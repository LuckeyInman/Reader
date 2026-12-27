use super::*;
use books::Result;
use serde_json::{json, Value};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

pub(super) enum Target {
    Personal(PathBuf, String),
    Enterprise(String),
}
fn valid_id(id: &str) -> bool {
    (8..=128).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
fn parse(s: &str, exe: Option<PathBuf>) -> Result<Target> {
    let s = s.trim();
    if s.starts_with("projects/") {
        let parts: Vec<_> = s.split('/').collect();
        if parts.len() == 6
            && !parts[1].is_empty()
            && parts[1].bytes().all(|b| b.is_ascii_digit())
            && parts[2] == "locations"
            && matches!(parts[3], "global" | "us" | "eu")
            && parts[4] == "notebooks"
            && valid_id(parts[5])
        {
            return Ok(Target::Enterprise(format!(
                "https://{}-discoveryengine.googleapis.com/v1alpha/{s}/sources:batchCreate",
                parts[3]
            )));
        }
        return Err("请使用 projects/项目编号/locations/global/notebooks/笔记本ID".into());
    }
    let id = s
        .strip_prefix("https://notebooklm.google.com/notebook/")
        .unwrap_or(s)
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim_end_matches('/');
    if !valid_id(id) {
        return Err("请填写完整的 NotebookLM 笔记本链接或 ID".into());
    }
    let p = exe.ok_or("请先配置 notebooklm.exe")?;
    if !p.is_absolute()
        || !p.is_file()
        || !p
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("notebooklm.exe"))
    {
        return Err("请在导出菜单中重新选择已安装的 notebooklm.exe".into());
    }
    Ok(Target::Personal(p, id.to_owned()))
}
impl App {
    pub(super) unsafe fn notebook(&self, setup: bool) -> Result<Option<Target>> {
        let path = self.config.join("notebook.json");
        let old = fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .unwrap_or_default();
        let previous = old["target"].as_str().unwrap_or_default();
        if !setup && !previous.is_empty() {
            return parse(previous, old["exe"].as_str().map(PathBuf::from)).map(Some);
        }
        let Some(id) = self.prompt("NotebookLM · 粘贴目标笔记本网址或企业资源名", previous)
        else {
            return Ok(None);
        };
        let exe = if id.starts_with("projects/") {
            None
        } else {
            if ask(self.h,"个人账号需安装第三方 notebooklm-py，并在终端运行 notebooklm login。\n\n请选择你信任的 notebooklm.exe。Reader 将调用它导入当前书籍。\n\n现在选择程序？",MB_YESNO|MB_ICONINFORMATION)!=IDYES{return Ok(None)}
            let Some(p) = pick(self.h, "NotebookLM CLI\0notebooklm.exe\0") else {
                return Ok(None);
            };
            Some(p)
        };
        let target = parse(&id, exe.clone())?;
        if ask(self.h,&format!("目标笔记本\n{id}\n\n以后点击“导入”将直接上传当前文件正文或当前在线章节。仅上传有权分享的内容。\n\n{}",if setup{"保存设置？"}else{"保存并立即导入？"}),MB_YESNO|MB_ICONQUESTION)!=IDYES{return Ok(None)}
        fs::write(path, json!({"target":id,"exe":exe}).to_string())?;
        Ok(Some(target))
    }
}
fn request_body(name: &str, text: &str) -> String {
    json!({"userContents":[{"textContent":{"sourceName":name,"content":text}}]}).to_string()
}
impl Target {
    fn send(&self, file: &Path) -> Result<()> {
        match self {
            Self::Personal(exe, id) => {
                let result = Command::new(exe)
                    .args(["source", "add"])
                    .arg(file)
                    .args(["--type", "file", "-n", id, "--json"])
                    .current_dir(exe.parent().ok_or("程序路径错误")?)
                    .stdin(Stdio::null())
                    .creation_flags(0x08000000)
                    .output()?;
                if !result.status.success() {
                    return Err("NotebookLM CLI 导入失败，请检查登录、目标权限与来源额度".into());
                }
                if let Ok(v) = serde_json::from_slice::<Value>(&result.stdout) {
                    if v["error"] == true || v["success"] == false {
                        return Err("CLI 报告导入失败".into());
                    }
                }
            }
            Self::Enterprise(url) => {
                let token = std::env::var("READER_GOOGLE_TOKEN")
                    .map_err(|_| "请先设置企业版 READER_GOOGLE_TOKEN")?;
                if token.is_empty() || token.chars().any(|c| c.is_control()) {
                    return Err("企业版令牌无效".into());
                }
                let headers=format!("Content-Type: application/json; charset=utf-8\r\nAuthorization: Bearer {token}\r\n");
                let body = request_body(
                    &file.file_name().unwrap_or_default().to_string_lossy(),
                    &fs::read_to_string(file)?,
                );
                let reply = crate::http::request(url, Some((&headers, &body)))?;
                let response: Value = serde_json::from_str(&reply)?;
                if response["sources"][0]["sourceId"]["id"].as_str().is_none() {
                    return Err("Google 未返回来源 ID".into());
                }
            }
        }
        Ok(())
    }
    pub(super) fn upload(
        &self,
        dir: &Path,
        tx: &mpsc::Sender<Output>,
        cancel: &AtomicBool,
    ) -> Result<Output> {
        let _runtime = pdf::Runtime::init()?;
        let mut files = fs::read_dir(dir)?
            .map(|e| e.map(|e| e.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        files.sort();
        let n = files.len();
        if n == 0 {
            return Err("没有可上传的分卷".into());
        }
        for (i, file) in files.iter().enumerate() {
            let _ = tx.send(Output::Progress(format!("NotebookLM  ·  {} / {n}", i + 1)));
            if cancel.load(Ordering::Relaxed) {
                return Err(format!("已停止，已提交 {i} / {n} 卷。").into());
            }
            if let Err(e) = self.send(file) {
                return Err(format!(
                    "已提交 {i} / {n} 卷。第 {} 卷未确认。{e}。请先核对笔记本，避免重复导入。",
                    i + 1
                )
                .into());
            }
        }
        Ok(Output::Notice(format!(
            "已向 NotebookLM 提交 {n} 个来源。解析进度请在笔记本中查看。"
        )))
    }
}
#[cfg(test)]
#[test]
fn validate_notebook() {
    let Ok(Target::Enterprise(url)) =
        parse("projects/123/locations/global/notebooks/ab1234567", None)
    else {
        panic!()
    };
    assert_eq!(url,"https://global-discoveryengine.googleapis.com/v1alpha/projects/123/locations/global/notebooks/ab1234567/sources:batchCreate");
    assert!(parse("projects/12/locations/other/notebooks/ab1234567", None).is_err());
    let data: Value = serde_json::from_str(&request_body("书.md", "第一章")).unwrap();
    assert_eq!(data["userContents"][0]["textContent"]["content"], "第一章");
}

#[cfg(test)]
#[test]
fn import_parts() {
    let Some(exe) = std::env::var_os("READER_TEST_CLI") else {
        return;
    };
    let dir = books::export(
        &std::env::temp_dir(),
        Path::new("文档.md"),
        &"中文😀".repeat(1200),
        1000,
    )
    .unwrap();
    let target = parse(
        "https://notebooklm.google.com/notebook/fixture-123?x=1",
        Some(exe.into()),
    )
    .unwrap();
    let (tx, _) = mpsc::channel();
    target.upload(&dir, &tx, &AtomicBool::new(false)).unwrap();
    assert_eq!(
        fs::read_dir(&dir)
            .unwrap()
            .filter_map(|i| i.ok())
            .filter(|f| f.path().extension().unwrap() == "verified")
            .count(),
        4
    );
    fs::remove_dir_all(dir).unwrap();
}
