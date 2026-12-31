//! The C interface, see `include/platekit.h`. Everything unsafe is here.

use crate::bed::{Kind, Label, Plate, for_light_plate, labels, nozzle_labels};
use crate::{Area, free_place};
use std::ffi::{CStr, c_char};
use std::panic::catch_unwind;

/// # Safety
/// `bed`, `x` and `y` are valid, `taken` points to `count` boxes (or `count` is 0).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn platekit_free_place(
    bed: *const Area,
    taken: *const Area,
    count: usize,
    width: f64,
    depth: f64,
    gap: f64,
    x: *mut f64,
    y: *mut f64,
) -> bool {
    if bed.is_null() || x.is_null() || y.is_null() || (taken.is_null() && count > 0) {
        return false;
    }
    // SAFETY: checked for null above, valid as the caller promises
    let (bed, boxes, wanted) = unsafe { (*bed, if count == 0 { &[][..] } else { std::slice::from_raw_parts(taken, count) }, (*x, *y)) };
    match catch_unwind(|| free_place(bed, boxes, (width, depth), gap, wanted)) {
        Ok(Some(place)) => {
            // SAFETY: as above
            unsafe { (*x, *y) = place };
            true
        }
        _ => false,
    }
}

#[repr(C)]
pub struct CPlate {
    width: f32,
    depth: f32,
    wide: bool,
    end_name: *const c_char,
    bottom: *const c_char,
    bottom_longer: *const c_char,
    middle: *const c_char,
}

#[repr(C)]
pub struct CLabel {
    file: [c_char; 64],
    place: [f32; 4],
}

/// # Safety
/// `text` is null or ends with a zero.
unsafe fn text(text: *const c_char) -> String {
    // SAFETY: as the caller promises
    if text.is_null() { String::new() } else { unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned() }
}

/// # Safety
/// `out` has room for `room` labels.
unsafe fn give(found: &[Label], out: *mut CLabel, room: usize) -> usize {
    // a longer name is none of ours; the last byte stays zero
    let fitting = found.iter().filter(|l| l.file.len() < 64).take(room);
    let mut n = 0;
    for l in fitting {
        let mut c = CLabel { file: [0; 64], place: l.place };
        for (to, from) in c.file.iter_mut().zip(l.file.bytes()) {
            *to = from as c_char;
        }
        // SAFETY: n < room
        unsafe { out.add(n).write(c) };
        n += 1;
    }
    n
}

/// # Safety
/// `plate` is valid with texts that end with a zero (or are null), `out` has room for `room` labels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn platekit_labels(plate: *const CPlate, kind: i32, out: *mut CLabel, room: usize) -> usize {
    let Some(kind) = Kind::from_number(kind) else { return 0 };
    if plate.is_null() || out.is_null() {
        return 0;
    }
    // SAFETY: checked for null above, valid as the caller promises
    let plate = unsafe {
        let p = &*plate;
        Plate {
            width: p.width,
            depth: p.depth,
            wide: p.wide,
            end_name: text(p.end_name),
            bottom: text(p.bottom),
            bottom_longer: text(p.bottom_longer),
            middle: text(p.middle),
        }
    };
    let found = catch_unwind(|| labels(&plate, kind)).unwrap_or_default();
    // SAFETY: as the caller promises
    unsafe { give(&found, out, room) }
}

/// # Safety
/// Each area is four numbers, `out` has room for `room` labels.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn platekit_nozzle_labels(
    plate: *const [f32; 4],
    left: *const [f32; 4],
    right: *const [f32; 4],
    chinese: bool,
    out: *mut CLabel,
    room: usize,
) -> usize {
    if plate.is_null() || left.is_null() || right.is_null() || out.is_null() {
        return 0;
    }
    // SAFETY: checked for null above, valid as the caller promises
    let (plate, left, right) = unsafe { (*plate, *left, *right) };
    let found = catch_unwind(|| nozzle_labels(plate, left, right, chinese)).unwrap_or_default();
    // SAFETY: as the caller promises
    unsafe { give(&found, out, room) }
}

/// # Safety
/// `rgba` points to `bytes` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn platekit_for_light_plate(rgba: *mut u8, bytes: usize) {
    if !rgba.is_null() && bytes > 0 {
        // SAFETY: as the caller promises
        for_light_plate(unsafe { std::slice::from_raw_parts_mut(rgba, bytes) });
    }
}
