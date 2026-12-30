use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char};
use std::panic::catch_unwind;

/// # Safety
/// `text` is null or a C string.
unsafe fn read(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: a C string, as the caller promises
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

/// See `modelsites.h`.
///
/// # Safety
/// Both arguments are null or C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn modelsites_call(command: *const c_char, arguments: *const c_char) -> *mut c_char {
    // SAFETY: passed on from the caller
    let (command, arguments) = unsafe { (read(command), read(arguments)) };
    let out = catch_unwind(|| {
        match serde_json::from_str(&arguments).or_else(|e| if arguments.trim().is_empty() { Ok(Value::Null) } else { Err(e) }) {
            Ok(args) => crate::call(&command, &args),
            Err(_) => Err("the arguments are no JSON".into()),
        }
    });
    let out = match out {
        Ok(Ok(value)) => json!({ "ok": value }),
        Ok(Err(text)) => json!({ "error": text }),
        Err(_) => json!({"error": "internal error"}),
    };
    // JSON never holds a zero byte
    CString::new(out.to_string()).unwrap_or_default().into_raw()
}

/// See `modelsites.h`.
///
/// # Safety
/// `text` comes from [`modelsites_call`] and is given back once, or it is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn modelsites_free_text(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: made by into_raw above
        drop(unsafe { CString::from_raw(text) });
    }
}
