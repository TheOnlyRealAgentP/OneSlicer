//! The C interface, see `include/printers.h`. Everything unsafe is here.
#![allow(unsafe_code)]

use crate::hub::{Config, Hub};
use crate::{Error, Kind, json};
use serde_json::{Value, json as object};
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};

pub type EventFn = unsafe extern "C" fn(user: *mut c_void, kind: *const c_char, json: *const c_char);
pub type PictureFn = unsafe extern "C" fn(user: *mut c_void, id: *const c_char, picture: *const u8, size: usize);

/// The pointer the app wants back with every call. The library never looks behind it.
#[derive(Clone, Copy)]
struct User(*mut c_void);

// SAFETY: only passed back to the app, which promised (see `printers_new`) that it may be used from any thread
unsafe impl Send for User {}
// SAFETY: as above
unsafe impl Sync for User {}

impl User {
    fn get(self) -> *mut c_void {
        self.0
    }
}

/// Text for C. A zero inside would end it early, so it is left out.
fn text(value: &str) -> CString {
    CString::new(value).unwrap_or_else(|_| CString::new(value.replace('\0', "")).unwrap_or_default())
}

/// # Safety
/// `text` is null or a C string that stays as it is during the call.
unsafe fn read(text: *const c_char) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // SAFETY: the caller promises a C string
    Some(unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned())
}

/// Null only if something went very wrong.
///
/// # Safety
/// `config` is null or a C string. `event` and `picture` may be called with `user` from any thread, also at the same
/// time, until `printers_free` has returned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn printers_new(
    config: *const c_char,
    event: Option<EventFn>,
    picture: Option<PictureFn>,
    user: *mut c_void,
) -> *mut Hub {
    // SAFETY: passed on from the caller
    let config = unsafe { read(config) }.unwrap_or_default();
    let user = User(user);
    let made = catch_unwind(AssertUnwindSafe(|| {
        let config = Config::read(&json::parse(config.as_bytes()).unwrap_or(Value::Null));
        let events = Box::new(move |kind: &str, data: &Value| {
            if let Some(event) = event {
                let (kind, data) = (text(kind), text(&data.to_string()));
                // SAFETY: the caller of printers_new promised that this may be called from any thread until printers_free
                // has returned; Hub::close makes sure of the latter. Both texts live until the call is over.
                unsafe { event(user.get(), kind.as_ptr(), data.as_ptr()) }
            }
        });
        let pictures = Box::new(move |id: &str, bytes: &[u8]| {
            if let Some(picture) = picture {
                let id = text(id);
                // SAFETY: as above; `bytes` lives until the call is over
                unsafe { picture(user.get(), id.as_ptr(), bytes.as_ptr(), bytes.len()) }
            }
        });
        Box::into_raw(Box::new(Hub::new(config, events, pictures)))
    }));
    made.unwrap_or(std::ptr::null_mut())
}

/// Returns `{"ok": ...}` or `{"error": {...}}`; give it back with `printers_free_text`.
///
/// # Safety
/// `hub` comes from `printers_new` and is not freed during the call; `command` and `arguments` are null or C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn printers_call(hub: *const Hub, command: *const c_char, arguments: *const c_char) -> *mut c_char {
    // SAFETY: passed on from the caller
    let (command, arguments) = unsafe { (read(command).unwrap_or_default(), read(arguments).unwrap_or_default()) };
    let result = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the caller promises a valid hub, or null
        let hub = unsafe { hub.as_ref() }.ok_or_else(|| Error::new(Kind::Internal).detail("no hub"))?;
        let arguments = if arguments.trim().is_empty() {
            object!({})
        } else {
            json::parse(arguments.as_bytes()).map_err(|e| Error::new(Kind::Argument).detail(e.detail))?
        };
        hub.call(&command, &arguments)
    }));
    let out = match result {
        Ok(Ok(value)) => object!({"ok": value}),
        Ok(Err(error)) => object!({"error": error.json()}),
        Err(_) => object!({"error": Error::new(Kind::Internal).json()}),
    };
    text(&out.to_string()).into_raw()
}

/// Android: a USB device the person has allowed, for the next connection to `address`.
///
/// # Safety
/// `address` is a C string or null, and `fd` is open during this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn printers_give_cable(address: *const c_char, fd: i32) -> bool {
    // SAFETY: a C string or null, as the caller promises
    let Some(address) = unsafe { read(address) }.filter(|a| !a.is_empty() && fd >= 0) else { return false };
    // SAFETY: open during this call, as the caller promises; from here on we use a copy of our own
    let copy = unsafe { std::os::fd::BorrowedFd::borrow_raw(fd) }.try_clone_to_owned();
    copy.map(|fd| crate::family::usb::give(&address, fd)).is_ok()
}

/// # Safety
/// `text` is null or comes from `printers_call` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn printers_free_text(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: made by CString::into_raw in printers_call, freed once as the caller promises
        drop(unsafe { CString::from_raw(text) });
    }
}

/// Ends all connections. No callback runs any more once this has returned. Must not be called from inside a callback.
///
/// # Safety
/// `hub` is null or comes from `printers_new` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn printers_free(hub: *mut Hub) {
    if !hub.is_null() {
        // SAFETY: made by Box::into_raw in printers_new, freed once as the caller promises
        let hub = unsafe { Box::from_raw(hub) };
        let _ = catch_unwind(AssertUnwindSafe(|| drop(hub)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Log(Mutex<Vec<(String, Value)>>);

    unsafe extern "C" fn note(user: *mut c_void, kind: *const c_char, data: *const c_char) {
        // SAFETY: the test passes a Log that outlives the hub, and the library passes C strings
        let (log, kind, data) = unsafe { (&*user.cast::<Log>(), read(kind).unwrap(), read(data).unwrap()) };
        log.0.lock().unwrap().push((kind, json::parse(data.as_bytes()).unwrap()));
    }

    unsafe extern "C" fn see(user: *mut c_void, id: *const c_char, picture: *const u8, size: usize) {
        // SAFETY: the test passes a Log that outlives the hub, the library a C string and `size` bytes
        let (log, id, bytes) = unsafe { (&*user.cast::<Log>(), read(id).unwrap(), std::slice::from_raw_parts(picture, size)) };
        log.0.lock().unwrap().push((id, object!(bytes.iter().map(|b| u32::from(*b)).sum::<u32>())));
    }

    #[test]
    fn many_threads_and_a_sudden_end() {
        let log = Box::new(Log(Mutex::default()));
        let user = std::ptr::from_ref(&*log).cast_mut().cast::<c_void>();
        // SAFETY: the log outlives the hub
        let hub = unsafe { printers_new(std::ptr::null(), Some(note), Some(see), user) };
        std::thread::scope(|scope| {
            for i in 0..4 {
                // SAFETY: freed only after this scope
                let hub = unsafe { &*hub };
                scope.spawn(move || (0..5).for_each(|n| hub.echo("event\0x", object!({"i": i, "n": n}), &[1, 2, 3])));
                scope.spawn(move || assert_eq!(call(hub, "printers.list", "{}")["ok"], object!([])));
            }
        });
        // SAFETY: not used again
        unsafe { printers_free(hub) };
        let log = log.0.lock().unwrap();
        assert_eq!((log.len(), log.iter().filter(|(k, v)| k == "eventx" && *v == 6).count()), (40, 20));
    }

    fn call(hub: *const Hub, command: &str, arguments: &str) -> Value {
        let (command, arguments) = (text(command), text(arguments));
        // SAFETY: valid texts and a hub that is freed at the end of the test
        let out = unsafe { printers_call(hub, command.as_ptr(), arguments.as_ptr()) };
        // SAFETY: comes from printers_call and is freed once
        let value = unsafe { json::parse(read(out).unwrap().as_bytes()).unwrap() };
        // SAFETY: as above
        unsafe { printers_free_text(out) };
        value
    }

    #[test]
    fn from_c_and_back() {
        let log = Box::new(Log(Mutex::default()));
        let user = std::ptr::from_ref(&*log).cast_mut().cast::<c_void>();
        let config = text(r#"{"client": "Test/1"}"#);
        // SAFETY: the log outlives the hub
        let hub = unsafe { printers_new(config.as_ptr(), Some(note), None, user) };
        assert!(!hub.is_null());
        assert_eq!(call(hub, "printers.families", "")["ok"].as_array().unwrap().len(), crate::model::Family::ALL.len());
        assert_eq!(call(hub, "printers.nonsense", "{}")["error"]["kind"], "argument");
        assert_eq!(call(hub, "printers.list", "not json")["error"]["kind"], "argument");
        assert_eq!(call(hub, "printers.status", r#"{"id": "x"}"#)["error"]["kind"], "not_found");
        // SAFETY: null is allowed for every text
        let out = unsafe { printers_call(hub, std::ptr::null(), std::ptr::null()) };
        // SAFETY: comes from printers_call
        unsafe { printers_free_text(out) };
        assert_eq!(call(std::ptr::null(), "printers.list", "")["error"]["kind"], "internal");
        // SAFETY: not used again
        unsafe { printers_free(hub) };
        // SAFETY: null does nothing
        unsafe {
            printers_free(std::ptr::null_mut());
            printers_free_text(std::ptr::null_mut());
        }
        let count = log.0.lock().unwrap().len();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(log.0.lock().unwrap().len(), count);
    }

    #[test]
    fn a_zero_inside_a_text() {
        assert_eq!(text("a\0b").as_bytes(), b"ab");
    }
}
