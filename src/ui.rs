//! The main thread owns all HWNDs. Workers return plain data, never UI pointers.
use crate::{books, pdf};
use std::{
    cell::RefCell,
    ffi::{OsStr, OsString},
    mem::{size_of, zeroed},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, LibraryLoader::*},
    UI::{
        Controls::{
            Dialogs::*, EM_GETFIRSTVISIBLELINE, EM_LINEFROMCHAR, EM_LINEINDEX, EM_LINESCROLL,
            EM_SCROLLCARET, EM_SETLIMITTEXT, EM_SETMARGINS, EM_SETSEL,
        },
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};

const OPEN: usize = 1;
const PREV: usize = 2;
const NEXT: usize = 3;
const SMALL: usize = 4;
const LARGE: usize = 5;
const QUERY: usize = 6;
const FIND: usize = 7;
const EXPORT: usize = 8;
const GUIDE: usize = 9;
const TOC: usize = 10;
const MARK: usize = 11;
const BACK: usize = 12;
const DARK: usize = 13;
const FULL: usize = 14;
const QUIT: usize = 15;
const AUTO: usize = 16;
const RESET: usize = 17;
const STOP: usize = 18;
const LAST: usize = 19;
const COMPACT: usize = 24;
const ALPHA: usize = 25;
const EDIT: usize = 40;
const SAVE: usize = 41;
const SAVE_AS: usize = 42;
const SEARCH_WEB: usize = 50;
const IMPORT_RULES: usize = 51;
const WEB_URL: usize = 52;
const SHELF: usize = 53;
const REFRESH: usize = 54;
const RELOAD: usize = 55;
const PREV_CH: usize = 56;
const NEXT_CH: usize = 57;
const SYNC: usize = 58;
const AUTO_SYNC: usize = 59;
const SETUP: usize = 60;
const HELP: usize = 61;
const SCALE: [usize; 3] = [20000, 80000, 200000];
const FILES:&str="书籍与文档\0*.txt;*.ol;*.web;*.md;*.markdown;*.mdown;*.text;*.log;*.csv;*.tsv;*.org;*.adoc;*.rst;*.vtt;*.srt;*.epub;*.mobi;*.azw;*.azw3;*.prc;*.pdf;*.cbz;*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.tif;*.tiff;*.webp;*.fb2;*.fb2z;*.fbz;*.html;*.htm;*.xhtml;*.xht;*.xml;*.docx;*.pptx;*.odt;*.ods;*.odp;*.fodt;*.sxw\0PDF\0*.pdf\0所有文件\0*.*\0";
const INTRO:&str="Reader    /    阅读与整理\r\n\r\n按 Ctrl + O 打开，或将一本书拖到窗口中。\r\n\r\n阅读    用目录跳转章节，输入关键词查找正文。PDF 可输入页码跳转。\r\n\r\n整理    在「导出」菜单选择分卷大小，保存 UTF-8 Markdown。\r\n\r\n学习    在「导出」中配置 NotebookLM，再点击「导入笔记本」。";
fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
fn path(buf: &[u16]) -> PathBuf {
    OsString::from_wide(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]).into()
}
unsafe fn label(h: HWND, s: &str) {
    SetWindowTextW(h, wide(s).as_ptr());
}
unsafe fn ask(h: HWND, s: &str, style: u32) -> i32 {
    MessageBoxW(h, wide(s).as_ptr(), wide("Reader · Rust").as_ptr(), style)
}
unsafe fn pick(h: HWND, filter: &str) -> Option<PathBuf> {
    let mut buf = vec![0; 32768];
    let filter = wide(filter);
    let mut d: OPENFILENAMEW = zeroed();
    d.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    d.hwndOwner = h;
    d.lpstrFilter = filter.as_ptr();
    d.lpstrFile = buf.as_mut_ptr();
    d.nMaxFile = buf.len() as u32;
    d.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER | OFN_PATHMUSTEXIST;
    (GetOpenFileNameW(&mut d) != 0).then(|| path(&buf))
}
unsafe fn folder(h: HWND) -> Option<PathBuf> {
    let mut buf = [0; 260];
    let title = wide("选择保存 Markdown 分卷的位置");
    let mut b: BROWSEINFOW = zeroed();
    b.hwndOwner = h;
    b.lpszTitle = title.as_ptr();
    b.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
    let id = SHBrowseForFolderW(&b);
    if id.is_null() {
        return None;
    }
    let ok = SHGetPathFromIDListW(id, buf.as_mut_ptr());
    CoTaskMemFree(id.cast());
    (ok != 0).then(|| path(&buf))
}
unsafe fn launch(h: HWND, target: &OsStr) {
    if ShellExecuteW(
        h,
        wide("open").as_ptr(),
        wide(target).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    ) as isize
        <= 32
    {
        ask(
            h,
            "打开失败，请检查系统默认浏览器或文件夹。",
            MB_ICONWARNING,
        );
    }
}
unsafe fn guide(h: HWND) {
    if ask(h,"1. 在「导出」中配置目标笔记本。个人版需安装 notebooklm-py 并运行 notebooklm login。点击「导入笔记本」直接上传当前书籍或在线章节。\n2. 核对导出内容并登录 NotebookLM，创建或打开笔记本。\n3. 点击「添加来源 → 上传文件」，多选 .md 分卷，也可直接上传 PDF。\n4. 选中来源，提问「请按章节总结并标明引用」，或在工作室生成学习资料。\n\n仅上传有权分享的内容。也可 Ctrl+E 导出后手动添加。\n现在打开 NotebookLM？",MB_YESNO|MB_ICONINFORMATION)==IDYES{
        launch(h,OsStr::new("https://notebooklm.google.com/"));
    }
}
unsafe fn menu() -> HMENU {
    let bar = CreateMenu();
    for (title, items) in [
        (
            "文件",
            vec![
                (OPEN, "打开…\tCtrl+O"),
                (LAST, "上次阅读"),
                (EDIT, "编辑 / 结束编辑\tF2"),
                (SAVE, "保存\tCtrl+S"),
                (SAVE_AS, "另存为 UTF-8…\tCtrl+Shift+S"),
                (QUIT, "退出"),
            ],
        ),
        (
            "阅读",
            vec![
                (PREV, "上一页\tPgUp"),
                (NEXT, "下一页\tPgDn"),
                (FIND, "查找 / 跳页\tEnter"),
                (MARK, "添加书签\tCtrl+D"),
                (BACK, "返回书签\tCtrl+B"),
                (AUTO, "自动翻页 / 暂停\tF8"),
            ],
        ),
        (
            "显示",
            vec![
                (SMALL, "缩小"),
                (LARGE, "放大"),
                (RESET, "默认字号 / 整页"),
                (DARK, "切换纸色\tF6"),
                (FULL, "全屏 / 还原\tF11"),
                (COMPACT, "无边框阅读 / 还原\tF12"),
                (ALPHA, "切换窗口透明度\tF7"),
            ],
        ),
        (
            "导出",
            vec![
                (EXPORT, "导出 Markdown…\tCtrl+E"),
                (21, "每卷 2 万字符"),
                (22, "每卷 8 万字符"),
                (23, "每卷 20 万字符"),
                (STOP, "停止提取或导入"),
                (GUIDE, "一键导入 NotebookLM\tCtrl+I"),
                (SETUP, "配置目标笔记本…"),
                (HELP, "NotebookLM 使用说明"),
            ],
        ),
        (
            "在线",
            vec![
                (SEARCH_WEB, "选择书源并搜索…"),
                (IMPORT_RULES, "导入书源 JSON…"),
                (WEB_URL, "从目录网址打开…"),
                (SHELF, "Legado 书架…"),
                (PREV_CH, "上一章\tCtrl+PgUp"),
                (NEXT_CH, "下一章\tCtrl+PgDn"),
                (REFRESH, "刷新目录 / 拉取进度\tF5"),
                (RELOAD, "刷新本章\tCtrl+F5"),
                (SYNC, "推送到 Legado\tF9"),
                (AUTO_SYNC, "本书自动同步进度"),
            ],
        ),
    ] {
        let popup = CreatePopupMenu();
        for (id, s) in items {
            AppendMenuW(popup, MF_STRING, id, wide(s).as_ptr());
        }
        AppendMenuW(bar, MF_POPUP, popup as usize, wide(title).as_ptr());
    }
    bar
}

enum Output {
    Text(PathBuf, String),
    Page(PathBuf, pdf::Frame),
    Done(PathBuf),
    Results(crate::online::Backend, Vec<crate::online::Entry>),
    Chapter(crate::online::Book, PathBuf, String, bool),
    Notice(String),
    Tick,
    Synced((usize, usize), bool),
    Progress(String),
    Fail(String),
}
type Worker = Box<dyn FnOnce(&mpsc::Sender<Output>, &AtomicBool) -> books::Result<Output> + Send>;
struct App {
    h: HWND,
    bar: HMENU,
    controls: [HWND; 11],
    body: HWND,
    status: HWND,
    fonts: [HFONT; 2],
    brush: HBRUSH,
    file: PathBuf,
    editing: bool,
    sync: Option<network::SyncState>,
    remote: Option<crate::online::Book>,
    text: Arc<String>,
    toc: Vec<usize>,
    frame: Option<pdf::Frame>,
    zoom: i32,
    font: i32,
    pan: (i32, i32),
    area: RECT,
    search: usize,
    limit: usize,
    auto: bool,
    dark: bool,
    full: Option<RECT>,
    compact: bool,
    alpha: u8,
    rx: Option<mpsc::Receiver<Output>>,
    cancel: Arc<AtomicBool>,
    config: PathBuf,
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
unsafe fn control(h: HWND, class: &str, text: &str, style: u32, id: usize) -> HWND {
    CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        0,
        0,
        1,
        1,
        h,
        id as HMENU,
        GetModuleHandleW(null()),
        null(),
    )
}
unsafe fn font(size: i32) -> HFONT {
    CreateFontW(
        -size,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Microsoft YaHei UI").as_ptr(),
    )
}
impl App {
    unsafe fn new(h: HWND, bar: HMENU) -> Self {
        let mut controls = [null_mut(); 11];
        for (id, s) in [
            (OPEN, "打开"),
            (PREV, "上一页"),
            (NEXT, "下一页"),
            (SMALL, "A−"),
            (LARGE, "A+"),
            (FIND, "查找"),
            (EXPORT, "导出 MD"),
            (GUIDE, "导入笔记本"),
        ] {
            controls[id] = control(h, "BUTTON", s, WS_TABSTOP, id);
        }
        controls[QUERY] = control(
            h,
            "EDIT",
            "",
            WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            QUERY,
        );
        controls[TOC] = control(
            h,
            "COMBOBOX",
            "",
            WS_VSCROLL | WS_TABSTOP | CBS_DROPDOWNLIST as u32,
            TOC,
        );
        let body = control(
            h,
            "EDIT",
            INTRO,
            WS_TABSTOP
                | WS_VSCROLL
                | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY | ES_NOHIDESEL) as u32,
            30,
        );
        SendMessageW(body, EM_SETLIMITTEXT, 128 * 1024 * 1024, 0);
        let status = control(h, "STATIC", "", 0, 31);
        let config = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("ReaderRust");
        let _ = std::fs::create_dir_all(&config);
        let mut app = Self {
            h,
            bar,
            controls,
            body,
            status,
            fonts: [null_mut(); 2],
            brush: CreateSolidBrush(0xf5fafc),
            file: PathBuf::new(),
            editing: false,
            sync: None,
            remote: None,
            text: Arc::default(),
            toc: vec![],
            frame: None,
            zoom: 100,
            font: 20,
            pan: (0, 0),
            area: zeroed(),
            search: 0,
            limit: 80000,
            auto: false,
            dark: false,
            full: None,
            compact: false,
            alpha: 255,
            rx: None,
            cancel: Arc::default(),
            config,
        };
        app.fonts();
        app.layout();
        app.info();
        app
    }
    unsafe fn px(&self, n: i32) -> i32 {
        n * GetDpiForWindow(self.h).max(96) as i32 / 96
    }
    unsafe fn fonts(&mut self) {
        let old = self.fonts;
        self.fonts = [font(self.px(15)), font(self.px(self.font))];
        for h in self.controls.iter().skip(1).chain([&self.status]) {
            SendMessageW(*h, WM_SETFONT, self.fonts[0] as usize, 1);
        }
        SendMessageW(self.body, WM_SETFONT, self.fonts[1] as usize, 1);
        for f in old {
            if !f.is_null() {
                DeleteObject(f);
            }
        }
    }
    unsafe fn layout(&mut self) {
        let mut r = zeroed();
        GetClientRect(self.h, &mut r);
        let narrow = r.right < self.px(645);
        let pad = self.px(if narrow { 6 } else { 12 });
        let gap = self.px(6);
        let height = self.px(32);
        let mut x = pad;
        let mut y = pad;
        for (i, w) in [
            (OPEN, 64),
            (TOC, 162),
            (PREV, 68),
            (NEXT, 68),
            (SMALL, 42),
            (LARGE, 42),
            (QUERY, 140),
            (FIND, 56),
            (EXPORT, 84),
            (GUIDE, 120),
        ] {
            let visible =
                !self.compact && (!narrow || matches!(i, OPEN | TOC | GUIDE | QUERY | FIND));
            ShowWindow(self.controls[i], if visible { SW_SHOWNA } else { SW_HIDE });
            if !visible {
                continue;
            }
            let w = if narrow {
                match i {
                    OPEN => self.px(52),
                    TOC => r.right - pad * 2 - self.px(52) - gap,
                    GUIDE => self.px(104),
                    FIND => self.px(48),
                    _ => r.right - pad * 2 - self.px(152) - gap * 2,
                }
            } else {
                self.px(w)
            };
            if x + w > r.right - pad && x > pad {
                x = pad;
                y += height + gap
            }
            MoveWindow(
                self.controls[i],
                x,
                y,
                w,
                if i == TOC { self.px(340) } else { height },
                1,
            );
            x += w + gap;
        }
        let top = if self.compact { pad } else { y + height + pad };
        let bottom = (r.bottom - if self.compact { pad } else { self.px(38) }).max(top + 1);
        let width = (r.right - pad * 2).clamp(1, self.px(940));
        let left = (r.right - width) / 2;
        self.area = RECT {
            left: pad,
            right: r.right - pad,
            top,
            bottom,
        };
        MoveWindow(self.body, left, top, width, bottom - top, 1);
        let m = self.px(20).min(width / 12) as isize;
        SendMessageW(self.body, EM_SETMARGINS, 3, m | (m << 16));
        MoveWindow(
            self.status,
            pad,
            bottom + self.px(7),
            (r.right - pad * 2).max(1),
            self.px(28),
            1,
        );
        InvalidateRect(self.h, null(), 1);
    }
    unsafe fn info(&self) {
        let selected = SCALE.iter().position(|n| *n == self.limit).unwrap_or(1) as u32 + 21;
        CheckMenuRadioItem(GetSubMenu(self.bar, 3), 21, 23, selected, MF_BYCOMMAND);
        if self.editing {
            label(self.status, "编辑中    Ctrl+S 保存    F2 退出");
            return;
        }
        if let Some(b) = &self.remote {
            label(
                self.status,
                &format!(
                    "第 {} / {} 章   ·   Ctrl + PgDn 下一章",
                    b.index + 1,
                    b.chapters.len()
                ),
            );
            return;
        }
        let mode = if let Some(f) = &self.frame {
            format!(
                "{}   {} / {} 页    ·    {}%",
                books::extension(&self.file).to_ascii_uppercase(),
                f.page + 1,
                f.total,
                self.zoom
            )
        } else if self.file.as_os_str().is_empty() {
            "Ctrl + O 打开书籍".into()
        } else {
            format!("正文   {} 章    ·    字号 {}", self.toc.len(), self.font)
        };
        if self.area.right < self.px(475) {
            label(
                self.status,
                &format!("{} · {}万字/卷", mode, self.limit / 10000),
            );
            return;
        }
        label(
            self.status,
            &format!(
                "{}    ·    每卷 {} 万字{}    ·    {}",
                mode,
                self.limit / 10000,
                if self.auto {
                    "    ·    自动翻页"
                } else {
                    ""
                },
                if cfg!(feature = "full") {
                    "Full"
                } else {
                    "Lite"
                }
            ),
        );
    }
    unsafe fn start(&mut self, work: Worker) {
        if self.rx.is_some() {
            return;
        }
        label(self.status, "正在处理，请稍候…");
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        std::thread::spawn(move || {
            let result = work(&tx, &cancel).unwrap_or_else(|e| Output::Fail(e.to_string()));
            let _ = tx.send(result);
        });
        SetTimer(self.h, 1, 70, None);
    }
    unsafe fn open(&mut self, p: PathBuf, n: u32) {
        if self.rx.is_some() {
            return;
        }
        if !self.finish_edit() {
            return;
        }
        self.start(Box::new(move |_, _| {
            if pdf::supported(&p) {
                let _rt = pdf::Runtime::init()?;
                let frame = pdf::render(&p, n)?;
                Ok(Output::Page(p, frame))
            } else {
                let text = books::read(&p)?;
                Ok(Output::Text(p, text))
            }
        }));
    }
    unsafe fn export(&mut self, send: bool) {
        if self.file.as_os_str().is_empty() {
            ask(self.h, "请先打开一本书。", MB_OK);
            return;
        }
        if !self.finish_edit() {
            return;
        }
        let target = if send {
            match self.notebook(false) {
                Ok(Some(t)) => Some(t),
                Ok(None) => return,
                Err(e) => {
                    ask(self.h, &e.to_string(), MB_ICONWARNING);
                    return;
                }
            }
        } else {
            None
        };
        let folder = if send {
            self.config.clone()
        } else {
            let Some(folder) = folder(self.h) else { return };
            folder
        };
        let file = self.file.clone();
        let text = self.text.clone();
        let limit = self.limit;
        self.start(Box::new(move |tx, cancel| {
            let text = if pdf::supported(&file) {
                let _rt = pdf::Runtime::init()?;
                pdf::extract(&file, |i, n| {
                    let _ = tx.send(Output::Progress(format!(
                        "提取文字   {i} / {n} 页    ·    可在导出菜单取消"
                    )));
                    !cancel.load(Ordering::Relaxed)
                })?
            } else if matches!(
                books::extension(&file).as_str(),
                "md" | "markdown" | "mdown"
            ) {
                text.to_string()
            } else {
                books::markdown(&text)
            };
            if cancel.load(Ordering::Relaxed) {
                return Err("已取消导出".into());
            }
            let dir = books::export(&folder, &file, &text, limit)?;
            if let Some(target) = target {
                let result = target.upload(&dir, tx, cancel);
                let _ = std::fs::remove_dir_all(&dir);
                result
            } else {
                Ok(Output::Done(dir))
            }
        }));
    }

    unsafe fn position(&self) -> usize {
        if let Some(f) = &self.frame {
            return f.page as usize;
        }
        let line = SendMessageW(self.body, EM_GETFIRSTVISIBLELINE, 0, 0);
        SendMessageW(self.body, EM_LINEINDEX, line as usize, 0).max(0) as usize
    }
    fn state_file(&self, tag: &str) -> PathBuf {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.file.hash(&mut hash);
        self.config.join(format!("{:x}-{tag}", hash.finish()))
    }
    unsafe fn save(&self, tag: &str) {
        if !self.editing && !self.file.as_os_str().is_empty() {
            let _ = std::fs::write(self.state_file(tag), self.position().to_string());
        }
    }
    unsafe fn jump(&mut self, pos: usize) {
        if self.frame.is_some() {
            self.open(self.file.clone(), pos as u32);
            return;
        }
        let line = SendMessageW(self.body, EM_LINEFROMCHAR, pos, 0);
        let top = SendMessageW(self.body, EM_GETFIRSTVISIBLELINE, 0, 0);
        SendMessageW(self.body, EM_LINESCROLL, 0, line - top);
        SetFocus(self.body);
    }
    unsafe fn restore(&mut self, tag: &str) {
        if let Some(n) = std::fs::read_to_string(self.state_file(tag))
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
        {
            if self.frame.as_ref().is_none_or(|f| f.page as usize != n) {
                self.jump(n)
            }
        } else if tag == "mark" {
            ask(self.h, "本书还没有书签。", MB_OK);
        }
    }
    unsafe fn changed(&mut self, p: PathBuf) {
        self.save("progress");
        self.set_sync(None);
        self.remote = None;
        self.file = p;
        let _ = std::fs::write(
            self.config.join("last"),
            self.file.to_string_lossy().as_bytes(),
        );
        self.search = 0;
        self.pan = (0, 0);
        self.zoom = 100;
        self.toc.clear();
        label(
            self.h,
            &format!(
                "{}    ·    Reader",
                self.file.file_name().unwrap_or_default().to_string_lossy()
            ),
        );
        label(self.controls[QUERY], "");
        SendMessageW(self.controls[TOC], CB_RESETCONTENT, 0, 0);
    }
    unsafe fn show_text(&mut self, p: PathBuf, s: String) {
        self.changed(p);
        self.frame = None;
        label(self.controls[FIND], "查找");
        self.text = Arc::new(s.replace('\n', "\r\n"));
        let combo = self.controls[TOC];
        let mut offset = 0;
        SendMessageW(combo, WM_SETREDRAW, 0, 0);
        for l in self.text.split_inclusive('\n') {
            if books::heading(l) {
                let name: String = l
                    .trim()
                    .trim_start_matches('#')
                    .trim_start()
                    .chars()
                    .take(80)
                    .collect();
                self.toc.push(offset);
                SendMessageW(combo, CB_ADDSTRING, 0, wide(name).as_ptr() as isize);
                if self.toc.len() >= 5000 {
                    break;
                }
            }
            offset += l.encode_utf16().count()
        }
        if self.toc.is_empty() {
            SendMessageW(combo, CB_ADDSTRING, 0, wide("正文").as_ptr() as isize);
        }
        SendMessageW(combo, CB_SETCURSEL, 0, 0);
        SendMessageW(combo, WM_SETREDRAW, 1, 0);
        InvalidateRect(combo, null(), 1);
        label(self.body, &self.text);
        ShowWindow(self.body, SW_SHOW);
        SetFocus(self.body);
        self.restore("progress");
    }
    unsafe fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        let result = match rx.try_recv() {
            Ok(Output::Progress(s)) => {
                label(self.status, &s);
                return;
            }
            Ok(x) => x,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Output::Fail("后台任务中止".into()),
        };
        self.rx = None;
        KillTimer(self.h, 1);
        match result {
            Output::Text(p, s) => self.show_text(p, s),
            Output::Chapter(book, p, s, cached) => self.display_chapter(book, p, s, cached),
            Output::Results(source, mut items) => {
                let title = items.iter().map(|e| e.label()).collect::<Vec<_>>();
                if let Some(i) = self.choose("选择书籍", &title) {
                    self.catalog(source, items.remove(i));
                    return;
                }
            }
            Output::Tick => (),
            Output::Synced(pos, manual) => {
                self.synced(pos);
                if manual {
                    label(self.status, "已同步至 Legado");
                    return;
                }
            }
            Output::Notice(s) => {
                ask(self.h, &s, MB_ICONINFORMATION);
            }
            Output::Page(p, frame) => {
                let fresh = p != self.file;
                if fresh {
                    self.changed(p);
                    self.text = Arc::default();
                    label(self.body, "");
                    label(self.controls[FIND], "跳转");
                    SendMessageW(
                        self.controls[TOC],
                        CB_ADDSTRING,
                        0,
                        wide("输入页码跳转").as_ptr() as isize,
                    );
                    SendMessageW(self.controls[TOC], CB_SETCURSEL, 0, 0);
                }
                label(self.controls[QUERY], &(frame.page + 1).to_string());
                ShowWindow(self.body, SW_HIDE);
                SetFocus(self.h);
                self.pan = (0, 0);
                self.frame = Some(frame);
                if fresh {
                    self.restore("progress")
                }
            }
            Output::Done(dir) => {
                launch(self.h, dir.as_os_str());
                label(self.status, "已导出 Markdown 分卷");
            }
            Output::Fail(err) => {
                self.set_sync(None);
                self.auto = false;
                KillTimer(self.h, 2);
                ask(self.h, &err, MB_ICONWARNING);
            }
            Output::Progress(_) => (),
        }
        self.info();
        InvalidateRect(self.h, null(), 1);
    }
    unsafe fn find(&mut self) {
        let mut buf = [0; 512];
        let len = GetWindowTextW(self.controls[QUERY], buf.as_mut_ptr(), 512);
        let q = String::from_utf16_lossy(&buf[..len as usize]);
        if q.is_empty() {
            SetFocus(self.controls[QUERY]);
            return;
        }
        if self.frame.is_some() {
            if let Ok(n) = q.trim().parse::<u32>() {
                self.jump(n.saturating_sub(1) as usize)
            }
            return;
        }
        let s = &self.text;
        if let Some(i) = s[self.search..]
            .find(&q)
            .map(|n| n + self.search)
            .or_else(|| s.find(&q))
        {
            self.search = i + q.len();
            let a = s[..i].encode_utf16().count();
            SendMessageW(
                self.body,
                EM_SETSEL,
                a,
                (a + q.encode_utf16().count()) as isize,
            );
            SendMessageW(self.body, EM_SCROLLCARET, 0, 0);
            SetFocus(self.body);
        } else {
            label(self.status, "没有找到匹配文字")
        }
    }
    unsafe fn page(&mut self, dir: i32) {
        if let Some(f) = &self.frame {
            let n = f.page as i64 + dir as i64;
            if n >= 0 && n < f.total as i64 {
                self.open(self.file.clone(), n as u32)
            }
        } else {
            let before = self.position();
            SendMessageW(
                self.body,
                WM_VSCROLL,
                if dir < 0 { SB_PAGEUP } else { SB_PAGEDOWN } as usize,
                0,
            );
            if self.remote.is_some() && self.position() == before && self.rx.is_none() {
                let _ = self.network(if dir < 0 { PREV_CH } else { NEXT_CH });
            }
        }
    }
    unsafe fn compact(&mut self) {
        if self.full.is_some() {
            self.fullscreen()
        }
        self.compact = !self.compact;
        let style = if self.compact {
            WS_POPUP | WS_THICKFRAME
        } else {
            WS_OVERLAPPEDWINDOW
        };
        SetWindowLongW(
            self.h,
            GWL_STYLE,
            (style | WS_VISIBLE | WS_CLIPCHILDREN) as i32,
        );
        SetMenu(self.h, if self.compact { null_mut() } else { self.bar });
        for child in self.controls.iter().skip(1).chain([&self.status]) {
            ShowWindow(*child, if self.compact { SW_HIDE } else { SW_SHOWNA });
        }
        SetWindowPos(
            self.h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        );
        SetFocus(if self.frame.is_some() {
            self.h
        } else {
            self.body
        });
        self.layout();
    }
    unsafe fn fullscreen(&mut self) {
        if let Some(rect) = self.full.take() {
            SetWindowLongW(
                self.h,
                GWL_STYLE,
                (WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN) as i32,
            );
            SetMenu(self.h, self.bar);
            SetWindowPos(
                self.h,
                null_mut(),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_FRAMECHANGED | SWP_NOZORDER,
            );
        } else {
            let mut rect = zeroed();
            GetWindowRect(self.h, &mut rect);
            self.full = Some(rect);
            let mut m: MONITORINFO = zeroed();
            m.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(self.h, MONITOR_DEFAULTTONEAREST), &mut m);
            let r = m.rcMonitor;
            SetMenu(self.h, null_mut());
            SetWindowLongW(
                self.h,
                GWL_STYLE,
                (WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN) as i32,
            );
            SetWindowPos(
                self.h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_FRAMECHANGED | SWP_NOZORDER,
            );
        }
        self.layout();
    }
    unsafe fn command(&mut self, id: usize) {
        if self.rx.is_some() && !matches!(id, STOP | QUIT | FULL | DARK | COMPACT | ALPHA) {
            return;
        }
        if self.editing && matches!(id, SEARCH_WEB..=SYNC | TOC | AUTO) && !self.finish_edit() {
            return;
        }
        match id {
            EDIT => {
                self.begin_edit();
                return;
            }
            SAVE | SAVE_AS => {
                self.write_edit(id == SAVE_AS);
                return;
            }
            AUTO_SYNC => {
                self.toggle_sync();
                return;
            }
            SEARCH_WEB..=SYNC => {
                if let Err(e) = self.network(id) {
                    ask(self.h, &e.to_string(), MB_ICONWARNING);
                }
                return;
            }
            SETUP => {
                if let Err(e) = self.notebook(true) {
                    ask(self.h, &e.to_string(), MB_ICONWARNING);
                }
                return;
            }
            OPEN => {
                if let Some(p) = pick(self.h, FILES) {
                    self.open(p, 0)
                }
            }
            LAST => {
                if let Ok(s) = std::fs::read_to_string(self.config.join("last")) {
                    self.open(s.into(), 0)
                }
            }
            PREV | NEXT => self.page(if id == NEXT { 1 } else { -1 }),
            SMALL | LARGE | RESET => {
                let delta = if id == LARGE { 1 } else { -1 };
                if self.frame.is_some() {
                    self.zoom = if id == RESET {
                        100
                    } else {
                        (self.zoom + delta * 25).clamp(50, 400)
                    };
                    self.pan = (0, 0)
                } else {
                    let pos = self.position();
                    self.font = if id == RESET {
                        20
                    } else {
                        (self.font + delta * 2).clamp(12, 54)
                    };
                    self.fonts();
                    self.jump(pos)
                }
            }
            FIND => {
                self.find();
                return;
            }
            TOC => {
                let i = SendMessageW(self.controls[TOC], CB_GETCURSEL, 0, 0) as usize;
                if self.remote.is_some() {
                    self.goto_chapter(i);
                    return;
                } else if let Some(&n) = self.toc.get(i) {
                    self.jump(n)
                }
            }
            EXPORT | GUIDE => {
                self.export(id == GUIDE);
                return;
            }
            HELP => guide(self.h),
            MARK => {
                self.save("mark");
                label(self.status, "已保存当前位置为本书书签");
                return;
            }
            BACK => self.restore("mark"),
            DARK => {
                self.dark = !self.dark;
                DeleteObject(self.brush);
                self.brush = CreateSolidBrush(if self.dark { 0x302921 } else { 0xf5fafc });
                InvalidateRect(self.body, null(), 1);
                InvalidateRect(self.status, null(), 1);
            }
            FULL => {
                if self.compact {
                    self.compact()
                } else {
                    self.fullscreen()
                }
            }
            COMPACT => self.compact(),
            ALPHA => {
                self.alpha = match self.alpha {
                    255 => 215,
                    215 => 168,
                    _ => 255,
                };
                let style = GetWindowLongW(self.h, GWL_EXSTYLE) as u32;
                SetWindowLongW(self.h, GWL_EXSTYLE, (style | WS_EX_LAYERED) as i32);
                SetLayeredWindowAttributes(self.h, 0, self.alpha, LWA_ALPHA);
            }
            QUIT => {
                PostMessageW(self.h, WM_CLOSE, 0, 0);
            }
            AUTO => {
                self.auto = !self.auto;
                if self.auto {
                    SetTimer(self.h, 2, 15000, None);
                } else {
                    KillTimer(self.h, 2);
                }
            }
            STOP => self.cancel.store(true, Ordering::Relaxed),
            21..=23 => self.limit = SCALE[id - 21],
            _ => return,
        }
        if self.rx.is_none() {
            self.info()
        }
        InvalidateRect(self.h, null(), 1);
    }
    unsafe fn paint(&mut self) {
        let mut ps = zeroed();
        let dc = BeginPaint(self.h, &mut ps);
        FillRect(dc, &ps.rcPaint, self.brush);
        if let Some(f) = &self.frame {
            let r = self.area;
            let w = (r.right - r.left).max(1);
            let h = (r.bottom - r.top).max(1);
            let scale = (w as f64 / f.width as f64).min(h as f64 / f.height as f64)
                * self.zoom as f64
                / 100.;
            let dw = (f.width as f64 * scale) as i32;
            let dh = (f.height as f64 * scale) as i32;
            let dx = (dw - w).max(0) / 2;
            let dy = (dh - h).max(0) / 2;
            self.pan.0 = self.pan.0.clamp(-dx, dx);
            self.pan.1 = self.pan.1.clamp(-dy, dy);
            let mut b: BITMAPINFO = zeroed();
            b.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            b.bmiHeader.biWidth = f.width;
            b.bmiHeader.biHeight = -f.height;
            b.bmiHeader.biPlanes = 1;
            b.bmiHeader.biBitCount = 32;
            IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
            SetStretchBltMode(dc, HALFTONE);
            SetBrushOrgEx(dc, 0, 0, null_mut());
            StretchDIBits(
                dc,
                r.left + (w - dw) / 2 + self.pan.0,
                r.top + (h - dh) / 2 + self.pan.1,
                dw,
                dh,
                0,
                0,
                f.width,
                f.height,
                f.pixels.as_ptr().cast(),
                &b,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
        EndPaint(self.h, &ps);
    }
}

unsafe extern "system" fn window(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    if msg == WM_GETMINMAXINFO {
        let info = &mut *(l as *mut MINMAXINFO);
        let dpi = GetDpiForWindow(h).max(96) as i32;
        info.ptMinTrackSize = POINT {
            x: 268 * dpi / 96,
            y: 290 * dpi / 96,
        };
        return 0;
    }
    let result = APP.with(|cell| {
        // Synchronous child notifications can re-enter the window procedure.
        let Ok(mut state) = cell.try_borrow_mut() else {
            return None;
        };
        let a = state.as_mut()?;
        match msg {
            WM_SIZE if w != SIZE_MINIMIZED as usize => a.layout(),
            WM_LBUTTONDOWN if a.compact => {
                ReleaseCapture();
                PostMessageW(
                    h,
                    WM_NCLBUTTONDOWN,
                    HTCAPTION as usize,
                    GetMessagePos() as isize,
                );
            }
            WM_DPICHANGED => {
                let r = *(l as *const RECT);
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                a.fonts();
                a.layout()
            }
            WM_COMMAND => {
                let id = w & 65535;
                if (l == 0
                    || w >> 16 == BN_CLICKED as usize
                    || id == TOC && w >> 16 == CBN_SELCHANGE as usize)
                    && id != QUERY
                {
                    a.command(id)
                }
            }
            WM_TIMER if w == 1 => a.poll(),
            WM_TIMER if w == 2 && a.rx.is_none() => a.page(1),
            WM_TIMER if w == 4 => a.tick(),
            WM_TIMER if w == 3 => a.save("progress"),
            WM_DROPFILES => {
                let drop = w as HDROP;
                let mut b = vec![0; DragQueryFileW(drop, 0, null_mut(), 0) as usize + 1];
                DragQueryFileW(drop, 0, b.as_mut_ptr(), b.len() as u32);
                DragFinish(drop);
                a.open(path(&b), 0);
            }
            WM_MOUSEWHEEL if a.frame.is_some() => {
                let dir = if ((w >> 16) as i16) > 0 { 1 } else { -1 };
                if GetKeyState(VK_CONTROL as i32) < 0 {
                    a.command(if dir > 0 { LARGE } else { SMALL })
                } else if a.zoom > 100 {
                    if GetKeyState(VK_SHIFT as i32) < 0 {
                        a.pan.0 += dir * 90
                    } else {
                        a.pan.1 += dir * 90
                    }
                    InvalidateRect(h, null(), 1);
                } else if a.rx.is_none() {
                    a.page(-dir)
                }
            }
            WM_PAINT => a.paint(),
            WM_ERASEBKGND => return Some(1),
            WM_CTLCOLORSTATIC if l as HWND == a.body || l as HWND == a.status => {
                SetTextColor(w as HDC, if a.dark { 0xe5e9ef } else { 0x393223 });
                SetBkColor(w as HDC, if a.dark { 0x302921 } else { 0xf5fafc });
                return Some(a.brush as isize);
            }
            WM_CLOSE => {
                if !a.finish_edit() {
                    return Some(0);
                }
                a.save("progress");
                a.cancel.store(true, Ordering::Relaxed);
                DestroyWindow(h);
            }
            _ => return None,
        }
        Some(0)
    });
    result.unwrap_or_else(|| DefWindowProcW(h, msg, w, l))
}

unsafe fn key(msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
    let k = msg.wParam as u16;
    let id = match (ctrl, k) {
        (true, 79) => OPEN,
        (_, VK_F2) => EDIT,
        (true, 83) => {
            if GetKeyState(VK_SHIFT as i32) < 0 {
                SAVE_AS
            } else {
                SAVE
            }
        }
        (true, 73) => GUIDE,
        (true, VK_F5) => RELOAD,
        (_, VK_F5) => REFRESH,
        (_, VK_F9) => SYNC,
        (true, VK_NEXT) => NEXT_CH,
        (true, VK_PRIOR) => PREV_CH,
        (true, 69) => EXPORT,
        (true, 68) => MARK,
        (true, 66) => BACK,
        (true, 70) => QUERY,
        (_, VK_F6) => DARK,
        (_, VK_F7) => ALPHA,
        (_, VK_F12) => COMPACT,
        (_, VK_F8) => AUTO,
        (_, VK_F11) => FULL,
        (_, VK_NEXT) => NEXT,
        (_, VK_PRIOR) => PREV,
        (_, VK_RETURN) => FIND,
        (true, VK_OEM_PLUS) => LARGE,
        (true, VK_OEM_MINUS) => SMALL,
        (_, VK_ESCAPE) => FULL,
        _ => return false,
    };
    APP.with(|c| {
        let state = c.borrow();
        let a = state.as_ref().unwrap();
        if k == VK_RETURN && msg.hwnd != a.controls[QUERY] {
            return false;
        }
        if a.editing && msg.hwnd == a.body && matches!(k, VK_RETURN | VK_NEXT | VK_PRIOR) {
            return false;
        }
        if k == VK_ESCAPE && a.full.is_none() && !a.compact {
            return false;
        }
        if id == QUERY && a.compact {
            PostMessageW(a.h, WM_COMMAND, COMPACT, 0);
            PostMessageW(a.h, WM_COMMAND, FIND, 0);
        } else if id == QUERY {
            SetFocus(a.controls[QUERY]);
            SendMessageW(a.controls[QUERY], EM_SETSEL, 0, -1);
        } else {
            PostMessageW(a.h, WM_COMMAND, id, 0);
        }
        true
    })
}
pub unsafe fn run() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let com = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
    let class = wide("ReaderRustWindow");
    let instance = GetModuleHandleW(null());
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = Some(window);
    wc.lpszClassName = class.as_ptr();
    wc.hInstance = instance;
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.hIcon = LoadIconW(instance, 1usize as *const u16);
    RegisterClassW(&wc);
    let bar = menu();
    let dpi = GetDpiForSystem() as i32;
    let h = CreateWindowExW(
        0,
        class.as_ptr(),
        wide("Reader    ·    Rust").as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        (300 * dpi / 96).min(GetSystemMetrics(SM_CXSCREEN) * 9 / 10),
        (500 * dpi / 96).min(GetSystemMetrics(SM_CYSCREEN) * 9 / 10),
        null_mut(),
        bar,
        instance,
        null(),
    );
    if h.is_null() {
        return;
    }
    let mut app = App::new(h, bar);
    if let Some(s) = std::env::args_os().nth(1) {
        if let Ok(p) = std::path::absolute(s) {
            app.open(p, 0)
        }
    }
    APP.with(|cell| *cell.borrow_mut() = Some(app));
    DragAcceptFiles(h, 1);
    ShowWindow(h, SW_SHOW);
    UpdateWindow(h);
    SetTimer(h, 3, 30000, None);
    let mut msg = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.message == WM_KEYDOWN && msg.wParam == VK_TAB as usize {
            let next = GetNextDlgTabItem(h, GetFocus(), (GetKeyState(VK_SHIFT as i32) < 0) as i32);
            if !next.is_null() {
                SetFocus(next);
            }
            continue;
        }
        if key(&msg) {
            continue;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    APP.with(|cell| {
        if let Some(a) = cell.borrow_mut().take() {
            for f in a.fonts {
                DeleteObject(f);
            }
            DeleteObject(a.brush);
        }
    });
    if com >= 0 {
        CoUninitialize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_reading_controls() {
        unsafe {
            let h = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                780,
                600,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!h.is_null());
            let bar = menu();
            let mut app = App::new(h, bar);
            assert!(app.controls[1..].iter().all(|p| !p.is_null()));
            app.config = std::env::temp_dir().join(format!("reader-test-{}", std::process::id()));
            std::fs::create_dir_all(&app.config).unwrap();
            let p = app.config.join("中文.txt");
            let text = "第一章 测试\n".to_owned() + &"阅读正文\n".repeat(500) + "第二章 验证";
            let (tx, rx) = mpsc::channel();
            app.rx = Some(rx);
            std::fs::write(&p, &text).unwrap();
            tx.send(Output::Text(p, text)).unwrap();
            app.poll();
            assert_eq!(app.toc.len(), 2);
            assert!(GetWindowTextLengthW(app.body) > 1000);
            app.page(1);
            assert!(app.position() > 0);
            app.save("mark");
            app.jump(0);
            assert_eq!(app.position(), 0);
            app.restore("mark");
            assert!(app.position() > 0);
            app.command(LARGE);
            app.command(DARK);
            app.command(ALPHA);
            assert_eq!(app.alpha, 215);
            assert!(app.dark && app.font == 22);
            MoveWindow(h, 0, 0, 300, 500, 0);
            app.layout();
            assert!(app.area.bottom - app.area.top > 200);
            app.command(EDIT);
            assert!(app.editing);
            SendMessageW(app.body, EM_SETSEL, 0, 0);
            SendMessageW(
                app.body,
                windows_sys::Win32::UI::Controls::EM_REPLACESEL,
                1,
                wide("测试编辑").as_ptr() as isize,
            );
            app.command(SAVE);
            assert!(!app.editing);
            assert!(std::fs::read_to_string(&app.file)
                .unwrap()
                .starts_with("测试编辑"));
            std::fs::remove_dir_all(&app.config).unwrap();
            DestroyWindow(h);
            DestroyMenu(bar);
            for f in app.fonts {
                DeleteObject(f);
            }
            DeleteObject(app.brush);
        }
    }
}
mod dialog;
mod edit;
mod import;
mod network;
