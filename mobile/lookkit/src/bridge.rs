//! What Kotlin calls (bench.platform.Lookkit), on Android and on Linux. A failure inside comes back as a text or as
//! nothing, it never takes the app down.
use crate::color::Rgb;
use crate::scheme::{build, seed_from};
use jni::JNIEnv;
use jni::objects::JClass;
use jni::sys::{JNI_FALSE, jboolean, jint, jintArray};
use std::panic::catch_unwind;

/// The colors in the order of `Roles::NAMES`, made from one color and, when `has_gray`, the system's own gray.
#[unsafe(no_mangle)]
pub extern "system" fn Java_bench_platform_Lookkit_scheme<'l>(env: JNIEnv<'l>, _c: JClass<'l>, main: jint, gray: jint, has_gray: jboolean, strong: jboolean, dark: jboolean) -> jintArray {
    let made = catch_unwind(|| {
        let seed = seed_from(Rgb::from_argb(main as u32), (has_gray != JNI_FALSE).then(|| Rgb::from_argb(gray as u32)), strong != JNI_FALSE);
        build(&seed, dark != JNI_FALSE).values().iter().map(|c| c.argb() as i32).collect::<Vec<_>>()
    });
    let Ok(v) = made else { return std::ptr::null_mut() };
    let Ok(a) = env.new_int_array(v.len() as i32) else { return std::ptr::null_mut() };
    if env.set_int_array_region(&a, 0, &v).is_err() {
        return std::ptr::null_mut();
    }
    a.into_raw()
}

/// A question to the logic behind the screens (easy.rs), question and answer as JSON.
#[unsafe(no_mangle)]
pub extern "system" fn Java_bench_platform_Lookkit_ask0<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, what: jni::objects::JString<'l>, question: jni::objects::JString<'l>) -> jni::sys::jstring {
    let mut text = |s: &jni::objects::JString<'l>| env.get_string(s).map(String::from).unwrap_or_default();
    let (what, q) = (text(&what), text(&question));
    let answer = catch_unwind(|| crate::easy::ask(&what, &serde_json::from_str(&q).unwrap_or_default()).to_string()).unwrap_or_else(|_| r#"{"error":"failed"}"#.into());
    env.new_string(answer).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// The drawing of a setting (drawings.rs) as lines of text, in units of the screen; `dot`: how large one of its dots is.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_bench_platform_Lookkit_drawing0<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, what: jni::objects::JString<'l>, value: jni::sys::jdouble, choice: jint, second: jni::sys::jdouble, text: jni::objects::JString<'l>, w: jni::sys::jdouble, h: jni::sys::jdouble, big: jboolean, dot: jni::sys::jdouble) -> jni::sys::jstring {
    use crate::drawings::{Shown, by_name, draw, told};
    let mut read = |s: &jni::objects::JString<'l>| env.get_string(s).map(String::from).unwrap_or_default();
    let (what, text) = (read(&what), read(&text));
    let lines = catch_unwind(|| by_name(&what).map_or(String::new(), |d| told(&draw(d, Shown { value, choice: choice.into(), second, text: &text, dot }, w, h, big != 0)))).unwrap_or_default();
    env.new_string(lines).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// Looks (theme.rs). `what`: "presets" gives them all, one after the other with a line of "--" between; "dark" and "light" make the colors of one;
/// "picture W H" draws it in small; "write" gives its file, "read" takes one ("!" and a sentence when it is none).
#[unsafe(no_mangle)]
pub extern "system" fn Java_bench_platform_Lookkit_look0<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, what: jni::objects::JString<'l>, text: jni::objects::JString<'l>) -> jni::sys::jstring {
    use crate::theme::{from_lines, made, picture, presets, read};
    let mut get = |s: &jni::objects::JString<'l>| env.get_string(s).map(String::from).unwrap_or_default();
    let (what, text) = (get(&what), get(&text));
    let answer = catch_unwind(|| match what.split(' ').collect::<Vec<_>>()[..] {
        ["presets"] => presets().iter().map(|t| t.lines()).collect::<Vec<_>>().join("--\n"),
        [mode @ ("dark" | "light")] => made(&text, mode == "dark"),
        ["picture", w, h] => crate::drawings::told(&picture(&from_lines(&text), w.parse().unwrap_or(240.), h.parse().unwrap_or(150.))),
        ["to", v] => crate::theme::to_slide(v.parse().unwrap_or(0.), text.parse().unwrap_or(0.)).to_string(),
        ["from", s] => crate::theme::from_slide(s.parse().unwrap_or(0.), text.parse().unwrap_or(0.)).to_string(),
        ["write"] => from_lines(&text).write(),
        ["read"] => read(&text).map_or_else(|e| format!("!{e}"), |t| t.lines()),
        _ => String::new(),
    }).unwrap_or_default();
    env.new_string(answer).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// which drawing a pattern of infill has
#[unsafe(no_mangle)]
pub extern "system" fn Java_bench_platform_Lookkit_pattern0<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, word: jni::objects::JString<'l>) -> jint {
    let word: String = env.get_string(&word).map(String::from).unwrap_or_default();
    crate::infill::index(&word) as jint
}

/// A size as text (units.rs). `how`: 0 a length with `places` decimals in mm, 1 without zeros at the end, 2 with its unit;
/// 3 an area, 4 a volume, both without their unit; 5 grams as oz, 6 mm as ft, 7 °C as °F.
#[unsafe(no_mangle)]
pub extern "system" fn Java_bench_platform_Lookkit_length0<'l>(env: JNIEnv<'l>, _c: JClass<'l>, mm: jni::sys::jdouble, inches: jboolean, places: jint, how: jint) -> jni::sys::jstring {
    use crate::units::{Unit, area, fahrenheit, feet, ounces, said, short, show, volume};
    let (unit, places) = (Unit::of(inches != JNI_FALSE), places.clamp(0, 6) as usize);
    let text = match how { 0 => show(mm, unit, places), 1 => short(mm, unit, places), 2 => said(mm, unit, places), 3 => area(mm, unit).0, 4 => volume(mm, unit).0,
        5 => ounces(mm), 6 => feet(mm), _ => format!("{} °F", fahrenheit(mm)) };
    env.new_string(text).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
/// What was typed, in mm; not a number when it is no length.
#[unsafe(no_mangle)]
pub extern "system" fn Java_bench_platform_Lookkit_read0<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, text: jni::objects::JString<'l>, inches: jboolean) -> jni::sys::jdouble {
    let text = env.get_string(&text).map(String::from).unwrap_or_default();
    catch_unwind(|| crate::units::read(&text, crate::units::Unit::of(inches != JNI_FALSE))).ok().flatten().unwrap_or(f64::NAN)
}
/// The next value on the scale of a step (units.rs `nudge`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_bench_platform_Lookkit_nudge0<'l>(_e: JNIEnv<'l>, _c: JClass<'l>, mm: jni::sys::jdouble, step: jni::sys::jdouble, up: jboolean, inches: jboolean) -> jni::sys::jdouble {
    crate::units::nudge(mm, step, up != JNI_FALSE, crate::units::Unit::of(inches != JNI_FALSE))
}

/// My spools and the prints: one question, one answer (store.rs, stock.rs).
#[unsafe(no_mangle)]
pub extern "system" fn Java_bench_platform_Lookkit_stock0<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, question: jni::objects::JString<'l>) -> jni::sys::jstring {
    let q = env.get_string(&question).map(String::from).unwrap_or_default();
    let a = catch_unwind(|| crate::store::ask(&q)).unwrap_or_else(|_| "{\"error\":\"This went wrong inside the program. Nothing was changed.\"}".into());
    env.new_string(a).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// Draws the pretend 3D view into a direct buffer (4 bytes a pixel, red first). Nothing on success, else what went wrong.
#[cfg(feature = "scene")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_bench_platform_Lookkit_draw<'l>(
    mut env: JNIEnv<'l>,
    _c: JClass<'l>,
    spec: jni::objects::JString<'l>,
    out: jni::objects::JByteBuffer<'l>,
) -> jni::sys::jstring {
    let run = |env: &mut JNIEnv<'l>| -> Result<(), String> {
        let text: String = env.get_string(&spec).map_err(|e| e.to_string())?.into();
        let spec: crate::scene::Spec = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let at = env.get_direct_buffer_address(&out).map_err(|e| e.to_string())?;
        let len = env.get_direct_buffer_capacity(&out).map_err(|e| e.to_string())?;
        // the buffer belongs to the caller for the time of the call, Kotlin holds it and does not touch it meanwhile
        let bytes = unsafe { std::slice::from_raw_parts_mut(at, len) };
        catch_unwind(std::panic::AssertUnwindSafe(|| crate::scene::render(&spec, bytes))).unwrap_or_else(|_| Err("the picture could not be drawn".into()))
    };
    match run(&mut env) {
        Ok(()) => std::ptr::null_mut(),
        Err(e) => env.new_string(e).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut()),
    }
}
