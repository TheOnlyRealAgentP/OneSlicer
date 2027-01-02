//! The C interface, see `include/toolpaths.h`. Everything unsafe is here.

use crate::light::{Columns, Corner, LISTS, Ribbons, Wanted};
use crate::marks::{KINDS, Marks};
use crate::graded::{self, Family, Grading, Line, Object};
use crate::store::{Kind, Store};
use crate::tall::{self, Rule, Section, Share};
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

/// What is wanted of a light picture, as C++ writes it.
#[repr(C)]
pub struct LightWanted {
    /// x, y, z, height, width, look, layer
    columns: [u32; 7],
    kinds: *const u8,
    seen: *const u64,
    seen_words: usize,
    tolerance: f32,
    thin: f32,
    merge: u32,
    layers: u32,
    low: [f32; 3],
    step: f32,
}

/// # Safety
/// `store` is valid and nobody is changing it; `wanted` can be read, its `kinds` points to 65536 bytes and `seen` to `seen_words` words. Null when something went wrong.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_light(store: *const Store, wanted: *const LightWanted, first: usize, last: usize) -> *mut Ribbons {
    // SAFETY: the caller promises a valid store that nobody is changing, and something to read
    let (store, w) = unsafe { (&*store, &*wanted) };
    // SAFETY: the caller promises 65536 bytes
    let kinds = unsafe { slice::from_raw_parts(w.kinds, 1 << 16) };
    let c = w.columns.map(|c| c as usize);
    let wanted = Wanted {
        columns: Columns { position: [c[0], c[1], c[2]], height: c[3], width: c[4], look: c[5], layer: c[6] },
        kinds,
        // SAFETY: the caller promises `seen_words` words; the pointer is not used for none
        seen: if w.seen_words == 0 { &[] } else { unsafe { slice::from_raw_parts(w.seen, w.seen_words) } },
        tolerance: w.tolerance,
        thin: w.thin,
        merge: w.merge,
        layers: w.layers,
        low: w.low,
        step: w.step,
    };
    let mut ribbons = None;
    guarded(|| ribbons = Some(Ribbons::of(store, &wanted, first, last)));
    ribbons.map_or(std::ptr::null_mut(), |r| Box::into_raw(Box::new(r)))
}

/// Which lines of the inside are seen from outside: sets one bit of `out` for each row where one begins.
/// # Safety
/// `store` is valid and nobody is changing it; `columns` points to 7 numbers as in `LightWanted`, `kinds` to 65536 bytes and `out` to `words` initialized words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_seen(store: *const Store, columns: *const u32, kinds: *const u8, out: *mut u64, words: usize) -> bool {
    // SAFETY: the caller promises a valid store that nobody is changing, 7 numbers, 65536 bytes
    let (store, c, kinds) = unsafe { (&*store, slice::from_raw_parts(columns, 7), slice::from_raw_parts(kinds, 1 << 16)) };
    if words == 0 {
        return true;
    }
    // SAFETY: the caller promises `words` words
    let out = unsafe { slice::from_raw_parts_mut(out, words) };
    let c: Vec<usize> = c.iter().map(|&c| c as usize).collect();
    let columns = Columns { position: [c[0], c[1], c[2]], height: c[3], width: c[4], look: c[5], layer: c[6] };
    guarded(|| {
        let seen = crate::exposure::seen_from_outside(store, columns, kinds);
        out.iter_mut().zip(seen.into_iter().chain(std::iter::repeat(0))).for_each(|(o, s)| *o = s);
    })
}

/// Takes the parts, in the order of the print, and gives one of them all. A null among them is a part with nothing in it.
/// # Safety
/// `parts` points to `count` pointers from `toolpaths_light`, which are not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_light_join(parts: *const *mut Ribbons, count: usize) -> *mut Ribbons {
    // SAFETY: the caller promises `count` pointers
    let parts = if count == 0 { &[] } else { unsafe { slice::from_raw_parts(parts, count) } };
    // SAFETY: each was made by Box::into_raw in toolpaths_light and is given away here
    let parts: Vec<Ribbons> = parts.iter().filter(|p| !p.is_null()).map(|&p| *unsafe { Box::from_raw(p) }).collect();
    let mut all = None;
    guarded(|| all = Some(Ribbons::join(parts)));
    all.map_or(std::ptr::null_mut(), |r| Box::into_raw(Box::new(r)))
}

/// # Safety
/// `ribbons` is null or comes from one of the two above and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_light_free(ribbons: *mut Ribbons) {
    if !ribbons.is_null() {
        // SAFETY: made by Box::into_raw, freed once as the caller promises
        drop(unsafe { Box::from_raw(ribbons) });
    }
}

/// The corners of a list until `toolpaths_light_drop_corners`; `ids` gets the vertices they come from, which may be changed.
/// # Safety
/// `ribbons` is valid and not used by another thread, `ids` and `count` can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_light_corners(ribbons: *mut Ribbons, list: u32, ids: *mut *mut u32, count: *mut usize) -> *const Corner {
    // SAFETY: the caller promises valid ribbons that nobody else is using
    let ribbons = unsafe { &mut *ribbons };
    let list = list as usize;
    let (corners, vertices): (&[Corner], &mut [u32]) = if list < LISTS { (&ribbons.corners[list], &mut ribbons.ids[list]) } else { (&[], &mut []) };
    // SAFETY: the caller promises places for both
    unsafe {
        *ids = vertices.as_mut_ptr();
        *count = corners.len();
    }
    corners.as_ptr()
}

/// # Safety
/// `ribbons` is valid and not used by another thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_light_drop_corners(ribbons: *mut Ribbons) {
    // SAFETY: the caller promises valid ribbons that nobody else is using
    unsafe { &mut *ribbons }.drop_corners();
}

/// The first corner of a list that belongs to a line which begins at the vertex `id` or after it.
/// # Safety
/// `ribbons` is valid and nobody is changing it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn toolpaths_light_before(ribbons: *const Ribbons, list: u32, id: u32) -> usize {
    // SAFETY: the caller promises valid ribbons that nobody is changing
    let ribbons = unsafe { &*ribbons };
    if (list as usize) < LISTS { ribbons.before(list as usize, id) } else { 0 }
}

/// The layers of an object: tops and heights (`n` each), islands per layer (`n`), loops per island, corners per loop, and all corners one after
/// the other, two numbers each in mm. The first loop of an island is its outline.
#[repr(C)]
pub struct Slices {
    tops: *const f64,
    heights: *const f64,
    islands: *const u32,
    n: usize,
    loops: *const u32,
    n_islands: usize,
    corners: *const u32,
    n_loops: usize,
    points: *const f64,
    n_points: usize,
}

/// The layers as Rust has them. `None` if the numbers do not fit together.
///
/// # Safety
/// Each list has as many entries as the number after it says (`points` twice as many); an empty one may be null.
unsafe fn sections(s: &Slices) -> Option<Vec<Section>> {
    // SAFETY: the caller promises lists of these lengths
    unsafe fn list<'a, T>(p: *const T, n: usize) -> &'a [T] {
        if n == 0 || p.is_null() { &[] } else { unsafe { slice::from_raw_parts(p, n) } }
    }
    // SAFETY: as above
    let (tops, heights, islands, loops, corners, points, n) = unsafe {
        (list(s.tops, s.n), list(s.heights, s.n), list(s.islands, s.n), list(s.loops, s.n_islands), list(s.corners, s.n_loops), list(s.points, 2 * s.n_points), s.n)
    };
    let sum = |l: &[u32]| l.iter().map(|x| *x as usize).sum::<usize>();
    if tops.len() != n || heights.len() != n || islands.len() != n || sum(islands) != loops.len() || sum(loops) != corners.len() || 2 * sum(corners) != points.len() {
        return None;
    }
    let (mut loops, mut corners, mut points) = (loops.iter(), corners.iter(), points.chunks_exact(2));
    Some(
        (0..n)
            .map(|i| Section {
                top: tops[i],
                height: heights[i],
                islands: loops
                    .by_ref()
                    .take(islands[i] as usize)
                    .map(|l| {
                        let rings = corners.by_ref().take(*l as usize);
                        rings.map(|c| points.by_ref().take(*c as usize).map(|p| [p[0], p[1]]).collect()).collect()
                    })
                    .collect(),
            })
            .collect(),
    )
}

/// How thin the object is at each layer (`tall::ratios`); false and zeros if the numbers do not fit together.
///
/// # Safety
/// As for `sections`, and `out` has room for `n`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tall_ratios(slices: *const Slices, out: *mut f64) -> bool {
    // SAFETY: the caller promises a valid struct with valid lists
    let s = unsafe { &*slices };
    if s.n == 0 {
        return true;
    }
    // SAFETY: the caller promises room for n numbers
    let out = unsafe { slice::from_raw_parts_mut(out, s.n) };
    out.fill(0.);
    // SAFETY: as above
    let Some(layers) = (unsafe { sections(s) }) else { return false };
    guarded(|| out.copy_from_slice(&tall::ratios(&layers)))
}

#[unsafe(no_mangle)]
pub extern "C" fn tall_share(rule: Rule, at: f64) -> Share {
    rule.at(at)
}

#[unsafe(no_mangle)]
pub extern "C" fn tall_speed(now: f64, share: f64, least: f64, outer: f64) -> f64 {
    tall::speed(now, share, least, outer)
}

/// # Safety
/// `model` is null or a text that ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tall_bed_moves(model: *const std::ffi::c_char) -> bool {
    // SAFETY: the caller promises a text with an end
    !model.is_null() && tall::bed_moves(&unsafe { std::ffi::CStr::from_ptr(model) }.to_string_lossy())
}

/// # Safety
/// `model` and `preset` are texts that end with a zero, `out` can be written to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tall_advice(model: *const std::ffi::c_char, preset: *const std::ffi::c_char, acceleration: f64, out: *mut tall::Advice) -> bool {
    // SAFETY: the caller promises texts with an end
    let (model, preset) = unsafe { (std::ffi::CStr::from_ptr(model).to_string_lossy(), std::ffi::CStr::from_ptr(preset).to_string_lossy()) };
    let Some(a) = tall::advice(&model, &preset, acceleration) else { return false };
    // SAFETY: the caller promises a place for it
    unsafe { *out = a };
    true
}

/// Hands the slower text to `take` with `user` as it is ready; nothing is called if it is not a text.
///
/// # Safety
/// `text` has `len` bytes; `take` copies what it gets before it returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tall_slower_text(text: *const u8, len: usize, share: Share, take: extern "C" fn(*mut std::ffi::c_void, *const u8, usize), user: *mut std::ffi::c_void) {
    if len == 0 || text.is_null() {
        return;
    }
    // SAFETY: the caller promises len bytes
    if let Ok(t) = std::str::from_utf8(unsafe { slice::from_raw_parts(text, len) }) {
        let s = tall::slower_text(t, share);
        take(user, s.as_ptr(), s.len());
    }
}

/// # Safety
/// As for `sections`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn graded_new(slices: *const Slices) -> *mut Object {
    // SAFETY: the caller promises a valid struct with valid lists
    let Some(layers) = (unsafe { sections(&*slices) }) else { return std::ptr::null_mut() };
    let mut object = None;
    guarded(|| object = Some(Object::new(&layers)));
    object.map_or(std::ptr::null_mut(), |o| Box::into_raw(Box::new(o)))
}

/// # Safety
/// `object` is null or comes from `graded_new` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn graded_free(object: *mut Object) {
    if !object.is_null() {
        // SAFETY: made by Box::into_raw in graded_new, freed once as the caller promises
        drop(unsafe { Box::from_raw(object) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn graded_steps(outside: f64, inside: f64) -> u32 {
    graded::steps(outside, inside)
}

/// # Safety
/// `object` is valid; the lists have as many entries as said; `take` copies what it gets before it returns. If something goes wrong the lines
/// are handed over as they came.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn graded_grade(
    object: *const Object, layer: usize, families: *const Family, n_families: usize, lines: *const Line, n_lines: usize, grading: *const Grading,
    take: extern "C" fn(*mut std::ffi::c_void, *const f64, usize), user: *mut std::ffi::c_void,
) {
    if n_lines == 0 || n_families == 0 {
        return;
    }
    // SAFETY: the caller promises valid pointers and lengths
    let (object, families, lines, grading) = unsafe { (&*object, slice::from_raw_parts(families, n_families), slice::from_raw_parts(lines, n_lines), &*grading) };
    let mut out = None;
    guarded(|| out = Some(object.grade(layer, families, lines, grading)));
    for l in out.unwrap_or_else(|| lines.iter().map(|l| vec![l.from, l.to]).collect()) {
        take(user, l.as_ptr().cast(), l.len());
    }
}

/// The radius of a tree support `below` mm under the part, when its tip is thin.
#[unsafe(no_mangle)]
pub extern "C" fn thin_tip_radius(below: f64, branch: f64, tip: f64, length: f64, growth: f64) -> f64 {
    crate::thin::radius(below, branch, tip, length, growth)
}

/// Rings of points in mm: the outline and the holes of any number of areas, one after the other.
#[repr(C)]
pub struct ArcRings {
    points: *const f64,
    counts: *const u32,
    n: usize,
}

impl ArcRings {
    /// # Safety
    /// `counts` holds `n` numbers, `points` two for each point they count.
    unsafe fn rings(&self) -> Vec<Vec<[f64; 2]>> {
        if self.n == 0 { return vec![] }
        // SAFETY: as promised above
        let counts = unsafe { slice::from_raw_parts(self.counts, self.n) };
        let all: usize = counts.iter().map(|c| *c as usize).sum();
        if all == 0 { return vec![] }
        // SAFETY: as promised above
        let mut points = unsafe { slice::from_raw_parts(self.points.cast::<[f64; 2]>(), all) };
        counts.iter().map(|c| { let (a, b) = points.split_at(*c as usize); points = b; a.to_vec() }).collect()
    }
}

/// See toolpaths.h, overhang_arcs.
///
/// # Safety
/// The rings are valid, `left` points to a number.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn overhang_arcs(
    area: *const ArcRings, firm: *const ArcRings, spacing: f64, widest: f64, bridge: f64, left: *mut f64,
    take: extern "C" fn(*mut std::ffi::c_void, *const f64, usize), user: *mut std::ffi::c_void,
) -> bool {
    // SAFETY: the caller promises valid rings
    let (area, firm) = unsafe { ((*area).rings(), (*firm).rings()) };
    let mut out = None;
    guarded(|| out = crate::arcs::arcs(&area, &firm, crate::arcs::Rule { spacing, widest, bridge: bridge.is_finite().then_some(bridge) }));
    let Some(out) = out else { return false };
    // SAFETY: the caller promises a valid pointer
    unsafe { *left = if out.area > 0. { out.left / out.area } else { 0. } };
    for l in &out.lines { take(user, l.as_ptr().cast(), l.len()) }
    true
}

/// See toolpaths.h, inside_plan.
///
/// # Safety
/// The four lists are as long as their numbers say.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inside_plan(need: *const f64, n_changes: usize, places: *const crate::inside::Place, n_places: usize, after: *mut u8, left: *mut f64, shining: *mut f64) {
    if n_changes == 0 { return }
    // SAFETY: the caller promises the lengths; an empty list may come with a pointer to nothing
    let (need, places) = unsafe { (slice::from_raw_parts(need, n_changes), if n_places == 0 { &[][..] } else { slice::from_raw_parts(places, n_places) }) };
    let mut out = crate::inside::Plan { after: vec![crate::inside::NOWHERE; n_places], left: need.to_vec(), shining: vec![0.; n_changes] };
    guarded(|| out = crate::inside::plan(need, places));
    // SAFETY: as above
    unsafe {
        slice::from_raw_parts_mut(left, n_changes).copy_from_slice(&out.left);
        slice::from_raw_parts_mut(shining, n_changes).copy_from_slice(&out.shining);
        if n_places > 0 { slice::from_raw_parts_mut(after, n_places).copy_from_slice(&out.after) }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn inside_density(need: f64, area: f64, height: f64, now: f64) -> f64 {
    crate::inside::density_for(need, area, height, now).unwrap_or(-1.)
}

/// # Safety
/// Both colors are three numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inside_shines_through(inside: *const u8, wall: *const u8, thickness: f64) -> f64 {
    // SAFETY: the caller promises three each
    let c = |p: *const u8| unsafe { [*p, *p.add(1), *p.add(2)] };
    crate::inside::shines_through(c(inside), c(wall), thickness)
}

/// See toolpaths.h, inside_least.
///
/// # Safety
/// `table` holds n x n numbers, `filaments` as many as said.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn inside_least(table: *const f64, n: usize, filaments: *const u32, n_filaments: usize) -> f64 {
    if n == 0 || n_filaments == 0 { return 0. }
    // SAFETY: the caller promises the lengths
    let (table, filaments) = unsafe { (slice::from_raw_parts(table, n * n), slice::from_raw_parts(filaments, n_filaments)) };
    let mut out = 0.;
    guarded(|| out = crate::inside::least(table, n, &filaments.iter().map(|f| *f as usize).collect::<Vec<_>>()));
    out
}

/// See toolpaths.h, change_by_file.
///
/// # Safety
/// `printer` is null or a text that ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn change_by_file(printer: *const std::ffi::c_char, first: bool) -> *const std::ffi::c_char {
    static TEXTS: std::sync::LazyLock<[std::ffi::CString; 2]> = std::sync::LazyLock::new(|| [crate::change::change(), crate::change::first()].map(|t| std::ffi::CString::new(t).unwrap_or_default()));
    // SAFETY: the caller promises a whole text
    if printer.is_null() || unsafe { std::ffi::CStr::from_ptr(printer) }.to_bytes() != crate::change::PRINTER.as_bytes() { return std::ptr::null() }
    TEXTS[usize::from(first)].as_ptr()
}

/// See toolpaths.h, print_file_check.
///
/// # Safety
/// `path` is a text that ends with a zero; `go_on` is null or may be called with `user` from this thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn print_file_check(path: *const std::ffi::c_char, go_on: Option<unsafe extern "C" fn(*mut std::ffi::c_void) -> bool>, user: *mut std::ffi::c_void) -> *mut std::ffi::c_char {
    if path.is_null() { return std::ptr::null_mut() }
    // SAFETY: the caller promises a whole text
    let path = unsafe { std::ffi::CStr::from_ptr(path) }.to_string_lossy().into_owned();
    let mut out = None;
    // SAFETY: the caller promises that it may be called
    guarded(|| out = std::fs::File::open(path).ok().and_then(|f| crate::check::check(f, || go_on.is_none_or(|g| unsafe { g(user) })).ok().flatten()).map(|r| r.json()));
    out.and_then(|t| std::ffi::CString::new(t).ok()).map_or(std::ptr::null_mut(), std::ffi::CString::into_raw)
}

/// # Safety
/// `text` is null or comes from `print_file_check` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn print_file_check_free(text: *mut std::ffi::c_char) {
    // SAFETY: made by into_raw above, freed once as the caller promises
    if !text.is_null() { drop(unsafe { std::ffi::CString::from_raw(text) }) }
}

/// See toolpaths.h, gcode_nested_too_deeply.
///
/// # Safety
/// `text` is a text that ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gcode_nested_too_deeply(text: *const std::ffi::c_char, whole: bool) -> bool {
    // SAFETY: the caller promises a whole text
    !text.is_null() && crate::nesting::deepest(&unsafe { std::ffi::CStr::from_ptr(text) }.to_string_lossy(), whole) > crate::nesting::MOST
}

/// See toolpaths.h, model_nested_too_deeply.
///
/// # Safety
/// `path` is a text that ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn model_nested_too_deeply(path: *const std::ffi::c_char) -> bool {
    if path.is_null() { return false }
    // SAFETY: the caller promises a whole text
    let path = unsafe { std::ffi::CStr::from_ptr(path) }.to_string_lossy().into_owned();
    let mut deep = false;
    guarded(|| deep = std::fs::read(path).is_ok_and(|d| crate::nesting::deepest_model(&d) > crate::nesting::MOST_PARTS));
    deep
}
