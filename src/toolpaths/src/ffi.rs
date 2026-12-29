//! The C interface, see `include/toolpaths.h`. Everything unsafe is here.

use crate::marks::{KINDS, Marks};
use crate::store::{Kind, Store};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::slice;

fn guarded(work: impl FnOnce()) -> bool {
    catch_unwind(AssertUnwindSafe(work)).is_ok()
}

/// `floats` has bit c set when column c holds floats. Null if `columns` is not 1..=32.
#[unsafe(no_mangle)]
pub extern "C" fn toolpaths_new(columns: u32, floats: u32) -> *mut Store {
    if !(1..=32).contains(&columns) {
        return std::ptr::null_mut();
    }
    let kinds: Vec<Kind> = (0..columns).map(|c| if floats >> c & 1 == 1 { Kind::Float } else { Kind::Bits }).collect();
    Box::into_raw(Box::new(Store::new(&kinds)))
}

/// # Safety
/// `store` is null or comes from `toolpaths_new` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_free(store: *mut Store) {
    if !store.is_null() {
        // SAFETY: made by Box::into_raw in toolpaths_new, freed once as the caller promises
        drop(unsafe { Box::from_raw(store) });
    }
}

/// # Safety
/// `store` is valid and not used by another thread; `rows` points to `count` rows.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_push(store: *mut Store, rows: *const u32, count: usize) -> bool {
    // SAFETY: the caller promises a valid store that nobody else is using
    let store = unsafe { &mut *store };
    if count == 0 {
        return true;
    }
    // SAFETY: the caller promises `count` whole rows behind `rows`
    let rows = unsafe { slice::from_raw_parts(rows, count * store.columns()) };
    guarded(|| store.push(rows))
}

/// # Safety
/// `store` is valid and not used by another thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_finish(store: *mut Store) -> bool {
    // SAFETY: the caller promises a valid store that nobody else is using
    let store = unsafe { &mut *store };
    guarded(|| store.finish())
}

/// # Safety
/// `store` is valid and nobody is changing it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_len(store: *const Store) -> usize {
    // SAFETY: the caller promises a valid store that nobody is changing
    unsafe { &*store }.len()
}

/// # Safety
/// `store` is valid and nobody is changing it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_bytes(store: *const Store) -> usize {
    // SAFETY: the caller promises a valid store that nobody is changing
    unsafe { &*store }.bytes()
}

/// # Safety
/// `store` is valid and nobody is changing it; `out` has room for `count` rows and is initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_read(store: *const Store, first: usize, count: usize, out: *mut u32) -> bool {
    // SAFETY: the caller promises a valid store that nobody is changing
    let store = unsafe { &*store };
    if count == 0 {
        return true;
    }
    // SAFETY: the caller promises room for `count` rows
    let out = unsafe { slice::from_raw_parts_mut(out, count * store.columns()) };
    guarded(|| store.read(first, out))
}

/// # Safety
/// `store` is valid and nobody is changing it; `out` has room for `count` values and is initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_read_column(store: *const Store, column: u32, first: usize, count: usize, out: *mut u32) -> bool {
    // SAFETY: the caller promises a valid store that nobody is changing
    let store = unsafe { &*store };
    if count == 0 {
        return true;
    }
    // SAFETY: the caller promises room for `count` values
    let out = unsafe { slice::from_raw_parts_mut(out, count) };
    guarded(|| store.read_column(column as usize, first, out))
}

/// # Safety
/// `store` is valid and nobody is changing it; `kinds` points to 65536 bytes and `valid` to `words` words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_mark(store: *const Store, column: u32, kinds: *const u8, valid: *const u64, words: usize) -> *mut Marks {
    // SAFETY: the caller promises a valid store that nobody is changing
    let store = unsafe { &*store };
    // SAFETY: the caller promises 65536 bytes
    let kinds = unsafe { slice::from_raw_parts(kinds, 1 << 16) };
    // SAFETY: the caller promises `words` words; the pointer is not used for none
    let valid = if words == 0 { &[] } else { unsafe { slice::from_raw_parts(valid, words) } };
    let mut marks = None;
    guarded(|| marks = Some(store.mark(column as usize, kinds, valid)));
    marks.map_or(std::ptr::null_mut(), |marks| Box::into_raw(Box::new(marks)))
}

/// # Safety
/// `marks` is null or comes from `toolpaths_mark` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_marks_free(marks: *mut Marks) {
    if !marks.is_null() {
        // SAFETY: made by Box::into_raw in toolpaths_mark, freed once as the caller promises
        drop(unsafe { Box::from_raw(marks) });
    }
}

/// # Safety
/// `marks` is valid and nobody is changing it, `count` can be written to. The list lives until `toolpaths_marks_drop_lists`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_marks_list(marks: *const Marks, kind: u32, count: *mut usize) -> *const u32 {
    // SAFETY: the caller promises valid marks that nobody is changing
    let marks = unsafe { &*marks };
    let list = if (kind as usize) < KINDS { marks.list(kind as usize) } else { &[] };
    // SAFETY: the caller promises a place for the count
    unsafe { *count = list.len() };
    list.as_ptr()
}

/// # Safety
/// `marks` is valid and not used by another thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_marks_drop_lists(marks: *mut Marks) {
    // SAFETY: the caller promises valid marks that nobody else is using
    unsafe { &mut *marks }.drop_lists();
}

/// # Safety
/// `marks` and `store` are valid and nobody is changing them. `usize::MAX` for a wrong call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_marks_before(marks: *const Marks, store: *const Store, kind: u32, row: usize) -> usize {
    // SAFETY: the caller promises valid marks and a valid store that nobody is changing
    let (marks, store) = unsafe { (&*marks, &*store) };
    let mut count = usize::MAX;
    guarded(|| count = marks.before(store, kind as usize, row));
    count
}
