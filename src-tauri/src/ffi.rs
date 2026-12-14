//! The C functions that the native phone shells call; `mobile/core/tansu.h`
//! describes them for that side.
//!
//! `unsafe` marks the places where Rust has to trust the caller: a pointer
//! that comes from C can't be checked, only used as agreed.

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use crate::mobile::Phone;

#[repr(C)]
pub struct TansuFile {
    data: *mut u8,
    len: usize,
    mime: *mut c_char,
    policy: *mut c_char,
}

/// A panic must not cross into C, so it becomes `or` instead.
fn safely<T>(or: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(or)
}

/// # Safety
/// `s` is null or a zero-terminated string.
unsafe fn text<'a>(s: *const c_char) -> Option<&'a str> {
    if s.is_null() {
        return None;
    }
    CStr::from_ptr(s).to_str().ok()
}

fn give(s: String) -> *mut c_char {
    CString::new(s).map_or(ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// Both arguments are zero-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn tansu_start(data: *const c_char, vault: *const c_char) -> *mut Phone {
    let (Some(data), Some(vault)) = (text(data), text(vault)) else {
        return ptr::null_mut();
    };
    safely(ptr::null_mut(), || {
        Phone::start(data.into(), vault.into())
            .map_or(ptr::null_mut(), |p| Box::into_raw(Box::new(p)))
    })
}

/// # Safety
/// `phone` comes from `tansu_start`; the rest are zero-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn tansu_call(
    phone: *const Phone,
    cmd: *const c_char,
    args: *const c_char,
) -> *mut c_char {
    let (Some(phone), Some(cmd), Some(args)) = (phone.as_ref(), text(cmd), text(args)) else {
        return give(r#"{"err":"the call couldn't be read"}"#.into());
    };
    let failed = || format!(r#"{{"err":"something went wrong inside Tansu ({cmd})"}}"#);
    give(safely(None, || Some(phone.call(cmd, args))).unwrap_or_else(failed))
}

/// # Safety
/// `phone` comes from `tansu_start`, `path` is a zero-terminated string and
/// `out` has room for one `TansuFile`.
#[no_mangle]
pub unsafe extern "C" fn tansu_file(
    phone: *const Phone,
    path: *const c_char,
    out: *mut TansuFile,
) -> bool {
    let (Some(phone), Some(path)) = (phone.as_ref(), text(path)) else {
        return false;
    };
    let Some(file) = safely(None, || phone.file(path)) else {
        return false;
    };
    let bytes = file.bytes.into_boxed_slice();
    out.write(TansuFile {
        len: bytes.len(),
        data: Box::into_raw(bytes).cast(),
        mime: give(file.mime.into()),
        policy: give(file.policy.into()),
    });
    true
}

/// # Safety
/// `phone` comes from `tansu_start`, `rel` is a zero-terminated string.
#[no_mangle]
pub unsafe extern "C" fn tansu_path(phone: *const Phone, rel: *const c_char) -> *mut c_char {
    let (Some(phone), Some(rel)) = (phone.as_ref(), text(rel)) else {
        return ptr::null_mut();
    };
    safely(None, || phone.path(rel)).map_or(ptr::null_mut(), |p| give(p.display().to_string()))
}

/// # Safety
/// `text` is null or was returned by a function here, and is freed once.
#[no_mangle]
pub unsafe extern "C" fn tansu_free_text(text: *mut c_char) {
    if !text.is_null() {
        drop(CString::from_raw(text));
    }
}

/// # Safety
/// `file` was filled in by `tansu_file`. Freeing it twice does nothing.
#[no_mangle]
pub unsafe extern "C" fn tansu_free_file(file: *mut TansuFile) {
    if let Some(f) = file.as_mut() {
        if !f.data.is_null() {
            drop(Box::from_raw(ptr::slice_from_raw_parts_mut(f.data, f.len)));
            tansu_free_text(f.mime);
            tansu_free_text(f.policy);
            f.data = ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shells_can_call_and_read_files() {
        let dir = std::env::temp_dir().join(format!("tansu-ffi-{}", std::process::id()));
        let c = |s: &str| CString::new(s).unwrap();
        let path = |p: &str| c(&dir.join(p).display().to_string());
        std::fs::create_dir_all(dir.join("vault/MSc")).unwrap();
        std::fs::write(dir.join("vault/MSc/über.txt"), "hello").unwrap();
        // SAFETY: every pointer comes from a live `CString` or from the library.
        unsafe {
            let phone = tansu_start(path("data").as_ptr(), path("vault").as_ptr());
            assert!(!phone.is_null());

            let call = |cmd: &str, args: &str| {
                let out = tansu_call(phone, c(cmd).as_ptr(), c(args).as_ptr());
                let s = CStr::from_ptr(out).to_str().unwrap().to_owned();
                tansu_free_text(out);
                s
            };
            assert!(call("nonsense", "{}").starts_with(r#"{"err""#));
            assert!(call("get_app_info", "{}").starts_with(r#"{"ok""#));
            assert!(call("get_app_info", "not json").starts_with(r#"{"err""#));

            let mut f = std::mem::zeroed::<TansuFile>();
            assert!(tansu_file(phone, c("vault/MSc/über.txt").as_ptr(), &mut f));
            assert_eq!(std::slice::from_raw_parts(f.data, f.len), b"hello");
            assert!(text(f.policy).unwrap().contains("script-src 'none'"));
            tansu_free_file(&mut f);
            tansu_free_file(&mut f);
            assert!(!tansu_file(phone, c("vault/../data/x").as_ptr(), &mut f));
            assert!(tansu_path(phone, c("../data").as_ptr()).is_null());
            assert!(tansu_start(ptr::null(), ptr::null()).is_null());
        }
        // The search index may still be open on Windows; leftovers are harmless.
        let _ = std::fs::remove_dir_all(dir);
    }
}
