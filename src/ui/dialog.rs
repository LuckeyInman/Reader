use super::*;
struct Prompt<'a> {
    caption: &'a str,
    initial: &'a str,
    items: &'a [String],
    font: HFONT,
    result: Option<String>,
}
unsafe extern "system" fn proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, l as _);
        let p = &*(l as *const Prompt);
        label(h, p.caption);
        let dpi = GetDpiForWindow(h).max(96) as i32;
        let px = |v| v * dpi / 96;
        let list = !p.items.is_empty();
        let height = if list { 268 } else { 32 };
        let width = 428;
        let mut r = zeroed();
        GetWindowRect(h, &mut r);
        let mut inside = zeroed();
        GetClientRect(h, &mut inside);
        let cx = px(width) + r.right - r.left - inside.right;
        let cy = px(height + 70) + r.bottom - r.top - inside.bottom;
        let mut owner = zeroed();
        GetWindowRect(GetWindow(h, GW_OWNER), &mut owner);
        let mut monitor: MONITORINFO = zeroed();
        monitor.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(
            MonitorFromWindow(GetWindow(h, GW_OWNER), MONITOR_DEFAULTTONEAREST),
            &mut monitor,
        );
        let area = monitor.rcWork;
        MoveWindow(
            h,
            ((owner.left + owner.right - cx) / 2)
                .max(area.left)
                .min((area.right - cx).max(area.left)),
            ((owner.top + owner.bottom - cy) / 2)
                .max(area.top)
                .min((area.bottom - cy).max(area.top)),
            cx,
            cy,
            1,
        );
        let edit = if list {
            let boxh = control(
                h,
                "LISTBOX",
                "",
                WS_TABSTOP
                    | WS_BORDER
                    | WS_VSCROLL
                    | WS_HSCROLL
                    | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32,
                10,
            );
            for item in p.items {
                SendMessageW(boxh, LB_ADDSTRING, 0, wide(item).as_ptr() as isize);
            }
            SendMessageW(boxh, LB_SETCURSEL, 0, 0);
            SendMessageW(boxh, LB_SETHORIZONTALEXTENT, px(900) as usize, 0);
            boxh
        } else {
            control(
                h,
                "EDIT",
                p.initial,
                WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                10,
            )
        };
        let ok = control(h, "BUTTON", "确定", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 1);
        let cancel = control(h, "BUTTON", "取消", WS_TABSTOP, 2);
        for (item, x, y, width, height) in [
            (edit, 12, 12, width - 24, height),
            (ok, width - 206, height + 26, 92, 32),
            (cancel, width - 106, height + 26, 94, 32),
        ] {
            SendMessageW(item, WM_SETFONT, p.font as usize, 0);
            MoveWindow(item, px(x), px(y), px(width), px(height), 1);
        }
        SetFocus(edit);
        if !list {
            SendMessageW(edit, EM_SETSEL, 0, -1);
        }
        return 0;
    }
    if msg == WM_CLOSE || msg == WM_COMMAND && w & 65535 == 2 {
        EndDialog(h, 0);
        return 1;
    }
    if msg == WM_COMMAND && (w & 65535 == 1 || w & 65535 == 10 && w >> 16 == LBN_DBLCLK as usize) {
        let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Prompt;
        if ptr.is_null() {
            return 0;
        }
        let p = &mut *ptr;
        let edit = GetDlgItem(h, 10);
        if p.items.is_empty() {
            let mut buf = [0u16; 4096];
            let n = GetWindowTextW(edit, buf.as_mut_ptr(), 4096);
            let s = String::from_utf16_lossy(&buf[..n as usize]);
            if s.trim().is_empty() {
                return 1;
            }
            p.result = Some(s.trim().to_owned())
        } else {
            let i = SendMessageW(edit, LB_GETCURSEL, 0, 0);
            if i < 0 {
                return 1;
            }
            p.result = Some(i.to_string())
        }
        EndDialog(h, 1);
        return 1;
    }
    0
}
impl App {
    unsafe fn dialog(&self, caption: &str, initial: &str, items: &[String]) -> Option<String> {
        // An empty, DWORD-aligned DLGTEMPLATE, followed by three zero WORDs.
        let mut raw = [0u32; 8];
        let template = raw.as_mut_ptr().cast::<DLGTEMPLATE>();
        (*template).style = WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME as u32;
        (*template).cx = 210;
        (*template).cy = 65;
        let mut p = Prompt {
            caption,
            initial,
            items,
            font: self.fonts[0],
            result: None,
        };
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            template,
            self.h,
            Some(proc),
            (&mut p as *mut Prompt) as isize,
        );
        p.result
    }
    pub(super) unsafe fn prompt(&self, caption: &str, initial: &str) -> Option<String> {
        self.dialog(caption, initial, &[])
    }
    pub(super) unsafe fn choose(&self, title: &str, items: &[String]) -> Option<usize> {
        if items.is_empty() {
            ask(self.h, "没有可选结果，请检查服务或更换书源。", MB_OK);
            return None;
        }
        self.dialog(title, "", items)?
            .parse()
            .ok()
            .filter(|i: &usize| *i < items.len())
    }
}
