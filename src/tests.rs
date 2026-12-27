use super::books::*;
use std::{fs, io::Write, path::Path};

#[test]
fn split_exact() {
    let s = format!(
        "{}😀\r\n第六章\n\n{}",
        "汉".repeat(19999),
        "a".repeat(67000)
    );
    for size in [2, 3, 11, 20000, 80000] {
        let chunks = split(&s, size);
        assert_eq!(chunks.concat(), s);
        assert!(chunks
            .iter()
            .all(|c| !c.is_empty() && !c.ends_with('\r') && c.chars().count() <= size));
    }
    let out = export(&std::env::temp_dir(), Path::new("书.txt"), &s, 20000).unwrap();
    assert!(fs::read_to_string(out.join("R-书-0001.md"))
        .unwrap()
        .ends_with('😀'));
    fs::remove_dir_all(out).unwrap();
}
#[test]
fn encodings() {
    assert_eq!(decode(&[0xff, 0xfe, 0x2d, 0x4e]), "中");
    assert_eq!(decode(&[0xd6, 0xd0]), "中");
    assert_eq!(markdown("第一章 阅读\nabc"), "## 第一章 阅读\nabc");
    let s = markup("<body><h1>标题</h1><p>a &amp; b</p><script>bad</script></body>").unwrap();
    assert_eq!(s, "## 标题\na & b\n");
}
fn archive(ext: &str, files: &[(&str, &str)]) -> String {
    let path = std::env::temp_dir().join(format!("book-{}.{ext}", std::process::id()));
    let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    for (name, xml) in files {
        z.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(xml.as_bytes()).unwrap()
    }
    z.finish().unwrap();
    let s = read(&path).unwrap();
    fs::remove_file(path).unwrap();
    s
}
#[test]
fn epub_order() {
    let s = archive(
        "epub",
        &[
            (
                "META-INF/container.xml",
                r#"<rootfile full-path="OPS/b.opf"/>"#,
            ),
            (
                "OPS/b.opf",
                r#"<package><manifest><item id="a" href="a.xhtml"/><item id="b" href="../b%20b.xhtml"/></manifest><spine><itemref idref="b"/><itemref idref="a"/></spine></package>"#,
            ),
            ("OPS/a.xhtml", "<p>end</p>"),
            ("b b.xhtml", "<p>start</p>"),
        ],
    );
    assert!(s.find("start").unwrap() < s.find("end").unwrap())
}
#[test]
fn office_and_fb2() {
    for (ext, part) in [
        ("fbz", "a.fb2"),
        ("odt", "content.xml"),
        ("docx", "word/document.xml"),
        ("pptx", "ppt/slides/slide1.xml"),
    ] {
        let text = archive(ext, &[(part, "<w:p><w:r><w:t>测试</w:t></w:r></w:p>")]);
        assert!(text.contains("测试"));
    }
}
#[cfg(windows)]
#[test]
fn system_pdf() {
    use crate::pdf;
    let _rt = pdf::Runtime::init().unwrap();
    let file = std::env::current_dir().unwrap().join("sample.pdf");
    let f = pdf::render(&file, 0).unwrap();
    assert_eq!(f.total, 1);
    assert!(f.pixels.iter().any(|c| *c < 128));
    #[cfg(feature = "full")]
    assert!(pdf::extract(&file, |_, _| true).unwrap().contains("Hello"));
}

#[cfg(windows)]
#[test]
fn comic_order() {
    let _rt = crate::pdf::Runtime::init().unwrap();
    let file = std::env::current_dir().unwrap().join("sample.cbz");
    let a = crate::pdf::render(&file, 0).unwrap();
    let b = crate::pdf::render(&file, 1).unwrap();
    assert_eq!((a.width, b.width, a.total), (2, 10, 2));
}

#[test]
fn legacy_cache() {
    for ext in ["ol", "web"] {
        let p = std::env::temp_dir().join(format!("legacy-{}.{ext}", std::process::id()));
        let mut buf = vec![0; 80];
        buf[0] = 80;
        for c in "正文😀".encode_utf16() {
            buf.extend_from_slice(&c.to_le_bytes());
        }
        fs::write(&p, &buf).unwrap();
        assert_eq!(read(&p).unwrap(), "正文😀");
        buf[0] = 255;
        fs::write(&p, &buf).unwrap();
        assert!(read(&p).is_err());
        fs::remove_file(p).unwrap();
    }
}
