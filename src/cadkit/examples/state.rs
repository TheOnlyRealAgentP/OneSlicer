//! Prints what the screens get, for a boss on a plate.
fn call(c: &str) -> String {
    let c = std::ffi::CString::new(c).expect("text");
    unsafe {
        let a = cadkit::ffi::cad_call(c.as_ptr());
        let s = std::ffi::CStr::from_ptr(a).to_string_lossy().into_owned();
        cadkit::ffi::cad_text_free(a);
        s
    }
}
fn main() {
    for c in [r#"{"do":"arm","kind":"box"}"#, r#"{"do":"set","key":"width","value":"80"}"#, r#"{"do":"set","key":"depth","value":"50"}"#, r#"{"do":"set","key":"height","value":"12"}"#, r#"{"do":"settle","seconds":9}"#, r#"{"do":"arm","kind":"cylinder"}"#, r#"{"do":"touch","phase":4,"ray":[14,0,200,0,0,-1,0.2,188]}"#, r#"{"do":"set","key":"diameter","value":"30"}"#, r#"{"do":"set","key":"height","value":"16"}"#] {
        call(c);
    }
    println!("{}", call(r#"{"do":"settle","seconds":9}"#));
}
