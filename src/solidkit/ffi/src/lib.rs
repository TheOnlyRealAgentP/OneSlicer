//! C interface, see `include/solidkit.h`. The only file with `unsafe`: it turns pointers from C into references and back.
//! Rules: NULL is allowed everywhere and gives an empty answer; arrays are read with the length that comes with them; a panic
//! becomes `SK_INTERNAL`.
#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]

use solidkit::combine::{self, Effect, Outcome};
use solidkit::make::{self, Detail, Extrude, FillRule, Hole, Path2, Region, Segment, SegmentKind};
use solidkit::open::{self, OpenOptions, Opened, Reason, Repair, Unit, UnitReason};
use solidkit::{
    Curve3, Draw, Error, ErrorKind, FaceName, Job, Limits, Picture, Ray, Solid, Surface, Transform, Vec3, edit, vec2, vec3,
};
use std::ffi::{CString, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::null;
use std::slice::from_raw_parts;
use std::sync::Mutex;
use std::time::Duration;

const NONE: u32 = u32::MAX;

pub struct SkJob {
    job: Job,
    last: Mutex<(Option<Error>, CString)>,
}
pub struct SkPicture(Picture, Vec<u32>);

/// Reads a reference from C.
unsafe fn get<'a, T>(p: *const T) -> Option<&'a T> {
    // SAFETY: the header asks for NULL or a pointer that came from this library and was not freed.
    unsafe { p.as_ref() }
}
unsafe fn list<'a, T>(p: *const T, n: usize) -> &'a [T] {
    // An array cannot be longer than the address space; such a length is a mistake of the caller.
    if n > isize::MAX as usize / size_of::<T>().max(1) || !p.is_aligned() {
        return &[];
    }
    // SAFETY: the header asks for NULL or an array with at least n entries.
    if p.is_null() || n == 0 { &[] } else { unsafe { from_raw_parts(p, n) } }
}
unsafe fn put<T>(p: *mut T, x: T) {
    if !p.is_null() {
        // SAFETY: NULL or a place for one T.
        unsafe { p.write(x) }
    }
}
unsafe fn point(p: *const f64) -> Vec3 {
    // SAFETY: NULL or three numbers.
    let l = unsafe { list(p, 3) };
    if let [x, y, z] = *l { vec3(x, y, z) } else { Vec3::ZERO }
}
unsafe fn put_point(p: *mut f64, v: Vec3) {
    if !p.is_null() {
        // SAFETY: NULL or room for three numbers.
        unsafe { (p as *mut [f64; 3]).write([v.x, v.y, v.z]) }
    }
}

type Answer<T> = Result<T, Error>;

/// Runs f, keeps the error in the job.
unsafe fn run<T>(job: *const SkJob, f: impl FnOnce(&Job) -> Answer<T>) -> Option<T> {
    let j = unsafe { get(job) };
    let own = j.map_or_else(Job::new, |j| j.job.clone());
    let r = catch_unwind(AssertUnwindSafe(|| f(&own))).unwrap_or_else(|_| Err(Error::internal("panic")));
    let (out, e) = match r {
        Ok(x) => (Some(x), None),
        Err(e) => (None, Some(e)),
    };
    if let Some(j) = j {
        let text = e.as_ref().map(|e| e.to_string().replace('\0', " ")).unwrap_or_default();
        *j.last.lock().unwrap_or_else(|p| p.into_inner()) = (e, CString::new(text).unwrap_or_default());
    }
    out
}
unsafe fn solid(job: *const SkJob, f: impl FnOnce(&Job) -> Answer<Solid>) -> *mut Solid {
    unsafe { run(job, f) }.map_or(std::ptr::null_mut(), |s| Box::into_raw(Box::new(s)))
}
fn missing() -> Error {
    Error::bad("NULL instead of a solid")
}
unsafe fn need<'a, T>(p: *const T) -> Answer<&'a T> {
    unsafe { get(p) }.ok_or_else(missing)
}
fn detail(height: f64, angle: f64) -> Detail {
    Detail {
        height: if height == 0.0 { Detail::NORMAL.height } else { height },
        angle: if angle == 0.0 { Detail::NORMAL.angle } else { angle },
    }
}
unsafe fn transform(rows: *const f64) -> Answer<Transform> {
    let [a, b, c, x, d, e, f, y, g, h, i, z] = *(unsafe { list(rows, 12) }) else { return Err(Error::bad("no matrix")) };
    Ok(Transform { x: vec3(a, d, g), y: vec3(b, e, h), z: vec3(c, f, i), shift: vec3(x, y, z) })
}

macro_rules! c {
    ($(fn $name:ident($($a:ident: $t:ty),* $(,)?) $(-> $r:ty)? $body:block)*) => {
        $(#[unsafe(no_mangle)] pub unsafe extern "C" fn $name($($a: $t),*) $(-> $r)? { #[allow(unused_unsafe)] unsafe { $body } })*
    };
}

c! {
fn sk_job_new(triangles: u64, bytes: u64, ms: u32) -> *mut SkJob {
    let d = Limits::default();
    let pick = |x: u64, d: usize| if x == 0 { d } else { usize::try_from(x).unwrap_or(usize::MAX) };
    let limits = Limits { triangles: pick(triangles, d.triangles), bytes: pick(bytes, d.bytes), time: (ms > 0).then(|| Duration::from_millis(ms as u64)) };
    Box::into_raw(Box::new(SkJob { job: Job::with_limits(limits), last: Mutex::new((None, CString::default())) }))
}
fn sk_job_free(j: *mut SkJob) { if !j.is_null() { drop(Box::from_raw(j)) } }
fn sk_job_cancel(j: *const SkJob) { if let Some(j) = get(j) { j.job.cancel() } }
fn sk_job_progress(j: *const SkJob, stage: *mut u32, part: *mut f32) {
    if let Some(j) = get(j) {
        let p = j.job.progress();
        put(stage, p.stage as u32);
        put(part, p.part);
    }
}
fn sk_job_status(j: *const SkJob) -> c_int {
    let Some(j) = get(j) else { return 0 };
    match j.last.lock().unwrap_or_else(|p| p.into_inner()).0.as_ref().map(|e| e.kind) {
        None => 0,
        Some(ErrorKind::Canceled) => 1,
        Some(ErrorKind::TimeUp) => 2,
        Some(ErrorKind::TooLarge) => 3,
        Some(ErrorKind::BadInput) => 4,
        Some(ErrorKind::DoesNotFit) => 5,
        Some(ErrorKind::NotPossible) => 6,
        Some(ErrorKind::Internal) => 7,
    }
}
fn sk_job_message(j: *const SkJob) -> *const c_char { get(j).map_or(c"".as_ptr(), |j| j.last.lock().unwrap_or_else(|p| p.into_inner()).1.as_ptr()) }
fn sk_job_point(j: *const SkJob, out: *mut f64) -> c_int {
    let p = get(j).and_then(|j| j.last.lock().unwrap_or_else(|p| p.into_inner()).0.as_ref().and_then(|e| e.place.point));
    if let Some(p) = p { put_point(out, p) }
    p.is_some() as c_int
}
fn sk_job_number(j: *const SkJob, out: *mut f64) -> c_int {
    let p = get(j).and_then(|j| j.last.lock().unwrap_or_else(|p| p.into_inner()).0.as_ref().and_then(|e| e.place.number));
    if let Some(p) = p { put(out, p) }
    p.is_some() as c_int
}

fn sk_solid_free(s: *mut Solid) { if !s.is_null() { drop(Box::from_raw(s)) } }
fn sk_solid_copy(s: *const Solid) -> *mut Solid { get(s).map_or(std::ptr::null_mut(), |s| Box::into_raw(Box::new(s.clone()))) }
fn sk_solid_corners(s: *const Solid, xyz: *mut *const f64) -> u32 {
    let p = get(s).map_or(&[][..], |s| s.positions());
    put(xyz, p.as_ptr() as *const f64);
    p.len() as u32
}
fn sk_solid_triangles(s: *const Solid, abc: *mut *const u32) -> u32 {
    let t = get(s).map_or(&[][..], |s| s.triangles());
    put(abc, t.as_ptr() as *const u32);
    t.len() as u32
}
fn sk_solid_face_of_triangle(s: *const Solid) -> *const u32 { get(s).map_or(null(), |s| s.face_of_triangle().as_ptr()) }
fn sk_solid_measure(s: *const Solid, volume: *mut f64, area: *mut f64, center: *mut f64, bounds: *mut f64) {
    if let Some(s) = get(s) {
        let (m, b) = (s.mass(), s.bounds());
        put(volume, m.volume);
        put(area, m.area);
        put_point(center, m.center);
        if !bounds.is_null() {
            put_point(bounds, b.min);
            put_point(bounds.add(3), b.max);
        }
    }
}
fn sk_solid_tolerance(s: *const Solid) -> f64 { get(s).map_or(0.0, |s| s.tolerance()) }
fn sk_solid_pieces(s: *const Solid, out: *mut *mut Solid, room: u32) -> u32 {
    let p = run(null(), |_| Ok(need(s)?.pieces())).unwrap_or_default();
    let n = p.len() as u32;
    if !out.is_null() {
        for (i, s) in p.into_iter().take(room as usize).enumerate() { out.add(i).write(Box::into_raw(Box::new(s))) }
    }
    n
}
fn sk_transformed(s: *const Solid, rows: *const f64, j: *const SkJob) -> *mut Solid { solid(j, |_| need(s)?.transformed(&transform(rows)?)) }

fn sk_box(x: f64, y: f64, z: f64, step: u32, j: *const SkJob) -> *mut Solid { solid(j, |_| make::cuboid(vec3(x, y, z), step)) }
fn sk_wedge(x: f64, y: f64, z: f64, top: f64, step: u32, j: *const SkJob) -> *mut Solid { solid(j, |_| make::wedge(vec3(x, y, z), top, step)) }
fn sk_cylinder(r: f64, h: f64, height: f64, angle: f64, step: u32, j: *const SkJob) -> *mut Solid { solid(j, |_| make::cylinder(r, h, detail(height, angle), step)) }
fn sk_cone(r: f64, t: f64, h: f64, height: f64, angle: f64, step: u32, j: *const SkJob) -> *mut Solid { solid(j, |_| make::cone(r, t, h, detail(height, angle), step)) }
fn sk_tube(r: f64, i: f64, h: f64, height: f64, angle: f64, step: u32, j: *const SkJob) -> *mut Solid { solid(j, |_| make::tube(r, i, h, detail(height, angle), step)) }
fn sk_ball(r: f64, height: f64, angle: f64, step: u32, j: *const SkJob) -> *mut Solid { solid(j, |_| make::ball(r, detail(height, angle), step)) }
fn sk_ring(r: f64, t: f64, height: f64, angle: f64, step: u32, j: *const SkJob) -> *mut Solid { solid(j, |_| make::ring(r, t, detail(height, angle), step)) }
fn sk_hole_cutter(h: *const SkHole, height: f64, angle: f64, step: u32, j: *const SkJob) -> *mut Solid {
    solid(j, |job| {
        let h = need(h)?;
        let two = |a: f64, b: f64| (a != 0.0).then_some((a, b));
        let hole = Hole { radius: h.radius, depth: h.depth, tip_angle: h.tip_angle, countersink: two(h.sink_radius, h.sink_angle), counterbore: two(h.bore_radius, h.bore_depth) };
        make::hole(&hole, h.above, detail(height, angle), step, job)
    })
}
fn sk_region_new(non_zero: c_int) -> *mut Region {
    Box::into_raw(Box::new(Region { paths: Vec::new(), rule: if non_zero != 0 { FillRule::NonZero } else { FillRule::EvenOdd } }))
}
fn sk_region_free(r: *mut Region) { if !r.is_null() { drop(Box::from_raw(r)) } }
fn sk_region_start(r: *mut Region, x: f64, y: f64) { if let Some(r) = r.as_mut() { r.paths.push(Path2::new(vec2(x, y))) } }
fn sk_region_line(r: *mut Region, x: f64, y: f64, id: u32) { segment(r, x, y, SegmentKind::Line, id) }
fn sk_region_arc(r: *mut Region, x: f64, y: f64, bulge: f64, id: u32) { segment(r, x, y, SegmentKind::Arc { bulge }, id) }
fn sk_region_quad(r: *mut Region, cx: f64, cy: f64, x: f64, y: f64, id: u32) { segment(r, x, y, SegmentKind::Quad { c: vec2(cx, cy) }, id) }
fn sk_region_cubic(r: *mut Region, ax: f64, ay: f64, bx: f64, by: f64, x: f64, y: f64, id: u32) { segment(r, x, y, SegmentKind::Cubic { c1: vec2(ax, ay), c2: vec2(bx, by) }, id) }
fn sk_extrude(r: *const Region, h: f64, taper: f64, twist: f64, height: f64, angle: f64, step: u32, j: *const SkJob) -> *mut Solid {
    solid(j, |job| make::extrude(need(r)?, &Extrude { height: h, taper, twist }, detail(height, angle), step, job))
}
fn sk_revolve(r: *const Region, turn: f64, height: f64, angle: f64, step: u32, j: *const SkJob) -> *mut Solid {
    solid(j, |job| make::revolve(need(r)?, turn, detail(height, angle), step, job))
}

fn sk_join(a: *const Solid, b: *const Solid, e: *mut c_int, j: *const SkJob) -> *mut Solid { solid(j, |job| told(combine::join(need(a)?, need(b)?, job), e)) }
fn sk_cut(a: *const Solid, b: *const Solid, e: *mut c_int, j: *const SkJob) -> *mut Solid { solid(j, |job| told(combine::cut(need(a)?, need(b)?, job), e)) }
fn sk_common(a: *const Solid, b: *const Solid, e: *mut c_int, j: *const SkJob) -> *mut Solid { solid(j, |job| told(combine::common(need(a)?, need(b)?, job), e)) }
fn sk_join_all(l: *const *const Solid, n: u32, j: *const SkJob) -> *mut Solid { solid(j, |job| told(combine::join_all(&solids(l, n)?, job), std::ptr::null_mut())) }
fn sk_cut_all(a: *const Solid, l: *const *const Solid, n: u32, e: *mut c_int, j: *const SkJob) -> *mut Solid { solid(j, |job| told(combine::cut_all(need(a)?, &solids(l, n)?, job), e)) }
fn sk_split_by_plane(s: *const Solid, p: *const f64, n: *const f64, step: u32, above: *mut *mut Solid, below: *mut *mut Solid, j: *const SkJob) -> c_int {
    put(above, std::ptr::null_mut());
    put(below, std::ptr::null_mut());
    match run(j, |job| combine::split_by_plane(need(s)?, point(p), point(n), step, job)) {
        None => if j.is_null() { 7 } else { sk_job_status(j) },
        Some((a, b)) => {
            for (o, s) in [(above, a), (below, b)] { if !o.is_null() { o.write(Box::into_raw(Box::new(s.solid))) } }
            0
        }
    }
}

fn sk_pull(s: *const Solid, f: u32, d: f64, step: u32, j: *const SkJob) -> *mut Solid { solid(j, |job| edit::pull(need(s)?, f, d, step, job)) }
fn sk_resize_round(s: *const Solid, f: u32, r: f64, height: f64, angle: f64, j: *const SkJob) -> *mut Solid { solid(j, |job| edit::resize_round(need(s)?, f, r, detail(height, angle), job)) }
fn sk_remove_faces(s: *const Solid, f: *const u32, n: u32, j: *const SkJob) -> *mut Solid { solid(j, |job| edit::remove(need(s)?, list(f, n as usize), job)) }
fn sk_move_faces(s: *const Solid, f: *const u32, n: u32, rows: *const f64, j: *const SkJob) -> *mut Solid { solid(j, |job| edit::move_faces(need(s)?, list(f, n as usize), &transform(rows)?, job)) }
fn sk_round_edges(s: *const Solid, e: *const u32, n: u32, radius: f64, height: f64, angle: f64, step: u32, j: *const SkJob) -> *mut Solid {
    solid(j, |job| edit::blend(need(s)?, list(e, n as usize), &edit::Blend::Round { radius }, detail(height, angle), step, job))
}
fn sk_bevel_edges(s: *const Solid, e: *const u32, n: u32, distance: f64, face: u32, other: f64, step: u32, j: *const SkJob) -> *mut Solid {
    let how = if face == u32::MAX { edit::Blend::Bevel { distance } } else { edit::Blend::BevelUneven { face, distance, other } };
    solid(j, |job| edit::blend(need(s)?, list(e, n as usize), &how, detail(0.0, 0.0), step, job))
}
fn sk_smooth_chain(s: *const Solid, e: *const u32, n: u32, out: *mut u32, room: u32) -> u32 {
    let l = run(null(), |_| Ok(edit::smooth_chain(need(s)?, list(e, n as usize)))).unwrap_or_default();
    if !out.is_null() { for (i, e) in l.iter().take(room as usize).enumerate() { out.add(i).write(*e) } }
    l.len() as u32
}
fn sk_hollow(s: *const Solid, open: *const u32, n: u32, thickness: f64, step: u32, j: *const SkJob) -> *mut Solid {
    solid(j, |job| edit::hollow(need(s)?, list(open, n as usize), thickness, step, job))
}
fn sk_feature_faces(s: *const Solid, f: u32, out: *mut u32, room: u32) -> u32 {
    let l = run(null(), |_| Ok(edit::feature(need(s)?, f))).unwrap_or_default();
    if !out.is_null() { for (i, f) in l.iter().take(room as usize).enumerate() { out.add(i).write(*f) } }
    l.len() as u32
}

fn sk_face_count(s: *const Solid) -> u32 { get(s).map_or(0, |s| s.faces().len() as u32) }
fn sk_face_get(s: *const Solid, i: u32, out: *mut SkFace) -> c_int {
    let Some(f) = get(s).and_then(|s| s.faces().get(i as usize)) else { return 0 };
    let a = |v: Vec3| [v.x, v.y, v.z];
    let (o, d, radius, second) = match &f.surface {
        Surface::Plane { origin, normal } => (*origin, *normal, 0.0, 0.0),
        Surface::Cylinder { origin, axis, radius } => (*origin, *axis, *radius, 0.0),
        Surface::Cone { apex, axis, half_angle } => (*apex, *axis, 0.0, half_angle.to_degrees()),
        Surface::Sphere { center, radius } => (*center, Vec3::ZERO, *radius, 0.0),
        Surface::Torus { center, axis, major, minor } => (*center, *axis, *major, *minor),
        _ => (f.center, Vec3::ZERO, 0.0, 0.0),
    };
    put(out, SkFace { step: f.name.step, role: f.name.role, piece: f.name.piece, kind: f.surface.kind() as c_int, hollow: f.hollow as c_int, area: f.area, center: a(f.center), origin: a(o), axis: a(d), radius, second, loops: f.loops.len() as u32 });
    1
}
fn sk_edge_count(s: *const Solid) -> u32 { get(s).map_or(0, |s| s.edges().len() as u32) }
fn sk_edge_get(s: *const Solid, i: u32, out: *mut SkEdge) -> c_int {
    let Some(e) = get(s).and_then(|s| s.edges().get(i as usize)) else { return 0 };
    let a = |v: Vec3| [v.x, v.y, v.z];
    let (curve, center, axis, radius) = match e.curve {
        Curve3::Line => (0, e.center, Vec3::ZERO, 0.0),
        Curve3::Circle { center, axis, radius } => (1, center, axis, radius),
        Curve3::Other => (2, e.center, Vec3::ZERO, 0.0),
    };
    put(out, SkEdge { faces: e.faces, piece: e.piece, curve, length: e.length, center: a(center), axis: a(axis), radius, inner: e.inner as c_int, smooth: e.smooth as c_int, closed: e.closed as c_int, corners: e.corners.len() as u32 });
    1
}
fn sk_edge_corners(s: *const Solid, i: u32, out: *mut *const u32) -> u32 {
    let c = get(s).and_then(|s| s.edges().get(i as usize)).map_or(&[][..], |e| &e.corners[..]);
    put(out, c.as_ptr());
    c.len() as u32
}
fn sk_find_face(s: *const Solid, step: u32, role: u32, piece: u32, near: *const f64) -> u32 {
    get(s).and_then(|s| s.find_face(FaceName { step, role, piece }, point(near))).unwrap_or(NONE)
}
fn sk_find_edge(s: *const Solid, a: u32, b: u32, piece: u32, near: *const f64) -> u32 {
    get(s).and_then(|s| s.find_edge(a, b, piece, point(near))).unwrap_or(NONE)
}
fn sk_pick_ray(s: *const Solid, from: *const f64, dir: *const f64, spread: f64, out: *mut SkPick) {
    let p = get(s).map(|s| s.pick(Ray { from: point(from), dir: point(dir), spread })).unwrap_or_default();
    let a = |v: Vec3| [v.x, v.y, v.z];
    put(out, SkPick {
        face: p.face.map_or(NONE, |f| f.face), triangle: p.face.map_or(NONE, |f| f.triangle),
        edge: p.edge.map_or(NONE, |e| e.what), corner: p.corner.map_or(NONE, |e| e.what),
        point: p.face.map_or([0.0; 3], |f| a(f.point)), normal: p.face.map_or([0.0; 3], |f| a(f.normal)), distance: p.face.map_or(0.0, |f| f.distance),
        edge_point: p.edge.map_or([0.0; 3], |e| a(e.point)), corner_point: p.corner.map_or([0.0; 3], |e| a(e.point)),
    });
}

fn sk_picture_new(s: *const Solid, height: f64, angle: f64, crease: f64, j: *const SkJob) -> *mut SkPicture {
    run(j, |job| {
        let d = Draw { detail: (height > 0.0).then(|| detail(height, angle)), crease: if crease > 0.0 { crease } else { 30.0 } };
        let p = need(s)?.picture(&d, job)?;
        let strips = p.strips.iter().flat_map(|s| [s.first, s.count, s.edge, s.smooth as u32]).collect();
        Ok(Box::into_raw(Box::new(SkPicture(p, strips))))
    }).unwrap_or(std::ptr::null_mut())
}
fn sk_slicer_mesh(s: *const Solid, j: *const SkJob) -> *mut SkPicture {
    run(j, |_| {
        let m = need(s)?.slicer_mesh();
        Ok(Box::into_raw(Box::new(SkPicture(Picture { positions: m.positions, triangles: m.triangles, ..Picture::default() }, Vec::new()))))
    }).unwrap_or(std::ptr::null_mut())
}
fn sk_picture_free(p: *mut SkPicture) { if !p.is_null() { drop(Box::from_raw(p)) } }
fn sk_picture_corners(p: *const SkPicture, xyz: *mut *const f32, normals: *mut *const f32) -> u32 {
    let Some(p) = get(p) else { return 0 };
    put(xyz, p.0.positions.as_ptr() as *const f32);
    put(normals, if p.0.normals.is_empty() { null() } else { p.0.normals.as_ptr() as *const f32 });
    p.0.positions.len() as u32
}
fn sk_picture_triangles(p: *const SkPicture, abc: *mut *const u32, faces: *mut *const u32) -> u32 {
    let Some(p) = get(p) else { return 0 };
    put(abc, p.0.triangles.as_ptr() as *const u32);
    put(faces, if p.0.face_of_triangle.is_empty() { null() } else { p.0.face_of_triangle.as_ptr() });
    p.0.triangles.len() as u32
}
fn sk_picture_lines(p: *const SkPicture, xyz: *mut *const f32, strips: *mut *const u32, count: *mut u32) -> u32 {
    let Some(p) = get(p) else { return 0 };
    put(xyz, p.0.lines.as_ptr() as *const f32);
    put(strips, p.1.as_ptr());
    put(count, p.0.strips.len() as u32);
    p.0.lines.len() as u32
}
fn sk_refined(s: *const Solid, height: f64, angle: f64, j: *const SkJob) -> *mut Solid { solid(j, |job| need(s)?.refined(detail(height, angle), job)) }
fn sk_save(s: *const Solid) -> *mut Vec<u8> { get(s).map_or(std::ptr::null_mut(), |s| Box::into_raw(Box::new(s.to_bytes()))) }
fn sk_bytes_get(b: *const Vec<u8>, n: *mut usize) -> *const u8 {
    let Some(b) = get(b) else { return null() };
    put(n, b.len());
    b.as_ptr()
}
fn sk_bytes_free(b: *mut Vec<u8>) { if !b.is_null() { drop(Box::from_raw(b)) } }
fn sk_load(b: *const u8, n: usize, j: *const SkJob) -> *mut Solid { solid(j, |job| Solid::from_bytes(list(b, n), job)) }
fn sk_deviation(a: *const Solid, b: *const Solid, at: *mut f64, mean: *mut f64, j: *const SkJob) -> f64 {
    run(j, |job| need(a)?.deviation_from(need(b)?, job)).map_or(-1.0, |d| {
        put_point(at, d.at);
        put(mean, d.mean);
        d.largest
    })
}

fn sk_open_file(b: *const u8, n: usize, o: *const SkOpenOptions, r: *mut SkReport, j: *const SkJob) -> *mut Solid {
    solid(j, |job| Ok(report(open::file_bytes(list(b, n), &options(get(o)), job)?, r)))
}
fn sk_open_triangles(xyz: *const f32, corners: u32, abc: *const u32, triangles: u32, o: *const SkOpenOptions, r: *mut SkReport, j: *const SkJob) -> *mut Solid {
    solid(j, |job| {
        let p = list(xyz as *const [f32; 3], corners as usize);
        let t = list(abc as *const [u32; 3], triangles as usize);
        Ok(report(open::triangles(p, t, &options(get(o)), job)?, r))
    })
}
}

unsafe fn segment(r: *mut Region, x: f64, y: f64, kind: SegmentKind, id: u32) {
    // SAFETY: NULL or a region of ours that nobody else uses at the moment.
    if let Some(p) = unsafe { r.as_mut() }.and_then(|r| r.paths.last_mut()) {
        p.segments.push(Segment { to: vec2(x, y), kind, id: (id != NONE).then_some(id) });
    }
}
unsafe fn told(o: Answer<Outcome>, e: *mut c_int) -> Answer<Solid> {
    let o = o?;
    let n = match o.effect {
        Effect::Changed => 0,
        Effect::Nothing => 1,
        Effect::Empty => 2,
    };
    unsafe { put(e, n) };
    Ok(o.solid)
}
unsafe fn solids(l: *const *const Solid, n: u32) -> Answer<Vec<Solid>> {
    unsafe { list(l, n as usize) }.iter().map(|&s| unsafe { need(s) }.cloned()).collect()
}
fn options(o: Option<&SkOpenOptions>) -> OpenOptions {
    let d = OpenOptions::default();
    let Some(o) = o else { return d };
    let unit = [Unit::Auto, Unit::Micron, Unit::Millimeter, Unit::Centimeter, Unit::Inch, Unit::Foot, Unit::Meter]
        .get(o.unit as usize)
        .copied()
        .unwrap_or(Unit::Auto);
    OpenOptions {
        repair: o.no_repair == 0,
        find_faces: o.no_faces == 0,
        unit,
        tolerance: (o.tolerance > 0.0).then_some(o.tolerance),
        step: o.step,
    }
}
unsafe fn report(o: Opened, out: *mut SkReport) -> Solid {
    let r = &o.report;
    let mut repairs = [0; 9];
    for (k, n) in &r.repairs {
        let i = match k {
            Repair::BadNumbers => 0,
            Repair::ZeroTriangles => 1,
            Repair::DoubleTriangles => 2,
            Repair::Flipped => 3,
            Repair::GapsClosed => 4,
            Repair::SidesSplit => 5,
            Repair::HolesFilled => 6,
            Repair::ShellsTurned => 7,
            Repair::CrossingsResolved => 8,
        };
        repairs[i] = *n as u32;
    }
    let unit = match r.unit {
        Unit::Auto => 0,
        Unit::Micron => 1,
        Unit::Millimeter => 2,
        Unit::Centimeter => 3,
        Unit::Inch => 4,
        Unit::Foot => 5,
        Unit::Meter => 6,
    };
    let unit_reason = match r.unit_reason {
        UnitReason::Usual => 0,
        UnitReason::Asked => 1,
        UnitReason::FromFile => 2,
        UnitReason::TooSmall => 3,
    };
    let kept_as_mesh = match r.kept_as_mesh {
        None => 0,
        Some(Reason::NotAsked) => 1,
        Some(Reason::NothingFound) => 2,
        Some(Reason::TooFarOff) => 3,
    };
    let c = SkReport {
        unit,
        unit_reason,
        repairs,
        open_before: r.open_before as u32,
        pieces: r.pieces as u32,
        share: r.share,
        largest_distance: r.largest_distance,
        mean_distance: r.mean_distance,
        tolerance: r.tolerance,
        largest_hole: r.largest_hole,
        kept_as_mesh,
        unresolved: r.unresolved.len() as u32,
        unresolved_box: r
            .unresolved
            .iter()
            .max_by(|a, b| a.size().length().total_cmp(&b.size().length()))
            .map_or([0.0; 6], |b| [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z]),
        in_doubt: r.doubt.is_some() as c_int,
        doubt: r.doubt.map_or([0.0; 3], |p| [p.x, p.y, p.z]),
    };
    // SAFETY: NULL or a place for one report.
    unsafe { put(out, c) };
    o.solid
}

#[repr(C)]
pub struct SkHole {
    radius: f64,
    depth: f64,
    tip_angle: f64,
    sink_radius: f64,
    sink_angle: f64,
    bore_radius: f64,
    bore_depth: f64,
    above: f64,
}
#[repr(C)]
pub struct SkFace {
    step: u32,
    role: u32,
    piece: u32,
    kind: c_int,
    hollow: c_int,
    area: f64,
    center: [f64; 3],
    origin: [f64; 3],
    axis: [f64; 3],
    radius: f64,
    second: f64,
    loops: u32,
}
#[repr(C)]
pub struct SkEdge {
    faces: [u32; 2],
    piece: u32,
    curve: c_int,
    length: f64,
    center: [f64; 3],
    axis: [f64; 3],
    radius: f64,
    inner: c_int,
    smooth: c_int,
    closed: c_int,
    corners: u32,
}
#[repr(C)]
pub struct SkPick {
    face: u32,
    triangle: u32,
    edge: u32,
    corner: u32,
    point: [f64; 3],
    normal: [f64; 3],
    distance: f64,
    edge_point: [f64; 3],
    corner_point: [f64; 3],
}
#[repr(C)]
pub struct SkOpenOptions {
    no_repair: c_int,
    no_faces: c_int,
    unit: c_int,
    tolerance: f64,
    step: u32,
}
#[repr(C)]
pub struct SkReport {
    unit: c_int,
    unit_reason: c_int,
    repairs: [u32; 9],
    open_before: u32,
    pieces: u32,
    share: [f32; 8],
    largest_distance: f64,
    mean_distance: f64,
    tolerance: f64,
    largest_hole: f64,
    kept_as_mesh: c_int,
    unresolved: u32,
    unresolved_box: [f64; 6],
    in_doubt: c_int,
    doubt: [f64; 3],
}
