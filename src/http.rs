use crate::books::Result;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows::Foundation::Uri;
use windows_sys::Win32::Networking::WinHttp::*;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn handle(h: *mut c_void) -> Result<Handle> {
    check((!h.is_null()) as i32)?;
    Ok(Handle(h))
}
fn check(ok: i32) -> Result<()> {
    if ok == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
pub fn base(url: &str) -> Result<Uri> {
    if url.len() > 16384 || url.contains(['\0', '\n', '\r']) {
        return Err("网址无效".into());
    }
    let uri = Uri::CreateUri(&url.trim().into())?;
    if !matches!(uri.SchemeName()?.to_string().as_str(), "http" | "https")
        || uri.Host()?.is_empty()
        || !uri.UserName()?.is_empty()
        || !uri.Password()?.is_empty()
    {
        return Err("仅接受 HTTP 或 HTTPS 地址".into());
    }
    Ok(uri)
}
pub fn join(url: &str, relative: &str) -> Result<String> {
    if relative.trim().is_empty() {
        return Err("目录链接为空".into());
    }
    let link = base(url)?
        .CombineUri(&relative.trim().into())?
        .AbsoluteUri()?
        .to_string();
    base(&link)?;
    Ok(link)
}
pub fn get(url: &str) -> Result<String> {
    request(url, None)
}
pub fn request(url: &str, post: Option<(&str, &str)>) -> Result<String> {
    let uri = base(url)?;
    let tls = uri.SchemeName()?.to_string() == "https";
    let port = uri.Port()?;
    let target = format!("{}{}", uri.Path()?, uri.Query()?);
    let (headers, body) = post.unwrap_or(("", ""));
    unsafe {
        let s = handle(WinHttpOpen(
            wide("Reader/4.1").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        check(WinHttpSetTimeouts(s.0, 10000, 10000, 30000, 30000))?;
        let c = handle(WinHttpConnect(
            s.0,
            wide(&uri.Host()?.to_string()).as_ptr(),
            if port > 0 {
                port as u16
            } else if tls {
                443
            } else {
                80
            },
            0,
        ))?;
        let r = handle(WinHttpOpenRequest(
            c.0,
            wide(if post.is_some() { "POST" } else { "GET" }).as_ptr(),
            wide(&target).as_ptr(),
            null(),
            null(),
            null(),
            if tls { WINHTTP_FLAG_SECURE } else { 0 },
        ))?;
        if post.is_some() {
            let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            check(WinHttpSetOption(
                r.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                (&never as *const u32).cast(),
                4,
            ))?;
        }
        let headers = wide(headers);
        check(WinHttpSendRequest(
            r.0,
            headers.as_ptr(),
            headers.len() as u32 - 1,
            if body.is_empty() {
                null()
            } else {
                body.as_ptr().cast()
            },
            body.len() as u32,
            body.len() as u32,
            0,
        ))?;
        check(WinHttpReceiveResponse(r.0, null_mut()))?;
        let mut status = 0u32;
        check(WinHttpQueryHeaders(
            r.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut 4,
            null_mut(),
        ))?;
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}，请检查服务地址和权限").into());
        }
        let mut data = vec![];
        let mut buf = [0u8; 16384];
        loop {
            let mut count = 0;
            check(WinHttpReadData(
                r.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut count,
            ))?;
            if count == 0 {
                break;
            }
            data.extend_from_slice(&buf[..count as usize]);
            if data.len() > 16 * 1024 * 1024 {
                return Err("服务器响应超过 16 MiB".into());
            }
        }
        Ok(crate::books::decode(&data))
    }
}
