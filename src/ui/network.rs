use super::*;
use crate::online::{self, Backend, Book, Entry};
use std::fs;
fn chapter(book: Book, root: PathBuf) -> books::Result<Output> {
    let path = book.cache(&root);
    let s = match book.content() {
        Ok(s) => {
            fs::write(&path, &s)?;
            s
        }
        Err(e) => {
            if let Ok(s) = fs::read_to_string(&path) {
                return Ok(Output::Chapter(book, path, s, true));
            } else {
                return Err(e);
            }
        }
    };
    Ok(Output::Chapter(book, path, s, false))
}
impl App {
    pub(super) unsafe fn network(&mut self, id: usize) -> books::Result<()> {
        let rules = self.config.join("sources.json");
        let endpoint = self.config.join("legado.txt");
        match id {
            IMPORT_RULES => {
                let Some(path) = pick(self.h, "Reader JSON\0*.json\0") else {
                    return Ok(());
                };
                if fs::metadata(&path)?.len() > 2_000_000 {
                    return Err("书源文件过大".into());
                }
                let raw = fs::read_to_string(path)?;
                let list = online::rules(&raw)?;
                if ask(
                    self.h,
                    &format!(
                        "导入 {} 个书源并替换当前自定义列表？仅使用可信来源。",
                        list.len()
                    ),
                    MB_YESNO,
                ) == IDYES
                {
                    fs::write(rules, raw)?
                }
            }
            SEARCH_WEB => {
                let raw = fs::read_to_string(rules)
                    .unwrap_or_else(|_| include_str!("../../misc/bs.json").to_string());
                let mut list = online::rules(&raw)?;
                let items = list
                    .iter()
                    .map(|r| {
                        format!(
                            "{}   {}",
                            r["title"].as_str().unwrap_or("书源"),
                            r["host"].as_str().unwrap_or("")
                        )
                    })
                    .collect::<Vec<_>>();
                let Some(i) = self.choose("选择书源 · 双击打开", &items) else {
                    return Ok(());
                };
                let source = list.remove(i);
                let Some(q) = self.prompt("搜索书名或作者", "") else {
                    return Ok(());
                };
                self.start(Box::new(move |_, _| {
                    let _rt = pdf::Runtime::init()?;
                    let results = online::search(&source, &q)?;
                    Ok(Output::Results(Backend::Web(source), results))
                }));
            }
            WEB_URL => {
                let Some(url) = self.prompt("输入章节目录页网址", "https://") else {
                    return Ok(());
                };
                self.catalog(online::simple(), Entry::direct(&url))
            }
            SHELF => {
                let initial = fs::read_to_string(&endpoint)
                    .unwrap_or_else(|_| "http://192.168.1.100:1122".into());
                let Some(mut base) = self.prompt("Legado · 输入手机 Web 服务地址", &initial)
                else {
                    return Ok(());
                };
                if !base.contains("://") {
                    base = format!("http://{base}")
                }
                self.start(Box::new(move |_, _| {
                    let _rt = pdf::Runtime::init()?;
                    let results = online::shelf(&base)?;
                    fs::write(endpoint, &base)?;
                    Ok(Output::Results(Backend::Legado(base), results))
                }));
            }
            REFRESH | SYNC | PREV_CH | NEXT_CH | RELOAD => {
                let Some(mut book) = self.remote.clone() else {
                    return Err("请先打开在线书籍".into());
                };
                let pos = self.position();
                if id == PREV_CH || id == NEXT_CH {
                    let i = if id == PREV_CH {
                        book.index.saturating_sub(1)
                    } else {
                        book.index + 1
                    };
                    self.goto_chapter(i);
                    return Ok(());
                }
                let root = self.config.clone();
                self.start(Box::new(move |_, _| {
                    let _rt = pdf::Runtime::init()?;
                    if id == SYNC {
                        book.save(pos)?;
                        return Ok(Output::Notice("已将当前章节与位置同步到 Legado。".into()));
                    }
                    if id == REFRESH {
                        book = book.refresh(pos)?;
                    } else {
                        book.pos = pos
                    }
                    chapter(book, root)
                }))
            }
            _ => (),
        }
        Ok(())
    }
    pub(super) unsafe fn catalog(&mut self, source: Backend, entry: Entry) {
        let root = self.config.clone();
        self.start(Box::new(move |_, _| {
            let _rt = pdf::Runtime::init()?;
            chapter(Book::load(source, entry)?, root)
        }))
    }
    pub(super) unsafe fn goto_chapter(&mut self, i: usize) {
        let Some(mut book) = self.remote.clone() else {
            return;
        };
        if i >= book.chapters.len() || i == book.index {
            return;
        }
        book.index = i;
        book.pos = 0;
        let root = self.config.clone();
        self.start(Box::new(move |_, _| {
            let _rt = pdf::Runtime::init()?;
            chapter(book, root)
        }))
    }
    pub(super) unsafe fn display_chapter(
        &mut self,
        book: Book,
        path: PathBuf,
        s: String,
        cached: bool,
    ) {
        self.changed(path);
        self.frame = None;
        label(
            self.h,
            &format!(
                "{} · {} — Reader",
                book.entry.name, book.chapters[book.index].0
            ),
        );
        label(self.controls[FIND], "查找");
        let combo = self.controls[TOC];
        SendMessageW(combo, WM_SETREDRAW, 0, 0);
        for (name, _) in &book.chapters {
            SendMessageW(combo, CB_ADDSTRING, 0, wide(name).as_ptr() as isize);
        }
        SendMessageW(combo, CB_SETCURSEL, book.index, 0);
        SendMessageW(combo, WM_SETREDRAW, 1, 0);
        InvalidateRect(combo, null(), 1);
        self.text = Arc::new(s.replace('\n', "\r\n"));
        label(self.body, &self.text);
        ShowWindow(self.body, SW_SHOW);
        self.jump(book.pos);
        self.remote = Some(book);
        if cached {
            ask(self.h, "在线读取失败，已显示上次缓存。", MB_ICONINFORMATION);
        }
    }
}
