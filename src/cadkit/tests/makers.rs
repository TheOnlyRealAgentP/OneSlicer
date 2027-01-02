//! The desk of the makers through the C interface, as the app and the page use it.
use cadkit::{ffi, maker};
use serde_json::{Value, json};
use std::ffi::{CStr, CString};

fn call(c: Value) -> Result<Value, String> {
    let c = CString::new(c.to_string()).unwrap();
    let t = unsafe { ffi::cad_call(c.as_ptr()) };
    let v: Value = serde_json::from_str(unsafe { CStr::from_ptr(t) }.to_str().unwrap()).unwrap();
    unsafe { ffi::cad_text_free(t) };
    if v["error"].is_object() { Err(v["error"]["msg"].as_str().unwrap().into()) } else { Ok(v["ok"].clone()) }
}
fn field<'a>(v: &'a Value, key: &str) -> &'a Value {
    v["fields"].as_array().unwrap().iter().find(|f| f["key"] == key).unwrap_or(&Value::Null)
}
fn set(key: &str, value: &str) -> Value {
    call(json!({"do": "make_set", "key": key, "value": value})).unwrap()
}
fn build(n: u64) -> Value {
    call(json!({"do": "make_build", "number": n})).unwrap()
}

/// (One test: there is only one desk.)
#[test]
fn a_maker_from_opening_to_the_plate() {
    let list = call(json!({"do": "make_list"})).unwrap();
    assert!(list.as_array().unwrap().iter().all(|m| ["id", "name", "line"].iter().all(|k| !m[*k].as_str().unwrap().is_empty())));
    assert!(call(json!({"do": "make_open", "id": "nothing"})).is_err());
    assert!(call(json!({"do": "make_set", "key": "width", "value": "1"})).is_err());
    assert!(call(json!({"do": "make_show"})).unwrap()["maker"].is_null());

    // a lithophane: the picture first
    let s = call(json!({"do": "make_open", "id": "lithophane"})).unwrap();
    assert_eq!((s["maker"]["id"].as_str(), s["ready"].as_bool(), s["picture"].is_null()), (Some("lithophane"), Some(false), true));
    let s = build(1);
    assert_eq!(s["wrong"]["msg"], "Choose a picture first.");
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../makers/tests/pictures/held_6.jpg");
    assert!(call(json!({"do": "make_picture", "path": concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"), "name": "x"})).is_err());
    let s = call(json!({"do": "make_picture", "path": file, "name": "held.jpg"})).unwrap();
    assert_eq!((s["picture"]["w"].as_u64(), s["picture"]["h"].as_u64(), s["stale"].as_bool()), (Some(80), Some(60), Some(true)));
    let small = call(json!({"do": "make_small"})).unwrap();
    assert!(small["png"].as_str().unwrap().starts_with("iVBORw0KGgo"));
    let s = build(2);
    assert_eq!((s["ready"].as_bool(), s["wrong"].is_null()), (Some(true), true));
    // 94 x 70.5 mm of picture in a frame of 3 mm, standing
    let size: Vec<f64> = s["size"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!((size[0] - 100.0).abs() < 1e-3 && (size[2] - 76.5).abs() < 1e-3 && (size[1] - 4.0).abs() < 1e-3, "{size:?}");
    assert!(s["grams"].as_f64().unwrap() > 10.0);
    let first = s["volume"].as_f64().unwrap();
    // with light behind it, until that is switched off
    assert_eq!(s["light"], true);
    let glows = || unsafe { let s = ffi::cad_scene(0); let mut l = std::mem::zeroed(); ffi::cad_scene_layer(s, 0, &mut l); let g = !ffi::layer_glow(&l).is_null(); ffi::cad_scene_free(s); g };
    assert!(glows());
    assert_eq!(call(json!({"do": "make_light", "on": false})).unwrap()["light"], false);
    assert!(!glows());
    // only fields that mean something now
    assert!(field(&s, "angle").is_null() && !field(&s, "pose").is_null());
    let s = set("shape", "bent");
    assert!(!field(&s, "angle").is_null() && field(&s, "pose").is_null() && s["stale"] == true && s["ready"] == false);
    // work that is not wanted any more is given up, and what was there stays
    maker::hurry(9);
    let s = build(3);
    assert_eq!((s["stale"].as_bool(), s["volume"].as_f64()), (Some(true), Some(first)));
    assert_eq!(build(10)["stale"], false);

    // cut out, turned and mirrored: four quarters and two mirrors are where it began
    let start = [0.1, 0.2, 0.6, 0.9];
    let crop = |s: &Value| -> Vec<f64> { s["picture"]["crop"].as_array().unwrap().iter().map(|v| (v.as_f64().unwrap() * 1e6).round() / 1e6).collect() };
    let s = call(json!({"do": "make_crop", "crop": start})).unwrap();
    assert_eq!(crop(&s), start);
    let volume = |n: u64| { set("shape", "flat"); build(n)["volume"].as_f64().unwrap() };
    let was = volume(11);
    for how in ["right", "right", "mirror", "left", "mirror", "right"] { call(json!({"do": "make_turn", "how": how})).unwrap(); }
    let s = call(json!({"do": "make_show"})).unwrap();
    // right, right, then left between two mirrors, which is right: with the last one a full turn
    assert_eq!((crop(&s), s["picture"]["w"].as_u64()), (start.to_vec(), Some(80)));
    assert!((volume(12) - was).abs() < 1e-3);
    let s = call(json!({"do": "make_turn", "how": "left"})).unwrap();
    assert_eq!((s["picture"]["w"].as_u64(), crop(&s)), (Some(60), vec![0.2, 0.4, 0.9, 0.9]));

    // inches: shown, typed, and the thing stays the same
    call(json!({"do": "units", "inches": true})).unwrap();
    let s = call(json!({"do": "make_show"})).unwrap();
    assert_eq!((field(&s, "width")["value"].as_str(), field(&s, "width")["unit"].as_str(), field(&s, "bright")["unit"].as_str()), (Some("3.937"), Some("in"), Some("%")));
    let s = set("width", "4 1/2");
    assert_eq!(field(&s, "width")["value"], "4.5");
    assert!((build(13)["size"][0].as_f64().unwrap() - 114.3).abs() < 1e-3);
    assert!(call(json!({"do": "make_set", "key": "width", "value": "900"})).unwrap_err().contains("has to be between"));
    call(json!({"do": "units", "inches": false})).unwrap();
    assert!(call(json!({"do": "make_set", "key": "width", "value": "wide"})).is_err());

    // the scene is the maker's, the finger only turns it, and the box is around it
    let known = unsafe { let s = ffi::cad_scene(0); let n = ffi::cad_scene_number(s); assert_eq!(ffi::cad_scene_layers(s), 1); ffi::cad_scene_free(s); n };
    assert!(ffi::cad_scene(known).is_null());
    assert_eq!(unsafe { ffi::cad_touch(0, [0.0, 0.0, 200.0, 0.0, 0.0, -1.0, 0.2, 200.0].as_ptr()) }, 0);
    let (mut l, mut h) = ([0.0; 3], [0.0; 3]);
    assert_eq!(unsafe { ffi::cad_bounds(l.as_mut_ptr(), h.as_mut_ptr()) }, 2);
    assert!((h[0] - l[0] - 114.3).abs() < 1e-3);

    // the same picture for the next one; a code has colors, a change of color and nothing of its text in what is said
    assert!(!call(json!({"do": "make_open", "id": "relief"})).unwrap()["picture"].is_null());
    assert!(call(json!({"do": "make_done"})).is_err());
    call(json!({"do": "make_open", "id": "qr"})).unwrap();
    for (k, v) in [("what", "wifi"), ("net", "Home"), ("word", "s3cret-word")] { set(k, v); }
    let s = build(20);
    assert_eq!((s["ready"].as_bool(), s["maker"]["secrets"].as_bool()), (Some(true), Some(true)));
    let done = call(json!({"do": "make_done"})).unwrap();
    assert_eq!(done["changes"], json!([[2.0, "#101010"]]));
    assert!(!done.to_string().contains("s3cret"));
    let mut error = std::ptr::null_mut();
    unsafe {
        let p = ffi::cad_made(&mut error);
        assert_eq!(ffi::cad_plate_parts(p), 2);
        let (mut body, mut name, mut c, mut cn, mut t, mut tn, mut key, mut same) = (0, std::ptr::null(), std::ptr::null(), 0, std::ptr::null(), 0, 0, 0);
        ffi::cad_plate_part(p, 1, &mut body, &mut name, &mut c, &mut cn, &mut t, &mut tn, &mut key, &mut same);
        assert_eq!((body, key, CStr::from_ptr(name).to_str().unwrap()), (2, 0x01101010, "Code"));
        assert!(tn > 100);
        ffi::cad_plate_free(p);
    }
    // closed: nothing is left of what was typed, and the design is back
    call(json!({"do": "make_close"})).unwrap();
    assert!(call(json!({"do": "make_show"})).unwrap()["maker"].is_null());
    let s = call(json!({"do": "make_open", "id": "qr"})).unwrap();
    assert!(field(&s, "link")["value"] == "" && !s.to_string().contains("Home"));
    call(json!({"do": "make_close"})).unwrap();
    assert!(unsafe { ffi::cad_bounds(l.as_mut_ptr(), h.as_mut_ptr()) } == 0);
    assert!(call(json!({"do": "show"})).unwrap()["empty"] == true);

    // words without letters; as soon as those are there the same thing can be made, though nothing else has changed
    call(json!({"do": "make_open", "id": "qr"})).unwrap();
    set("link", "example.com");
    set("label", "Hi");
    let s = build(30);
    assert_eq!((s["wrong"]["msg"].as_str(), s["ready"].as_bool()), (Some(makers::NO_LETTERS), Some(false)));
    let folder = std::env::temp_dir().join(format!("cadkit-makers-{}", std::process::id()));
    call(json!({"do": "prepare", "font": concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf"), "folder": folder})).unwrap();
    let s = build(31);
    assert_eq!((s["wrong"].is_null(), s["ready"].as_bool()), (true, Some(true)));
    call(json!({"do": "make_close"})).unwrap();
    let _ = std::fs::remove_dir_all(folder);
}

/// The plate from a drawing through the C interface: with an error only when there is one, and stopped when it is asked for.
#[test]
fn a_plate_from_outlines_through_the_c_interface() {
    extern "C" fn yes() -> i32 { 1 }
    extern "C" fn no() -> i32 { 0 }
    let square = |a: f64, b: f64| [a, a, b, a, b, b, a, b];
    let (points, sizes) = ([square(0.0, 30.0), square(10.0, 20.0)].concat(), [4u32, 4]);
    let ask = |points: &[f64], sizes: &[u32], even_odd: i32, go_on: extern "C" fn() -> i32| unsafe {
        let mut error = std::ptr::null_mut();
        let p = ffi::cad_outline(points.as_ptr(), sizes.as_ptr(), sizes.len() as u32, even_odd, 10.0, go_on, &mut error);
        let said = if error.is_null() { String::new() } else { let t = std::ffi::CStr::from_ptr(error).to_string_lossy().into_owned(); ffi::cad_text_free(error); t };
        let parts = if p.is_null() { 0 } else { ffi::cad_plate_parts(p) };
        ffi::cad_plate_free(p);
        (parts, said)
    };
    for even_odd in [0, 1] { assert_eq!(ask(&points, &sizes, even_odd, yes), (1, String::new())) }
    assert_eq!(ask(&[], &[], 1, yes), (0, String::new()));
    assert_eq!(ask(&[points.clone(), points[8..].to_vec(), points[..8].to_vec()].concat()[..32].to_vec(), &[4, 4, 4, 4], 1, yes), (0, String::new()), "everything is there twice");
    let (parts, said) = ask(&points, &sizes, 1, no);
    assert!(parts == 0 && said.contains("Canceled"), "{said}");
    // it can be done again after that, and stopping nothing does nothing
    ffi::cad_outline_stop();
    assert_eq!(ask(&points, &sizes, 1, yes).0, 1);
    let mut steps = [0.0; 2];
    unsafe { ffi::cad_sweep(points.as_ptr(), sizes.as_ptr(), 2, steps.as_mut_ptr()) };
    assert_eq!(steps, [18.0, 18.0]);
}

/// A maker that is a file opens in the design tool with only the sizes it asks for.
#[test]
fn edit_in_design_asks_what_the_maker_asks() {
    let design = cadkit::recipe::built_in().iter().find(|r| r.id == "box_lid").map(|r| r.design(&makers::form::Values::new(r.fields), 0.4).unwrap().0).unwrap();
    assert!(cadkit::own::candidates(&design).iter().any(|c| c["key"] == "nozzle"));
    let mut d = design.clone();
    for (_, f) in &mut d.names { if f == "0.4 mm" { *f = "0.4 mm + 0 mm + 0 mm".into() } }
    assert!(!cadkit::own::candidates(&d).iter().any(|c| c["key"] == "nozzle"));
    assert!(!cadkit::objects::named(&d, false).iter().any(|n| n.name == "nozzle"), "the design tool offers it as a size");
    assert!(d.values()["nozzle"].as_ref().is_ok_and(|v| (v.value - 0.4).abs() < 1e-9));
}
