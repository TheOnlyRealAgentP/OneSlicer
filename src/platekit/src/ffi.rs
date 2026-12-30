//! The C interface, see `include/platekit.h`. Everything unsafe is here.

use crate::{Area, free_place};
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
