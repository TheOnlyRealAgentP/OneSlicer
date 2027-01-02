//! The C interface, see `include/cadkit.h`. Everything unsafe of this crate is here. A panic never leaves it.

use crate::design::{Design, How, Op, Source};
use crate::maker;
use crate::session::{ForPlate, Session, Ticket, Touch};
use crate::shapes::Kind;
use crate::teach::Teacher;
use crate::text::Text;
use crate::view::Scene;
use serde::Deserialize;
use serde_json::Value;
use solidkit::open::{OpenOptions, Unit};
use solidkit::make::FillRule;
use solidkit::{Job, Vec2, vec2, vec3};
use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

static SESSION: OnceLock<Session> = OnceLock::new();
static NEWS: OnceLock<extern "C" fn()> = OnceLock::new();

fn session() -> &'static Session {
    SESSION.get_or_init(|| Session::new(|| if let Some(f) = NEWS.get() { f() }))
}
fn guarded<T>(bad: T, work: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(bad)
}
fn c_text(s: String) -> *mut c_char {
    CString::new(s.replace('\0', "")).unwrap_or_default().into_raw()
}
/// # Safety
/// `s` is null or a text that ends with 0.
unsafe fn text(s: *const c_char) -> String {
    if s.is_null() { String::new() } else { unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned() }
}
/// # Safety
/// `data` points to `count` values, or `count` is 0.
unsafe fn slice<'a, T>(data: *const T, count: u64) -> &'a [T] {
    if data.is_null() || count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, count as usize) } }
}

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Command {
    Show,
    /// letters for texts, and the folder the open design is kept in
    Prepare { font: PathBuf, folder: PathBuf },
    /// a new sheet; its number comes from the screens (0: always a new one). `again`: also when it is there already
    New { #[serde(default)] sheet: u64, #[serde(default)] again: bool },
    /// a ready-made design (its file, or itself) with other values for its named sizes and texts, on a new sheet
    Object { sheet: u64, #[serde(flatten)] object: Object },
    /// lengths are shown and typed in inches from now on, or in millimeters; no design changes
    Units { inches: bool },
    /// a named size of the open design
    Name { name: String, value: String },
    /// the open design goes on under this number; "left" in the answer: the user is on a later one
    Sheet { sheet: u64 },
    /// a shape, or "round", "bevel", "hollow"
    Arm { kind: String },
    Combine { op: Op },
    /// a drawing on the face that is touched next, or on the ground
    Draw,
    /// what the finger does in the open drawing: "line", "rectangle", "circle", "arc", "erase", "move", "corner", "offset"
    Pen { tool: String },
    /// several things can be picked in a drawing, and get rules
    PenMore { on: bool },
    Disarm,
    Set { key: String, value: String },
    Text { value: String },
    How { how: How },
    Act { what: String },
    Select { step: u32 },
    /// the difference from the opened model
    Compare { on: bool },
    /// the part is shown cut open: "front", "side", "top", "face", "flip", "on", "off"; or how much is cut away, from a slider or typed
    Section { #[serde(default)] way: String, #[serde(default)] deep: Option<f64>, #[serde(default)] value: Option<String>, #[serde(default)] eye: Option<[f64; 3]> },
    Rename { title: String },
    Inches { on: bool },
    Undo,
    Redo,
    CancelOpen,
    /// a DXF or SVG file becomes a drawing, on the sheet it was chosen for
    OpenDrawing { path: std::path::PathBuf, #[serde(default)] name: String, #[serde(default)] sheet: u64, #[serde(default)] stage: u64 },
    /// the drawing at hand as "dxf", "svg" or "pdf"; `letter`: on the paper of North America
    SaveDrawing { path: std::path::PathBuf, kind: String, #[serde(default)] letter: bool },
    /// what the part would be printed with
    PrintWith(crate::weigh::Printing),
    /// the drawing on paper: opened with the usual paper, what the part is printed with and today's date
    PaperOpen { #[serde(default)] letter: bool, #[serde(default)] material: String, #[serde(default)] date: String },
    PaperClose,
    PaperSet { key: String, value: String },
    /// a finger, in millimeters of paper from the lower left corner
    PaperTouch { x: f64, y: f64, reach: f64 },
    /// the lines, arrows and texts of the sheet
    PaperLines,
    PaperSave { path: std::path::PathBuf, kind: String },
    Lessons,
    Lesson { id: String, #[serde(default)] at: usize },
    LessonNext,
    LessonLeave,
    Touch { phase: i32, ray: [f64; 8] },
    // the makers (maker.rs); each of these answers with what `maker::seen` says
    MakeList,
    /// what of the open design could stay open in a maker of one's own, and such a maker made of it (kept by the screens)
    MakeCandidates,
    /// the open maker's design, for the design tool (`object` takes it)
    MakeDesign,
    /// the picture for the card of a maker
    MakeCard { id: String },
    MakeFromDesign { name: String, #[serde(default)] line: String, picks: Vec<crate::own::Pick> },
    /// a maker file people have: taken in, or forgotten
    MakeOwn { data: String },
    MakeForget { id: String },
    MakeOpen { id: String },
    MakeShow,
    MakeSet { key: String, value: String },
    /// left, top, right, bottom in shares of the picture
    MakeCrop { crop: [f64; 4] },
    /// "left", "right", "mirror"
    MakeTurn { how: String },
    /// a lithophane with light behind it, or as it lies on the table
    MakeLight { on: bool },
    MakePicture { path: PathBuf, #[serde(default)] name: String },
    /// a picture to try it with
    MakeSample,
    /// the picture as a small PNG
    MakeSmall,
    /// makes it with what is chosen now; work on a smaller number stops (see also `cad_hurry`)
    MakeBuild { number: u64 },
    /// name, settings and changes of color of what was made, for who puts it on the plate
    MakeDone,
    MakeClose,
    /// waits for the result; for tests from outside
    Settle { seconds: f64 },
}

fn teacher() -> MutexGuard<'static, Teacher> {
    static TEACHER: OnceLock<Mutex<Teacher>> = OnceLock::new();
    TEACHER.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner())
}

impl Command {
    /// The page asks or tells this by itself, the user did nothing. What was said about a lost file stays.
    fn by_the_page(&self) -> bool {
        matches!(self, Command::Show | Command::Settle { .. } | Command::Prepare { .. } | Command::PenMore { .. } | Command::PrintWith(_) | Command::PaperLines | Command::Units { .. })
    }
}
#[test]
fn what_the_page_says_by_itself_is_no_deed_of_the_user() {
    let is = |j: &str| serde_json::from_str::<Command>(j).unwrap().by_the_page();
    for j in [r#"{"do":"show"}"#, r#"{"do":"settle","seconds":1}"#, r#"{"do":"pen_more","on":true}"#, r#"{"do":"print_with","walls":0.8,"top":1,"bottom":0.6,"infill":0.15,"density":1.24}"#, r#"{"do":"paper_lines"}"#] { assert!(is(j), "{j}") }
    for j in [r#"{"do":"undo"}"#, r#"{"do":"disarm"}"#, r#"{"do":"paper_close"}"#, r#"{"do":"arm","kind":"box"}"#] { assert!(!is(j), "{j}") }
}

fn run(c: Command) -> Result<Value, Text> {
    let s = session();
    let mut left = false;
    match c {
        Command::Lessons => return Ok(teacher().list()),
        Command::PaperLines => return Ok(s.sheet_lines()),
        Command::MakeList => return Ok(maker::list()),
        Command::MakeCandidates => return Ok(crate::own::candidates(&s.design()).into()),
        Command::MakeDesign => return maker::design(),
        Command::MakeCard { id } => return maker::card(&id, s.font().as_ref()),
        Command::MakeFromDesign { name, line, picks } => {
            let file = crate::own::write(&s.design(), &name, &line, &picks)?;
            return Ok(serde_json::json!({ "id": crate::own::add(file.as_bytes())?, "file": file }));
        }
        Command::MakeOwn { data } => return Ok(serde_json::json!({ "id": crate::own::add(data.as_bytes())? })),
        Command::MakeForget { id } => { crate::own::forget(&id); return Ok(maker::list()) }
        Command::MakeSmall => return Ok(maker::small()),
        Command::MakeDone => return maker::done(),
        c @ (Command::MakeOpen { .. } | Command::MakeShow | Command::MakeSet { .. } | Command::MakeCrop { .. } | Command::MakeTurn { .. } | Command::MakeLight { .. } | Command::MakePicture { .. } | Command::MakeSample | Command::MakeBuild { .. } | Command::MakeClose) => {
            let inches = s.sees_inches();
            match c {
                Command::MakeOpen { id } => maker::open(&id)?,
                Command::MakeSet { key, value } => maker::set(&key, &value, inches)?,
                Command::MakeCrop { crop } => maker::crop(crop)?,
                Command::MakeTurn { how } => maker::turn(&how)?,
                Command::MakeLight { on } => maker::light(on)?,
                Command::MakePicture { path, name } => maker::take_picture(&std::fs::read(path).map_err(|_| Text::new("This picture can't be read. The file is damaged or not complete."))?, &name)?,
                Command::MakeSample => maker::take_sample()?,
                Command::MakeBuild { number } => maker::build(number, s.font().as_ref()),
                Command::MakeClose => maker::close(),
                _ => {}
            }
            return Ok(maker::seen(inches));
        }
        Command::Lesson { id, at } => teacher().start(&id, at, s, stage)?,
        Command::LessonNext => teacher().next(s, stage)?,
        Command::LessonLeave => teacher().leave(s),
        Command::Sheet { sheet } => left = !s.go_on(sheet),
        c => {
            if !c.by_the_page() { s.seen_lost() }
            perform(c)?
        }
    }
    let lesson = teacher().see(s);
    let mut shown = s.seen();
    shown["lesson"] = lesson;
    if left { shown["left"] = true.into() }
    Ok(shown)
}

fn perform(c: Command) -> Result<(), Text> {
    let s = session();
    match c {
        Command::Show => {}
        Command::Prepare { font, folder } => {
            if let Ok(data) = std::fs::read(font) {
                s.set_font(data)?;
            }
            teacher().keep_in(folder.with_extension("lessons"));
            s.keep_in(&folder);
        }
        Command::New { sheet, again } => { s.new_sheet(sheet, again); }
        Command::Object { sheet, object } => { s.open_object(sheet, object.design()?); }
        Command::Name { name, value } => s.set_name(&name, &value)?,
        Command::Arm { kind } => match serde_json::from_value::<Kind>(kind.clone().into()) {
            Ok(k) => s.arm(k),
            Err(_) if s.arm_dress(&kind) => {}
            Err(_) => return Err(Text::new("There is no tool called \"%1%\".").with(kind)),
        },
        Command::Combine { op } => s.arm_combine(op),
        Command::Draw => s.draw(),
        Command::Pen { tool } => if !s.pen(&tool) { return Err(Text::new("There is no tool called \"%1%\".").with(tool)) },
        Command::PenMore { on } => s.pen_more(on),
        Command::Disarm => s.disarm(),
        Command::Set { key, value } => s.set(&key, &value)?,
        Command::Text { value } => s.set_text(&value),
        Command::How { how } => s.set_how(how),
        Command::Act { what } => s.act(&what),
        Command::Select { step } => s.select_step(step),
        Command::Compare { on } => s.compare(on),
        Command::Section { deep: Some(d), .. } => if d.is_finite() { s.section_to(d) },
        Command::Section { value: Some(v), .. } => s.section_typed(&v)?,
        Command::Section { way, eye, .. } => s.section(&way, eye),
        Command::Rename { title } => s.rename(&title),
        Command::Inches { on } => s.set_inches(on),
        Command::Units { inches } => s.see_inches(inches),
        Command::Undo => s.undo(),
        Command::Redo => s.redo(),
        Command::CancelOpen => s.cancel_open(),
        Command::OpenDrawing { path, name, sheet, stage } => {
            let data = std::fs::read(&path).map_err(|e| Text::new("The file can't be read: %1%").with(e))?;
            let name = if name.is_empty() { path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() } else { name };
            s.open_drawing(Ticket { sheet, stage }, &name, &data)?;
        }
        Command::SaveDrawing { path, kind, letter } => {
            let (data, said) = s.drawing_file(&kind, s.paper(letter))?;
            std::fs::write(path, data).map_err(|e| Text::new("The file can't be written: %1%").with(e))?;
            if let Some(t) = said { s.say(t) }
        }
        Command::Touch { phase, ray } => { touch(phase, &ray); }
        Command::Settle { seconds } => { s.settle(std::time::Duration::from_secs_f64(seconds.clamp(0.0, 600.0))); }
        Command::PrintWith(p) => { s.set_printing(p); maker::set_printing(p) }
        Command::PaperOpen { letter, material, date } => s.open_sheet(s.paper(letter), &material, &date),
        Command::PaperClose => s.close_sheet(),
        Command::PaperSet { key, value } => s.set_sheet(&key, &value)?,
        Command::PaperTouch { x, y, reach } => if [x, y, reach].iter().all(|v| v.is_finite()) { s.touch_sheet(x, y, reach.clamp(0.1, 50.0)) },
        Command::PaperSave { path, kind } => std::fs::write(path, s.sheet_file(&kind)?).map_err(|e| Text::new("The file can't be written: %1%").with(e))?,
        Command::MakeList | Command::MakeCandidates | Command::MakeDesign | Command::MakeCard { .. } | Command::MakeFromDesign { .. } | Command::MakeOwn { .. } | Command::MakeForget { .. } | Command::MakeOpen { .. } | Command::MakeShow | Command::MakeSet { .. } | Command::MakeCrop { .. } | Command::MakeTurn { .. } | Command::MakeLight { .. } | Command::MakePicture { .. } | Command::MakeSample | Command::MakeSmall | Command::MakeDone | Command::MakeBuild { .. } | Command::MakeClose
        | Command::PaperLines | Command::Lessons | Command::Lesson { .. } | Command::LessonNext | Command::LessonLeave | Command::Sheet { .. } => {}
    }
    Ok(())
}

/// A command a lesson sets its stage with.
fn stage(c: &Value) -> Result<(), Text> {
    if c["do"] == "sample" {
        if let Some((c, t)) = crate::teach::sample() {
            session().open(c, t, Source { name: "Bracket".into(), ..Source::default() }, OpenOptions::default());
        }
        return Ok(());
    }
    let c = serde_json::from_value(c.clone()).map_err(|e| Text::new("The design tool does not know this: %1%").with(e))?;
    perform(c)
}

fn touch(phase: i32, r: &[f64; 8]) -> bool {
    if !r.iter().all(|v| v.is_finite()) || r[6] <= 0.0 {
        return false;
    }
    let t = Touch { from: vec3(r[0], r[1], r[2]), dir: vec3(r[3], r[4], r[5]), mm: r[6], far: r[7] };
    let s = session();
    match phase {
        0 => return s.grab(t),
        1 => s.drag(t),
        2 => s.drop(true),
        3 => s.drop(false),
        4 => s.tap(t),
        _ => {}
    }
    true
}

/// In a browser each thread is a worker with memory of its own, and the slicer has its own ones already; without shared memory
/// everything is done by the thread that asks.
fn few_threads() {
    #[cfg(target_family = "wasm")]
    {
        let pool = rayon::ThreadPoolBuilder::new().stack_size(4 << 20);
        // Only without threads the pool may be the one who asks: others would wait for it for ever.
        let pool = if cfg!(target_feature = "atomics") {
            pool.num_threads(std::thread::available_parallelism().map_or(1, |n| n.get()).min(4))
        } else {
            pool.num_threads(1).use_current_thread()
        };
        // (it is there already when this is asked for again)
        let _ = pool.build_global();
    }
}

/// A large STEP file in pieces, see cadkit.h.
pub struct StepPieces(solidkit::open::step::Pieces);

/// # Safety
/// `path` is a text that ends with 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn step_pieces(path: *const c_char, most: u64) -> *mut StepPieces {
    let path = unsafe { text(path) };
    guarded(None, || solidkit::open::step::Pieces::of(std::fs::read(path).ok()?, usize::try_from(most).ok()?)).map_or(std::ptr::null_mut(), |p| Box::into_raw(Box::new(StepPieces(p))))
}
/// # Safety
/// `p` comes from `step_pieces`; the same holds for the functions below.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn step_pieces_count(p: *const StepPieces) -> u32 {
    unsafe { &*p }.0.len() as u32
}
/// # Safety
/// see `step_pieces_count`
#[unsafe(no_mangle)]
pub unsafe extern "C" fn step_piece_bodies(p: *const StepPieces, index: u32) -> u32 {
    unsafe { &*p }.0.bodies(index as usize) as u32
}
/// # Safety
/// see `step_pieces_count`
#[unsafe(no_mangle)]
pub unsafe extern "C" fn step_piece_goes_on(p: *const StepPieces, index: u32) -> i32 {
    unsafe { &*p }.0.goes_on(index as usize) as i32
}
/// # Safety
/// see `step_pieces_count`; `size` can be written
#[unsafe(no_mangle)]
pub unsafe extern "C" fn step_piece(p: *const StepPieces, index: u32, size: *mut u64) -> *mut u8 {
    let p = unsafe { &*p };
    let b = guarded(Vec::new(), || p.0.piece(index as usize)).into_boxed_slice();
    unsafe { size.write(b.len() as u64) };
    Box::into_raw(b).cast()
}
/// # Safety
/// `p` comes from `step_pieces` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn step_pieces_free(p: *mut StepPieces) {
    if !p.is_null() {
        drop(unsafe { Box::from_raw(p) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn cad_start(news: extern "C" fn()) {
    few_threads();
    let _ = NEWS.set(news);
    guarded((), || {
        session();
    });
}

/// # Safety
/// `json` is a text that ends with 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_call(json: *const c_char) -> *mut c_char {
    let json = unsafe { text(json) };
    let answer = guarded(None, || {
        let r = match serde_json::from_slice::<Command>(json.as_bytes()) {
            Ok(c) => run(c),
            Err(e) => Err(Text::new("The design tool does not know this: %1%").with(e)),
        };
        Some(match r {
            Ok(s) => serde_json::json!({ "ok": s }).to_string(),
            Err(t) => serde_json::json!({ "error": t.in_unit(session().sees_inches()) }).to_string(),
        })
    });
    c_text(answer.unwrap_or_else(|| r#"{"error":{"msg":"Something went wrong inside the program."}}"#.into()))
}

/// # Safety
/// `t` comes from this library and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_text_free(t: *mut c_char) {
    if !t.is_null() {
        drop(unsafe { CString::from_raw(t) });
    }
}

/// # Safety
/// `ray` points to 8 numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_touch(phase: i32, ray: *const f64) -> i32 {
    let Some(ray) = (unsafe { slice(ray, 8) }).first_chunk::<8>() else { return 0 };
    // what a maker made is only looked at
    guarded(0, || { if maker::is_open() { return 0 } if phase != 1 { session().seen_lost() } i32::from(touch(phase, ray)) })
}

pub struct CadScene {
    number: u64,
    scene: Arc<Scene>,
}

#[repr(C)]
pub struct CadLayer {
    corners: *const f32,
    normals: *const f32,
    triangles: *const u32,
    marked: *const u32,
    lines: *const f32,
    corner_count: u64,
    triangle_count: u64,
    marked_count: u64,
    line_points: u64,
    geometry: u64,
    glow: *const f32,
    tint: u32,
    light: *const u32,
    light_count: u64,
}

/// (for tests)
pub fn layer_glow(l: &CadLayer) -> *const f32 {
    l.glow
}
#[unsafe(no_mangle)]
pub extern "C" fn cad_scene(known: u64) -> *mut CadScene {
    guarded(std::ptr::null_mut(), || {
        let (number, scene) = maker::scene().unwrap_or_else(|| session().scene());
        if number == known { std::ptr::null_mut() } else { Box::into_raw(Box::new(CadScene { number, scene })) }
    })
}
/// # Safety
/// `s` comes from `cad_scene`. The same holds for the functions below.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_scene_number(s: *const CadScene) -> u64 {
    unsafe { &*s }.number
}
/// # Safety
/// see `cad_scene_number`
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_scene_layers(s: *const CadScene) -> u32 {
    unsafe { &*s }.scene.layers.len() as u32
}
/// # Safety
/// see `cad_scene_number`; `out` can be written
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_scene_layer(s: *const CadScene, index: u32, out: *mut CadLayer) {
    let Some(l) = unsafe { &*s }.scene.layers.get(index as usize) else { return };
    let p = &*l.picture;
    let layer = CadLayer {
        corners: p.positions.as_ptr().cast(),
        normals: p.normals.as_ptr().cast(),
        triangles: p.triangles.as_ptr().cast(),
        marked: l.marked.as_ptr().cast(),
        lines: l.lines.as_ptr().cast(),
        corner_count: p.positions.len() as u64,
        triangle_count: p.triangles.len() as u64,
        marked_count: l.marked.len() as u64,
        line_points: l.lines.len() as u64,
        geometry: l.geometry,
        glow: if l.glow.is_empty() { std::ptr::null() } else { l.glow.as_ptr() },
        tint: l.color.map_or(l.tint as u32, color_number),
        light: l.light.as_ptr().cast(),
        light_count: l.light.len() as u64,
    };
    unsafe { out.write(layer) };
}
/// # Safety
/// `plane` has room for 4 numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_section(plane: *mut f64) -> i32 {
    // (what a maker made is in the same view, and is not cut)
    let Some(p) = guarded(None, || if maker::scene().is_some() { None } else { session().section_plane() }) else { return 0 };
    unsafe { std::ptr::copy_nonoverlapping(p.as_ptr(), plane, 4) };
    1
}
/// # Safety
/// see `cad_scene_number`; `points` can be written
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_scene_ghost(s: *const CadScene, points: *mut u64) -> *const f32 {
    let g = &unsafe { &*s }.scene.ghost;
    unsafe { points.write(g.len() as u64) };
    g.as_ptr().cast()
}
/// # Safety
/// `s` comes from `cad_scene` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_scene_free(s: *mut CadScene) {
    if !s.is_null() {
        drop(unsafe { Box::from_raw(s) });
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct About {
    name: String,
    page: String,
    license: String,
    author: String,
    /// one part of an object that has several
    part: String,
    key: u32,
    repair: bool,
    find_faces: bool,
    unit: String,
    tolerance: Option<f64>,
    /// the sheet and the stage it was chosen for, see `Ticket`
    sheet: u64,
    stage: u64,
}
impl Default for About {
    fn default() -> Self {
        About { name: String::new(), page: String::new(), license: String::new(), author: String::new(), part: String::new(), key: 0, repair: true, find_faces: true, unit: String::new(), tolerance: None, sheet: 0, stage: 0 }
    }
}

/// # Safety
/// The pointers hold 3 numbers for each corner and each triangle; `about` is a text that ends with 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_open(corners: *const f32, corner_count: u64, triangles: *const u32, triangle_count: u64, about: *const c_char) {
    let (c, t, a) = unsafe { (slice(corners.cast::<[f32; 3]>(), corner_count).to_vec(), slice(triangles.cast::<[u32; 3]>(), triangle_count).to_vec(), text(about)) };
    guarded((), || {
        let a: About = serde_json::from_slice(a.as_bytes()).unwrap_or_default();
        let unit = match a.unit.as_str() {
            "mm" => Unit::Millimeter,
            "in" => Unit::Inch,
            "m" => Unit::Meter,
            _ => Unit::Auto,
        };
        let options = OpenOptions { repair: a.repair, unit, tolerance: a.tolerance.filter(|t| t.is_finite() && *t > 0.0), find_faces: a.find_faces, step: 0 };
        let part = (a.key > 0).then_some((a.part, a.key));
        session().open_for(Ticket { sheet: a.sheet, stage: a.stage }, c, t, Source { name: a.name, page: a.page, license: a.license, author: a.author }, options, part);
    });
}

pub struct CadPlate(Vec<(ForPlate, CString)>);
fn plate(parts: Vec<ForPlate>) -> *mut CadPlate {
    Box::into_raw(Box::new(CadPlate(parts.into_iter().map(|p| { let n = CString::new(p.name.replace('\0', "")).unwrap_or_default(); (p, n) }).collect())))
}

/// One of the useful objects: where its design is, and what is changed about it.
#[derive(Deserialize)]
struct Object {
    #[serde(default)]
    path: PathBuf,
    /// instead of the file
    #[serde(default)]
    design: Option<Design>,
    #[serde(default)]
    sizes: std::collections::BTreeMap<String, f64>,
    #[serde(default)]
    texts: std::collections::BTreeMap<String, String>,
    /// letters, for those who have no design tool open
    #[serde(default)]
    font: PathBuf,
}
impl Object {
    fn design(&self) -> Result<Design, Text> {
        let damaged = || Text::new("This object can't be read.");
        let mut d = match &self.design { Some(d) => d.clone(), None => std::fs::read(&self.path).ok().filter(|b| b.len() < 4 << 20).and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(damaged)? };
        crate::objects::with_values(&mut d, self.sizes.iter().map(|(n, v)| (n.as_str(), *v)), self.texts.iter().map(|(s, t)| (s.parse().unwrap_or(0), t.as_str())))?;
        Ok(d)
    }
}

/// A ready-made design with other values as meshes for the plate, without the design tool. `about`: JSON with `path` of the design
/// (or the `design` itself), `sizes` {"width": 60}, `texts` {"3": "KEYS"} by the number of the step, `font`. Null and an error (a
/// text like all others) when these sizes don't go together. The parts are read with `cad_plate_part` and freed with
/// `cad_plate_free`. Any thread.
/// # Safety
/// `about` is text that ends with 0, `error` can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_object(about: *const c_char, error: *mut *mut c_char) -> *mut CadPlate {
    few_threads();
    let a = unsafe { text(about) };
    let r = guarded(Err(Text::new("Something went wrong inside the program.")), || {
        let o: Object = serde_json::from_slice(a.as_bytes()).map_err(|_| Text::new("This object can't be read."))?;
        let font = std::fs::read(&o.font).ok().and_then(|b| crate::letters::Font::new(b).ok());
        crate::objects::build(&o.design()?, font, &Job::with_limits(solidkit::Limits { time: Some(std::time::Duration::from_secs(30)), ..Default::default() }))
    });
    match r {
        Ok(parts) => plate(parts),
        Err(t) => {
            unsafe { error.write(c_text(serde_json::to_string(&t.in_unit(session().sees_inches())).unwrap_or_default())) };
            std::ptr::null_mut()
        }
    }
}

/// `original`: not the design, but the models it was made from, as they came.
/// # Safety
/// `error` can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_plate(original: i32, error: *mut *mut c_char) -> *mut CadPlate {
    let r = guarded(Err(Text::new("Something went wrong inside the program.")), || if original != 0 { session().as_they_came() } else { session().for_plate() });
    match r {
        Ok(parts) => plate(parts),
        Err(t) => {
            unsafe { error.write(c_text(serde_json::to_string(&t.in_unit(session().sees_inches())).unwrap_or_default())) };
            std::ptr::null_mut()
        }
    }
}
/// What a maker made. `key` of each part is its color: 1 in the highest byte, then red, green, blue; 0 when it has none.
/// # Safety
/// `error` can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_made(error: *mut *mut c_char) -> *mut CadPlate {
    match guarded(Err(Text::new("Something went wrong inside the program.")), maker::made) {
        Ok(m) => plate(m.parts.iter().enumerate().map(|(i, p)| ForPlate {
            body: i as u32 + 1,
            name: p.name.clone(),
            mesh: solidkit::SlicerMesh { positions: p.mesh.pos.clone(), triangles: p.mesh.tri.clone(), bad: 0 },
            key: p.color.map_or(0, color_number),
            same: false,
            moved: solidkit::Transform::default(),
        }).collect()),
        Err(t) => {
            unsafe { error.write(c_text(serde_json::to_string(&t.in_unit(session().sees_inches())).unwrap_or_default())) };
            std::ptr::null_mut()
        }
    }
}
/// The plate that is being made from a drawing, so that it can be stopped from beside.
static OUTLINE: Mutex<Option<Job>> = Mutex::new(None);
/// # Safety
/// see `cad_outline`
unsafe fn rings(points: *const f64, sizes: *const u32, count: u32) -> Vec<Vec<Vec2>> {
    let sizes = unsafe { slice(sizes, count as u64) };
    let mut all = unsafe { slice(points, 2 * sizes.iter().map(|n| *n as u64).sum::<u64>()) }.chunks_exact(2).map(|p| vec2(p[0], p[1]));
    sizes.iter().map(|n| all.by_ref().take(*n as usize).collect()).collect()
}
/// A plate from the outlines of a drawing with very many lines (`makers::plate`), as one part. Null with a text (free it) when it can't be made or was
/// stopped, and null without one when there is nothing inside. `go_on` is asked once, when `cad_outline_stop` works: 0 stops it then already.
/// # Safety
/// `sizes` points to `count` numbers, `points` to two for each point of all rings, `error` can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_outline(points: *const f64, sizes: *const u32, count: u32, even_odd: i32, height: f64, go_on: extern "C" fn() -> i32, error: *mut *mut c_char) -> *mut CadPlate {
    few_threads();
    let rings = unsafe { rings(points, sizes, count) };
    // (a phone has little memory: what needs more than this is refused)
    let job = Job::with_limits(solidkit::Limits { triangles: 8_000_000, bytes: 1 << 30, time: None });
    let mut open = OUTLINE.lock().unwrap_or_else(|e| e.into_inner());
    *open = Some(job.clone());
    drop(open);
    if go_on() == 0 { job.cancel() }
    let rule = if even_odd != 0 { FillRule::EvenOdd } else { FillRule::NonZero };
    let r = guarded(Err(Text::new("Something went wrong inside the program.")), || makers::plate::plate(&rings, rule, height, &job).map_err(|s| Text { msg: s.msg, args: s.args }));
    *OUTLINE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    match r {
        Ok(m) if m.triangles.is_empty() => std::ptr::null_mut(),
        Ok(mesh) => plate(vec![ForPlate { body: 1, name: String::new(), mesh, key: 0, same: false, moved: solidkit::Transform::default() }]),
        Err(t) => {
            unsafe { error.write(c_text(serde_json::to_string(&t).unwrap_or_default())) };
            std::ptr::null_mut()
        }
    }
}
/// The plate that is being made isn't wanted any more. It takes no time and can be called beside everything else.
#[unsafe(no_mangle)]
pub extern "C" fn cad_outline_stop() {
    if let Some(j) = &*OUTLINE.lock().unwrap_or_else(|e| e.into_inner()) { j.cancel() }
}
/// How much work these outlines are for a sweep from below to above and one from left to right (`makers::plate::sweep`).
/// # Safety
/// see `cad_outline`; `steps` can take two numbers
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_sweep(points: *const f64, sizes: *const u32, count: u32, steps: *mut f64) {
    let rings = unsafe { rings(points, sizes, count) };
    let s = guarded([0.0; 2], || makers::plate::sweep(&rings));
    unsafe { steps.cast::<[f64; 2]>().write(s) }
}
/// What is wanted from a maker now is the build with this number: work on an older one stops. It takes no time and no lock, so it can be called
/// beside everything else.
#[unsafe(no_mangle)]
pub extern "C" fn cad_hurry(number: u64) {
    maker::hurry(number);
}
/// The box around what is shown: the design with its drawings, or what a maker made (then the answer is 2). 0: there is nothing.
/// # Safety
/// `low` and `high` have room for 3 numbers each
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_bounds(low: *mut f64, high: *mut f64) -> i32 {
    let b = guarded(None, || if maker::is_open() { maker::bounds().map(|b| (b, 2)) } else { session().bounds().map(|b| (b, 1)) });
    let Some(((l, h), whose)) = b else { return 0 };
    unsafe {
        std::ptr::copy_nonoverlapping(l.as_ptr(), low, 3);
        std::ptr::copy_nonoverlapping(h.as_ptr(), high, 3);
    }
    whose
}
fn color_number(c: [u8; 3]) -> u32 {
    1 << 24 | u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2])
}

/// # Safety
/// `p` comes from `cad_plate`. The same holds below.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_plate_parts(p: *const CadPlate) -> u32 {
    unsafe { &*p }.0.len() as u32
}
/// # Safety
/// see `cad_plate_parts`; all other pointers can be written
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_plate_part(p: *const CadPlate, index: u32, body: *mut u32, name: *mut *const c_char, corners: *mut *const f32, corner_count: *mut u64, triangles: *mut *const u32, triangle_count: *mut u64, key: *mut u32, same: *mut i32) {
    let Some((part, n)) = (unsafe { &*p }).0.get(index as usize) else { return };
    unsafe {
        body.write(part.body);
        name.write(n.as_ptr());
        corners.write(part.mesh.positions.as_ptr().cast());
        corner_count.write(part.mesh.positions.len() as u64);
        triangles.write(part.mesh.triangles.as_ptr().cast());
        triangle_count.write(part.mesh.triangles.len() as u64);
        key.write(part.key);
        same.write(i32::from(part.same));
    }
}
/// How a part was moved, turned and scaled as a whole: three rows of four numbers.
/// # Safety
/// see `cad_plate_parts`; `rows` has room for 12 numbers
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_plate_moved(p: *const CadPlate, index: u32, rows: *mut f64) {
    let Some((part, _)) = (unsafe { &*p }).0.get(index as usize) else { return };
    let m = part.moved;
    let all = [[m.x.x, m.y.x, m.z.x, m.shift.x], [m.x.y, m.y.y, m.z.y, m.shift.y], [m.x.z, m.y.z, m.z.z, m.shift.z]];
    unsafe { std::ptr::copy_nonoverlapping(all.as_ptr().cast::<f64>(), rows, 12) };
}
/// # Safety
/// `p` comes from `cad_plate` and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_plate_free(p: *mut CadPlate) {
    if !p.is_null() {
        drop(unsafe { Box::from_raw(p) });
    }
}

/// # Safety
/// `size` can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_save(size: *mut u64) -> *mut u8 {
    let data = guarded(Vec::new(), || session().to_bytes()).into_boxed_slice();
    unsafe { size.write(data.len() as u64) };
    Box::into_raw(data).cast()
}
/// # Safety
/// `data` and `size` come from `cad_save` and are not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_bytes_free(data: *mut u8, size: u64) {
    if !data.is_null() {
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(data, size as usize)) });
    }
}
/// # Safety
/// `data` points to `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_load(data: *const u8, size: u64) -> i32 {
    let data = unsafe { slice(data, size) };
    guarded(0, || match crate::pack::from_bytes(data, &Job::new()) {
        Ok((d, m)) => {
            session().start_over(d, m);
            1
        }
        Err(_) => 0,
    })
}

/// Which design is open: the same number again after going back to it.
#[unsafe(no_mangle)]
pub extern "C" fn cad_link() -> u32 {
    guarded(0, || session().link())
}

/// # Safety
/// `shelf` points to `size` bytes; `id` and `new_size` can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_shelve(shelf: *const u8, size: u64, id: *mut u32, new_size: *mut u64) -> *mut u8 {
    let old = unsafe { slice(shelf, size) };
    let wanted = unsafe { id.read() };
    let (data, got) = guarded((old.to_vec(), 0), || crate::pack::shelve(old, wanted, &session().to_bytes(), None));
    let data = data.into_boxed_slice();
    unsafe {
        id.write(got);
        new_size.write(data.len() as u64);
    }
    Box::into_raw(data).cast()
}
/// # Safety
/// `shelf` and `more` point to as many bytes as is said; `by` and `new_size` can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_shelf_join(shelf: *const u8, size: u64, more: *const u8, more_size: u64, by: *mut u32, new_size: *mut u64) -> *mut u8 {
    let (data, moved) = crate::pack::join(unsafe { slice(shelf, size) }, unsafe { slice(more, more_size) });
    let data = data.into_boxed_slice();
    unsafe {
        by.write(moved);
        new_size.write(data.len() as u64);
    }
    Box::into_raw(data).cast()
}
/// # Safety
/// `shelf` points to `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_unshelve(shelf: *const u8, size: u64, id: u32) -> i32 {
    unsafe { cad_unshelve_on(shelf, size, id, 0) }
}
/// The same for the sheet with this number (0: any). 2: the user is on a later one.
/// # Safety
/// `shelf` points to `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_unshelve_on(shelf: *const u8, size: u64, id: u32, sheet: u64) -> i32 {
    let Some(data) = crate::pack::from_shelf(unsafe { slice(shelf, size) }, id) else { return 0 };
    guarded(0, || match crate::pack::from_bytes(&data, &Job::new()) {
        Ok((d, m)) => if session().fill_sheet(sheet, true, d, m) { 1 } else { 2 },
        Err(_) => 0,
    })
}

/// A number that changes with one design on the shelf, 0 when it is not there.
/// # Safety
/// `shelf` points to `size` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cad_shelf_print(shelf: *const u8, size: u64, id: u32) -> u64 {
    crate::pack::shelf_print(unsafe { slice(shelf, size) }, id)
}
