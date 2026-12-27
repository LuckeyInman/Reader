use quick_xml::{
    events::{BytesStart, Event},
    Reader,
};
use std::{
    collections::HashMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use zip::ZipArchive;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const MAX: usize = 64 * 1024 * 1024;
pub fn extension(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn decode(b: &[u8]) -> String {
    if let Some((enc, n)) = encoding_rs::Encoding::for_bom(b) {
        return enc.decode(&b[n..]).0.into_owned();
    }
    match std::str::from_utf8(b) {
        Ok(s) => s.into(),
        Err(_) => encoding_rs::GB18030.decode(b).0.into_owned(),
    }
}
fn bounded(r: impl Read, left: &mut usize) -> Result<String> {
    let mut buf = Vec::new();
    r.take(*left as u64 + 1).read_to_end(&mut buf)?;
    if buf.len() > *left {
        return Err("正文超过 64 MiB".into());
    }
    *left -= buf.len();
    Ok(decode(&buf))
}
fn attr(t: &BytesStart, key: &[u8]) -> Option<String> {
    t.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == key)
        .and_then(|a| a.unescape_value().ok().map(|v| v.into_owned()))
}
fn elements(s: &str, mut visit: impl FnMut(&BytesStart)) -> Result<()> {
    let mut r = Reader::from_str(s);
    loop {
        match r.read_event()? {
            Event::Start(t) | Event::Empty(t) => visit(&t),
            Event::Eof => break,
            _ => (),
        }
    }
    Ok(())
}
fn package_path(opf: &str, href: &str) -> Result<String> {
    let decoded =
        percent_encoding::percent_decode_str(href.split('#').next().unwrap_or("")).decode_utf8()?;
    let mut parts = opf.split('/').collect::<Vec<_>>();
    parts.pop();
    if decoded.starts_with('/') {
        parts.clear()
    }
    for c in decoded.split('/') {
        match c {
            "" | "." => (),
            ".." => {
                parts.pop().ok_or("EPUB 路径无效")?;
            }
            _ => parts.push(c),
        }
    }
    Ok(parts.join("/"))
}
fn epub_order(zip: &mut ZipArchive<File>, left: &mut usize) -> Result<Vec<String>> {
    let container = bounded(zip.by_name("META-INF/container.xml")?, left)?;
    let mut root = None;
    elements(&container, |t| {
        if t.local_name().as_ref() == b"rootfile" && root.is_none() {
            root = attr(t, b"full-path")
        }
    })?;
    let root = root.ok_or("EPUB 缺少 OPF")?;
    let xml = bounded(zip.by_name(&root)?, left)?;
    let mut manifest = HashMap::new();
    let mut spine = vec![];
    elements(&xml, |t| match t.local_name().as_ref() {
        b"item" => {
            if let (Some(id), Some(href)) = (attr(t, b"id"), attr(t, b"href")) {
                let mime = attr(t, b"media-type").unwrap_or_default();
                if mime.contains("html") || mime.is_empty() {
                    manifest.insert(id, href);
                }
            }
        }
        b"itemref" => {
            if let Some(id) = attr(t, b"idref") {
                spine.push(id)
            }
        }
        _ => (),
    })?;
    spine
        .iter()
        .filter_map(|id| manifest.get(id))
        .map(|h| package_path(&root, h))
        .collect()
}
fn line(out: &mut String) {
    if !out.ends_with('\n') && !out.is_empty() {
        out.push('\n')
    }
}
fn entities(text: &str) -> String {
    quick_xml::escape::unescape_with(text, |name| match name {
        "nbsp" => Some(" "),
        "mdash" => Some("—"),
        "hellip" => Some("…"),
        "ldquo" => Some("“"),
        "rdquo" => Some("”"),
        _ => quick_xml::escape::resolve_xml_entity(name),
    })
    .map(|v| v.into_owned())
    .unwrap_or_else(|_| text.to_string())
}
pub fn markup(s: &str) -> Result<String> {
    let mut r = Reader::from_str(s);
    r.config_mut().check_end_names = false;
    r.config_mut().allow_unmatched_ends = true;
    let mut out = String::new();
    let mut skip = String::new();
    let mut title = false;
    loop {
        let event = r.read_event()?;
        let opening = matches!(event, Event::Start(_));
        match event {
            Event::Start(t) | Event::Empty(t) if skip.is_empty() => {
                let tag = String::from_utf8_lossy(t.local_name().as_ref()).to_ascii_lowercase();
                match tag.as_str() {
                    "script" | "style" | "head" | "binary" | "description" | "noscript"
                        if opening =>
                    {
                        skip = tag
                    }
                    "title" => title = true,
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "h" | "subtitle" => {
                        line(&mut out);
                        out.push_str("## ")
                    }
                    "p" => {
                        line(&mut out);
                        if title {
                            out.push_str("## ")
                        }
                    }
                    "pstyle"
                        if attr(&t, b"val")
                            .unwrap_or_default()
                            .to_lowercase()
                            .starts_with("heading") =>
                    {
                        out.push_str("## ")
                    }
                    "li" => {
                        line(&mut out);
                        out.push_str("- ")
                    }
                    "br" | "div" | "tr" | "section" | "pagebreak" => line(&mut out),
                    "tab" | "td" | "s" => out.push(' '),
                    _ => (),
                }
            }
            Event::End(t) => {
                let name = String::from_utf8_lossy(t.local_name().as_ref()).to_ascii_lowercase();
                if name == skip {
                    skip.clear()
                } else if skip.is_empty() {
                    match name.as_str() {
                        "title" => title = false,
                        "p" | "h" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "div" | "li"
                        | "tr" => line(&mut out),
                        _ => (),
                    }
                }
            }
            Event::Text(t) if skip.is_empty() => {
                let txt = String::from_utf8_lossy(t.as_ref());
                if !txt.trim().is_empty() || !txt.contains('\n') {
                    out.push_str(&entities(&txt))
                }
            }
            Event::CData(t) if skip.is_empty() => {
                out.push_str(&String::from_utf8_lossy(t.as_ref()))
            }
            Event::Eof => break,
            _ => (),
        }
        if out.len() > MAX {
            return Err("正文过大".into());
        }
    }
    Ok(out)
}
pub fn read(path: &Path) -> Result<String> {
    let ext = extension(path);
    let mut left = MAX;
    let book = match ext.as_str() {
        // 3.x HeaderBase starts with the offset of its packed UTF-16LE body.
        "ol" | "web" => {
            let mut bytes = Vec::new();
            File::open(path)?
                .take(MAX as u64 + 1)
                .read_to_end(&mut bytes)?;
            let first = bytes.get(..4).ok_or("旧版缓存缺少文件头")?;
            let start = u32::from_le_bytes(first.try_into()?) as usize;
            let min = if ext == "ol" { 48 } else { 32 };
            if start < min
                || start >= bytes.len()
                || bytes.len() > MAX
                || (bytes.len() - start) % 2 != 0
            {
                return Err("旧版缓存为空、损坏或超过 64 MiB".into());
            }
            encoding_rs::UTF_16LE.decode(&bytes[start..]).0.into_owned()
        }
        "epub" | "docx" | "odt" | "odp" | "pptx" | "fb2z" | "fbz" | "sxw" | "ods" => {
            let mut zip = ZipArchive::new(File::open(path)?)?;
            if zip.len() > 30000 {
                return Err("压缩包内文件过多".into());
            }
            let names = match ext.as_str() {
                "epub" => epub_order(&mut zip, &mut left)?,
                "docx" => vec!["word/document.xml".into()],
                "pptx" => {
                    let mut slides: Vec<_> = zip
                        .file_names()
                        .filter_map(|s| {
                            Some((
                                s.strip_prefix("ppt/slides/slide")?
                                    .strip_suffix(".xml")?
                                    .parse::<u32>()
                                    .ok()?,
                                s.to_owned(),
                            ))
                        })
                        .collect();
                    slides.sort();
                    slides.into_iter().map(|(_, s)| s).collect()
                }
                "fb2z" | "fbz" => zip
                    .file_names()
                    .filter(|s| s.to_lowercase().ends_with(".fb2"))
                    .map(str::to_owned)
                    .collect(),
                _ => vec!["content.xml".into()],
            };
            if names.len() > 10000 {
                return Err("章节数过多".into());
            }
            let mut text = String::new();
            for (i, name) in names.iter().enumerate() {
                let xml = bounded(zip.by_name(name)?, &mut left)?;
                if ext == "pptx" {
                    text.push_str(&format!("## 幻灯片 {}\n", i + 1))
                }
                text.push_str(&markup(&xml)?);
                text.push_str("\n\n");
                if text.len() > MAX {
                    return Err("正文过大".into());
                }
            }
            text
        }
        "html" | "htm" | "xhtml" | "fb2" | "fodt" | "xml" | "xht" => {
            markup(&bounded(File::open(path)?, &mut left)?)?
        }
        #[cfg(windows)]
        "mobi" | "azw" | "azw3" | "prc" => crate::kindle::read(path)?,
        "txt" | "md" | "markdown" | "text" | "log" | "csv" | "tsv" | "rst" | "org" | "adoc"
        | "srt" | "vtt" | "mdown" => bounded(File::open(path)?, &mut left)?,
        _ => return Err("不支持此文件格式".into()),
    };
    if book.trim().is_empty() {
        return Err("未找到正文，请检查格式或加密状态".into());
    }
    Ok(book
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\0', ""))
}
pub fn heading(s: &str) -> bool {
    let s = s.trim_start();
    s.starts_with('#')
        || (s.chars().take(101).count() <= 100
            && (s.starts_with('第') && s.contains(['章', '节', '回', '卷', '部', '篇'])
                || s.get(..8)
                    .is_some_and(|x| x.eq_ignore_ascii_case("chapter "))))
}
pub fn markdown(s: &str) -> String {
    let mut out = String::new();
    for l in s.split_inclusive('\n') {
        if heading(l) && !l.trim_start().starts_with('#') {
            out.push_str("## ")
        }
        out.push_str(l)
    }
    out
}
pub fn split(mut s: &str, limit: usize) -> Vec<&str> {
    assert!(limit >= 2);
    let mut chunks = vec![];
    while !s.is_empty() {
        let mut end = s.len();
        let mut last = 0;
        let mut title = 0;
        for (n, (i, c)) in s.char_indices().enumerate() {
            if n == limit {
                end = if title > 0 {
                    title
                } else if last > 0 {
                    last
                } else if c == '\n' && s[..i].ends_with('\r') {
                    i - 1
                } else {
                    i
                };
                break;
            }
            if n >= limit / 2 && c == '\n' {
                last = i + 1;
                if s[last..].starts_with(['#', '第']) {
                    title = last
                }
            }
        }
        chunks.push(&s[..end]);
        s = &s[end..];
    }
    chunks
}
pub fn export(parent: &Path, book: &Path, s: &str, limit: usize) -> Result<PathBuf> {
    use std::io::Write;
    if s.trim().is_empty() {
        return Err("没有可导出的内容".into());
    }
    let name: String = book
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .take(50)
        .collect();
    let dir = parent.join(format!(
        "Reader-{}-{}",
        name,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis()
    ));
    std::fs::create_dir(&dir)?;
    for (i, part) in split(s, limit).iter().enumerate() {
        let file = format!("R-{}-{:04}.md", name, i + 1);
        let mut f = File::create_new(dir.join(file))?;
        write!(f, "# {} · {:04}\n\n{}", name, i + 1, part)?;
    }
    Ok(dir)
}
