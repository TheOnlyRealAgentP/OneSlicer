//! The C interface, see `station.h`.

use crate::server::{Config, Printers, Station};
use printers::hub::Hub;
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

pub type EventFn = unsafe extern "C" fn(user: *mut c_void, kind: *const c_char, json: *const c_char);

/// The app's own pointer, given back with every event.
#[derive(Clone, Copy)]
struct User(*mut c_void);
// SAFETY: never looked at here, only passed back; the app promises that any thread may do so
unsafe impl Send for User {}
// SAFETY: as above
unsafe impl Sync for User {}

/// The app's hub, which it promises to keep.
struct Borrowed(*const Hub);
// SAFETY: a hub may be used from every thread
unsafe impl Send for Borrowed {}
// SAFETY: as above
unsafe impl Sync for Borrowed {}

impl Printers for Borrowed {
    fn call(&self, command: &str, args: &Value) -> Result<Value, Value> {
        // SAFETY: the hub outlives the station, as `station.h` asks for
        unsafe { &*self.0 }.call(command, args).map_err(|e| e.json())
    }
}

/// # Safety
/// `text` is null or a C string.
unsafe fn read(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: a C string, as the caller promises
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

/// # Safety
/// See `station.h`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn station_new(hub: *const Hub, config: *const c_char, event: Option<EventFn>, user: *mut c_void) -> *mut Station {
    // SAFETY: passed on from the caller
    let config = unsafe { read(config) };
    let user = User(user);
    let made = catch_unwind(AssertUnwindSafe(|| {
        let config: Value = serde_json::from_str(&config).ok()?;
        let pages = config["pages"].as_array()?.iter().map(|p| p.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>()?;
        let folder = config["folder"].as_str().filter(|f| !f.is_empty())?.into();
        let origins = pages.iter().map(|p| crate::wire::origin(p)).collect::<Option<Vec<_>>>()?;
        let page = Some(pages.into_iter().next()?);
        let config = Config { origins, page, folder, browsers: Vec::new(), largest: config["largest"].as_u64().unwrap_or(1 << 30) };
        // SAFETY: null or a hub, as the caller promises
        let listener = unsafe { hub.as_ref() }?;
        let tell = move |kind: &str, data: &Value| {
            let user = user;
            if let (Some(event), Ok(kind), Ok(data)) = (event, CString::new(kind), CString::new(data.to_string())) {
                // SAFETY: the app's own function, with texts that live until it returns
                unsafe { event({ user }.0, kind.as_ptr(), data.as_ptr()) };
            }
        };
        let station = Station::new(config, Box::new(Borrowed(hub)), Box::new(tell));
        listener.listen(Arc::new(station.ear()));
        Some(station)
    }));
    made.ok().flatten().map_or(std::ptr::null_mut(), |s| Box::into_raw(Box::new(s)))
}

/// # Safety
/// See `station.h`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn station_call(station: *const Station, command: *const c_char, arguments: *const c_char) -> *mut c_char {
    // SAFETY: passed on from the caller
    let (command, arguments) = unsafe { (read(command), read(arguments)) };
    let out = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: null or a station, as the caller promises
        let Some(station) = (unsafe { station.as_ref() }) else {
            return json!({"error": {"kind": "internal", "text": "The print station is not there.", "hint": ""}});
        };
        let args = serde_json::from_str(&arguments).unwrap_or(Value::Null);
        match station.call(&command, &args) {
            Ok(value) => json!({ "ok": value }),
            Err(trouble) => json!({ "error": trouble }),
        }
    }));
    let out = out.unwrap_or_else(
        |_| json!({"error": {"kind": "internal", "text": "The print station made a mistake.", "hint": "Switch it off and on again."}}),
    );
    // JSON never holds a zero byte
    CString::new(out.to_string()).unwrap_or_default().into_raw()
}

/// # Safety
/// See `station.h`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn station_free_text(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: made by into_raw above, given back once
        drop(unsafe { CString::from_raw(text) });
    }
}

/// # Safety
/// See `station.h`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn station_free(station: *mut Station) {
    if !station.is_null() {
        // SAFETY: made by into_raw above, given back once
        drop(unsafe { Box::from_raw(station) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    unsafe extern "C" fn hear(user: *mut c_void, kind: *const c_char, data: *const c_char) {
        // SAFETY: the test below gives a list and waits for the end
        let list = unsafe { &*user.cast::<Mutex<Vec<String>>>() };
        // SAFETY: texts of the library
        list.lock().unwrap().push(unsafe { format!("{} {}", read(kind), read(data)) });
    }

    #[test]
    fn from_c() {
        let list = Mutex::new(Vec::<String>::new());
        let hub = Hub::new(printers::hub::Config::default(), Box::new(|_, _| {}), Box::new(|_, _| {}));
        let user = (&raw const list).cast_mut().cast();
        let folder = std::env::temp_dir().join("station-ffi");
        let config = CString::new(
            json!({"pages": ["https://page.example/app/", "https://first.example/Slicer/app/"], "folder": folder}).to_string(),
        )
        .unwrap();
        // SAFETY: all pointers live to the end of the block
        unsafe {
            for pages in [
                json!(null),
                json!([]),
                json!("https://x.example"),
                json!(["http://x.example"]),
                json!(["https://x.example", "x"]),
                json!([1]),
            ] {
                let bad = CString::new(json!({"pages": pages, "folder": "/tmp"}).to_string()).unwrap();
                assert!(station_new(&hub, bad.as_ptr(), Some(hear), user).is_null(), "{bad:?}");
            }
            for bad in [c"", c"{}", c"{\"pages\": [\"https://x.example\"]}"] {
                assert!(station_new(&hub, bad.as_ptr(), Some(hear), user).is_null());
            }
            assert!(station_new(std::ptr::null(), config.as_ptr(), Some(hear), user).is_null());
            let station = station_new(&hub, config.as_ptr(), Some(hear), user);
            let call = |command: &CStr, args: &CStr| {
                let text = station_call(station, command.as_ptr(), args.as_ptr());
                let out: Value = serde_json::from_str(&read(text)).unwrap();
                station_free_text(text);
                out
            };
            assert_eq!(call(c"station.code", c"")["error"]["kind"], "off");
            assert_eq!(call(c"station.start", c"{\"port\": 0}")["ok"]["on"], true);
            let code = &call(c"station.code", c"")["ok"]["code"];
            assert!(
                code["link"].as_str().unwrap().starts_with("https://page.example/app/#station=")
                    && code["picture"][0].as_str().unwrap().starts_with("1111111"),
                "{code}"
            );
            assert_eq!(call(c"nonsense", c"{")["error"]["kind"], "argument");
            station_free(station);
            let text = station_call(std::ptr::null(), c"x".as_ptr(), std::ptr::null());
            assert!(read(text).contains("internal"));
            station_free_text(text);
            station_free_text(std::ptr::null_mut());
            station_free(std::ptr::null_mut());
        }
        let heard = list.lock().unwrap();
        assert!(
            heard.iter().any(|l| l.starts_with("station {") && l.contains("\"on\":true")) && heard.last().unwrap().contains("\"on\":false"),
            "{heard:?}"
        );
    }
}
