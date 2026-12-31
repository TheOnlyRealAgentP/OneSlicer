//! The slicer's core (`liborcacore.so`) for Rust programs, over its plain C interface (`core/include/core_api.h`).
//!
//! The library is opened while the program runs, so one program can work with any build of the core.
//!
//! ```no_run
//! # use core_api::{Core, Quiet}; use serde_json::json; use std::path::Path;
//! let core = Core::load(Path::new("liborcacore.so"), Box::new(Quiet))?;
//! let engine = core.start(Path::new("resources"), Path::new("data"), "en")?;
//! let project = engine.call("project.load", &json!({"paths": ["cube.stl"]}))?;
//! println!("{}", project["objects"]);
//! # Ok::<(), core_api::Error>(())
//! ```
//!
//! Threads, as the core wants them: [`Engine`] stays on the thread that started it, [`View`] (the 3D view, drawn into
//! memory) on the thread that opened it, [`Core`] may be shared. Long work runs inside the core and is reported to the
//! [`Host`].

use std::cell::Cell;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fmt;
use std::marker::PhantomData;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

/// The version of the C interface this crate speaks.
pub const API_VERSION: c_int = 1;

/// Why something did not work, in words for people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}

/// What the core tells its program. The calls come from any thread, also while [`Engine::call`] runs. They must be quick
/// and must not call the core.
pub trait Host: Send + Sync {
    /// Something happened: progress, a new state. `data` is JSON.
    fn event(&self, kind: &str, data: &str) {
        let _ = (kind, data);
    }
    /// A question to the user; the core waits for the answer. Both are JSON. `None`: the dialog was closed.
    fn ask(&self, request: &str) -> Option<String> {
        let _ = request;
        None
    }
    /// A line for the log. Level as in Android's log: 4 information, 5 warning, 6 error.
    fn log(&self, level: i32, tag: &str, text: &str) {
        eprintln!("[{level}] {tag}: {text}");
    }
}

/// A host that listens to nothing and closes every dialog.
pub struct Quiet;
impl Host for Quiet {
    fn log(&self, _: i32, _: &str, _: &str) {}
}

#[repr(C)]
struct RawHost {
    user: *mut c_void,
    on_event: Option<unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char)>,
    on_ask: Option<unsafe extern "C" fn(*mut c_void, *const c_char, *mut c_void)>,
    on_log: Option<unsafe extern "C" fn(*mut c_void, c_int, *const c_char, *const c_char)>,
}

struct Functions {
    set_host: unsafe extern "C" fn(*const RawHost),
    answer: unsafe extern "C" fn(*mut c_void, *const c_char),
    init: unsafe extern "C" fn(*const c_char, *const c_char, *const c_char) -> *mut c_char,
    call: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_char,
    call_pure: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_char,
    translate: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_char),
    view: unsafe extern "C" fn(*const c_char, *const c_char) -> *mut c_char,
    view_open: unsafe extern "C" fn(c_int, c_int) -> *mut c_char,
    view_resize: unsafe extern "C" fn(c_int, c_int) -> c_int,
    view_draw: unsafe extern "C" fn() -> c_int,
    view_read: unsafe extern "C" fn(*mut c_void, usize) -> c_int,
    view_read_previous: unsafe extern "C" fn(*mut c_void, usize) -> c_int,
    view_renderer: unsafe extern "C" fn() -> *const c_char,
    view_close: unsafe extern "C" fn(),
}

struct HostBox {
    host: Box<dyn Host>,
    answer: unsafe extern "C" fn(*mut c_void, *const c_char),
}

struct Inner {
    f: Functions,
    started: AtomicBool,
    viewed: AtomicBool,
    // the library is never closed: its threads may still run
    _lib: std::mem::ManuallyDrop<libloading::Library>,
}

/// The loaded library. There is one core in a process.
#[derive(Clone)]
pub struct Core(Arc<Inner>);

/// The engine, on the thread that started it: every command of the app.
pub struct Engine {
    core: Core,
    _one_thread: PhantomData<*const ()>,
}

/// The 3D view drawn into memory, on the thread that opened it.
pub struct View {
    core: Core,
    size: Cell<(u32, u32)>,
    _one_thread: PhantomData<*const ()>,
}

static LOADED: AtomicBool = AtomicBool::new(false);

/// # Safety
/// `s` is null or a C string that lives as long as the result is used.
unsafe fn text<'a>(s: *const c_char) -> std::borrow::Cow<'a, str> {
    if s.is_null() { "".into() } else { unsafe { CStr::from_ptr(s) }.to_string_lossy() }
}

/// A panic must not run into C++: the program ends with its message instead.
fn guarded<R>(f: impl FnOnce() -> R) -> R {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| std::process::abort())
}

unsafe extern "C" fn on_event(user: *mut c_void, kind: *const c_char, json: *const c_char) {
    guarded(|| unsafe { (*(user as *const HostBox)).host.event(&text(kind), &text(json)) })
}
unsafe extern "C" fn on_ask(user: *mut c_void, json: *const c_char, to: *mut c_void) {
    guarded(|| {
        let me = unsafe { &*(user as *const HostBox) };
        if let Some(Ok(answer)) = me.host.ask(&unsafe { text(json) }).map(CString::new) {
            unsafe { (me.answer)(to, answer.as_ptr()) }
        }
    })
}
unsafe extern "C" fn on_log(user: *mut c_void, level: c_int, tag: *const c_char, line: *const c_char) {
    guarded(|| unsafe { (*(user as *const HostBox)).host.log(level, &text(tag), &text(line)) })
}

fn c_text(s: &str) -> Result<CString, Error> {
    CString::new(s).map_err(|_| Error("a text with a zero character cannot be sent".into()))
}
fn c_path(p: &Path) -> Result<CString, Error> {
    let p = std::path::absolute(p).map_err(|e| Error(format!("{}: {e}", p.display())))?;
    c_text(p.to_str().ok_or_else(|| Error(format!("{}: not a UTF-8 name", p.display())))?)
}

impl Core {
    /// Opens the library. Works once per process.
    pub fn load(path: &Path, host: Box<dyn Host>) -> Result<Core, Error> {
        if LOADED.swap(true, Ordering::SeqCst) {
            return Err(Error("the core is already loaded".into()));
        }
        Core::load_once(path, host).inspect_err(|_| LOADED.store(false, Ordering::SeqCst))
    }

    fn load_once(path: &Path, host: Box<dyn Host>) -> Result<Core, Error> {
        // Safety: the functions below have the types of core_api.h; the version is checked before any other is called.
        unsafe {
            let lib = libloading::Library::new(path).map_err(|e| Error(format!("{}: {e}", path.display())))?;
            macro_rules! get {
                ($name:literal) => {
                    *lib.get(concat!($name, "\0").as_bytes()).map_err(|e| Error(format!("{}: {e}", path.display())))?
                };
            }
            let version: unsafe extern "C" fn() -> c_int = get!("core_api_version");
            let found = version();
            if found != API_VERSION {
                return Err(Error(format!("{}: interface {found}, this program needs {API_VERSION}", path.display())));
            }
            let f = Functions {
                set_host: get!("core_set_host"),
                answer: get!("core_answer"),
                init: get!("core_init"),
                call: get!("core_call"),
                call_pure: get!("core_call_pure"),
                translate: get!("core_translate"),
                free: get!("core_free"),
                view: get!("core_view"),
                view_open: get!("core_view_open"),
                view_resize: get!("core_view_resize"),
                view_draw: get!("core_view_draw"),
                view_read: get!("core_view_read"),
                view_read_previous: get!("core_view_read_previous"),
                view_renderer: get!("core_view_renderer"),
                view_close: get!("core_view_close"),
            };
            // for the rest of the process, like the library
            let user = Box::leak(Box::new(HostBox { host, answer: f.answer })) as *const HostBox as *mut c_void;
            (f.set_host)(&RawHost { user, on_event: Some(on_event), on_ask: Some(on_ask), on_log: Some(on_log) });
            Ok(Core(Arc::new(Inner {
                f,
                started: AtomicBool::new(false),
                viewed: AtomicBool::new(false),
                _lib: std::mem::ManuallyDrop::new(lib),
            })))
        }
    }

    /// Starts the engine: this thread is the engine's from now on. `resources` is the resources folder, `data` keeps
    /// settings, presets, logs and temporary files.
    pub fn start(&self, resources: &Path, data: &Path, language: &str) -> Result<Engine, Error> {
        self.start_with_info(resources, data, language).map(|(e, _)| e)
    }

    /// [`Core::start`], with what the core says about itself: version, first_run, error, language.
    pub fn start_with_info(&self, resources: &Path, data: &Path, language: &str) -> Result<(Engine, Value), Error> {
        let (resources, data, language) = (c_path(resources)?, c_path(data)?, c_text(language)?);
        if self.0.started.swap(true, Ordering::SeqCst) {
            return Err(Error("the engine runs already".into()));
        }
        let info = self.take(unsafe { (self.0.f.init)(resources.as_ptr(), data.as_ptr(), language.as_ptr()) })?;
        Ok((Engine { core: self.clone(), _one_thread: PhantomData }, info))
    }

    /// Takes over an answer: `{"ok": value}` or `{"error": text}`.
    fn take(&self, answer: *mut c_char) -> Result<Value, Error> {
        if answer.is_null() {
            return Err(Error("the core gave no answer (out of memory)".into()));
        }
        // Safety: core_api.h: a C string that is ours until core_free
        let parsed = serde_json::from_slice::<Value>(unsafe { CStr::from_ptr(answer) }.to_bytes());
        unsafe { (self.0.f.free)(answer) };
        match parsed.map_err(|e| Error(format!("the core's answer is not JSON: {e}")))? {
            Value::Object(mut o) => match o.remove("error") {
                Some(Value::String(s)) => Err(Error(s)),
                Some(e) => Err(Error(e.to_string())),
                None => Ok(o.remove("ok").unwrap_or(Value::Null)),
            },
            v => Err(Error(format!("the core's answer is not an object: {v}"))),
        }
    }

    /// A command that touches nothing shared: from any thread, also while the engine waits for an answer.
    pub fn call_pure(&self, command: &str, args: &Value) -> Result<Value, Error> {
        let (command, args) = (c_text(command)?, c_text(&args.to_string())?);
        self.take(unsafe { (self.0.f.call_pure)(command.as_ptr(), args.as_ptr()) })
    }

    /// What hand and mouse do in the 3D view, and what the app asks it (core_api.h: core_view). From any thread.
    pub fn view(&self, action: &str, args: &Value) -> Result<Value, Error> {
        let (action, args) = (c_text(action)?, c_text(&args.to_string())?);
        self.take(unsafe { (self.0.f.view)(action.as_ptr(), args.as_ptr()) })
    }

    /// A text of the slicer in the chosen language.
    pub fn translate(&self, s: &str, context: Option<&str>) -> String {
        let (Ok(c), Ok(context)) = (c_text(s), context.map(c_text).transpose()) else { return s.to_owned() };
        let out = unsafe { (self.0.f.translate)(c.as_ptr(), context.as_ref().map_or(std::ptr::null(), |c| c.as_ptr())) };
        if out.is_null() {
            return s.to_owned();
        }
        let t = unsafe { CStr::from_ptr(out) }.to_string_lossy().into_owned();
        unsafe { (self.0.f.free)(out) };
        t
    }

    /// Opens the 3D view: this thread draws from now on. One at a time.
    pub fn open_view(&self, width: u32, height: u32) -> Result<View, Error> {
        if self.0.viewed.swap(true, Ordering::SeqCst) {
            return Err(Error("the 3D view is open already".into()));
        }
        let reason = unsafe { (self.0.f.view_open)(to_int(width), to_int(height)) };
        if reason.is_null() {
            return Ok(View { core: self.clone(), size: Cell::new((width, height)), _one_thread: PhantomData });
        }
        let e = Error(unsafe { CStr::from_ptr(reason) }.to_string_lossy().into_owned());
        unsafe { (self.0.f.free)(reason) };
        self.0.viewed.store(false, Ordering::SeqCst);
        Err(e)
    }
}

fn to_int(n: u32) -> c_int {
    c_int::try_from(n).unwrap_or(c_int::MAX)
}

impl Engine {
    /// Runs a command of the app and gives its result. `args` is a JSON object.
    pub fn call(&self, command: &str, args: &Value) -> Result<Value, Error> {
        let (command, args) = (c_text(command)?, c_text(&args.to_string())?);
        self.core.take(unsafe { (self.core.0.f.call)(command.as_ptr(), args.as_ptr()) })
    }

    pub fn core(&self) -> &Core {
        &self.core
    }
}

impl View {
    /// The picture's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size.get()
    }

    /// `false`: too big for the graphics card, nothing changed.
    pub fn resize(&self, width: u32, height: u32) -> bool {
        let ok = unsafe { (self.core.0.f.view_resize)(to_int(width), to_int(height)) } == 1;
        if ok {
            self.size.set((width, height));
        }
        ok
    }

    /// One frame. `true`: it is not finished (something is loading or moving), draw again.
    pub fn draw(&self) -> bool {
        unsafe { (self.core.0.f.view_draw)() == 1 }
    }

    /// The frame drawn last: RGBA, the top row first.
    pub fn read(&self, pixels: &mut Vec<u8>) -> Result<(), Error> {
        let bytes = self.fit(pixels);
        match unsafe { (self.core.0.f.view_read)(pixels.as_mut_ptr().cast(), bytes) } {
            1 => Ok(()),
            _ => Err(Error("the picture could not be read back".into())),
        }
    }

    /// The same for a moving picture: does not wait for the graphics card and gives the frame before; `false`: none yet.
    pub fn read_previous(&self, pixels: &mut Vec<u8>) -> bool {
        let bytes = self.fit(pixels);
        unsafe { (self.core.0.f.view_read_previous)(pixels.as_mut_ptr().cast(), bytes) == 1 }
    }

    fn fit(&self, pixels: &mut Vec<u8>) -> usize {
        let (w, h) = self.size.get();
        let bytes = w as usize * h as usize * 4;
        pixels.resize(bytes, 0);
        bytes
    }

    /// The graphics card, for reports.
    pub fn renderer(&self) -> String {
        unsafe { text((self.core.0.f.view_renderer)()) }.into_owned()
    }
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe { (self.core.0.f.view_close)() };
        self.core.0.viewed.store(false, Ordering::SeqCst);
    }
}
