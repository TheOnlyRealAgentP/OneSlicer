//! The door for C++ (include/pluginkit.h). Nothing here panics into C++: a mistake of ours becomes an error text.

use crate::guard::{self, Hands, Lane, Why};
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// # Safety
/// `p` is null or a string that ends with a zero.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

fn give(v: &Value) -> *mut c_char {
    // JSON has no zero byte in it: they are written as \u0000
    CString::new(v.to_string()).unwrap_or_default().into_raw()
}

/// Runs a command: {"ok": ...} or {"error": "..."}. Give the text back with pk_free.
///
/// # Safety
/// Both are strings that end with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pk_call(cmd: *const c_char, args: *const c_char) -> *mut c_char {
    let (cmd, args) = unsafe { (text(cmd), text(args)) };
    let r = catch_unwind(AssertUnwindSafe(|| {
        let a: Value = serde_json::from_str(&args).unwrap_or(Value::Null);
        match crate::commands::call(&cmd, &a) { Ok(v) => json!({"ok": v}), Err(e) => json!({"error": e}) }
    }));
    give(&r.unwrap_or_else(|_| json!({"error": format!("Something went wrong inside the app ({cmd}).")})))
}

/// # Safety
/// `p` came from pk_call, and is given back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pk_free(p: *mut c_char) {
    if !p.is_null() {
        drop(unsafe { CString::from_raw(p) });
    }
}

/// The names of all commands, one after the other: null at the end.
#[unsafe(no_mangle)]
pub extern "C" fn pk_command(n: c_int) -> *const c_char {
    static ALL: std::sync::OnceLock<Vec<CString>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| crate::commands::NAMES.iter().map(|n| CString::new(*n).unwrap_or_default()).collect());
    all.get(n.max(0) as usize).map_or(std::ptr::null(), |c| c.as_ptr())
}

struct Cpp {
    interrupt: extern "C" fn(u64),
    tell: extern "C" fn(*const c_char),
}

impl Hands for Cpp {
    fn interrupt(&self, thread: u64) {
        (self.interrupt)(thread);
    }
    fn tell(&self, e: Value) {
        if let Ok(s) = CString::new(e.to_string()) {
            (self.tell)(s.as_ptr());
        }
    }
}

/// Starts the watch. `interrupt` raises the stop error in a Python thread, if `pk_must_stop` still says so once it has
/// Python's lock; `tell` shows something on the screen.
#[unsafe(no_mangle)]
pub extern "C" fn pk_guard_start(interrupt: extern "C" fn(u64), tell: extern "C" fn(*const c_char)) {
    let _ = catch_unwind(|| {
        guard::fit_memory();
        guard::start(Box::new(Cpp { interrupt, tell }));
    });
}

/// A plugin gets the word on this thread; gives the number for pk_end.
///
/// # Safety
/// Both are strings that end with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pk_begin(plugin: *const c_char, what: *const c_char, lane: c_int, thread: u64) -> u64 {
    let (p, w) = unsafe { (text(plugin), text(what)) };
    catch_unwind(|| guard::the().map_or(0, |g| g.begin(&p, &w, Lane::from(lane), thread))).unwrap_or(0)
}

/// 0: it was not being stopped; 1: somebody stopped it, 2: the slicing was canceled, 3: too much memory
#[unsafe(no_mangle)]
pub extern "C" fn pk_end(id: u64) -> c_int {
    catch_unwind(|| match guard::the().and_then(|g| g.end(id)) { None => 0, Some(Why::Asked) => 1, Some(Why::Canceled) => 2, Some(Why::Memory) => 3 }).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn pk_pause(thread: u64) {
    let _ = catch_unwind(|| if let Some(g) = guard::the() { g.pause(thread) });
}

#[unsafe(no_mangle)]
pub extern "C" fn pk_resume(thread: u64) {
    let _ = catch_unwind(|| if let Some(g) = guard::the() { g.resume(thread) });
}

#[unsafe(no_mangle)]
pub extern "C" fn pk_must_stop(thread: u64) -> c_int {
    catch_unwind(|| c_int::from(guard::the().is_some_and(|g| g.must_stop(thread)))).unwrap_or(0)
}

/// How often memory was refused so far.
#[unsafe(no_mangle)]
pub extern "C" fn pk_refused() -> u64 {
    guard::refused()
}

/// What a plugin printed. `error`: it went to stderr.
///
/// # Safety
/// `plugin` ends with a zero, `data` has `n` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pk_print(plugin: *const c_char, error: c_int, data: *const c_char, n: usize) {
    if data.is_null() {
        return;
    }
    let (p, t) = unsafe { (text(plugin), String::from_utf8_lossy(std::slice::from_raw_parts(data.cast::<u8>(), n)).into_owned()) };
    let _ = catch_unwind(|| crate::output::with(|o| o.add(&p, error != 0, &t)));
}

/// Python's way to memory (PyMemAllocatorEx and PyObjectArenaAllocator), counted and with an end.
#[cfg(all(unix, not(target_family = "wasm")))]
mod memory {
    use crate::guard::heap;
    use std::ffi::c_void;

    #[unsafe(no_mangle)]
    pub extern "C" fn pk_malloc(c: *mut c_void, n: usize) -> *mut c_void { heap::malloc(c, n) }
    #[unsafe(no_mangle)]
    pub extern "C" fn pk_calloc(c: *mut c_void, n: usize, size: usize) -> *mut c_void { heap::calloc(c, n, size) }
    #[unsafe(no_mangle)]
    pub extern "C" fn pk_realloc(c: *mut c_void, p: *mut c_void, n: usize) -> *mut c_void { heap::realloc(c, p, n) }
    #[unsafe(no_mangle)]
    pub extern "C" fn pk_mfree(c: *mut c_void, p: *mut c_void) { heap::free(c, p) }
    #[unsafe(no_mangle)]
    pub extern "C" fn pk_block(c: *mut c_void, n: usize) -> *mut c_void { heap::block(c, n) }
    #[unsafe(no_mangle)]
    pub extern "C" fn pk_unblock(c: *mut c_void, p: *mut c_void, n: usize) { heap::unblock(c, p, n) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn through_the_door() {
        let c = |cmd: &str, a: &str| unsafe {
            let (x, y) = (CString::new(cmd).unwrap(), CString::new(a).unwrap());
            let p = pk_call(x.as_ptr(), y.as_ptr());
            let s = CStr::from_ptr(p).to_str().unwrap().to_string();
            pk_free(p);
            s
        };
        assert_eq!(c("color", "{\"text\":\"1\"}"), "{\"ok\":[0,1,2]}");
        assert!(c("color", "not json").contains("error") && c("nonsense", "{}").contains("unknown command"));
        unsafe {
            pk_free(std::ptr::null_mut());
            let p = pk_call(std::ptr::null(), std::ptr::null());
            assert!(!p.is_null());
            pk_free(p);
            pk_print(std::ptr::null(), 0, c"x\xff\n".as_ptr(), 3);
            pk_print(std::ptr::null(), 0, std::ptr::null(), 3);
        }
        assert!(!pk_command(0).is_null() && pk_command(9999).is_null() && !pk_command(-1).is_null());
        assert_eq!(pk_end(12345), 0);
    }
}
