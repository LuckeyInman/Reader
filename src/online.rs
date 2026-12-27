use crate::{books::Result, http};
use serde_json::{json, Value as V};
use std::{
    collections::HashSet,
    ffi::{c_void, CStr, CString},
    hash::{Hash, Hasher},
    path::PathBuf,
};
fn field<'a>(r: &'a V, k: &str) -> &'a str {
    r[k].as_str().unwrap_or_default()
}
fn enabled(r: &V, k: &str) -> bool {
    r[k] == true || r[k] == 1
}
fn encode(bytes: &[u8]) -> String {
    percent_encoding::percent_encode(bytes, percent_encoding::NON_ALPHANUMERIC).to_string()
}

extern "C" {
    fn reader_xpath(
        bytes: *const u8,
        len: i32,
        expr: *const i8,
        body: i32,
        emit: unsafe extern "C" fn(*mut c_void, *const u8) -> i32,
        arg: *mut c_void,
    ) -> i32;
}
#[derive(Default)]
struct Hits {
    bytes: usize,
    items: Vec<String>,
}
unsafe extern "C" fn collect(ctx: *mut c_void, ptr: *const u8) -> i32 {
    let list = &mut *ctx.cast::<Hits>();
    let s = CStr::from_ptr(ptr.cast()).to_string_lossy();
    list.bytes += s.len();
    if list.bytes > 16 * 1024 * 1024 || list.items.len() >= 50000 {
        return 0;
    }
    list.items.push(s.trim().to_owned());
    1
}
fn extract(doc: &str, expr: &str, body: bool) -> Result<Vec<String>> {
    if expr.is_empty() {
        return Ok(vec![]);
    }
    if doc.trim_start().starts_with(['{', '[']) {
        let value: V = serde_json::from_str(doc)?;
        let (prefix, key) = if let Some(s) = expr
            .strip_prefix("concat(")
            .and_then(|s| s.strip_suffix(')'))
        {
            let (pref, path) = s.split_once(',').ok_or("concat 参数不正确")?;
            (pref.trim().trim_matches(['\'', '"']), path.trim())
        } else {
            ("", expr)
        };
        let mut nodes = vec![&value];
        let keys = key.trim_start_matches('$').replace(['[', ']', '.'], "/");
        for part in keys.split('/').filter(|s| !s.is_empty()) {
            let k = part.trim_matches(['\'', '"']);
            let mut next = vec![];
            for n in nodes {
                if k == "*" {
                    if let Some(a) = n.as_array() {
                        next.extend(a)
                    }
                } else if let Some(child) = n.get(k).or_else(|| n.get(k.parse::<usize>().ok()?)) {
                    next.push(child)
                }
            }
            if next.len() > 50000 {
                return Err("返回条目过多".into());
            }
            nodes = next;
        }
        let mut list = Hits::default();
        for n in nodes {
            let s = match n {
                V::String(v) => v.to_owned(),
                _ => n.to_string(),
            };
            list.bytes += prefix.len() + s.len();
            if list.bytes > 16 * 1024 * 1024 {
                return Err("返回内容过大".into());
            }
            list.items.push(format!("{prefix}{s}"))
        }
        return Ok(list.items);
    }
    let mut hits = Hits::default();
    let exp = CString::new(expr)?;
    if unsafe {
        reader_xpath(
            doc.as_ptr(),
            doc.len() as i32,
            exp.as_ptr(),
            body as i32,
            collect,
            (&mut hits as *mut Hits).cast(),
        )
    } == 0
    {
        return Err("无法解析网页或 XPath，或结果超过限制".into());
    }
    Ok(hits.items)
}
pub fn rules(s: &str) -> Result<Vec<V>> {
    let v: V = serde_json::from_str(s.trim_start_matches('\u{feff}'))?;
    let list = match v {
        V::Array(a) => a,
        other => vec![other],
    };
    if list.is_empty()
        || list.len() > 500
        || list
            .iter()
            .any(|r| field(r, "queryUrl").is_empty() || field(r, "contentXpath").is_empty())
    {
        return Err("请选择 Reader 的书源 JSON 文件".into());
    }
    Ok(list)
}
#[derive(Clone)]
pub enum Backend {
    Web(V),
    Legado(String),
}
#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub author: String,
    url: String,
    idx: usize,
    pos: usize,
}
impl Entry {
    pub fn direct(url: &str) -> Self {
        Self {
            name: "网页阅读".into(),
            author: String::new(),
            url: url.into(),
            idx: 0,
            pos: 0,
        }
    }
    pub fn label(&self) -> String {
        format!("{}    {}", self.name, self.author)
    }
}
#[derive(Clone)]
pub struct Book {
    pub source: Backend,
    pub entry: Entry,
    pub chapters: Vec<(String, String)>,
    pub index: usize,
    pub pos: usize,
}
fn data(response: &str) -> Result<V> {
    let mut reply: V = serde_json::from_str(response)?;
    if reply["isSuccess"] != true {
        return Err(format!("Legado 请求失败 {}", field(&reply, "errorMsg")).into());
    }
    Ok(reply["data"].take())
}
fn legado_url(base: &str, method: &str, book: &str) -> String {
    format!(
        "{}/{method}?url={}",
        base.trim_end_matches('/'),
        encode(book.as_bytes())
    )
}
pub fn shelf(base: &str) -> Result<Vec<Entry>> {
    let v = data(&http::get(&format!(
        "{}/getBookshelf",
        base.trim_end_matches('/')
    ))?)?;
    Ok(v.as_array()
        .ok_or("书架格式无效")?
        .iter()
        .filter(|x| !field(x, "bookUrl").is_empty())
        .map(|x| Entry {
            name: field(x, "name").into(),
            author: field(x, "author").into(),
            url: field(x, "bookUrl").into(),
            idx: x["durChapterIndex"].as_u64().unwrap_or(0) as usize,
            pos: x["durChapterPos"].as_u64().unwrap_or(0) as usize,
        })
        .collect())
}
pub fn search(rule: &V, keyword: &str) -> Result<Vec<Entry>> {
    let key = if rule["queryCharset"] == 2 {
        encode(&encoding_rs::GBK.encode(keyword).0)
    } else {
        encode(keyword.as_bytes())
    };
    let url = field(rule, "queryUrl").replace("%s", &key);
    let params = field(rule, "queryParams").replace("%s", &key);
    let html = http::request(
        &url,
        (rule["queryMethod"] == 1).then_some((
            "Content-Type: application/x-www-form-urlencoded\r\n",
            params.as_str(),
        )),
    )?;
    let names = extract(&html, field(rule, "bookNameXpath"), false)?;
    let links = extract(&html, field(rule, "bookMainpageXpath"), false)?;
    let authors = extract(&html, field(rule, "bookAuthorXpath"), false)?;
    Ok(names
        .into_iter()
        .zip(links)
        .enumerate()
        .filter_map(|(i, (name, s))| {
            Some(Entry {
                name,
                url: http::join(&url, &s).ok()?,
                author: authors.get(i).cloned().unwrap_or_default(),
                idx: 0,
                pos: 0,
            })
        })
        .collect())
}
fn next(rule: &V, prefix: &str, html: &str, url: &str) -> Result<Option<String>> {
    let mut tag = prefix.to_string();
    tag[..1].make_ascii_uppercase();
    if !enabled(rule, &format!("enable{tag}Next")) {
        return Ok(None);
    }
    let links = extract(html, field(rule, &format!("{prefix}NextUrlXpath")), false)?;
    let key = field(rule, &format!("{prefix}NextKeyword"));
    let i = if key.is_empty() {
        Some(0)
    } else {
        extract(
            html,
            field(rule, &format!("{prefix}NextKeywordXpath")),
            false,
        )?
        .iter()
        .position(|s| s.contains(key))
    };
    i.and_then(|i| links.get(i))
        .map(|s| http::join(url, s))
        .transpose()
}
impl Book {
    pub fn load(source: Backend, entry: Entry) -> Result<Self> {
        let mut chapters = vec![];
        match &source {
            Backend::Legado(base) => {
                let list = data(&http::get(&legado_url(base, "getChapterList", &entry.url))?)?;
                for item in list.as_array().ok_or("Legado 目录无效")? {
                    chapters.push((field(item, "title").to_owned(), String::new()))
                }
            }
            Backend::Web(r) => {
                let mut url = entry.url.clone();
                if enabled(r, "enableChapterPage") {
                    let p = extract(&http::get(&url)?, field(r, "chapterPageXpath"), false)?;
                    url = http::join(&url, p.first().ok_or("没有找到目录链接")?)?;
                }
                let mut visited = HashSet::new();
                for _ in 0..50 {
                    if !visited.insert(url.clone()) {
                        break;
                    }
                    let doc = http::get(&url)?;
                    let titles = extract(&doc, field(r, "chapterTitleXpath"), false)?;
                    let links = extract(&doc, field(r, "chapterUrlXpath"), false)?;
                    for (title, href) in titles.into_iter().zip(links) {
                        if let Ok(link) = http::join(&url, &href) {
                            if !title.is_empty() {
                                chapters.push((title, link))
                            }
                        }
                    }
                    if chapters.len() > 50000 {
                        return Err("目录过长".into());
                    }
                    if let Some(more) = next(r, "chapter", &doc, &url)? {
                        url = more
                    } else {
                        break;
                    }
                }
            }
        }
        if chapters.is_empty() || chapters.len() > 50000 {
            return Err("目录为空或过长，请检查书源规则".into());
        }
        let index = entry.idx.min(chapters.len() - 1);
        Ok(Self {
            source,
            index,
            pos: entry.pos,
            entry,
            chapters,
        })
    }
    pub fn cache(&self, root: &std::path::Path) -> PathBuf {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.entry.url.hash(&mut h);
        if let Backend::Legado(b) = &self.source {
            b.hash(&mut h)
        }
        self.chapters[self.index].hash(&mut h);
        let name: String = self
            .entry
            .name
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(30)
            .collect();
        root.join(format!(
            "R-{name}-{:016x}-{}.md",
            h.finish(),
            self.index + 1
        ))
    }
    pub fn content(&self) -> Result<String> {
        let mut body = String::new();
        match &self.source {
            Backend::Legado(b) => {
                let link = format!(
                    "{}&index={}",
                    legado_url(b, "getBookContent", &self.entry.url),
                    self.index
                );
                body = data(&http::get(&link)?)?
                    .as_str()
                    .ok_or("Legado 正文为空")?
                    .to_string();
            }
            Backend::Web(r) => {
                let mut url = self.chapters[self.index].1.clone();
                let mut visited = HashSet::new();
                for _ in 0..30 {
                    if !visited.insert(url.clone()) {
                        break;
                    }
                    let doc = http::get(&url)?;
                    let parts = extract(&doc, field(r, "contentXpath"), true)?;
                    body.push_str(&parts.join("\n"));
                    body.push('\n');
                    if body.len() > 16 * 1024 * 1024 {
                        return Err("章节过长".into());
                    }
                    if let Some(more) = next(r, "content", &doc, &url)? {
                        url = more
                    } else {
                        break;
                    }
                }
                let key = field(r, "contentFilterKeyword");
                if !key.is_empty() {
                    if r["contentFilterType"] == 1 {
                        body = body.replace(key, "")
                    }
                    if r["contentFilterType"] == 2 {
                        body = regex_lite::Regex::new(key)?
                            .replace_all(&body, "")
                            .into_owned()
                    }
                }
            }
        }
        if body.trim().is_empty() {
            return Err("未提取到正文，请检查书源或访问权限".into());
        }
        Ok(
            format!("## {}\n\n{}", self.chapters[self.index].0, body.trim())
                .replace("\r\n", "\n")
                .replace('\0', ""),
        )
    }
    pub fn save(&self, pos: usize) -> Result<()> {
        let Backend::Legado(base) = &self.source else {
            return Err("请先打开 Legado 书籍".into());
        };
        let payload = json!({"name":self.entry.name,"author":self.entry.author,"durChapterIndex":self.index,
            "durChapterTitle":self.chapters[self.index].0,"durChapterPos":pos,
            "durChapterTime":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis()as u64});
        data(&http::request(
            &format!("{}/saveBookProgress", base.trim_end_matches('/')),
            Some((
                "Content-Type: application/json; charset=utf-8\r\n",
                &payload.to_string(),
            )),
        )?)?;
        Ok(())
    }
}
pub fn simple() -> Backend {
    Backend::Web(
        json!({"chapterTitleXpath":"//a[@href]","chapterUrlXpath":"//a/@href","contentXpath":"(//article|//*[@id='content']|//*[@class='content'])[1]"}),
    )
}
#[cfg(test)]
#[test]
fn rules_and_links() {
    let _rt = crate::pdf::Runtime::init().unwrap();
    assert_eq!(
        http::join("https://example.com/books/1", "../c").unwrap(),
        "https://example.com/c"
    );
    let html = "<article>A<br>B</article><a href='/book'>书名</a>";
    assert_eq!(extract(html, "//article", true).unwrap(), ["A\nB"]);
    assert_eq!(extract(html, "//a/@href", false).unwrap(), ["/book"]);
    assert_eq!(
        extract(
            r#"{"a":[{"url":"b"}]}"#,
            "concat('prefix/', /a/*/url)",
            false
        )
        .unwrap(),
        ["prefix/b"]
    );
    assert!(rules(include_str!("../misc/bs.json")).unwrap().len() > 1);
}

#[test]
fn loopback_legado() {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    let _rt = crate::pdf::Runtime::init().unwrap();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let handler = std::thread::spawn(move || {
        for (method, answer) in [
            (
                "GET /getBookshelf ",
                json!([{"name":"本地书","author":"作者","bookUrl":"content://a b","durChapterIndex":1,"durChapterPos":12}]),
            ),
            (
                "GET /getChapterList?url=content%3A%2F%2Fa%20b ",
                json!([{"title":"一"},{"title":"二"}]),
            ),
            (
                "GET /getBookContent?url=content%3A%2F%2Fa%20b&index=1 ",
                json!("测试正文"),
            ),
            ("POST /saveBookProgress ", json!(true)),
        ] {
            let (mut stream, _) = server.accept().unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(line.starts_with(method), "{line}");
            let mut len = 0;
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap()
                }
            }
            if method.starts_with("POST") {
                let mut bytes = vec![0; len];
                reader.read_exact(&mut bytes).unwrap();
                let sent: V = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(sent["durChapterPos"], 17);
                assert_eq!(sent["durChapterIndex"], 1);
            }
            let body = json!({"isSuccess":true,"data":answer}).to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        }
    });
    let entry = shelf(&base).unwrap().remove(0);
    let book = Book::load(Backend::Legado(base), entry).unwrap();
    assert_eq!(book.pos, 12);
    assert!(book.content().unwrap().contains("测试正文"));
    book.save(17).unwrap();
    handler.join().unwrap();
}

impl Book {
    pub fn refresh(&self, pos: usize) -> Result<Self> {
        let mut entry = self.entry.clone();
        if let Backend::Legado(base) = &self.source {
            entry = shelf(base)?
                .into_iter()
                .find(|x| x.url == entry.url)
                .ok_or("Legado 书架中找不到本书")?;
        } else {
            entry.idx = self.index;
            entry.pos = pos
        }
        Self::load(self.source.clone(), entry)
    }
}

impl Book {
    pub fn server_position(&self) -> (usize, usize) {
        (self.entry.idx, self.entry.pos)
    }
    pub fn remote_entry(&self) -> Result<Entry> {
        let Backend::Legado(base) = &self.source else {
            return Err("请先打开 Legado 书籍".into());
        };
        shelf(base)?
            .into_iter()
            .find(|e| e.url == self.entry.url)
            .ok_or_else(|| "书架中找不到本书".into())
    }
}
impl Entry {
    pub fn position(&self) -> (usize, usize) {
        (self.idx, self.pos)
    }
}

#[test]
fn source_round_trip() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
    };
    let _rt = crate::pdf::Runtime::init().unwrap();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let handler = std::thread::spawn(move || {
        for (path, body) in [
            ("/q?kw=book", "<a href='list'>示例</a>"),
            ("/list", "<a href='./1'>第1章</a>"),
            (
                "/1",
                "<article>阅读<br>广告正文</article><a href='2'>下页</a>",
            ),
            ("/2", "<article>续页</article>"),
        ] {
            let (mut stream, _) = server.accept().unwrap();
            let mut r = BufReader::new(&mut stream);
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            assert!(line.starts_with(&format!("GET {path} ")), "{line}");
            loop {
                line.clear();
                if r.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
            }
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        }
    });
    let source = json!({"queryUrl":format!("{base}/q?kw=%s"),"bookNameXpath":"//a","bookMainpageXpath":"//a/@href",
        "chapterTitleXpath":"//a","chapterUrlXpath":"//a/@href","contentXpath":"//article",
        "contentFilterType":1,"contentFilterKeyword":"广告","enableContentNext":true,
        "contentNextUrlXpath":"//a/@href","contentNextKeywordXpath":"//a","contentNextKeyword":"下页"});
    let result = search(&source, "book").unwrap().remove(0);
    let book = Book::load(Backend::Web(source), result).unwrap();
    let text = book.content().unwrap();
    assert!(text.contains("阅读\n正文\n续页"), "{text}");
    handler.join().unwrap();
}
