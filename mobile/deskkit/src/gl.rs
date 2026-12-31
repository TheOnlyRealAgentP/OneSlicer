//! Can the window be drawn by the graphics card? Asked before the window is made: the toolkit (Skiko) also tries, but when
//! its OpenGL fails it changes to another way of drawing in a hurry, and can end the program on the way.
use libloading::{Library, Symbol};
use std::ffi::{CStr, c_char, c_int, c_ulong, c_void};

type P = *mut c_void;
unsafe extern "C" fn quiet(_: P, _: P) -> c_int { 0 }

/// The name of what draws with OpenGL on this display, None when nothing does.
pub fn renderer() -> Option<String> { unsafe { ask() } }

unsafe fn ask() -> Option<String> {
    unsafe {
        let x = Library::new("libX11.so.6").ok()?;
        let gl = Library::new("libGL.so.1").ok()?;
        macro_rules! f { ($l:ident, $n:literal, $t:ty) => {{ let s: Symbol<$t> = $l.get($n).ok()?; s }} }
        let open = f!(x, b"XOpenDisplay\0", unsafe extern "C" fn(*const c_char) -> P);
        let close = f!(x, b"XCloseDisplay\0", unsafe extern "C" fn(P) -> c_int);
        let handler = f!(x, b"XSetErrorHandler\0", unsafe extern "C" fn(Option<unsafe extern "C" fn(P, P) -> c_int>) -> Option<unsafe extern "C" fn(P, P) -> c_int>);
        let root = f!(x, b"XDefaultRootWindow\0", unsafe extern "C" fn(P) -> c_ulong);
        let screen = f!(x, b"XDefaultScreen\0", unsafe extern "C" fn(P) -> c_int);
        let map = f!(x, b"XCreateColormap\0", unsafe extern "C" fn(P, c_ulong, P, c_int) -> c_ulong);
        let window = f!(x, b"XCreateWindow\0", unsafe extern "C" fn(P, c_ulong, c_int, c_int, u32, u32, u32, c_int, u32, P, c_ulong, *mut [c_ulong; 16]) -> c_ulong);
        let unwindow = f!(x, b"XDestroyWindow\0", unsafe extern "C" fn(P, c_ulong) -> c_int);
        let sync = f!(x, b"XSync\0", unsafe extern "C" fn(P, c_int) -> c_int);
        let choose = f!(gl, b"glXChooseVisual\0", unsafe extern "C" fn(P, c_int, *mut c_int) -> *mut Visual);
        let context = f!(gl, b"glXCreateContext\0", unsafe extern "C" fn(P, *mut Visual, P, c_int) -> P);
        let current = f!(gl, b"glXMakeCurrent\0", unsafe extern "C" fn(P, c_ulong, P) -> c_int);
        let uncontext = f!(gl, b"glXDestroyContext\0", unsafe extern "C" fn(P, P));
        let text = f!(gl, b"glGetString\0", unsafe extern "C" fn(u32) -> *const c_char);

        let d = open(std::ptr::null());
        if d.is_null() { return None }
        let before = handler(Some(quiet));   // a refused request must not end the program
        let mut name = None;
        // GLX_RGBA, GLX_DOUBLEBUFFER, GLX_RED_SIZE 8, GLX_DEPTH_SIZE 24
        let v = choose(d, screen(d), [4, 5, 8, 8, 12, 24, 0].as_mut_ptr());
        if let Some(vis) = v.as_ref() {
            let r = root(d);
            let mut a = [0; 16];
            a[13] = map(d, r, vis.visual, 0);   // XSetWindowAttributes.colormap
            let w = window(d, r, 0, 0, 8, 8, 0, vis.depth, 1, vis.visual, 1 << 13, &mut a);
            let c = context(d, v, std::ptr::null_mut(), 1);
            if !c.is_null() {
                if current(d, w, c) != 0 {
                    let s = text(0x1F01);
                    if !s.is_null() { name = Some(CStr::from_ptr(s).to_string_lossy().into_owned()) }
                    current(d, 0, std::ptr::null_mut());
                }
                uncontext(d, c);
            }
            unwindow(d, w);
        }
        sync(d, 0);
        handler(before);
        close(d);
        // the libraries stay loaded: taking a graphics driver out of a program again is what fails
        std::mem::forget((x, gl));
        name
    }
}

/// XVisualInfo
#[repr(C)]
struct Visual { visual: P, id: c_ulong, screen: c_int, depth: c_int }
