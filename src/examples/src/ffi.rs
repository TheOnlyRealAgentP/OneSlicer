//! The C interface, see `include/examples.h`. Everything unsafe is here.
use std::ffi::{CStr, CString, c_char};
use std::panic::catch_unwind;

/// # Safety
/// `question` is null or a text ending in a zero byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn examples_ask(question: *const c_char) -> *mut c_char {
    let q = if question.is_null() {
        String::new()
    } else {
        // SAFETY: not null, and a C string as the caller promises
        unsafe { CStr::from_ptr(question) }.to_string_lossy().into_owned()
    };
    let a = catch_unwind(|| super::ask(&q)).unwrap_or_else(|_| r#"{"error":"failed"}"#.into());
    CString::new(a).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// `answer` is null or what `examples_ask` gave, and is not used after.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn examples_free(answer: *mut c_char) {
    if !answer.is_null() {
        // SAFETY: from CString::into_raw, as the caller promises
        drop(unsafe { CString::from_raw(answer) });
    }
}
