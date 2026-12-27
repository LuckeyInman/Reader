use super::*;
use std::{fs, io::Write};
use windows_sys::Win32::{
    Storage::FileSystem::ReplaceFileW,
    UI::Controls::{EM_GETMODIFY, EM_SETMODIFY, EM_SETREADONLY},
};

fn encode(original: &[u8], value: &str) -> books::Result<Vec<u8>> {
    use encoding_rs::{Encoding, GB18030, UTF_16BE, UTF_16LE};
    let s = books::decode(original);
    let mut text = value.replace("\r\n", "\n");
    if s.contains("\r\n") {
        text = text.replace('\n', "\r\n")
    } else if s.contains('\r') && !s.contains('\n') {
        text = text.replace('\n', "\r")
    }
    if let Some((enc, n)) = Encoding::for_bom(original) {
        let mut data = original[..n].to_vec();
        if enc == UTF_16LE || enc == UTF_16BE {
            for unit in text.encode_utf16() {
                let bytes = if enc == UTF_16LE {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                };
                data.extend_from_slice(&bytes);
            }
        } else {
            data.extend_from_slice(text.as_bytes())
        }
        return Ok(data);
    }
    if std::str::from_utf8(original).is_ok() {
        return Ok(text.into_bytes());
    }
    let (bytes, _, bad) = GB18030.encode(&text);
    if bad || GB18030.decode(&bytes).0 != text {
        return Err("此编码不能保存新字符，请另存为 UTF-8".into());
    }
    Ok(bytes.into_owned())
}
fn replace(path: &std::path::Path, loaded: &str, edited: &str) -> books::Result<()> {
    let orig = fs::read(path)?;
    if books::decode(&orig)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        != loaded.replace("\r\n", "\n")
    {
        return Err("原文件已在其他程序中更改或含特殊字符。请另存，避免覆盖。".into());
    }
    let bytes = encode(&orig, edited)?;
    let temp = path.with_file_name(format!(
        ".reader-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    let mut f = fs::File::create_new(&temp)?;
    let result = (|| -> books::Result<()> {
        f.write_all(&bytes)?;
        f.sync_all()?;
        drop(f);
        if fs::read(path)? != orig {
            return Err("原文件发生变化，请另存".into());
        }
        if unsafe {
            ReplaceFileW(
                wide(path).as_ptr(),
                wide(&temp).as_ptr(),
                null(),
                0,
                null(),
                null(),
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
impl App {
    pub(super) unsafe fn finish_edit(&mut self) -> bool {
        if !self.editing {
            return true;
        }
        if SendMessageW(self.body, EM_GETMODIFY, 0, 0) != 0 {
            match ask(
                self.h,
                "保存编辑内容？选择“否”将放弃本次修改。",
                MB_YESNOCANCEL | MB_ICONQUESTION,
            ) {
                IDYES => return self.write_edit(false),
                IDNO => label(self.body, &self.text),
                _ => return false,
            }
        }
        self.editing = false;
        SendMessageW(self.body, EM_SETREADONLY, 1, 0);
        self.info();
        true
    }
    pub(super) unsafe fn begin_edit(&mut self) {
        if self.editing {
            self.finish_edit();
            return;
        }
        if self.remote.is_some()
            || !matches!(
                books::extension(&self.file).as_str(),
                "txt"
                    | "text"
                    | "md"
                    | "markdown"
                    | "mdown"
                    | "org"
                    | "rst"
                    | "adoc"
                    | "csv"
                    | "tsv"
                    | "log"
                    | "srt"
                    | "vtt"
            )
        {
            ask(
                self.h,
                "仅支持编辑纯文本和 Markdown。其他书籍可先导出为 Markdown。",
                MB_OK,
            );
            return;
        }
        if self.auto {
            self.command(AUTO)
        }
        SendMessageW(self.body, EM_SETREADONLY, 0, 0);
        SendMessageW(self.body, EM_SETMODIFY, 0, 0);
        self.editing = true;
        SetFocus(self.body);
        self.info()
    }
    pub(super) unsafe fn write_edit(&mut self, save_as: bool) -> bool {
        if !self.editing {
            return true;
        }
        let mut buf = vec![0; GetWindowTextLengthW(self.body) as usize + 1];
        let count = GetWindowTextW(self.body, buf.as_mut_ptr(), buf.len() as i32);
        if count as usize + 1 != buf.len() {
            return false;
        }
        let Ok(text) = String::from_utf16(&buf[..count as usize]) else {
            return false;
        };
        let mut p = self.file.clone();
        let result = if save_as {
            let mut b = vec![0; 32768];
            let filter = wide("Markdown / TXT\0*.md;*.txt\0");
            let ext = wide("md");
            let mut dialog: OPENFILENAMEW = zeroed();
            dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
            dialog.hwndOwner = self.h;
            dialog.lpstrFile = b.as_mut_ptr();
            dialog.nMaxFile = b.len() as u32;
            dialog.lpstrDefExt = ext.as_ptr();
            dialog.lpstrFilter = filter.as_ptr();
            dialog.Flags = OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
            if GetSaveFileNameW(&mut dialog) == 0 {
                return false;
            }
            p = path(&b);
            fs::File::create_new(&p)
                .and_then(|mut f| {
                    f.write_all(text.as_bytes())?;
                    f.sync_all()
                })
                .map_err(Into::into)
        } else {
            replace(&p, &self.text, &text)
        };
        if let Err(e) = result {
            ask(
                self.h,
                &format!("未保存：{e}\n可用 Ctrl + Shift + S 另存为新文件。"),
                MB_ICONWARNING,
            );
            return false;
        }
        let pos = self.position();
        self.editing = false;
        SendMessageW(self.body, EM_SETREADONLY, 1, 0);
        self.show_text(p, text.replace("\r\n", "\n"));
        self.jump(pos);
        self.info();
        true
    }
}
#[test]
fn editing() {
    let file = std::env::temp_dir().join(format!("edit-{}.txt", std::process::id()));
    let bytes = encode(&[255, 254], "初稿").unwrap();
    fs::write(&file, bytes).unwrap();
    replace(&file, "初稿", "新稿😀").unwrap();
    let b = fs::read(&file).unwrap();
    assert!(b.starts_with(&[255, 254]));
    assert_eq!(books::decode(&b), "新稿😀");
    assert!(replace(&file, "初稿", "错误").is_err());
    assert_eq!(fs::read(&file).unwrap(), b);
    fs::remove_file(file).unwrap()
}
