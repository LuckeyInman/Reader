use crate::books::{markup, Result};
use std::{ffi::c_void, os::windows::ffi::OsStrExt, path::Path};
type Ptr = *mut c_void;
extern "C" {
    fn mobi_init() -> Ptr;
    fn mobi_free(book: Ptr);
    fn mobi_load_file(book: Ptr, file: Ptr) -> i32;
    fn mobi_is_encrypted(book: Ptr) -> bool;
    fn mobi_get_text_maxsize(book: Ptr) -> usize;
    fn mobi_get_rawml(book: Ptr, buf: *mut u8, len: *mut usize) -> i32;
    fn _wfopen(path: *const u16, mode: *const u16) -> Ptr;
    fn fclose(file: Ptr) -> i32;
}
struct Book(Ptr);
impl Drop for Book {
    fn drop(&mut self) {
        unsafe { mobi_free(self.0) }
    }
}
pub fn read(path: &Path) -> Result<String> {
    let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    // libmobi owns the parsed records. The CRT handle is needed only during load.
    unsafe {
        let ptr = mobi_init();
        if ptr.is_null() {
            return Err("无法初始化 MOBI".into());
        }
        let book = Book(ptr);
        let fp = _wfopen(name.as_ptr(), [114, 98, 0].as_ptr());
        if fp.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let status = mobi_load_file(book.0, fp);
        fclose(fp);
        if status != 0 || mobi_is_encrypted(book.0) {
            return Err("无法打开 MOBI 或文件受 DRM 保护".into());
        }
        let mut size = mobi_get_text_maxsize(book.0);
        if size == 0 || size > 64 * 1024 * 1024 {
            return Err("MOBI 为空或超过 64 MiB".into());
        }
        let mut buf = vec![0; size + 1];
        if mobi_get_rawml(book.0, buf.as_mut_ptr(), &mut size) != 0 || size >= buf.len() {
            return Err("MOBI 解压失败".into());
        }
        let bytes = &buf[..size];
        match std::str::from_utf8(bytes) {
            Ok(s) => markup(s),
            Err(_) => markup(&encoding_rs::WINDOWS_1252.decode(bytes).0),
        }
    }
}
