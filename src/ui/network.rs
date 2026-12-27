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
                        return Ok(Output::Synced((book.index, pos), true));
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
        self.set_sync(None);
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
        let old = self.sync;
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
        if let Some(sync) = old.filter(|_| !cached) {
            let next =
                if book.index == book.server_position().0 && book.pos == book.server_position().1 {
                    SyncState {
                        local: (book.index, self.position()),
                        server: book.server_position(),
                    }
                } else {
                    sync
                };
            self.set_sync(Some(next));
        }
        self.remote = Some(book);
        if cached {
            ask(self.h, "在线读取失败，已显示上次缓存。", MB_ICONINFORMATION);
        }
    }
}

type Position = (usize, usize);
#[derive(Clone, Copy)]
pub(super) struct SyncState {
    local: Position,
    server: Position,
}
impl App {
    pub(super) unsafe fn set_sync(&mut self, state: Option<SyncState>) {
        self.sync = state;
        CheckMenuItem(
            GetSubMenu(self.bar, 4),
            AUTO_SYNC as u32,
            MF_BYCOMMAND
                | if self.sync.is_some() {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                },
        );
        if self.sync.is_some() {
            SetTimer(self.h, 4, 10000, None);
        } else {
            KillTimer(self.h, 4);
        }
    }
    pub(super) unsafe fn toggle_sync(&mut self) {
        if self.sync.is_some() {
            self.set_sync(None);
            return;
        }
        let Some(book) = self
            .remote
            .as_ref()
            .filter(|b| matches!(b.source, Backend::Legado(_)))
        else {
            ask(self.h, "请先打开 Legado 书籍。", MB_OK);
            return;
        };
        self.set_sync(Some(SyncState {
            local: (book.index, self.position()),
            server: book.server_position(),
        }));
        label(self.status, "本书已开启双向进度同步")
    }
    pub(super) unsafe fn tick(&mut self) {
        if self.rx.is_some() {
            return;
        }
        let (Some(state), Some(book)) = (self.sync, self.remote.clone()) else {
            return;
        };
        let now = (book.index, self.position());
        let root = self.config.clone();
        self.start(Box::new(move |_, _| {
            let _rt = pdf::Runtime::init()?;
            let remote = book.remote_entry()?;
            let changed = remote.position() != state.server;
            if changed && remote.position() != now {
                if now != state.local {
                    return Err(
                        "两端进度都已变化，已暂停同步。F5 采用手机进度，F9 采用电脑进度。".into(),
                    );
                }
                return chapter(Book::load(book.source, remote)?, root);
            }
            if now != state.local && remote.position() != now {
                book.save(now.1)?;
                return Ok(Output::Synced(now, false));
            }
            Ok(Output::Tick)
        }));
    }
    pub(super) unsafe fn synced(&mut self, pos: Position) {
        if self.sync.is_some() {
            self.sync = Some(SyncState {
                local: pos,
                server: pos,
            });
        }
    }
}
