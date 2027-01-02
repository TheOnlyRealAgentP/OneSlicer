//! One open design and what the user does with it: selecting, dragging, typing, undo, opening models.
//!
//! The screens send touches as rays into the scene and get back one description of everything there is to show. The
//! geometry is computed on a thread of its own; while a finger drags, the latest result stays in sight until the next one
//! is there, and results nobody waits for any more are skipped.

use crate::compare::Compared;
use crate::design::*;
use crate::many::Many;
use crate::formula::{self, Formula};
use crate::letters::Font;
use crate::shapes::{Kind, said};
use crate::text::{Text, number};
use crate::view::Scene;
use crate::weigh::{self, Printing};
use serde::Serialize;
use solidkit::make::Detail;
use solidkit::open::{self, OpenOptions, Opened, Reason, Repair, Report};
use solidkit::{Curve3, EdgeId, ErrorKind, FaceId, Frame, Job, Limits, Ray, SlicerMesh, Solid, Stage, Surface, Transform, Vec3, edit, vec3};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

#[path = "desk.rs"]
mod desk;
#[path = "dress.rs"]
mod dress;
pub use dress::Offer;
use dress::{Dress, set_dress};
#[path = "flat.rs"]
mod flat;
#[path = "pen.rs"]
mod pen;
use pen::{Pen, Stroke};
pub use pen::{PenTool, ShownPen};
#[path = "screw.rs"]
mod screw;
#[path = "again.rs"]
mod again;
#[path = "section.rs"]
mod section;
pub use section::ShownSection;
pub use screw::Pick;
pub use desk::ShownLeaf;

/// Touches closer than this to a handle take it, in pixels of the density the screens count in (dp).
pub const REACH: f64 = 26.0;
const SNAP: f64 = 9.0;
const LEAST_SIZE: f64 = 0.05;
const MOST_UNDO: usize = 300;

/// A touch: a ray into the scene, and how many millimeters a dp is where the scene is looked at.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub from: Vec3,
    pub dir: Vec3,
    pub mm: f64,
    /// from the eye to the place where `mm` counts
    pub far: f64,
}
impl Touch {
    fn ray(&self) -> Ray {
        Ray { from: self.from, dir: self.dir.unit(), spread: (REACH * 0.5 * self.mm / self.far.max(1.0)).clamp(0.0, 0.5) }
    }
    /// Where on the line p + t u the finger points.
    fn along(&self, p: Vec3, u: Vec3) -> Option<f64> {
        let d = self.dir.unit();
        let (w, b) = (p - self.from, u.dot(d));
        let flat = 1.0 - b * b;
        // looking almost along the line says nothing about it
        (flat > 0.01).then(|| (b * d.dot(w) - u.dot(w)) / flat)
    }
    fn on_plane(&self, at: Vec3, normal: Vec3) -> Option<Vec3> {
        let d = self.dir.unit();
        let down = d.dot(normal);
        let t = (at - self.from).dot(normal) / down;
        (down.abs() > 0.03 && t > 0.0).then(|| self.from + d * t)
    }
    fn off(&self, p: Vec3) -> f64 {
        let d = self.dir.unit();
        let w = p - self.from;
        (w - d * w.dot(d)).length()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Selection {
    None,
    /// a shape that was put there, by its step
    Shape(u32),
    Face { body: u32, face: FaceRef },
    /// a hole, pin or pocket of an opened model
    Feature { body: u32, face: FaceRef },
    Body(u32),
}

/// What the next touch of the part does.
#[derive(Clone, Debug, PartialEq)]
enum Armed {
    Shape(Kind),
    Combine(u32, Op),
    Dress(Dress),
    /// a face for a new drawing
    Draw,
}

enum DragKind {
    /// a size of a shape along a line; `both`: the shape grows to both sides
    Size { step: u32, key: String, from: f64, line: (Vec3, Vec3), start: f64, both: bool, x: f64, y: f64 },
    Slide { step: u32, grab: Vec3, frame: Frame, x: f64, y: f64 },
    Pull { step: u32, line: (Vec3, Vec3), start: f64, from: f64 },
    /// the size of a rounding or bevel
    Edge { step: u32, line: (Vec3, Vec3), start: f64, from: f64 },
    Round { step: u32, line: (Vec3, Vec3), start: f64, from: f64 },
    Shift { step: u32, grab: Vec3, normal: Vec3, from: [f64; 3] },
    Carry { step: u32, grab: Vec3, from: [f64; 3] },
    /// the plane the part is shown cut open at
    Section { line: (Vec3, Vec3), start: f64, from: f64 },
    Pen(Stroke),
}
struct Drag {
    kind: DragKind,
    before: Arc<Design>,
    moved: bool,
}

/// An arrow that can be dragged.
#[derive(Clone, Debug, Serialize)]
pub struct Handle {
    pub id: String,
    pub at: P3,
    pub dir: P3,
}
/// A dimension mark: the line from a to b, and the points of the part it measures.
#[derive(Clone, Debug, Serialize)]
pub struct Mark {
    pub key: String,
    pub name: &'static str,
    pub value: String,
    pub lead: &'static str,
    pub a: P3,
    pub b: P3,
    pub from_a: P3,
    pub from_b: P3,
    /// the side of the shape it lies on, or none when it can be read from everywhere
    pub side: Option<P3>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Value {
    pub key: String,
    pub name: &'static str,
    pub value: String,
    pub unit: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub formula: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Busy {
    pub what: Text,
    pub percent: i32,
    pub can_cancel: bool,
    /// a file is being opened; otherwise it is a step of the design
    pub opens: bool,
}

/// Everything there is to show, except the solids themselves (see [`Scene`]).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Shown {
    pub title: String,
    pub empty: bool,
    pub inches: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// what is selected: "none", "shape", "face", "feature" or "body"
    pub selected: &'static str,
    /// another number whenever something else is selected
    pub which: u32,
    pub name: String,
    /// "box", "hole", ... or "round", "bevel", "hollow"
    pub kind: Option<String>,
    pub text: Option<String>,
    /// adds, cuts or stands alone; none when there is no choice
    pub how: Option<How>,
    pub values: Vec<Value>,
    pub handles: Vec<Handle>,
    pub marks: Vec<Mark>,
    pub guides: Vec<[P3; 2]>,
    /// the part is shown cut open
    pub section: Option<ShownSection>,
    pub actions: Vec<&'static str>,
    /// where the selection is, for the bar beside it
    pub spot: Option<P3>,
    pub armed: Option<String>,
    /// a sentence that says what to do next
    pub hint: Option<Text>,
    pub message: Option<Text>,
    /// how many edges a rounding or bevel was given
    pub edges: usize,
    /// the drawing that is open
    pub pen: Option<ShownPen>,
    /// drawings nothing was made of yet: their lines, to be seen and touched
    pub loose: Vec<LooseLine>,
    /// there is a drawing at hand that can be given out as a file
    pub drawing: bool,
    /// the drawing on paper, when it is open
    pub leaf: Option<ShownLeaf>,
    /// what hollowing means for the filament, and for printing it
    pub filament: Vec<Text>,
    /// the sizes that have names, while nothing is selected
    pub names: Vec<crate::objects::Named>,
    /// something with names to choose from: the size of a thread
    pub pick: Option<screw::Pick>,
    /// what can be made to fit: "nut", "cap", "bolt"
    pub mates: Vec<&'static str>,
    /// how something is repeated or mirrored: "row", "grid", "round", "mirror", "across"; "both", "apart", "only"
    pub again: Option<&'static str>,
    /// drawings have rules: Intermediate and Pro
    pub many: bool,
    /// a button beside what is said
    pub offer: Option<Offer>,
    pub busy: Option<Busy>,
    pub size: Option<P3>,
    pub volume: f64,
    pub low: P3,
    pub high: P3,
    pub parts: usize,
    pub steps: Vec<ShownStep>,
    pub source: Source,
    pub report: Option<ShownReport>,
    /// the model can be had again as it came
    pub original: bool,
    /// what its maker allows
    pub allows: Option<Text>,
    /// the difference from the opened model, while it is shown
    pub compared: Option<ShownCompared>,
    /// the number of this sheet, and one that changes when a lesson takes the stage or leaves it
    pub sheet: u64,
    pub stage: u64,
    /// counts up whenever the solids or their marks change
    pub scene: u64,
    /// everything is done and in the scene; as long as it is not, ask again: nothing depends on a call that may be missed
    pub settled: bool,
    /// the scene shows the design as it is now, also when the result that is kept is still worked on, or the model that is being opened
    pub looks: bool,
    /// what one sees is a first look, and the result that is kept takes long enough to say so. Nobody has to wait for it
    pub first_look: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct LooseLine {
    pub points: Vec<P3>,
    pub help: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct ShownStep {
    pub id: u32,
    pub name: String,
    pub note: Option<Text>,
    pub left_out: bool,
}
/// How much was added and taken away, and what there was before.
#[derive(Clone, Debug, Serialize)]
pub struct ShownCompared {
    pub added: f64,
    pub removed: f64,
    pub size: P3,
    pub volume: f64,
}
/// What was done to an opened model, in words.
#[derive(Clone, Debug, Serialize)]
pub struct ShownReport {
    pub lines: Vec<Text>,
    pub largest_distance: f64,
    /// boxes around places where the surface still runs through itself: from one corner to the other
    pub places: Vec<[P3; 2]>,
}

/// Where a file belongs that takes a while to be read: the sheet that was open when it was chosen, and whether a lesson had
/// the stage then ([`Shown::sheet`], [`Shown::stage`]). 0: whatever is there when it comes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ticket {
    pub sheet: u64,
    pub stage: u64,
}

/// What the plate gets.
#[derive(Debug)]
pub struct ForPlate {
    pub body: u32,
    pub name: String,
    pub mesh: SlicerMesh,
    /// which part of the opened object it was, 0: none
    pub key: u32,
    /// nothing was done to it since it was opened
    pub same: bool,
    /// how it was moved, turned and scaled as a whole
    pub moved: Transform,
}

struct Opening {
    /// tells it from others: one that was left may still be running when the next one begins
    id: u64,
    job: Job,
    name: String,
    chosen: bool,
}
/// A model on its way into the design.
struct File {
    corners: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    source: Source,
    options: OpenOptions,
    /// one part of an object that has several: its name and number. It stays where it is
    part: Option<(String, u32)>,
    /// the user chose it, no lesson did
    chosen: bool,
}

struct Inner {
    design: Arc<Design>,
    undo: Vec<Past>,
    redo: Vec<Past>,
    /// which design this is, for the plate: another one after "New", the same again after going back
    link: u32,
    links: u32,
    store: Store,
    selection: Selection,
    armed: Option<Armed>,
    pen: Option<Pen>,
    /// in a drawing several things can be picked, and get rules: not in the simplest mode
    many: bool,
    /// the text that is being typed: its step, when the last letter came, and how long the way back was then
    typed: Option<(u32, Instant, usize)>,
    drag: Option<Drag>,
    /// this step's size goes down to what fits as soon as that is known
    limit: Option<u32>,
    /// whether pulling the selected face leaves a step, tried once
    stepped: std::cell::RefCell<Option<((u64, Selection), bool)>>,
    guides: Vec<[P3; 2]>,
    message: Option<Text>,
    opening: Option<Opening>,
    /// the box around the model on its way, while the scene shows it as it is in the file
    coming: Option<solidkit::Box3>,
    /// opened while another one was still on its way: they come one after the other
    files: VecDeque<File>,
    opened: u64,
    report: Option<ShownReport>,
    /// the change the user made last, and the one whose result is shown
    wanted: u64,
    computed: u64,
    running: Option<(Job, Instant)>,
    /// inches or not, once somebody has chosen; before that each design is seen in its own unit
    seen_in: Option<bool>,
    /// a step that took long enough to offer "Cancel": which one was done, and when
    just_done: Option<(u64, Instant)>,
    /// the step that is being worked on, and how far that was last said to be: it never goes back
    working_on: Arc<AtomicU32>,
    furthest: (AtomicU32, AtomicI32),
    state: Arc<State>,
    scene: Arc<Scene>,
    scene_number: u64,
    /// the change whose result the scene shows, and the one it shows a first look of
    pictured: u64,
    looked: u64,
    /// where the open design is kept after every change
    folder: Option<PathBuf>,
    ended: bool,
    /// what is different from the opened model is shown; anything the user does ends that
    compare: bool,
    compared: Option<Arc<Compared>>,
    /// the part is shown cut open, and where it was last
    section: Option<section::Section>,
    section_before: Option<section::Section>,
    /// the user's design while a lesson has the stage
    aside: Option<Aside>,
    /// "New part" makes another sheet. The screens number them, because their calls can overtake each other
    sheet: u64,
    stage: u64,
    /// a file that was not opened because a lesson began or ended; said until the user does something
    lost: Option<Text>,
    /// the drawing on paper, while it is open
    desk: Option<desk::Desk>,
    /// the settings the part would be printed with, and what hollow parts weigh with them: before and after, by both solids
    printing: Option<Printing>,
    weighed: Option<([Solid; 2], Printing, [f64; 2])>,
}

/// A design with all that belongs to it, to go back to.
struct Past {
    design: Arc<Design>,
    models: Arc<Models>,
    report: Option<ShownReport>,
    link: u32,
}

struct Aside {
    now: Past,
    undo: Vec<Past>,
    redo: Vec<Past>,
    folder: Option<PathBuf>,
}

struct Shared {
    /// held while a sheet is changed for another one, or a file finds out where it belongs: both take several steps
    sheets: Mutex<()>,
    inner: Mutex<Inner>,
    changed: Condvar,
    /// tells the screens that there is something new to show
    tell: Box<dyn Fn() + Send + Sync>,
    /// there are no other threads: what they would do is done by `Session::catch_up`
    alone: bool,
    alone_with: Mutex<Work>,
    /// the file that would be opened in the background
    waiting: Mutex<Option<(u64, File, Job)>>,
}
/// What the thread that computes keeps from one time to the next.
#[derive(Default)]
struct Work {
    computer: Computer,
    written: Arc<Design>,
    /// the design whose picture is there already, from dragging
    looked_at: Option<Arc<Design>>,
}
/// A page in a browser without shared memory has one thread. ALONE=1 plays that in tests.
fn alone() -> bool {
    cfg!(all(target_family = "wasm", not(target_feature = "atomics"))) || cfg!(debug_assertions) && std::env::var_os("ALONE").is_some()
}
impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn sheets(&self) -> MutexGuard<'_, ()> {
        self.sheets.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub struct Session(Arc<Shared>);

impl Drop for Session {
    fn drop(&mut self) {
        let mut i = self.0.lock();
        i.ended = true;
        if let Some((j, _)) = &i.running {
            j.cancel();
        }
        if let Some(o) = &i.opening {
            o.job.cancel();
        }
        self.0.changed.notify_all();
    }
}

/// Parts with more triangles go to the plate as they are.
const MANY: usize = 60_000;
const NOT_OPENED: &str = "This model can't be opened for editing. It can still be printed as it is.";

fn limits(seconds: u64) -> Limits {
    let bytes = allowed(free_memory());
    Limits { triangles: bytes / 300, bytes, time: Some(Duration::from_secs(seconds)) }
}
/// How much of the free memory one step may ask for. Opening a model takes about 400 bytes for each triangle, so the largest one that is let in takes less
/// than half of what is free. Never less than every device of today has.
fn allowed(free: Option<usize>) -> usize {
    (free.unwrap_or(0) / 3).clamp(1_200 << 20, usize::try_from(6u64 << 30).unwrap_or(usize::MAX))
}
/// What the system says programs can still have. In a browser nobody says it.
fn free_memory() -> Option<usize> {
    let all = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = all.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?;
    line.trim().trim_end_matches("kB").trim().parse::<usize>().ok()?.checked_mul(1024)
}

/// The step in which values are dragged: about three dp, and a round number, or parts of an inch as they stand on a ruler.
fn grid(mm: f64, inches: bool) -> f64 {
    if inches { return 25.4 * [1.0 / 32.0, 1.0 / 16.0, 0.125, 0.25, 0.5].into_iter().find(|g| 25.4 * g >= 3.0 * mm).unwrap_or(0.5) }
    [0.1, 0.5, 1.0, 5.0, 10.0].into_iter().find(|g| *g >= 3.0 * mm).unwrap_or(10.0)
}
fn snap(v: f64, g: f64) -> f64 {
    let v = (v / g).round() * g;
    (v * 1e6).round() / 1e6
}

impl Session {
    pub fn new(tell: impl Fn() + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared {
            sheets: Mutex::new(()),
            inner: Mutex::new(Inner {
                design: Arc::default(),
                undo: Vec::new(),
                redo: Vec::new(),
                link: 1,
                links: 1,
                store: Store::default(),
                typed: None,
                selection: Selection::None,
                armed: None,
                pen: None,
                many: false,
                drag: None,
                limit: None,
                stepped: Default::default(),
                guides: Vec::new(),
                message: None,
                opening: None,
                coming: None,
                files: VecDeque::new(),
                opened: 0,
                report: None,
                wanted: 0,
                computed: 0,
                running: None,
            seen_in: None,
            just_done: None,
                working_on: Arc::default(),
                furthest: Default::default(),
                state: Arc::default(),
                scene: Arc::default(),
                scene_number: 0,
                looked: 0,
                pictured: 0,
                folder: None,
                ended: false,
                compare: false,
                compared: None,
                section: None,
                section_before: None,
                aside: None,
                sheet: 1,
                stage: 1,
                lost: None,
                desk: None,
                printing: None,
                weighed: None,
            }),
            changed: Condvar::new(),
            tell: Box::new(tell),
            alone: alone(),
            alone_with: Mutex::default(),
            waiting: Mutex::default(),
        });
        if shared.alone {
            let watched = shared.lock().working_on.clone();
            shared.alone_with.lock().unwrap_or_else(|e| e.into_inner()).computer.now = watched;
            return Session(shared);
        }
        let s = shared.clone();
        // the screens hold the session; when it goes, this thread ends with the next look at `ended`
        let _ = std::thread::Builder::new().name("design".into()).stack_size(8 << 20).spawn(move || {
            let mut work = Work::default();
            work.computer.now = s.lock().working_on.clone();
            compute(&s, &mut work);
        });
        let s = shared.clone();
        let _ = std::thread::Builder::new().name("design-paper".into()).stack_size(8 << 20).spawn(move || desk::draw(&s));
        Session(shared)
    }

    /// The letters. They may come later than a design that has some: then it is done again with them.
    pub fn set_font(&self, data: Vec<u8>) -> Result<(), Text> {
        let font = Font::new(data)?;
        self.edit(|i| {
            if i.store.font.replace(font).is_none() { i.wanted += 1 }
        });
        Ok(())
    }

    /// The box around everything there is to see, drawings too.
    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        let s = self.shown();
        (s.low != s.high).then_some((s.low, s.high))
    }
    pub fn font(&self) -> Option<Font> {
        self.0.lock().store.font.clone()
    }

    /// What the part would be printed with; from it follows what hollowing saves.
    pub fn set_printing(&self, p: Printing) {
        self.edit(|i| i.printing = Some(p).filter(Printing::is_sound));
    }

    /// Without other threads: does what they would do by now. Else nothing, and it costs nothing.
    pub fn catch_up(&self) {
        let s = &self.0;
        if !s.alone { return }
        // (asked for again by what it does itself)
        let Ok(mut work) = s.alone_with.try_lock() else { return };
        loop {
            compute(s, &mut work);
            let file = s.waiting.lock().unwrap_or_else(|e| e.into_inner()).take();
            let Some(f) = file else {
                desk::draw(s);
                return;
            };
            let next = open_file(&Arc::downgrade(s), f);
            *s.waiting.lock().unwrap_or_else(|e| e.into_inner()) = next;
        }
    }

    /// Waits until the result of the last change is there. For tests, and before a design goes to the plate.
    pub fn settle(&self, most: Duration) -> bool {
        self.catch_up();
        let end = Instant::now() + most;
        let mut i = self.0.lock();
        while !i.settled() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            i = self.0.changed.wait_timeout(i, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        true
    }

    pub fn design(&self) -> Arc<Design> {
        self.0.lock().design.clone()
    }
    pub fn state(&self) -> Arc<State> {
        self.0.lock().state.clone()
    }
    pub fn models(&self) -> Arc<Models> {
        self.0.lock().store.models.clone()
    }
    pub fn scene(&self) -> (u64, Arc<Scene>) {
        let i = self.0.lock();
        (i.scene_number, i.scene.clone())
    }

    fn edit<T>(&self, work: impl FnOnce(&mut Inner) -> T) -> T {
        let r = work(&mut self.0.lock());
        self.0.changed.notify_all();
        self.catch_up();
        (self.0.tell)();
        r
    }

    /// Keeps the open design in this folder from now on, and opens the one that is there. True when there was one.
    pub fn keep_in(&self, folder: &Path) -> bool {
        // the screens can be made once more in the same run, also in the middle of a lesson
        { let i = self.0.lock(); if i.aside.is_some() || i.folder.as_deref() == Some(folder) { return false } }
        let old = crate::pack::kept(folder, &Job::with_limits(limits(30)));
        self.0.lock().folder = Some(folder.into());
        let there = old.as_ref().is_some_and(|o| !o.0.steps.is_empty());
        let _sheets = self.0.sheets();
        // something is open already, or a new sheet was asked for: that is what the user wants to see now
        let free = { let i = self.0.lock(); i.sheet <= 1 && i.design.steps.is_empty() && i.opening.is_none() && i.undo.is_empty() };
        match old {
            Some((d, m)) if there && free => self.load(d, m),
            // and going back leads to what was kept, or it would be gone with the next change
            Some((d, m)) if there => self.edit(|i| {
                i.links += 1;
                let link = i.links;
                i.undo.insert(0, Past { design: Arc::new(d), models: Arc::new(m), report: None, link });
            }),
            _ => {}
        }
        there && free
    }
    pub fn to_bytes(&self) -> Vec<u8> {
        let (d, m) = { let i = self.0.lock(); (i.design.clone(), i.store.models.clone()) };
        crate::pack::to_bytes(&d, &m)
    }

    /// Starts over with another design.
    pub fn load(&self, design: Design, models: Models) {
        self.edit(|i| {
            i.leave_files();
            i.store.models = Arc::new(models);
            i.design = Arc::new(design);
            i.undo.clear();
            i.redo.clear();
            i.selection = Selection::None;
            i.armed = None;
            i.pen = None;
            i.drag = None;
            i.section = None;
            i.section_before = None;
            i.message = None;
            i.report = None;
            i.links += 1;
            i.link = i.links;
            i.want();
        });
    }
    /// Another design, by the user's wish: going back leads to the one that was open. Only that one is kept, its models may be large.
    pub fn start_over(&self, design: Design, models: Models) {
        let (mut undo, now) = {
            let mut i = self.0.lock();
            let link = i.link;
            let mut undo = std::mem::take(&mut i.undo);
            undo.retain(|p| p.link == link);
            (undo, i.now())
        };
        if !now.design.steps.is_empty() {
            undo.push(now);
        }
        self.load(design, models);
        self.edit(|i| i.undo = undo);
    }
    pub fn link(&self) -> u32 {
        self.0.lock().link
    }

    /// Another value for a size that has a name; everything that uses it follows.
    pub fn set_name(&self, name: &str, typed: &str) -> Result<(), Text> {
        self.edit(|i| {
            let text = crate::objects::typed(&i.design, name, typed, i.inches())?;
            i.changing(|d| if let Some(n) = d.names.iter_mut().find(|n| n.0 == name) { n.1 = text });
            Ok(())
        })
    }
    /// A ready-made design with these values on a new sheet.
    pub fn open_object(&self, sheet: u64, design: Design) -> bool {
        self.fill_sheet(sheet, false, design, Models::new())
    }

    /// "New part" with the number of the new sheet: nothing happens when that sheet or a later one is there already, because
    /// a file for it was faster. `again`: the sheet with this number is emptied too.
    pub fn new_sheet(&self, sheet: u64, again: bool) -> bool {
        // (made in the unit that is seen)
        let inches = self.0.lock().seen_in.unwrap_or(false);
        self.fill_sheet(sheet, again, Design { inches, ..Design::default() }, Models::new())
    }
    /// The same with a design from the plate on the new sheet. False: the user is on a later one.
    pub fn fill_sheet(&self, sheet: u64, again: bool, design: Design, models: Models) -> bool {
        let _sheets = self.0.sheets();
        let there = self.0.lock().sheet;
        if sheet != 0 && (sheet < there || sheet == there && !again) {
            return false;
        }
        self.start_over(design, models);
        self.0.lock().sheet = there.max(sheet);
        true
    }
    /// The open design goes on under this number. False: the user is on a later sheet.
    pub fn go_on(&self, sheet: u64) -> bool {
        let _sheets = self.0.sheets();
        let mut i = self.0.lock();
        let ours = sheet == 0 || sheet >= i.sheet;
        i.sheet = i.sheet.max(sheet);
        ours
    }
    /// The user did something: what was said about a lost file has been seen.
    pub fn seen_lost(&self) {
        let mut i = self.0.lock();
        if i.lost.take().is_some() { drop(i); (self.0.tell)() }
    }

    /// A lesson takes the stage: the user's design is put aside with all it has, and is not written over meanwhile.
    pub fn set_aside(&self) {
        let _sheets = self.0.sheets();
        {
            let mut i = self.0.lock();
            if i.aside.is_some() {
                return;
            }
            let now = i.now();
            let (undo, redo) = (std::mem::take(&mut i.undo), std::mem::take(&mut i.redo));
            let folder = i.folder.take();
            i.aside = Some(Aside { now, undo, redo, folder });
        }
        self.other_stage();
    }
    /// One lesson after the other.
    pub fn next_lesson(&self) {
        let _sheets = self.0.sheets();
        self.other_stage();
    }
    /// An empty stage. A file that is on its way belongs to the old one, and the user hears about it.
    fn other_stage(&self) {
        let mut i = self.0.lock();
        i.stage += 1;
        let on_way = i.opening.iter().filter(|o| o.chosen).map(|o| o.name.clone()).chain(i.files.iter().filter(|f| f.chosen).map(|f| f.source.name.clone()));
        let names: Vec<String> = on_way.collect();
        if !names.is_empty() { i.lost = Some(not_opened(&names.join(", "))) }
        drop(i);
        self.load(Design::default(), Models::new());
    }
    pub fn bring_back(&self) {
        let _sheets = self.0.sheets();
        let Some(a) = self.0.lock().aside.take() else { return };
        self.other_stage();
        self.edit(|i| {
            i.go_to(a.now);
            i.undo = a.undo;
            i.redo = a.redo;
            i.want();
            i.folder = a.folder;
        });
    }
    /// What is shown, as lessons look at it.
    pub fn seen(&self) -> serde_json::Value {
        let x = self.shown();
        let mut v = serde_json::to_value(&x).unwrap_or_default();
        crate::text::write_out(&mut v, x.inches);
        v
    }

    pub fn undo(&self) {
        self.edit(|i| {
            i.drag = None;
            if let Some(p) = i.undo.pop() {
                let now = i.now();
                i.redo.push(now);
                i.go_to(p);
                i.after_travel();
            }
        });
    }
    pub fn redo(&self) {
        self.edit(|i| {
            i.drag = None;
            if let Some(p) = i.redo.pop() {
                let now = i.now();
                i.undo.push(now);
                i.go_to(p);
                i.after_travel();
            }
        });
    }

    /// A shape from the list: the first one of a design stands in the middle at once, others wait for a touch that says where.
    pub fn arm(&self, kind: Kind) {
        self.edit(|i| {
            i.message = None;
            // what counts is the design, not its result: after "New" the old part is there for a moment longer
            if i.design.steps.is_empty() {
                if kind == Kind::Hole {
                    i.message = Some(Text::new("A hole needs a part. Start with a shape."));
                    return;
                }
                i.place(kind, Place::at(0.0, 0.0), How::New, 0);
            } else {
                i.armed = (i.armed != Some(Armed::Shape(kind))).then_some(Armed::Shape(kind));
                i.selection = Selection::None;
            }
        });
    }
    /// A drawing on the face that is touched next, or on the ground.
    pub fn draw(&self) {
        self.edit(|i| { i.close_drawing(); i.draw() });
    }
    /// What the finger does in the open drawing: "line", "rectangle", "circle", "arc", "erase" or "move".
    pub fn pen(&self, tool: &str) -> bool {
        self.edit(|i| i.pen_tool(tool))
    }
    /// Rules for several picked things, in this drawing and all others.
    pub fn pen_more(&self, on: bool) {
        self.edit(|i| i.many = on);
    }
    /// Rounding, bevel or hollowing by name; the next touch says where.
    pub fn arm_dress(&self, name: &str) -> bool {
        let Some(tool) = Dress::named(name) else { return false };
        self.edit(|i| {
            i.message = None;
            if i.design.steps.is_empty() {
                i.message = Some(Text::new("There is no part yet. Start with a shape."));
                return;
            }
            i.armed = (i.armed != Some(Armed::Dress(tool))).then_some(Armed::Dress(tool));
            i.selection = Selection::None;
            // hollow already: go on with that step, a second one would make the same cavity again
            if tool == Dress::Hollow && i.state.bodies.len() == 1 && let Some(id) = i.newest_hollow() {
                i.armed = None;
                i.selection = Selection::Shape(id);
            }
        });
        true
    }
    /// The next touched part is joined with, cut from, or overlapped with the selected one.
    pub fn arm_combine(&self, op: Op) {
        self.edit(|i| {
            i.message = None;
            match i.body_of(&i.selection) {
                Some(b) if i.state.bodies.len() > 1 => i.armed = Some(Armed::Combine(b, op)),
                Some(_) => i.message = Some(Text::new("There is only one part. Put another one beside it first.")),
                None => i.message = Some(Text::new("Select a part first.")),
            }
        });
    }
    pub fn disarm(&self) {
        self.edit(|i| {
            i.armed = None;
            i.selection = Selection::None;
            // (what was said about the tool goes with it)
            i.message = None;
        });
    }

    pub fn tap(&self, t: Touch) {
        self.edit(|i| i.tap(t));
    }
    /// True when something was taken; else the touch turns the view.
    pub fn grab(&self, t: Touch) -> bool {
        let mut i = self.0.lock();
        let kind = i.grab(t);
        let taken = kind.is_some();
        if let Some(kind) = kind {
            let before = match &i.drag { Some(d) => d.before.clone(), None => i.design.clone() };
            i.drag = Some(Drag { kind, before, moved: false });
        }
        taken
    }
    pub fn drag(&self, t: Touch) {
        self.edit(|i| i.drag_to(t));
    }
    /// The finger is lifted, or (`keep` false) the touch was taken away.
    pub fn drop(&self, keep: bool) {
        self.edit(|i| {
            i.guides.clear();
            if let Some(d) = i.drag.take() {
                if let DragKind::Edge { step, .. } = d.kind { i.limit = Some(step) }
                // laid down and lifted, or dragged back to where it was: as if nothing had been
                let idle = !d.moved || i.design.steps.last().is_some_and(|s| i.design.steps.len() > d.before.steps.len() && s.what.does_nothing());
                if !keep || idle {
                    if i.design != d.before {
                        i.design = d.before;
                        i.want();
                    }
                } else if d.before != i.design {
                    i.remember(d.before);
                    i.want();   // nothing new to compute, but now it is kept
                }
            }
        });
    }

    /// A typed value or formula.
    pub fn set(&self, key: &str, typed: &str) -> Result<(), Text> {
        self.edit(|i| i.set(key, typed))
    }
    pub fn set_text(&self, new: &str) {
        self.edit(|i| {
            if let Selection::Shape(id) = i.selection {
                let steps = i.undo.len();
                i.changing(|d| { d.change(id, |w| if let What::Shape { text, .. } = w { *text = new.into() }); });
                // it comes letter by letter: one step back takes away what was typed in one go
                if i.undo.len() > steps && i.typed.is_some_and(|(s, t, n)| s == id && n == steps && t.elapsed() < Duration::from_secs(4)) {
                    i.undo.pop();
                }
                i.typed = Some((id, Instant::now(), i.undo.len()));
            }
        });
    }
    pub fn set_how(&self, new: How) {
        self.edit(|i| {
            let Selection::Shape(id) = i.selection else { return };
            // what it cuts or adds to: its part so far, else one it touches, else any other
            let own = i.state.body(id).is_some();
            let target = if own { i.neighbor(id) } else { i.design.step(id).and_then(|s| match s.what { What::Shape { body, .. } => Some(body), _ => None }) };
            let Some(target) = target.filter(|_| new != How::New).or((new == How::New).then_some(0)) else {
                i.message = Some(Text::new("There is no other part to work on."));
                return;
            };
            i.changing(|d| { d.change(id, |w| if let What::Shape { how, body, .. } = w { *how = new; *body = target }); });
        });
    }
    /// The things in [`Shown::actions`].
    pub fn act(&self, what: &str) {
        self.edit(|i| i.act(what));
    }
    /// Shows what is different from the opened model, or the part again.
    pub fn compare(&self, on: bool) {
        self.edit(|i| {
            if on == i.compare {
                return;
            }
            i.selection = Selection::None;
            i.armed = None;
            i.message = None;
            i.want();
            i.compare = on;
        });
    }
    pub fn select_step(&self, id: u32) {
        self.edit(|i| {
            i.close_drawing();
            if matches!(i.design.step(id).map(|s| &s.what), Some(What::Draw { .. })) { return i.reopen(id) }
            i.selection = match i.design.step(id).map(|s| &s.what) {
                Some(What::Shape { .. } | What::Blend { .. } | What::Hollow { .. } | What::Thread { .. } | What::Repeat { .. } | What::Mirror { .. }) => Selection::Shape(id),
                Some(What::Open { .. }) => Selection::Body(id),
                Some(What::Pull { body, .. } | What::Resize { body, .. } | What::Shift { body, .. } | What::Remove { body, .. } | What::Move { body, .. } | What::Combine { body, .. } | What::Scale { body, .. } | What::Flatten { body, .. }) => Selection::Body(*body),
                _ => Selection::None,
            }
        });
    }
    pub fn rename(&self, title: &str) {
        self.edit(|i| {
            let title: String = title.chars().filter(|c| !c.is_control()).take(100).collect();
            i.changing(|d| d.title = title);
        });
    }
    /// The unit everything is shown and typed in, for this and all other designs. No step to undo, and nothing is computed again.
    pub fn see_inches(&self, on: bool) {
        self.edit(|i| i.seen_in = Some(on));
    }
    /// What a drawing begins on. Who sees inches has Letter in the printer, and the views as they are arranged in America.
    pub fn paper(&self, letter: bool) -> crate::sheet::Paper {
        if letter || self.sees_inches() { crate::sheet::Paper::Letter } else { crate::sheet::Paper::A4 }
    }
    pub fn sees_inches(&self) -> bool {
        self.0.lock().inches()
    }
    /// The unit the design itself is made in: what a number without a unit means in its formulas.
    pub fn set_inches(&self, on: bool) {
        self.edit(|i| i.changing(|d| d.inches = on));
    }

    /// Opens a file the user chose, on the sheet it was chosen for. When that sheet is not there yet, it is made first. When
    /// the user has left it, the file is not wanted any more. False: it was not opened.
    pub fn open_for(&self, ticket: Ticket, corners: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>, source: Source, options: OpenOptions, part: Option<(String, u32)>) -> bool {
        let _sheets = self.0.sheets();
        if !self.wanted_here(ticket, &source.name) { return false }
        self.open_file(File { corners, triangles, source, options, part, chosen: true });
        true
    }
    /// The sheet a file was chosen for is on the table, made if need be. False: the user has left it.
    fn wanted_here(&self, ticket: Ticket, name: &str) -> bool {
        let (sheet, stage) = { let i = self.0.lock(); (i.sheet, i.stage) };
        if ticket.stage != 0 && ticket.stage != stage {
            self.edit(|i| i.lost = Some(not_opened(name)));
            return false;
        }
        if ticket.sheet != 0 && ticket.sheet < sheet {
            return false;
        }
        if ticket.sheet > sheet {
            let inches = self.0.lock().seen_in.unwrap_or(false);
            self.start_over(Design { inches, ..Design::default() }, Models::new());
            self.0.lock().sheet = ticket.sheet;
        }
        true
    }
    /// Opens a model for editing: repairs it and finds its faces, in the background. It becomes a part of this design.
    pub fn open(&self, corners: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>, source: Source, options: OpenOptions) {
        self.open_part(corners, triangles, source, options, None);
    }
    /// The same for one part of an object: it stays where it is, and goes back as this part.
    pub fn open_part(&self, corners: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>, source: Source, options: OpenOptions, part: Option<(String, u32)>) {
        self.open_file(File { corners, triangles, source, options, part, chosen: false });
    }
    fn open_file(&self, file: File) {
        let mut first = None;
        self.edit(|i| {
            i.message = None;
            if i.opening.is_some() { i.files.push_back(file) } else { first = Some(i.begin_file(file)) }
        });
        if let Some(f) = first { self.open_files(f) }
    }
    /// Leaves the model that is on its way; the next one, if there is one, begins.
    /// Without one: leaves the step that is being worked on, and takes it back.
    pub fn cancel_open(&self) {
        let mut next = None;
        if self.0.lock().opening.is_none() { return self.cancel_step() }
        self.edit(|i| {
            if let Some(o) = i.opening.take() {
                o.job.cancel();
            }
            i.forget_coming();
            next = i.files.pop_front().map(|f| i.begin_file(f));
        });
        if let Some(f) = next { self.open_files(f) }
    }

    fn cancel_step(&self) {
        let comparing = {
            let i = self.0.lock();
            if let Some((job, _)) = &i.running {
                job.cancel();
                i.compare
            } else {
                // the button was still there when it was done: "Cancel" means the same a moment later
                let late = i.just_done.is_some_and(|(n, at)| n == i.wanted && at.elapsed() < Duration::from_millis(1500));
                let views = i.drawing_views().is_some();
                drop(i);
                if views { self.close_sheet() } else if late { self.undo() }
                return;
            }
        };
        // "Redo" would begin it once more
        if comparing { self.compare(false) } else { self.undo() }
    }

    /// All parts as closed meshes for the slicer, finer than any nozzle can show.
    pub fn for_plate(&self) -> Result<Vec<ForPlate>, Text> {
        if !self.settle(Duration::from_secs(60)) {
            return Err(Text::new("The part is still being worked on."));
        }
        let (state, design, models) = (self.state(), self.design(), self.models());
        for_plate(&state, &design, &models)
    }

    /// The opened models with the triangles they came with, whatever was done to them since.
    pub fn as_they_came(&self) -> Result<Vec<ForPlate>, Text> {
        let i = self.0.lock();
        let whole = if i.design.title.is_empty() { "Part" } else { &i.design.title };
        let all: Vec<ForPlate> = i.design.steps.iter().filter_map(|s| {
            let What::Open { model, ref name, key } = s.what else { return None };
            let raw = i.store.models.get(&model)?.raw.as_ref()?;
            Some(ForPlate { body: s.id, name: if name.is_empty() { whole.into() } else { name.clone() }, key, same: false, moved: Transform::IDENTITY, mesh: SlicerMesh { positions: raw.corners.clone(), triangles: raw.triangles.clone(), bad: 0 } })
        }).collect();
        if all.is_empty() { Err(Text::new("The original of this model is not there any more.")) } else { Ok(all) }
    }

    pub fn shown(&self) -> Shown {
        self.0.lock().shown()
    }
}

/// All parts as closed meshes for the slicer.
pub(crate) fn for_plate(state: &State, design: &Design, models: &Models) -> Result<Vec<ForPlate>, Text> {
    if state.bodies.is_empty() {
        return Err(Text::new("There is no part yet."));
    }
    let many = state.bodies.len() > 1;
    state.bodies.iter().enumerate().map(|(n, b)| {
        let job = Job::with_limits(limits(6));
        // round faces get smoother; a mesh that can't be made finer is good enough as it is. A model with this many triangles
        // was made fine by somebody else, and doing it again takes a quarter of a minute for nothing
        let fine = if b.solid.triangles().len() > MANY { b.solid.clone() } else { b.solid.refined(Detail::FINE, &job).unwrap_or_else(|_| b.solid.clone()) };
        let mesh = [&fine, &b.solid].into_iter().map(|s| s.slicer_mesh()).find(|m| m.bad == 0).ok_or(Text::new("This part has details too small for the slicer."))?;
        let title = if design.title.is_empty() { "Part" } else { &design.title };
        let (part, key, print) = match design.step(b.id).map(|s| &s.what) {
            Some(What::Open { model, name, key }) => (name.as_str(), *key, models.get(model).map(|m| m.print)),
            _ => ("", 0, None),
        };
        let name = if !part.is_empty() { part.into() } else if many { format!("{title} {}", n + 1) } else { title.into() };
        Ok(ForPlate { body: b.id, name, mesh, key, same: print == Some(b.solid.fingerprint()), moved: state.moved.get(&b.id).copied().unwrap_or_default() })
    }).collect()
}

impl Session {
    /// Prepares models in the background, one after the other, and puts each into the design.
    fn open_files(&self, first: (u64, File, Job)) {
        if self.0.alone {
            *self.0.waiting.lock().unwrap_or_else(|e| e.into_inner()) = Some(first);
            return self.catch_up();
        }
        let shared = Arc::downgrade(&self.0);
        let _ = std::thread::Builder::new().name("design-open".into()).stack_size(8 << 20).spawn(move || {
            let mut next = Some(first);
            while let Some(f) = next.take() { next = open_file(&shared, f) }
        });
    }
}

/// The model as it is in the file, seen before anything is done to it. Beside other parts it gets a place of its own later, so there it is not shown yet.
fn show_coming(shared: &Weak<Shared>, id: u64, f: &File) {
    let Some(s) = shared.upgrade() else { return };
    let (state, old) = { let i = s.lock(); if !i.is_open(id) || !(i.design.steps.is_empty() || f.part.is_some()) { return } (i.state.clone(), i.scene.clone()) };
    let by = open::unit_of(&f.corners, &f.triangles, f.options.unit).millimeters() as f32;
    let Ok(Some((picture, around))) = catch_unwind(AssertUnwindSafe(|| crate::coming::picture(&f.corners, &f.triangles, by))) else { return };
    let mut i = s.lock();
    if !i.is_open(id) || !Arc::ptr_eq(&i.state, &state) { return }
    i.scene = Arc::new(Scene::with_coming(&state, &old, picture, id));
    i.scene_number += 1;
    i.coming = Some(around);
    drop(i);
    (s.tell)();
}

/// Prepares one model and puts it into the design; what comes back is the one after it.
fn open_file(shared: &Weak<Shared>, (id, mut f, job): (u64, File, Job)) -> Option<(u64, File, Job)> {
    // tells the screens how far it is
    let (s, j) = (shared.clone(), job.clone());
    let ticking = Arc::new(AtomicBool::new(true));
    let t = ticking.clone();
    let alone = shared.upgrade().is_none_or(|s| s.alone);
    let _ = (!alone).then(|| std::thread::Builder::new().name("design-progress".into()).spawn(move || {
        while t.load(Ordering::Relaxed) && !j.is_canceled() {
            if let Some(s) = s.upgrade() { (s.tell)() }
            std::thread::sleep(Duration::from_millis(200));
        }
    }));
    if !alone { show_coming(shared, id, &f) }
    let step = shared.upgrade().map_or(1, |s| s.lock().design.next);
    let r = catch_unwind(AssertUnwindSafe(|| open::triangles(&f.corners, &f.triangles, &OpenOptions { step, ..f.options }, &job)));
    ticking.store(false, Ordering::Relaxed);
    if let Ok(Ok(o)) = &r && o.report.unit.millimeters() != 1.0 {
        let by = o.report.unit.millimeters() as f32;
        f.corners.iter_mut().flatten().for_each(|x| *x *= by);
    }
    let s = shared.upgrade()?;
    let mut i = s.lock();
    // where it goes depends on what is there: the change before it has to be done
    while i.is_open(id) && !i.ended && i.computed != i.wanted {
        i = s.changed.wait_timeout(i, Duration::from_millis(100)).unwrap_or_else(|e| e.into_inner()).0;
    }
    // left meanwhile: what is on its way now belongs to somebody else
    if !i.is_open(id) || i.ended {
        return None;
    }
    i.opening = None;
    match r {
        Ok(r) => i.opened(r, Raw { corners: f.corners, triangles: f.triangles }, step, f.source, f.part),
        Err(_) => i.message = Some(Text::new(NOT_OPENED)),
    }
    // it did not work: what was shown of it goes
    if i.computed == i.wanted { i.forget_coming() }
    let next = i.files.pop_front().map(|f| i.begin_file(f));
    drop(i);
    s.changed.notify_all();
    (s.tell)();
    next
}

/// A step that takes longer says so.
const SHOWN_AFTER: Duration = Duration::from_millis(400);

/// The thread that computes: always the latest design, never one that is outdated before it starts. Without threads it comes
/// back when all is done.
fn compute(shared: &Shared, Work { computer, written, looked_at }: &mut Work) {
    let mut i = shared.lock();
    let watched = i.working_on.clone();
    loop {
        while i.computed == i.wanted && !i.ended {
            if shared.alone { return }
            i = shared.changed.wait(i).unwrap_or_else(|e| e.into_inner());
        }
        if i.ended {
            return;
        }
        let (number, design, store, live) = (i.wanted, i.design.clone(), i.store.clone(), i.drag.is_some());
        let job = Job::with_limits(limits(30));
        i.running = Some((job.clone(), Instant::now()));
        drop(i);
        // Many steps take a while: a first look comes before the result that is kept. Nothing waits for it, and only the picture knows of it.
        if live {
            *looked_at = Some(design.clone());
        } else if !shared.alone && looked_at.take().is_none_or(|d| !Arc::ptr_eq(&d, &design)) && let Ok(Some(state)) = catch_unwind(AssertUnwindSafe(|| computer.first_look(&design, &store, &job))) {
            let state = Arc::new(state);
            let (selection, old) = { let i = shared.lock(); (i.selection, i.scene.clone()) };
            let scene = catch_unwind(AssertUnwindSafe(|| Scene::of(&state, &selection, &old))).map(Arc::new);
            i = shared.lock();
            if i.wanted != number {
                // it is about another design by now
                i.running = None;
                continue;
            }
            if let Ok(scene) = scene && !i.compare {
                i.state = state.clone();
                if i.selection == selection { i.scene = scene } else { i.reselect(&state) }
                i.scene_number += 1;
                i.looked = number;
            }
            drop(i);
            (shared.tell)();
        }
        let done = catch_unwind(AssertUnwindSafe(|| computer.compute_for(&design, &store, &job, live).map(Arc::new)));
        let state = done.unwrap_or_else(|_| {
            // never seen: a step that fails is caught where it is done. What was there stays
            *computer = Computer::default();
            computer.now = watched.clone();
            Some(shared.lock().state.clone())
        });
        i = shared.lock();
        let compare = i.compare && i.wanted == number;
        let long = i.running.as_ref().is_some_and(|r| r.1.elapsed() > SHOWN_AFTER) && state.is_some() && i.drag.is_none();
        i.just_done = (long && !compare).then(|| (number, Instant::now()));
        if !compare { i.running = None }
        if let Some(state) = state {
            i.state = state;
            i.computed = number;
            i.keep_selection();
            if i.drag.is_none() && i.computed == i.wanted && i.keep_to_the_limit() {
                continue;
            }
        }
        let done = i.computed;
        let (state, selection, old) = (i.state.clone(), i.selection, i.scene.clone());
        drop(i);
        // the same for the difference from the opened model, which can take a while
        let compared = compare.then(|| catch_unwind(AssertUnwindSafe(|| crate::compare::compare(&design, &state, &store, &job))).unwrap_or(Some(Err(Text::new("The difference can't be shown for this model."))))).flatten();
        // drawn without the lock: the finger goes on meanwhile
        let scene = catch_unwind(AssertUnwindSafe(|| Arc::new(match &compared { Some(Ok(c)) => Scene::compared(c), _ => Scene::of(&state, &selection, &old) }))).unwrap_or(old);
        i = shared.lock();
        i.running = None;
        if i.compare && compare {
            match compared {
                Some(Ok(c)) => i.compared = Some(Arc::new(c)),
                Some(Err(t)) => (i.compare, i.message) = (false, Some(t)),
                None => i.compare = false,
            }
        } else if compare {
            // left in the meantime: what was done instead has made its own picture, or is about to
            i.pictured = done;
            shared.changed.notify_all();
            continue;
        }
        // the selection may have changed in between; then `reselect` made a newer scene already
        if i.selection == selection {
            i.scene = scene;
            i.coming = None;
        } else {
            i.reselect(&state);
        }
        i.scene_number += 1;
        i.pictured = done;
        shared.changed.notify_all();
        // not while a finger drags: a design that is only half dragged is not the user's
        let keep = i.folder.clone().filter(|_| i.drag.is_none() && !Arc::ptr_eq(&i.design, written)).map(|f| (f, i.design.clone(), i.store.models.clone()));
        drop(i);
        (shared.tell)();
        if let Some((folder, design, models)) = keep && crate::pack::keep(&folder, &design, &models).is_ok() {
            *written = design;
        }
        i = shared.lock();
    }
}

impl Inner {
    fn is_open(&self, id: u64) -> bool {
        self.opening.as_ref().is_some_and(|o| o.id == id)
    }
    fn begin_file(&mut self, file: File) -> (u64, File, Job) {
        let job = Job::with_limits(limits(180));
        self.opened += 1;
        self.opening = Some(Opening { id: self.opened, job: job.clone(), name: file.source.name.clone(), chosen: file.chosen });
        (self.opened, file, job)
    }
    /// The scene without the model that was on its way.
    fn forget_coming(&mut self) {
        if self.coming.is_some() { let state = self.state.clone(); self.reselect(&state) }
    }
    fn leave_files(&mut self) {
        self.files.clear();
        self.forget_coming();
        if let Some(o) = self.opening.take() {
            o.job.cancel();
        }
    }
    /// Everything is done, and the scene shows it.
    fn settled(&self) -> bool {
        self.sheet_settled() && self.to_weigh().is_none() && self.computed == self.wanted && self.pictured == self.wanted && self.opening.is_none() && self.files.is_empty()
    }
    /// The hollowed part that is selected, before and after, when it is not known yet how much filament they take.
    fn to_weigh(&self) -> Option<(Printing, [Solid; 2])> {
        let (p, s) = (self.printing?, self.hollowed()?);
        (self.computed == self.wanted && self.drag.is_none() && self.weighed.as_ref().is_none_or(|w| !same(&w.0, &s) || w.1 != p)).then_some((p, s))
    }
    fn hollowed(&self) -> Option<[Solid; 2]> {
        let Selection::Shape(id) = self.selection else { return None };
        let What::Hollow { body, .. } = &self.design.step(id)?.what else { return None };
        if self.state.note(id).is_some_and(|n| n.left_out) { return None }
        Some([self.state.whole.get(&id)?.clone(), self.state.body(*body)?.solid.clone()])
    }
    fn about_hollowing(&self) -> Vec<Text> {
        let Some(s) = self.hollowed() else { return Vec::new() };
        let mut out = Vec::new();
        if let (Some(p), Some((key, with, [before, after]))) = (&self.printing, &self.weighed) && with == p && same(key, &s) { out.push(weigh::compared(*before, *after, p)) }
        if let Selection::Shape(id) = self.selection && let Some(What::Hollow { open, .. }) = self.design.step(id).map(|s| &s.what) && open.is_empty() {
            out.push(Text::new("Closed all around, its ceiling inside is printed in the air. Leave a face open, or turn on supports, which then stay inside."));
        }
        out
    }
    /// The scene shows the design already, and the result that is kept is not there yet.
    fn looks_first(&self) -> bool {
        self.computed != self.wanted && self.looked == self.wanted
    }
    /// What is said about a step that takes a while.
    fn at_work(&self, job: &Job) -> Busy {
        if self.compare { return Busy { what: Text::new("Comparing with the original"), percent: -1, can_cancel: true, opens: false } }
        let id = self.working_on.load(Ordering::Relaxed);
        let p = job.progress();
        // the stages of one step as one number; some steps go through them more than once
        let part = f64::from(p.part.clamp(0.0, 1.0));
        let now = match p.stage { Stage::Making => 0.6 * part, Stage::Combining => 0.6 + 0.3 * part, Stage::Checking | Stage::Measuring => 0.9 + 0.09 * part, Stage::Done => 0.99, _ => 0.0 };
        if self.furthest.0.swap(id, Ordering::Relaxed) != id { self.furthest.1.store(0, Ordering::Relaxed) }
        let percent = self.furthest.1.fetch_max((now * 100.0) as i32, Ordering::Relaxed).max((now * 100.0) as i32);
        let what = self.design.step(id).map_or("Working", |s| match &s.what {
            What::Hollow { .. } => "Hollowing out",
            What::Thread { .. } => "Cutting the thread",
            What::Repeat { .. } => "Repeating",
            What::Mirror { .. } => "Mirroring",
            What::Blend { bevel: false, .. } => "Rounding the edges",
            What::Blend { bevel: true, .. } => "Cutting the bevel",
            What::Combine { op: Op::Join, .. } => "Joining the parts",
            What::Combine { .. } => "Cutting",
            What::Shape { how: How::Cuts, .. } => "Cutting",
            What::Shape { how: How::Adds, .. } => "Joining",
            What::Pull { .. } | What::Resize { .. } | What::Shift { .. } => "Moving the face",
            What::Remove { .. } => "Closing the part",
            What::Flatten { .. } => "Cutting it flat",
            What::Open { .. } => "Opening the model",
            _ => "Working",
        });
        // only what was done last can be taken back; a design that is opened with many steps has to be worked out
        Busy { what: Text::new(what), percent, can_cancel: !self.undo.is_empty(), opens: false }
    }
    fn want(&mut self) {
        self.wanted += 1;
        self.leave_views();
        self.compare = false;
        self.compared = None;
        // a result that takes long and that nobody waits for any more
        if let Some((job, since)) = &self.running && since.elapsed() > Duration::from_millis(250) {
            job.cancel();
        }
    }
    fn reselect(&mut self, state: &State) {
        self.compare = false;
        self.compared = None;
        self.scene = Arc::new(Scene::of(state, &self.selection, &self.scene));
        self.scene_number += 1;
        self.coming = None;
    }
    fn select(&mut self, s: Selection) {
        self.selection = s;
        let state = self.state.clone();
        self.reselect(&state);
    }
    fn after_travel(&mut self) {
        self.keep_pen();
        self.keep_desk();
        self.armed = None;
        self.message = None;
        self.guides.clear();
        self.want();
    }
    fn now(&self) -> Past {
        Past { design: self.design.clone(), models: self.store.models.clone(), report: self.report.clone(), link: self.link }
    }
    fn go_to(&mut self, p: Past) {
        self.design = p.design;
        self.store.models = p.models;
        self.report = p.report;
        self.link = p.link;
    }
    fn remember(&mut self, before: Arc<Design>) {
        let before = Past { design: before, ..self.now() };
        self.undo.push(before);
        if self.undo.len() > MOST_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    /// One change of the user that can be undone.
    fn changing(&mut self, work: impl FnOnce(&mut Design)) {
        let before = self.design.clone();
        work(Arc::make_mut(&mut self.design));
        self.follow_mates(&before);
        if self.design != before {
            self.remember(before);
            self.message = None;
            self.want();
        }
    }
    /// The selection may be gone after a change.
    fn keep_selection(&mut self) {
        let there = match &self.selection {
            Selection::None => true,
            Selection::Shape(id) => self.design.step(*id).is_some(),
            Selection::Face { body, face } | Selection::Feature { body, face } => self.state.body(*body).is_some_and(|b| face.find(&b.solid).is_some()),
            Selection::Body(b) => self.state.body(*b).is_some(),
        };
        if !there {
            self.selection = Selection::None;
        }
    }
    fn body_of(&self, s: &Selection) -> Option<u32> {
        match s {
            Selection::None => (self.state.bodies.len() == 1).then(|| self.state.bodies[0].id),
            Selection::Face { body, .. } | Selection::Feature { body, .. } | Selection::Body(body) => Some(*body),
            Selection::Shape(id) => self.owner(*id),
        }
    }
    /// The part a shape belongs to.
    fn owner(&self, shape: u32) -> Option<u32> {
        if self.state.body(shape).is_some() {
            return Some(shape);
        }
        match self.design.step(shape)?.what {
            What::Shape { body, .. } | What::Blend { body, .. } | What::Hollow { body, .. } | What::Thread { body, .. } | What::Mirror { body, .. } => self.state.body(body).map(|b| b.id),
            _ => None,
        }
    }
    /// The part next to a shape that stands alone.
    fn neighbor(&self, shape: u32) -> Option<u32> {
        let me = self.state.shape(shape)?.1.bounds();
        let others = || self.state.bodies.iter().filter(|b| b.id != shape && b.id < shape);
        others().find(|b| b.solid.bounds().touches(&me)).or(others().next()).map(|b| b.id)
    }

    fn place(&mut self, kind: Kind, place: Place, how: How, body: u32) {
        let mut id = 0;
        let sizes = kind.begins(self.inches());
        let text = if kind == Kind::Text { "Text".to_string() } else { String::new() };
        self.changing(|d| id = d.add(What::Shape { kind, sizes, text, place, how, body, drawn: None }));
        self.armed = None;
        self.selection = Selection::Shape(id);
    }

    /// The part and face under the finger.
    fn hit(&self, t: &Touch) -> Option<(u32, FaceId, Vec3, f64)> {
        let ray = t.ray();
        // (the cut of one part hides what is behind it of the others)
        if self.cut_at(t).is_some() { return None }
        self.state.bodies.iter().filter_map(|b| self.look(&b.solid, ray).face.map(|h| (b.id, h.face, h.point, h.distance))).min_by(|a, b| a.3.total_cmp(&b.3))
    }

    /// A finger that just misses a part means the side it is next to: on a phone the side of a board is as thin as a line.
    fn beside(&self, t: &Touch) -> Option<(u32, FaceId, Vec3, f64)> {
        let ray = t.ray();
        self.state.bodies.iter().filter_map(|b| {
            let near = self.look(&b.solid, ray).edge?;
            // (the other face at that edge looks away)
            let face = b.solid.edges()[near.what as usize].faces.into_iter().find(|f| match b.solid.faces()[*f as usize].surface { Surface::Plane { normal, .. } => normal.dot(ray.dir) < -1e-3, _ => true })?;
            Some((b.id, face, near.point, near.distance))
        }).min_by(|a, b| a.3.total_cmp(&b.3))
    }

    /// The part and face the finger means. Near the rim of a hole it means the hole, whose wall is hardly to be seen.
    fn meant(&self, t: &Touch) -> Option<(u32, FaceId, Vec3, f64)> {
        let direct = self.hit(t);
        let ray = t.ray();
        let rim = self.state.bodies.iter().filter_map(|b| {
            let near = self.look(&b.solid, ray).edge?;
            let edge = &b.solid.edges()[near.what as usize];
            let Curve3::Circle { .. } = edge.curve else { return None };
            let wall = edge.faces.into_iter().find(|f| { let f = &b.solid.faces()[*f as usize]; f.hollow && !matches!(f.surface, Surface::Plane { .. }) })?;
            let beside = direct.is_none_or(|(body, face, _, _)| body != b.id || edge.faces.contains(&face));
            beside.then_some((b.id, wall, near.point, near.distance))
        }).min_by(|a, b| a.3.total_cmp(&b.3));
        match (rim, direct) {
            // a part in front of the rim hides it
            (Some(r), Some(d)) if d.3 < r.3 - 4.0 * REACH * t.mm => Some(d),
            (Some(r), _) => Some(r),
            (None, d) => d,
        }
    }

    fn tap(&mut self, t: Touch) {
        if self.pen.is_some() { return self.pen_tap(&t) }
        self.message = None;
        let hit = if self.armed.is_some() { self.hit(&t) } else { self.meant(&t) };
        if hit.is_none() && let Some(body) = self.cut_at(&t) {
            if self.armed.is_none() { return self.select(Selection::Body(body)) }
            self.message = Some(Text::new("This is where the part is shown cut open. Touch one of its faces."));
            return;
        }
        match self.armed.clone() {
            Some(Armed::Shape(kind)) => return self.put(kind, hit, &t),
            Some(Armed::Dress(tool)) => return self.dress(tool, &t),
            Some(Armed::Draw) => return self.draw_on(hit),
            Some(Armed::Combine(first, op)) => {
                let Some((other, ..)) = hit else {
                    self.armed = None;
                    return;
                };
                if other == first {
                    self.message = Some(Text::new("Touch the other part."));
                    return;
                }
                self.armed = None;
                self.changing(|d| { d.add(What::Combine { body: first, with: other, op }); });
                self.selection = Selection::Body(first);
                return;
            }
            None => {}
        }
        if self.dress_more(&t) {
            return;
        }
        if let Some(d) = self.touched_drawing(&t, hit.as_ref().map(|h| h.2)) { return self.reopen(d) }
        let Some((body, face, ..)) = hit else { return self.select(Selection::None) };
        let solid = &self.state.body(body).expect("just hit").solid;
        let f = &solid.faces()[face as usize];
        let flat = matches!(f.surface, Surface::Plane { .. });
        let Some(r) = FaceRef::of(solid, face) else { return };
        let maker = self.design.step(f.name.step).map(|s| &s.what);
        let new = match maker {
            // the shape first; a second touch means the face itself
            Some(What::Shape { .. }) if self.selection != Selection::Shape(f.name.step) || !flat => Selection::Shape(f.name.step),
            Some(What::Shape { .. }) => Selection::Face { body, face: r },
            Some(What::Blend { .. } | What::Thread { .. }) => Selection::Shape(f.name.step),
            Some(What::Hollow { .. } | What::Repeat { .. } | What::Mirror { .. }) if self.selection != Selection::Shape(f.name.step) => Selection::Shape(f.name.step),
            _ => {
                let faces = edit::feature(solid, face);
                if faces.len() < solid.faces().len() && (faces.len() > 1 || !flat) && edit::features(solid).iter().any(|k| k.faces.contains(&face)) {
                    if matches!(self.selection, Selection::Feature { face: old, .. } if old == r) && flat { Selection::Face { body, face: r } } else { Selection::Feature { body, face: r } }
                } else if flat && !matches!(self.selection, Selection::Face { face: old, .. } if old == r) {
                    Selection::Face { body, face: r }
                } else {
                    Selection::Body(body)
                }
            }
        };
        self.select(new);
    }

    /// Puts a new shape where the finger is.
    fn put(&mut self, kind: Kind, hit: Option<(u32, FaceId, Vec3, f64)>, t: &Touch) {
        let g = grid(t.mm, self.inches());
        let Some((body, face, point, _)) = hit else {
            if kind == Kind::Hole {
                self.message = Some(Text::new("Touch the face the hole goes into."));
                return;
            }
            let Some(p) = t.on_plane(Vec3::ZERO, Vec3::Z) else { return };
            return self.place(kind, Place::at(snap(p.x, g), snap(p.y, g)), How::New, 0);
        };
        let solid = &self.state.body(body).expect("just hit").solid;
        let Surface::Plane { normal, .. } = solid.faces()[face as usize].surface else {
            self.message = Some(Text::new("Touch a flat face."));
            return;
        };
        let plane = Plane { at: p3(point), out: p3(normal) };
        let frame = plane.frame();
        let p = frame.to_local(point);
        let (mut x, mut y) = (snap(p.x, g), snap(p.y, g));
        if let Some((low, high)) = outline(solid, face, &frame) {
            let (cx, cy) = ((low.0 + high.0) / 2.0, (low.1 + high.1) / 2.0);
            if (p.x - cx).abs() < 2.0 * SNAP * t.mm { x = snap(cx, 1e-3) }
            if (p.y - cy).abs() < 2.0 * SNAP * t.mm { y = snap(cy, 1e-3) }
        }
        let place = Place { on: FaceRef::of(solid, face), plane, ..Place::at(x, y) };
        self.place(kind, place, if kind == Kind::Hole { How::Cuts } else { How::Adds }, body);
    }

    fn grab(&mut self, t: Touch) -> Option<DragKind> {
        if self.armed.is_some() || self.opening.is_some() {
            return None;
        }
        if self.pen.is_some() { return self.pen_grab(&t).map(DragKind::Pen) }
        let handles: Vec<Handle> = self.handles().into_iter().chain(self.section_arrows()).collect();
        let near = handles.iter().filter(|h| v3(h.dir).dot(t.dir) < 0.0).map(|h| (h, (2..=7).map(|k| t.off(v3(h.at) + v3(h.dir) * (f64::from(k) * 4.0 * t.mm))).fold(f64::MAX, f64::min))).filter(|(_, d)| *d < REACH * t.mm).min_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0.clone());
        let values = self.numbers();
        let get = |key: &str| values.iter().find(|v| v.0 == key).map(|v| v.1);
        if let Some(h) = near {
            let line = (v3(h.at), v3(h.dir));
            let start = t.along(line.0, line.1)?;
            if h.id == section::HANDLE { return Some(DragKind::Section { line, start, from: self.section_deep()? }) }
            if let Some((step, _)) = self.dressed() {
                return Some(DragKind::Edge { step, line, start, from: get("size")? });
            }
            return match self.selection {
                Selection::Shape(step) => {
                    let (x, y) = self.spot_of(step)?;
                    Some(DragKind::Size { step, from: get(&h.id)?, both: !matches!(h.id.as_str(), "height" | "deep" | "head_deep"), key: h.id, line, start, x, y })
                }
                Selection::Face { body, face } => {
                    // pulling the same face again goes on with the same step
                    let same = self.design.steps.last().and_then(|s| match &s.what { What::Pull { face: f, by: Num::Value(v), .. } if f.step == face.step && f.role == face.role && f.piece == face.piece => Some((s.id, *v)), _ => None });
                    let (step, from) = same.unwrap_or_else(|| self.begin(What::Pull { body, face, by: 0.0.into() }));
                    Some(DragKind::Pull { step, line, start, from })
                }
                Selection::Feature { body, face } => {
                    let from = get("diameter")?;
                    let (step, _) = self.begin(What::Resize { body, face, diameter: from.into() });
                    Some(DragKind::Round { step, line, start, from })
                }
                _ => None,
            };
        }
        let (body, face, point, _) = self.meant(&t)?;
        match self.selection {
            Selection::Shape(step) => {
                // on the shape itself: its own faces, or for a cutter the place it cut
                let solid = &self.state.body(body)?.solid;
                let mine = solid.faces()[face as usize].name.step == step || body == step || self.state.shape(step)?.1.pick(t.ray()).face.is_some_and(|h| (h.point - point).length() < 8.0 * t.mm);
                let (x, y) = self.spot_of(step)?;
                let frame = self.plane_of(step)?;
                mine.then_some(DragKind::Slide { step, grab: point, frame, x, y })
            }
            Selection::Feature { body: b, face: r } if b == body => {
                let solid = &self.state.body(body)?.solid;
                edit::feature(solid, r.find(solid)?).contains(&face).then_some(())?;
                let normal = edit::features(solid).iter().find(|k| k.faces.contains(&face)).and_then(|k| k.axis).map_or(Vec3::Z, |a| a.1);
                let (step, _) = self.begin(What::Shift { body, face: r, by: [0.0.into(), 0.0.into(), 0.0.into()] });
                Some(DragKind::Shift { step, grab: point, normal, from: [0.0; 3] })
            }
            Selection::Body(b) if b == body => {
                let same = self.design.steps.last().and_then(|s| match &s.what { What::Move { body, by: [Num::Value(x), Num::Value(y), Num::Value(z)], .. } if *body == b => Some((s.id, [*x, *y, *z])), _ => None });
                let (step, from) = same.unwrap_or_else(|| (self.begin(What::Move { body, by: [0.0.into(), 0.0.into(), 0.0.into()], turn: [0.0.into(), 0.0.into(), 0.0.into()] }).0, [0.0; 3]));
                Some(DragKind::Carry { step, grab: point, from })
            }
            _ => None,
        }
    }
    /// Adds the step a drag works on. It only counts once the drag moved something: see `drop`.
    fn begin(&mut self, what: What) -> (u32, f64) {
        let before = self.design.clone();
        let id = Arc::make_mut(&mut self.design).add(what);
        self.drag = Some(Drag { kind: DragKind::Pull { step: id, line: (Vec3::ZERO, Vec3::Z), start: 0.0, from: 0.0 }, before, moved: false });
        (id, 0.0)
    }

    fn drag_to(&mut self, t: Touch) {
        let Some(mut drag) = self.drag.take() else { return };
        if let DragKind::Pen(stroke) = drag.kind {
            self.guides.clear();
            if let Some(d) = self.pen_drag(stroke, &drag.before, &t) && d != *self.design {
                self.design = Arc::new(d);
                self.want();
            }
            drag.moved = *self.design != *drag.before;
            self.drag = Some(drag);
            return;
        }
        let g = grid(t.mm, self.inches());
        if let DragKind::Section { line, start, from } = &drag.kind {
            if let Some(now) = t.along(line.0, line.1) {
                // (one of the two arrows points into the part)
                let by = (now - start) * self.section_now().map_or(1.0, |s| s.0.dot(line.1).signum());
                self.move_section(from - by, SNAP * t.mm, g);
            }
            self.drag = Some(drag);
            return;
        }
        let mut design = (*self.design).clone();
        self.guides.clear();
        match &drag.kind {
            DragKind::Size { step, key, from, line, start, both, x, y } => {
                if let Some(now) = t.along(line.0, line.1) {
                    let round = matches!(key.as_str(), "diameter" | "top" | "inner");
                    let least = self.design.step(*step).and_then(|s| match &s.what { What::Shape { kind, .. } => kind.sizes().iter().find(|s| s.key == key), _ => None }).map_or(0.1, |s| s.least.max(0.1));
                    let size = snap(from + (now - start) * if round { 2.0 } else { 1.0 }, g).clamp(least, 2000.0);
                    // the other side of a box stays where it is
                    let shift = (*both && !round).then(|| line.1 * ((size - from) / 2.0)).and_then(|d| Some(self.plane_of(*step)?.to_local(d + self.plane_of(*step)?.origin)));
                    design.change(*step, |w| if let What::Shape { sizes, place, .. } = w {
                        set_size(sizes, key, size.into());
                        if let Some(d) = shift {
                            place.x = snap(x + d.x, 1e-4).into();
                            place.y = snap(y + d.y, 1e-4).into();
                        }
                    });
                }
            }
            DragKind::Slide { step, grab, frame, x, y } => {
                if let Some(p) = t.on_plane(*grab, frame.z) {
                    let d = frame.to_local(p) - frame.to_local(*grab);
                    let (nx, ny) = self.aligned(*step, frame, (x + d.x, y + d.y), g, t.mm);
                    design.change(*step, |w| if let What::Shape { place, .. } = w { place.x = nx.into(); place.y = ny.into() });
                }
            }
            DragKind::Pull { step, line, start, from } => {
                if let Some(now) = t.along(line.0, line.1) {
                    design.change(*step, |w| if let What::Pull { by, .. } = w { *by = snap(from + now - start, g).into() });
                }
            }
            DragKind::Edge { step, line, start, from } => {
                if let Some(now) = t.along(line.0, line.1) {
                    design.change(*step, |w| set_dress(w, "size", snap(from + now - start, g).max(0.1).into()));
                }
            }
            DragKind::Round { step, line, start, from } => {
                if let Some(now) = t.along(line.0, line.1) {
                    design.change(*step, |w| if let What::Resize { diameter, .. } = w { *diameter = snap(from + 2.0 * (now - start), g).max(0.2).into() });
                }
            }
            DragKind::Shift { step, grab, normal, from } => {
                if let Some(p) = t.on_plane(*grab, *normal) {
                    let d = p - *grab;
                    let to = [snap(from[0] + d.x, g), snap(from[1] + d.y, g), snap(from[2] + d.z, g)];
                    design.change(*step, |w| if let What::Shift { by, .. } = w { *by = to.map(Num::Value) });
                }
            }
            DragKind::Pen(_) | DragKind::Section { .. } => {}
            DragKind::Carry { step, grab, from } => {
                if let Some(p) = t.on_plane(*grab, Vec3::Z) {
                    let d = p - *grab;
                    design.change(*step, |w| if let What::Move { by, .. } = w { *by = [snap(from[0] + d.x, g).into(), snap(from[1] + d.y, g).into(), from[2].into()] });
                }
            }
        }
        if design != *self.design {
            self.design = Arc::new(design);
            self.want();
            drag.moved = true;
        }
        self.drag = Some(drag);
    }

    /// x and y of a shape that is moved, drawn to the middle and the sides of the face it is on and to round things on it.
    fn aligned(&mut self, step: u32, frame: &Frame, (x, y): (f64, f64), g: f64, mm: f64) -> (f64, f64) {
        let mut best: [Option<(f64, f64, [P3; 2])>; 2] = [None, None];
        let state = self.state.clone();
        let on = self.design.step(step).and_then(|s| match &s.what { What::Shape { place, .. } => place.on, _ => None });
        let target = on.and_then(|r| state.bodies.iter().find_map(|b| Some((&b.solid, r.find(&b.solid)?))));
        if let (Some((solid, face)), Some((_, tool))) = (target, state.shape(step)) {
            let half = |pick: fn(Vec3) -> f64| {
                let own = |p: &Vec3| pick(frame.to_local(*p));
                let (l, h) = tool.positions().iter().map(own).fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(v), h.max(v)));
                (h - l) / 2.0
            };
            let half = [half(|p| p.x), half(|p| p.y)];
            if let Some((low, high)) = outline(solid, face, frame) {
                let (low, high) = ([low.0, low.1], [high.0, high.1]);
                let mut places: [Vec<f64>; 2] = [0, 1].map(|k| vec![(low[k] + high[k]) / 2.0, low[k] + half[k], high[k] - half[k]]);
                let z = frame.to_local(solid.faces()[face as usize].center).z;
                for e in solid.edges() {
                    if let Curve3::Circle { center, axis, .. } = e.curve {
                        let c = frame.to_local(center);
                        let mine = e.faces.iter().any(|f| solid.faces()[*f as usize].name.step == step);
                        if !mine && (c.z - z).abs() < 0.01 && axis.dot(frame.z).abs() > 0.999 {
                            places[0].push(c.x);
                            places[1].push(c.y);
                        }
                    }
                }
                for k in 0..2 {
                    let v = [x, y][k];
                    for p in &places[k] {
                        let d = (v - p).abs();
                        if d < SNAP * mm && best[k].is_none_or(|b| d < b.1) {
                            let end = |o: f64| p3(frame.to_world(if k == 0 { vec3(*p, o, z + 0.02) } else { vec3(o, *p, z + 0.02) }));
                            best[k] = Some((snap(*p, 1e-4), d, [end(low[1 - k] - 4.0), end(high[1 - k] + 4.0)]));
                        }
                    }
                }
            }
        }
        self.guides = best.iter().flatten().map(|b| b.2).collect();
        (best[0].map_or_else(|| snap(x, g), |b| b.0), best[1].map_or_else(|| snap(y, g), |b| b.0))
    }

    /// x and y of a shape on its plane.
    fn spot_of(&self, step: u32) -> Option<(f64, f64)> {
        let frame = self.plane_of(step)?;
        let p = frame.to_local(self.state.shape(step)?.0.origin);
        Some((p.x, p.y))
    }
    /// The plane a shape is on, as it is now.
    fn plane_of(&self, step: u32) -> Option<Frame> {
        let What::Shape { place, .. } = &self.design.step(step)?.what else { return None };
        if let Some(f) = self.state.plane(step) { return Some(f) }
        let now = place.on.and_then(|r| self.state.bodies.iter().find_map(|b| {
            let f = &b.solid.faces()[r.find(&b.solid)? as usize];
            match f.surface { Surface::Plane { normal, .. } => Some(Plane { at: p3(f.center), out: p3(normal) }), _ => None }
        }));
        Some(now.unwrap_or(place.plane).frame())
    }

    /// The numbers of the selection in millimeters and degrees, by key.
    fn numbers(&self) -> Vec<(String, f64)> {
        let mut out: Vec<(String, f64)> = Vec::new();
        match self.selection {
            Selection::Shape(step) => {
                let names = self.design.values();
                let value = |n: &Num, k| match n {
                    Num::Value(v) => *v,
                    Num::Formula { f } => Formula::parse(f).ok().and_then(|f| f.compute(self.design.unit(), |n| names.get(n)?.as_ref().ok().copied()).ok()?.to(k, self.design.unit()).ok()).unwrap_or(f64::NAN),
                };
                let (kind, sizes, place) = match self.design.step(step).map(|s| &s.what) {
                    Some(What::Shape { kind, sizes, place, .. }) => (kind, sizes, place),
                    Some(What::Blend { size, other, bevel, .. }) => {
                        out.push(("size".into(), value(size, formula::Kind::Length)));
                        if *bevel { out.push(("other".into(), value(other, formula::Kind::Length))) }
                        return out;
                    }
                    Some(What::Hollow { wall, .. }) => {
                        out.push(("wall".into(), value(wall, formula::Kind::Length)));
                        return out;
                    }
                    Some(What::Repeat { many, .. }) => {
                        for (k, n) in Inner::many_numbers(many) {
                            let kind = match k { "count" | "rows" => formula::Kind::Plain, "turn" | "angle" => formula::Kind::Angle, _ => formula::Kind::Length };
                            out.push((k.into(), n.map_or_else(|| self.own_middle(step, k), |n| value(n, kind))));
                        }
                        return out;
                    }
                    Some(What::Thread { diameter, pitch, gap, length, .. }) => {
                        for (k, n) in [("diameter", diameter), ("pitch", pitch), ("gap", gap), ("length", length)] { out.push((k.into(), value(n, formula::Kind::Length))) }
                        return out;
                    }
                    _ => return out,
                };
                for s in kind.sizes() {
                    let n = sizes.iter().find(|n| n.0 == s.key).map_or(s.start, |n| value(&n.1, match s.key { "angle" => formula::Kind::Angle, "teeth" => formula::Kind::Plain, _ => formula::Kind::Length }));
                    out.push((s.key.into(), n));
                }
                // it stands where its drawing is
                if matches!(kind, Kind::Raised | Kind::Turned) { return out }
                let (x, y) = (value(&place.x, formula::Kind::Length), value(&place.y, formula::Kind::Length));
                match self.edges_of(step) {
                    Some((low, _)) => out.extend([("left".into(), x - low.0), ("front".into(), y - low.1)]),
                    None => out.extend([("x".into(), x), ("y".into(), y)]),
                }
                if *kind != Kind::Hole { out.push(("lift".into(), value(&place.lift, formula::Kind::Length))) }
                if !matches!(kind, Kind::Cylinder | Kind::Sphere | Kind::Cone | Kind::Tube | Kind::Ring | Kind::Hole) { out.push(("turn".into(), value(&place.turn[2], formula::Kind::Angle))) }
            }
            Selection::Face { face, .. } => {
                let by = match self.design.steps.last().map(|s| &s.what) { Some(What::Pull { face: f, by: Num::Value(v), .. }) if f.step == face.step && f.role == face.role && f.piece == face.piece => *v, _ => 0.0 };
                out.push(("pull".into(), by));
            }
            Selection::Feature { body, face } => {
                let r = self.state.body(body).and_then(|b| Some((b, face.find(&b.solid)?))).and_then(|(b, f)| edit::features(&b.solid).into_iter().find(|k| k.faces.contains(&f))).and_then(|k| k.radius);
                if let Some(r) = r { out.push(("diameter".into(), snap(2.0 * r, 1e-3))) }
            }
            Selection::Body(body) => {
                let last = self.design.steps.last().and_then(|s| match &s.what { What::Move { body: b, by: [Num::Value(x), Num::Value(y), Num::Value(z)], turn: [_, _, Num::Value(t)] } if *b == body => Some([*x, *y, *z, *t]), _ => None }).unwrap_or([0.0; 4]);
                out.extend(["by_x", "by_y", "by_z", "turn"].iter().zip(last).map(|(k, v)| (k.to_string(), v)));
            }
            Selection::None => {}
        }
        out
    }
    /// The box of the face a shape stands on, in the coordinates of its plane.
    fn edges_of(&self, step: u32) -> Option<((f64, f64), (f64, f64))> {
        let What::Shape { place, .. } = &self.design.step(step)?.what else { return None };
        let r = place.on?;
        let (solid, face) = self.state.bodies.iter().find_map(|b| Some((&b.solid, r.find(&b.solid)?)))?;
        outline(solid, face, &self.plane_of(step)?)
    }

    /// What was typed, read in the unit that is seen, and how it is kept: a formula says that unit when the design has another one.
    fn typed(&self, f: &Formula, typed: &str, kind: formula::Kind, names: &std::collections::HashMap<String, Result<formula::Quantity, Text>>) -> Result<(f64, Num), Text> {
        let (seen, own) = (if self.inches() { formula::Unit::Inch } else { formula::Unit::Millimeter }, self.design.unit());
        let of = |n: &str| names.get(n)?.as_ref().ok().copied();
        // (3 in are 76.2 mm and not 76.19999999999999)
        let v = (f.compute(seen, of).map_err(|p| p.text)?.to(kind, seen)? * 1e9).round() / 1e9;
        if f.names().next().is_none() { return Ok((v, v.into())) }
        if kind != formula::Kind::Length { return Ok((v, Num::Formula { f: typed.trim().into() })) }
        let f = Formula::typed_in(typed, seen, own, of).ok_or_else(|| Text::new("Write the unit behind each length, for example \"%1%\".").with(if self.inches() { "1 in" } else { "1 mm" }))?;
        Ok((v, Num::Formula { f }))
    }
    /// Lengths are seen in inches. That is a matter of the screens: the design does not change with it.
    pub(crate) fn inches(&self) -> bool {
        // lessons speak of millimeters
        if self.aside.is_some() { return false }
        self.seen_in.unwrap_or(self.design.inches)
    }

    fn set(&mut self, key: &str, typed: &str) -> Result<(), Text> {
        if self.pen.is_some() { return self.pen_set(key, typed) }
        let angle = matches!(key, "turn" | "angle");
        let kind = if angle { formula::Kind::Angle } else if matches!(key, "count" | "rows" | "teeth") { formula::Kind::Plain } else { formula::Kind::Length };
        let parsed = Formula::parse(typed).map_err(|p| p.text)?;
        let names = self.design.values();
        let (v, mut num) = self.typed(&parsed, typed, kind, &names)?;
        match self.selection {
            Selection::Shape(step) => {
                if matches!(self.dressed(), Some((_, What::Repeat { .. }))) { self.set_many(step, key, num); return Ok(()) }
                if self.dressed().is_some() {
                    if !(0.0..=1000.0).contains(&v) || (v < LEAST_SIZE && !matches!(key, "other" | "gap" | "length")) {
                        return Err(Text::new("%1% has to be between %2% and %3%.").with(if key == "wall" { "The wall" } else { "The size" }).with_length(LEAST_SIZE).with_length(1000.0));
                    }
                    self.changing(|d| { d.change(step, |w| set_dress(w, key, num)); });
                    return Ok(());
                }
                let edges = self.edges_of(step);
                if let Some(What::Shape { kind, .. }) = self.design.step(step).map(|s| &s.what) && let Some(s) = kind.sizes().iter().find(|s| s.key == key) && !(s.least..=s.most).contains(&v) {
                    return Err(Text::new("%1% has to be between %2% and %3%.").with(s.name).with_length(s.least).with_length(s.most));
                }
                if matches!(key, "left" | "front") { num = v.into() }
                self.changing(|d| { d.change(step, |w| if let What::Shape { sizes, place, .. } = w {
                    match (key, edges) {
                        ("left", Some((low, _))) => place.x = snap(low.0 + v, 1e-4).into(),
                        ("front", Some((low, _))) => place.y = snap(low.1 + v, 1e-4).into(),
                        ("x", _) => place.x = num,
                        ("y", _) => place.y = num,
                        ("lift", _) => place.lift = num,
                        ("turn", _) => place.turn[2] = num,
                        _ => set_size(sizes, key, num),
                    }
                }); });
            }
            Selection::Face { body, face } if key == "pull" => {
                let same = self.design.steps.last().filter(|s| matches!(&s.what, What::Pull { face: f, .. } if f.step == face.step && f.role == face.role && f.piece == face.piece)).map(|s| s.id);
                self.changing(|d| match same {
                    Some(id) => { d.change(id, |w| if let What::Pull { by, .. } = w { *by = num }); }
                    None => { d.add(What::Pull { body, face, by: num }); }
                });
            }
            Selection::Feature { body, face } if key == "diameter" => self.changing(|d| { d.add(What::Resize { body, face, diameter: num }); }),
            Selection::Body(body) => {
                let same = self.design.steps.last().filter(|s| matches!(&s.what, What::Move { body: b, .. } if *b == body)).map(|s| s.id);
                self.changing(|d| {
                    let zero = || [0.0.into(), 0.0.into(), 0.0.into()];
                    let id = same.unwrap_or_else(|| d.add(What::Move { body, by: zero(), turn: zero() }));
                    d.change(id, |w| if let What::Move { by, turn, .. } = w {
                        match key { "by_x" => by[0] = num, "by_y" => by[1] = num, "by_z" => by[2] = num, _ => turn[2] = num }
                    });
                });
            }
            _ => {}
        }
        Ok(())
    }

    fn act(&mut self, what: &str) {
        if what == "closed" && self.armed == Some(Armed::Dress(Dress::Hollow)) {
            return self.hollow_closed();
        }
        if self.desk_act(what) || self.pen_act(what) || self.dress_act(what) || self.screw_act(what) || self.again_act(what) {
            return;
        }
        match (what, self.selection) {
            ("remove", Selection::Shape(id)) => {
                // a part of its own takes what was built on it along; the notes say so, and undo brings it back
                self.changing(|d| d.remove(id));
                self.selection = Selection::None;
            }
            ("remove", Selection::Feature { body, face }) => {
                self.changing(|d| { d.add(What::Remove { body, face }); });
                self.selection = Selection::None;
            }
            ("remove", Selection::Body(body)) => {
                self.changing(|d| { d.add(What::Delete { body }); });
                self.selection = Selection::None;
            }
            ("copy", Selection::Shape(id)) => {
                let Some(mut new) = self.design.step(id).map(|s| s.what.clone()) else { return };
                let step = self.state.shape(id).map_or(10.0, |s| s.1.bounds().size().x) + 5.0;
                if let (What::Shape { place, .. }, Some((x, _))) = (&mut new, self.spot_of(id)) { place.x = snap(x + step, 0.5).into() }
                let mut made = 0;
                self.changing(|d| made = d.add(new));
                self.selection = Selection::Shape(made);
            }
            ("part", Selection::Shape(id)) => if let Some(b) = self.owner(id) { self.select(Selection::Body(b)) },
            ("part", Selection::Face { body, .. } | Selection::Feature { body, .. }) => self.select(Selection::Body(body)),
            ("flatten", s) => if let Some(body) = self.body_of(&s) { self.changing(|d| { d.add(What::Flatten { body, height: 0.5.into() }); }) },
            ("inches", _) => if let Some(body) = self.perhaps_inches() {
                // it grows to all sides from its foot: beside other parts it moves away from them
                let more = self.state.body(body).filter(|_| self.state.bodies.len() > 1).map_or(0.0, |b| (b.solid.bounds().size().x * 24.4 / 2.0).ceil());
                self.changing(|d| {
                    d.add(What::Scale { body, by: 25.4.into() });
                    if more > 0.0 { d.add(What::Move { body, by: [more.into(), 0.0.into(), 0.0.into()], turn: [0.0.into(), 0.0.into(), 0.0.into()] }); }
                });
            },
            ("deselect", _) => self.select(Selection::None),
            _ => {}
        }
    }

    fn opened(&mut self, r: solidkit::Result<Opened>, raw: Raw, step: u32, source: Source, part: Option<(String, u32)>) {
        match r {
            Ok(o) => {
                // stands on the ground in the middle; the plate puts it back where it was by itself
                // beside what is there already, where it can be seen
                let beside = (!self.state.bodies.is_empty() && part.is_none()).then(|| {
                    let (all, own) = (self.state.bodies.iter().skip(1).fold(self.state.bodies[0].solid.bounds(), |a, b| a.union(b.solid.bounds())), o.solid.bounds());
                    [(all.max.x + 5.0 - own.min.x).ceil().into(), (all.center().y - own.center().y).round().into(), 0.0.into()]
                });
                let models = Arc::make_mut(&mut self.store.models);
                let model = models.keys().max().map_or(1, |m| m + 1);
                models.insert(model, Model { raw: Some(raw.into()), ..o.solid.into() });
                let mut id = 0;
                // opened on an empty page after another design: going back leads there, not to the empty page
                // (and all parts of an object come in one step)
                let more = part.is_some() && !self.design.steps.is_empty();
                let at_once = more || self.design.steps.is_empty() && self.undo.last().is_some_and(|p| p.link != self.link);
                let (name, key) = part.unwrap_or_default();
                self.changing(|d| {
                    d.next = d.next.max(step);
                    id = d.add(What::Open { model, name, key });
                    if let Some(by) = beside.clone() { d.add(What::Move { body: id, by, turn: [0.0.into(), 0.0.into(), 0.0.into()] }); }
                    if d.title.is_empty() { d.title = plain_name(&source.name).into() }
                    d.source = source;
                });
                if at_once {
                    self.undo.pop();
                }
                self.report = Some(match self.report.take().filter(|_| more) { Some(r) => r.and(in_words(&o.report)), None => in_words(&o.report) });
                self.selection = if beside.is_some() { Selection::Body(id) } else { Selection::None };
            }
            Err(e) if e.kind == ErrorKind::NotPossible => self.message = Some(Text::new("The surfaces of this model cross in too many places. It can be printed as it is, but not edited.")),
            Err(e) => self.message = Some(said(&e, NOT_OPENED)),
        }
    }

    fn handles(&self) -> Vec<Handle> {
        let h = |id: &str, at: Vec3, dir: Vec3| Handle { id: id.into(), at: p3(at), dir: p3(dir) };
        match self.selection {
            Selection::Shape(id) if matches!(self.dressed(), Some((_, What::Repeat { .. }))) => self.row_arrow(id).map(|(_, at, dir)| vec![h("size", at, dir)]).unwrap_or_default(),
            Selection::Shape(id) if matches!(self.dressed(), Some((_, What::Blend { .. }))) => self.state.extra(id).filter(|x| x.out != Vec3::ZERO).map(|x| vec![h("size", x.at, x.out)]).unwrap_or_default(),
            Selection::Shape(id) => {
                let (Some(What::Shape { kind, how, .. }), Some((f, tool))) = (self.design.step(id).map(|s| &s.what), self.state.shape(id)) else { return Vec::new() };
                let n = self.numbers();
                let g = |k: &str| n.iter().find(|v| v.0 == k).map_or(0.0, |v| v.1);
                let cuts = *how == How::Cuts;
                let side = |z: f64| if cuts { -z } else { z };
                let at = |x: f64, y: f64, z: f64| f.to_world(vec3(x, y, z));
                let up = if cuts { f.z * -1.0 } else { f.z };
                let (w, d, high, r) = (g("width") / 2.0, g("depth") / 2.0, g("height"), g("diameter") / 2.0);
                match kind {
                    Kind::Box | Kind::Slot | Kind::Wedge => vec![h("height", at(0.0, 0.0, side(high)), up), h("width", at(w, 0.0, side(high / 2.0)), f.x), h("width", at(-w, 0.0, side(high / 2.0)), f.x * -1.0), h("depth", at(0.0, d, side(high / 2.0)), f.y), h("depth", at(0.0, -d, side(high / 2.0)), f.y * -1.0)],
                    Kind::Cylinder | Kind::Tube => vec![h("height", at(0.0, 0.0, side(high)), up), h("diameter", at(r, 0.0, side(high / 2.0)), f.x), h("diameter", at(-r, 0.0, side(high / 2.0)), f.x * -1.0)],
                    Kind::Cone => vec![h("height", at(0.0, 0.0, side(high)), up), h("diameter", at(r, 0.0, 0.0), f.x), h("diameter", at(-r, 0.0, 0.0), f.x * -1.0)],
                    Kind::Sphere => vec![h("diameter", at(r, 0.0, if cuts { 0.0 } else { r }), f.x), h("diameter", at(-r, 0.0, if cuts { 0.0 } else { r }), f.x * -1.0)],
                    Kind::Ring => vec![h("diameter", at(r, 0.0, side(g("thickness") / 2.0)), f.x), h("diameter", at(-r, 0.0, side(g("thickness") / 2.0)), f.x * -1.0)],
                    Kind::Text => vec![h("height", at(0.0, 0.0, side(high)), up)],
                    Kind::Raised => { let (low, high_) = span(&tool, &f); vec![h("height", at((low.x + high_.x) / 2.0, (low.y + high_.y) / 2.0, side(high)), up)] }
                    Kind::Turned => Vec::new(),
                    Kind::Gear => vec![h("height", at(0.0, 0.0, side(high)), up)],
                    Kind::Bolt | Kind::Nut => { let b = kind_height(*kind, &g); vec![h("height", at(0.0, 0.0, side(b)), up)] }
                    Kind::Cap => vec![h("deep", at(0.0, 0.0, side(g("deep") + g("wall"))), up)],
                    Kind::Hole => {
                        let mut v = vec![h("diameter", at(r, 0.0, 0.0), f.x), h("diameter", at(-r, 0.0, 0.0), f.x * -1.0)];
                        if g("deep") > 0.0 { v.push(h("deep", at(0.0, 0.0, -g("deep")), f.z * -1.0)) }
                        v
                    }
                }
            }
            Selection::Face { body, face } => self.state.body(body).and_then(|b| Some((&b.solid, face.find(&b.solid)?))).and_then(|(s, f)| match s.faces()[f as usize].surface {
                Surface::Plane { normal, .. } => Some(vec![h("pull", middle(s, f), normal)]),
                _ => None,
            }).unwrap_or_default(),
            Selection::Feature { body, face } => self.state.body(body).and_then(|b| {
                let f = face.find(&b.solid)?;
                let k = edit::features(&b.solid).into_iter().find(|k| k.faces.contains(&f))?;
                let ((at, dir), r) = (k.axis?, k.radius?);
                let side = Frame::with_x(at, dir, Vec3::X).x;
                Some(vec![h("diameter", at + side * r, side), h("diameter", at - side * r, side * -1.0)])
            }).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn marks(&self) -> Vec<Mark> {
        if self.pen.is_some() { return self.pen_marks() }
        let Selection::Shape(id) = self.selection else { return Vec::new() };
        if let (Some((_, What::Blend { bevel, .. })), Some(x)) = (self.dressed(), self.state.extra(id)) {
            let v = self.numbers().first().map_or(0.0, |v| v.1);
            let at = p3(x.at);
            return vec![Mark { key: "size".into(), name: if *bevel { "Size" } else { "Radius" }, value: self.said(v), lead: if *bevel { "" } else { "R" }, a: at, b: at, from_a: at, from_b: at, side: None }];
        }
        if let Some((a, b, _)) = self.row_arrow(id) {
            let v = self.numbers().iter().find(|n| n.0 == "size").map_or(0.0, |n| n.1);
            return vec![Mark { key: "size".into(), name: "Distance", value: self.said(v), lead: "", a: p3(a), b: p3(b), from_a: p3(a), from_b: p3(b), side: None }];
        }
        let (Some(What::Shape { kind, how, .. }), Some((f, tool))) = (self.design.step(id).map(|s| &s.what), self.state.shape(id)) else { return Vec::new() };
        let n = self.numbers();
        let g = |k: &str| n.iter().find(|v| v.0 == k).map_or(0.0, |v| v.1);
        let out = (tool.bounds().size().largest() * 0.18).clamp(3.0, 24.0);
        let cuts = *how == How::Cuts;
        let mut marks = Vec::new();
        let mut add = |key: &str, lead: &'static str, a: [f64; 3], b: [f64; 3], off: [f64; 3]| {
            let w = |p: [f64; 3]| f.to_world(v3(p));
            let o = f.to_world(v3(off)) - f.origin;
            let name = kind.sizes().iter().find(|s| s.key == key).map_or("", |s| s.name);
            let side = solidkit::Vec3 { z: 0.0, ..v3(off) };
            let side = (side.length() > 0.0).then(|| p3(f.to_world(side) - f.origin));
            marks.push(Mark { key: key.into(), name, value: self.said(g(key)), lead, side, a: p3(w(a) + o), b: p3(w(b) + o), from_a: p3(w(a)), from_b: p3(w(b)) });
        };
        let (w, d, r) = (g("width") / 2.0, g("depth") / 2.0, g("diameter") / 2.0);
        let z = if cuts { -g("height") } else { g("height") };
        match kind {
            Kind::Box | Kind::Slot | Kind::Wedge => {
                for s in [-1.0, 1.0] {
                    add("width", "", [-w, s * d, 0.0], [w, s * d, 0.0], [0.0, s * out, 0.0]);
                    add("depth", "", [-s * w, -d, 0.0], [-s * w, d, 0.0], [-s * out, 0.0, 0.0]);
                    add("height", "", [s * w, -d, 0.0], [s * w, -d, z], [s * out, 0.0, 0.0]);
                    add("height", "", [s * w, d, 0.0], [s * w, d, z], [s * out, 0.0, 0.0]);
                }
            }
            Kind::Cylinder | Kind::Tube | Kind::Cone => {
                for s in [-1.0, 1.0] {
                    add("diameter", "Ø", [-r, 0.0, 0.0], [r, 0.0, 0.0], [0.0, s * (r + out), 0.0]);
                    add("height", "", [s * r, 0.0, 0.0], [s * r, 0.0, z], [s * out, 0.0, 0.0]);
                }
            }
            Kind::Raised => {
                let (low, high) = span(&tool, &f);
                for (x, s) in [(low.x, -1.0), (high.x, 1.0)] { for y in [low.y, high.y] { add("height", "", [x, y, 0.0], [x, y, z], [s * out, 0.0, 0.0]) } }
            }
            Kind::Turned => {}
            Kind::Gear => { let x = tool.bounds().size().x / 2.0; for s in [-1.0, 1.0] { add("height", "", [s * x, 0.0, 0.0], [s * x, 0.0, z], [s * out, 0.0, 0.0]) } }
            Kind::Bolt | Kind::Nut | Kind::Cap => {
                let low = match kind { Kind::Bolt => crate::thread::head_height(2.0 * r), Kind::Cap => g("wall"), _ => 0.0 };
                let (key, x) = (if *kind == Kind::Cap { "deep" } else { "height" }, tool.bounds().size().x / 2.0);
                let x = if *kind == Kind::Bolt { r } else { x };
                for s in [-1.0, 1.0] { add(key, "", [s * x, 0.0, low], [s * x, 0.0, low + g(key)], [s * out, 0.0, 0.0]) }
            }
            Kind::Sphere | Kind::Ring | Kind::Hole => for s in [-1.0, 1.0] { add("diameter", "Ø", [-r, 0.0, 0.0], [r, 0.0, 0.0], [0.0, s * (r + out), 0.0]) },
            Kind::Text => {
                let b = tool.positions().iter().map(|p| f.to_local(*p)).fold((f64::MAX, f64::MAX, f64::MIN), |m, p| (m.0.min(p.x), m.1.min(p.y), m.2.max(p.x)));
                let l = g("letters");
                add("letters", "", [b.2, -l / 2.0, 0.0], [b.2, l / 2.0, 0.0], [out, 0.0, 0.0]);
            }
        }
        if let (Some((low, _)), Some(p), Some((x, y))) = (self.edges_of(id), self.plane_of(id), self.spot_of(id)) {
            let z = p.to_local(f.origin).z;
            let at = |x: f64, y: f64| p3(p.to_world(vec3(x, y, z)));
            let mut dist = |key: &str, name, a: P3, b: P3| marks.push(Mark { key: key.into(), name, value: self.said(g(key)), lead: "", a, b, from_a: a, from_b: b, side: None });
            if g("left") > 0.5 { dist("left", "From the left edge", at(low.0, y), at(x, y)) }
            if g("front") > 0.5 { dist("front", "From the front edge", at(x, low.1), at(x, y)) }
        }
        marks
    }

    /// An opened model so small that its file may have been in inches: files of triangles don't say their unit.
    fn perhaps_inches(&self) -> Option<u32> {
        let steps = &self.design.steps;
        let body = match self.selection {
            Selection::None if steps.len() == 1 => steps[0].id,
            Selection::Body(b) if !steps.iter().any(|s| matches!(s.what, What::Scale { body, .. } if body == b)) => b,
            _ => return None,
        };
        let b = self.state.body(body).filter(|_| steps.iter().any(|s| s.id == body && matches!(s.what, What::Open { .. })))?;
        (b.solid.bounds().size().largest() < 10.0).then_some(b.id)
    }

    /// A length in the unit of the design.
    fn said(&self, mm: f64) -> String {
        number(if self.inches() { mm / 25.4 } else { mm })
    }

    fn values(&self) -> Vec<Value> {
        let upright = matches!(self.selection, Selection::Shape(id) if self.plane_of(id).is_some_and(|f| f.z.z.abs() < 0.5));
        let formula_of = |key: &str| match self.selection {
            Selection::Shape(id) => self.design.step(id).and_then(|s| match &s.what {
                What::Shape { sizes, place, .. } => match key { "x" => Some(&place.x), "y" => Some(&place.y), "lift" => Some(&place.lift), "turn" => Some(&place.turn[2]), _ => sizes.iter().find(|s| s.0 == key).map(|s| &s.1) },
                What::Blend { size, other, .. } => Some(if key == "other" { other } else { size }),
                What::Hollow { wall, .. } => Some(wall),
                What::Repeat { many, .. } => Inner::many_numbers(many).into_iter().find(|n| n.0 == key).and_then(|n| n.1),
                What::Thread { diameter, pitch, gap, length, .. } => Some(match key { "diameter" => diameter, "pitch" => pitch, "length" => length, _ => gap }),
                _ => None,
            }).and_then(|n| match n { Num::Formula { f } => Some(f.clone()), Num::Value(_) => None }),
            _ => None,
        };
        if self.pen.is_some() { return self.pen_values() }
        let kind = match self.selection { Selection::Shape(id) => self.design.step(id).and_then(|s| match &s.what { What::Shape { kind, .. } => Some(*kind), _ => None }), _ => None };
        let on_face = matches!(self.selection, Selection::Shape(id) if self.design.step(id).is_some_and(|s| matches!(&s.what, What::Shape { place, .. } if place.on.is_some())));
        let plain = !self.named_thread();
        self.numbers().into_iter().filter(|(key, _)| plain || !matches!(key.as_str(), "diameter" | "pitch")).map(|(key, v)| {
            let name = kind.and_then(|k| k.sizes().iter().find(|s| s.key == key)).map(|s| s.name).unwrap_or(match key.as_str() {
                "left" => "From the left edge",
                "front" if upright => "From the lower edge",
                "front" => "From the front edge",
                "x" => "To the right",
                "y" => "To the back",
                "lift" if on_face => "Above the face",
                "lift" => "Above the ground",
                "turn" if matches!(self.dressed(), Some((_, What::Repeat { .. }))) => "Direction (0: to the right)",
                "turn" => "Turned by",
                "pull" => "Moved by",
                "by_x" => "To the right",
                "by_y" => "To the back",
                "by_z" => "Up",
                "wall" => "Wall thickness",
                "pitch" => "Pitch",
                "gap" => "Gap",
                "count" => "How many",
                "rows" => "Rows",
                "apart" => "Distance of the rows",
                "size" if matches!(self.dressed(), Some((_, What::Repeat { .. }))) => "Distance",
                "angle" if matches!(self.dressed(), Some((_, What::Repeat { .. }))) => "Over an angle of",
                "cx" => "Middle, to the right",
                "cy" => "Middle, to the back",
                "at" => "Mirrored at",
                "length" => "Length (0: all of it)",
                "size" if matches!(self.dressed(), Some((_, What::Blend { bevel: false, .. }))) => "Radius",
                "size" => "Size",
                "other" => "On the other side (0: the same)",
                _ => "Diameter",
            });
            let (turn, plain) = (matches!(key.as_str(), "turn" | "angle"), matches!(key.as_str(), "count" | "rows" | "teeth"));
            Value { name, value: if turn || plain { number(v) } else { self.said(v) }, unit: if plain { "" } else if turn { "°" } else if self.inches() { "in" } else { "mm" }, formula: formula_of(&key), key }
        }).collect()
    }

    /// The marked places go along with the model they are on.
    fn where_it_is(&self, mut r: ShownReport) -> ShownReport {
        if r.places.is_empty() { return r }
        let id = self.design.steps.iter().rev().find(|s| matches!(s.what, What::Open { .. })).map(|s| s.id);
        let Some(t) = id.and_then(|id| self.state.moved.get(&id)) else { r.places.clear(); return r };
        for [a, b] in &mut r.places {
            let c = (0..8).map(|k| t.point(vec3(if k & 1 == 0 { a[0] } else { b[0] }, if k & 2 == 0 { a[1] } else { b[1] }, if k & 4 == 0 { a[2] } else { b[2] })));
            let (l, h) = c.fold((vec3(f64::MAX, f64::MAX, f64::MAX), vec3(f64::MIN, f64::MIN, f64::MIN)), |(l, h), p| (vec3(l.x.min(p.x), l.y.min(p.y), l.z.min(p.z)), vec3(h.x.max(p.x), h.y.max(p.y), h.z.max(p.z))));
            (*a, *b) = (p3(l), p3(h));
        }
        r
    }

    fn shown(&self) -> Shown {
        let (selected, name, kind, text, how) = match self.selection {
            Selection::None => ("none", String::new(), None, None, None),
            Selection::Shape(id) => match self.design.step(id).map(|s| &s.what) {
                Some(What::Shape { kind, text, how, .. }) => ("shape", kind.title().into(), serde_json::to_value(kind).ok().and_then(|v| v.as_str().map(str::to_string)), (*kind == Kind::Text).then(|| text.clone()), (*kind != Kind::Hole && (self.state.bodies.len() > 1 || *how != How::New)).then_some(*how)),
                Some(w @ What::Blend { bevel, .. }) => ("shape", title(w), Some(if *bevel { "bevel" } else { "round" }.into()), None, None),
                Some(w @ What::Hollow { .. }) => ("shape", title(w), Some("hollow".into()), None, None),
                Some(w @ What::Thread { .. }) => ("shape", title(w), Some("thread".into()), None, None),
                Some(w @ What::Repeat { .. }) => ("shape", title(w), Some("repeat".into()), None, None),
                Some(w @ What::Mirror { .. }) => ("shape", title(w), Some("mirror".into()), None, None),
                _ => ("none", String::new(), None, None, None),
            },
            Selection::Face { .. } => ("face", "Face".into(), None, None, None),
            Selection::Feature { body, face } => {
                let k = self.state.body(body).and_then(|b| { let f = face.find(&b.solid)?; edit::features(&b.solid).into_iter().find(|k| k.faces.contains(&f)) }).map(|k| k.kind);
                ("feature", match k { Some(edit::FeatureKind::ThroughHole | edit::FeatureKind::BlindHole) => "Hole", Some(edit::FeatureKind::Pin) => "Pin", Some(edit::FeatureKind::Raised) => "Raised part", _ => "Pocket" }.into(), None, None, None)
            }
            Selection::Body(_) => ("body", "Part".into(), None, None, None),
        };
        let actions: Vec<&'static str> = match self.selection {
            Selection::None if self.perhaps_inches().is_some() => vec!["inches"],
            Selection::None => vec![],
            Selection::Shape(_) if matches!(self.dressed(), Some((_, What::Repeat { .. }))) => vec!["repeat", "mirror", "part", "remove"],
            Selection::Shape(id) if self.dressed().is_some() && self.first_of(id).is_some() => vec!["repeat", "mirror", "part", "remove"],
            Selection::Shape(_) if self.dressed().is_some() => vec!["part", "remove"],
            Selection::Shape(id) if self.drawing_of(id).is_some() => vec!["drawing", "repeat", "mirror", "part", "remove"],
            Selection::Shape(_) => vec!["copy", "repeat", "mirror", "part", "remove"],
            Selection::Face { .. } => vec!["part"],
            Selection::Feature { .. } => vec!["part", "remove"],
            Selection::Body(_) if self.perhaps_inches().is_some() => vec!["inches", "combine", "flatten", "remove"],
            Selection::Body(_) => vec!["combine", "flatten", "remove"],
        };
        let mut all = solidkit::Box3::of([]);
        for b in &self.state.bodies { all = all.union(b.solid.bounds()) }
        let there = !self.state.bodies.is_empty();
        // what "show all" shows: the parts, and drawings that are to be seen
        let seen = self.drawings_box().union(all).union(self.coming.unwrap_or(solidkit::Box3::EMPTY));
        let to_see = !seen.is_empty();
        let spot = match self.selection {
            Selection::None => None,
            Selection::Shape(id) if self.dressed().is_some() => self.state.extra(id).filter(|x| x.out != Vec3::ZERO).map(|x| x.at).or_else(|| self.owner(id).and_then(|b| self.state.body(b)).map(|b| { let b = b.solid.bounds(); vec3(b.center().x, b.center().y, b.max.z) })),
            Selection::Shape(id) => self.state.shape(id).map(|s| { let b = s.1.bounds(); vec3(b.center().x, b.center().y, b.max.z) }),
            Selection::Face { body, face } | Selection::Feature { body, face } => self.state.body(body).and_then(|b| Some(b.solid.faces()[face.find(&b.solid)? as usize].center)),
            Selection::Body(b) => self.state.body(b).map(|b| { let b = b.solid.bounds(); vec3(b.center().x, b.center().y, b.max.z) }),
        };
        let own_note = match self.selection { Selection::Shape(id) => self.state.note(id), _ => None };
        let hint = match &self.armed {
            Some(Armed::Shape(Kind::Hole)) => Some(Text::new("Touch the face the hole goes into.")),
            Some(Armed::Shape(k)) => Some(Text::new("Touch where the %1% goes: a flat face, or the ground.").with(k.title().to_lowercase())),
            Some(Armed::Dress(d)) => Some(d.hint()),
            Some(Armed::Draw) => Some(Text::new("Touch the flat face to draw on, or the ground.")),
            None if self.pen.is_some() => self.pen_hint(),
            Some(Armed::Combine(_, Op::Join)) => Some(Text::new("Touch the part to join.")),
            Some(Armed::Combine(_, Op::Cut)) => Some(Text::new("Touch the part to cut away.")),
            Some(Armed::Combine(_, Op::Common)) => Some(Text::new("Touch the part to overlap with.")),
            None if self.design.steps.is_empty() && self.opening.is_none() => Some(Text::new("Start with a shape, or open a model.")),
            None if self.state.bodies.is_empty() && self.opening.is_none() && !self.loose().is_empty() => Some(Text::new("Touch the drawing to go on with it.")),
            None if self.perhaps_inches().is_some() => Some(Text::new("This model is only %1% large. Is the file in inches?").with_length(all.size().largest())),
            None if self.dressed().is_some_and(|d| matches!(d.1, What::Blend { .. })) && own_note.is_none() => Some(Text::new("Touch more edges, or pull the arrow. A rounded edge touched again is taken back.")),
            None if self.dressed().is_some_and(|d| matches!(d.1, What::Hollow { .. })) && own_note.is_none() => Some(Text::new("Touch more faces that stay open, or one again to close it.")),
            None if self.leaves_a_step() => Some(Text::new("A rounding beside this face stays where it is. Pulling the face leaves a step there.")),
            None => None,
        };
        // what went wrong with the selected thing, else the last thing that was left out
        let own = match self.selection { Selection::Shape(id) => self.state.note(id), _ => None };
        let last = self.design.steps.last().and_then(|s| self.state.note(s.id));
        let busy = self.opening.as_ref().map(|o| {
            let p = o.job.progress();
            let what = match p.stage {
                Stage::Repairing | Stage::Combining => Text::new("Repairing %1%"),
                Stage::LookingForFlatFaces | Stage::LookingForRoundFaces | Stage::Measuring | Stage::Checking => Text::new("Finding the faces of %1%"),
                _ => Text::new("Opening %1%"),
            };
            let name = if o.name.is_empty() { "the model" } else { &o.name };
            Busy { what: what.with(name), percent: (p.part.clamp(0.0, 1.0) * 100.0) as i32, can_cancel: true, opens: true }
        }).or_else(|| self.running.as_ref().filter(|r| r.1.elapsed() > SHOWN_AFTER && self.drag.is_none() && !self.looks_first()).map(|r| self.at_work(&r.0))).or_else(|| self.drawing_views());
        Shown {
            title: self.design.title.clone(),
            empty: self.design.steps.is_empty(),
            inches: self.inches(),
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            selected,
            which: { let mut h = DefaultHasher::new(); format!("{:?}", self.selection).hash(&mut h); h.finish() as u32 },
            name,
            kind,
            text,
            how,
            values: self.values(),
            handles: self.handles().into_iter().chain(self.section_arrows()).collect(),
            marks: self.marks(),
            guides: self.guides.clone(),
            section: self.shown_section(),
            actions,
            spot: spot.map(p3),
            armed: self.armed.as_ref().map(|a| match a { Armed::Shape(k) => serde_json::to_value(k).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(), Armed::Combine(..) => "combine".into(), Armed::Dress(d) => d.name().into(), Armed::Draw => "draw".into() }),
            hint,
            message: self.message.clone().or(self.lost.clone()).or_else(|| own.or(last).map(|n| n.text.clone())),
            edges: match self.dressed() { Some((_, What::Blend { edges, .. })) => edges.len(), _ => 0 },
            pen: self.shown_pen(),
            offer: self.pen_offer().or_else(|| self.offer()),
            busy,
            size: there.then(|| p3(all.size())),
            volume: self.state.bodies.iter().map(|b| b.solid.volume()).sum::<f64>() + 0.0,
            low: if to_see { p3(seen.min) } else { [0.0; 3] },
            high: if to_see { p3(seen.max) } else { [0.0; 3] },
            loose: self.loose_lines(),
            drawing: self.drawing_at_hand().is_some(),
            many: self.many,
            leaf: self.shown_leaf(),
            filament: self.about_hollowing().into_iter().chain(self.about_thread()).collect(),
            names: if self.selection == Selection::None && self.armed.is_none() && self.pen.is_none() { crate::objects::named(&self.design, self.inches()) } else { Vec::new() },
            pick: self.pick(),
            mates: self.mates(),
            again: self.again_kind(),
            parts: self.state.bodies.len(),
            steps: self.design.steps.iter().map(|s| { let n = self.state.note(s.id); ShownStep { id: s.id, name: title(&s.what), note: n.map(|n| n.text.clone()), left_out: n.is_some_and(|n| n.left_out) } }).collect(),
            source: self.design.source.clone(),
            original: self.design.steps.iter().any(|s| matches!(s.what, What::Open { model, .. } if self.store.models.get(&model).is_some_and(|m| m.raw.is_some()))),
            report: self.report.clone().map(|r| self.where_it_is(r)),
            allows: crate::source::allows(&self.design.source.license),
            compared: self.compared.as_ref().map(|c| { let v = |s: &[Solid]| s.iter().map(|s| s.volume()).sum(); ShownCompared { added: v(&c.added), removed: v(&c.removed), size: c.size.map_or([0.0; 3], |b| p3(b.size())), volume: c.volume } }),
            sheet: self.sheet,
            stage: self.stage,
            scene: self.scene_number,
            settled: self.settled(),
            looks: self.coming.is_some() || self.opening.is_none() && (self.pictured == self.wanted || self.looked == self.wanted),
            first_look: self.looks_first() && self.running.as_ref().is_some_and(|r| r.1.elapsed() > SHOWN_AFTER),
        }
    }
}

fn not_opened(name: &str) -> Text {
    Text::new("\"%1%\" was not opened, because a lesson began or ended in the meantime. Open it again.").with(if name.is_empty() { "The file" } else { name })
}

fn same(a: &[Solid; 2], b: &[Solid; 2]) -> bool {
    a[0].is_same(&b[0]) && a[1].is_same(&b[1])
}

/// "Bracket.stl" is called "Bracket".
fn plain_name(file: &str) -> &str {
    let ending = file.rfind('.').map(|i| &file[i + 1..]).unwrap_or_default().to_ascii_lowercase();
    if ["stl", "3mf", "obj", "step", "stp", "amf", "ply", "drc", "dxf", "svg"].contains(&ending.as_str()) { &file[..file.len() - ending.len() - 1] } else { file }
}

fn set_size(sizes: &mut Vec<(String, Num)>, key: &str, to: Num) {
    match sizes.iter_mut().find(|s| s.0 == key) {
        Some(s) => s.1 = to,
        None => sizes.push((key.into(), to)),
    }
}

/// How high a screw or a nut is with all it has.
fn kind_height(kind: Kind, g: &dyn Fn(&str) -> f64) -> f64 {
    if kind == Kind::Bolt { g("height") + crate::thread::head_height(g("diameter")) } else { g("height") }
}

fn title(w: &What) -> String {
    match w {
        What::Shape { kind, .. } => kind.title(),
        What::Draw { .. } => "Drawing",
        What::Open { .. } => "Opened model",
        What::Pull { .. } => "Pulled face",
        What::Resize { .. } => "New diameter",
        What::Shift { .. } => "Moved hole",
        What::Remove { .. } => "Removed",
        What::Move { .. } => "Moved part",
        What::Combine { op: Op::Join, .. } => "Joined",
        What::Combine { op: Op::Cut, .. } => "Cut away",
        What::Combine { op: Op::Common, .. } => "Overlap",
        What::Scale { .. } => "Scaled",
        What::Flatten { .. } => "Flat bottom",
        What::Blend { bevel: false, .. } => "Rounding",
        What::Blend { bevel: true, .. } => "Bevel",
        What::Hollow { .. } => "Hollow",
        What::Thread { .. } => "Screw thread",
        What::Repeat { many: Many::Mirror { .. }, .. } => "Mirrored",
        What::Repeat { .. } => "Repeated",
        What::Mirror { .. } => "Mirrored part",
        What::Delete { .. } => "Deleted part",
    }.into()
}

/// From where to where a shape reaches in the coordinates of its frame.
fn span(s: &Solid, frame: &Frame) -> (Vec3, Vec3) {
    s.positions().iter().map(|p| frame.to_local(*p)).fold((vec3(f64::MAX, f64::MAX, f64::MAX), vec3(f64::MIN, f64::MIN, f64::MIN)), |(a, b), p| (vec3(a.x.min(p.x), a.y.min(p.y), a.z.min(p.z)), vec3(b.x.max(p.x), b.y.max(p.y), b.z.max(p.z))))
}

/// The box around a flat face in the coordinates of a frame on it.
fn outline(s: &Solid, face: FaceId, frame: &Frame) -> Option<((f64, f64), (f64, f64))> {
    let (mut low, mut high) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (e, _) in s.faces().get(face as usize)?.loops.iter().flatten() {
        for c in &s.edges()[*e as usize].corners {
            let p = frame.to_local(s.positions()[*c as usize]);
            low = (low.0.min(p.x), low.1.min(p.y));
            high = (high.0.max(p.x), high.1.max(p.y));
        }
    }
    (low.0 <= high.0).then_some((low, high))
}

/// A place on the face for its handle: the center, or if that is in a hole a corner of the triangle next to it.
fn middle(s: &Solid, face: FaceId) -> Vec3 {
    let c = s.faces()[face as usize].center;
    let on = |t: &[u32; 3]| { let [a, b, d] = t.map(|i| s.positions()[i as usize]); solidkit::geom::closest_on_triangle(c, a, b, d) };
    s.triangles().iter().zip(s.face_of_triangle()).filter(|(_, f)| **f == face).map(|(t, _)| on(t)).min_by(|a, b| a.distance(c).total_cmp(&b.distance(c))).unwrap_or(c)
}

impl ShownReport {
    /// Two parts of one object.
    fn and(mut self, other: ShownReport) -> ShownReport {
        for l in other.lines { if !self.lines.contains(&l) { self.lines.push(l) } }
        self.largest_distance = self.largest_distance.max(other.largest_distance);
        self.places.extend(other.places);
        self
    }
}

/// What was done to an opened model.
fn in_words(r: &Report) -> ShownReport {
    let mut lines = Vec::new();
    match r.unit {
        open::Unit::Inch => lines.push(Text::new("The file was in inches. It is shown in its real size.")),
        open::Unit::Meter => lines.push(Text::new("The file was in meters. It is shown in its real size.")),
        _ => {}
    }
    let holes = r.count(Repair::HolesFilled);
    if holes > 0 { lines.push(Text::new("Holes in the surface closed: %1%").with(holes)) }
    let crossings = r.count(Repair::CrossingsResolved);
    if crossings > 0 { lines.push(Text::new("Shells that ran into each other were joined.")) }
    let small = r.count(Repair::ZeroTriangles) + r.count(Repair::DoubleTriangles) + r.count(Repair::Flipped) + r.count(Repair::ShellsTurned) + r.count(Repair::GapsClosed);
    if small > 0 { lines.push(Text::new("Small faults repaired: %1%").with(small)) }
    match r.kept_as_mesh {
        None => lines.push(Text::new("Flat and round faces were found. They can be pulled and resized.")),
        Some(Reason::NothingFound) => lines.push(Text::new("This model is freely shaped. It can be cut, drilled, hollowed out and joined.")),
        Some(_) => lines.push(Text::new("The faces did not fit exactly, so the model stays as it was. It can be cut, drilled and joined.")),
    }
    match r.unresolved.len() {
        0 => {}
        1 => lines.push(Text::new("At one place the surface still runs through itself by a hair. It is marked. Editing and printing work; look there in the preview.")),
        n => lines.push(Text::new("At %1% places the surface still runs through itself by a hair. They are marked. Editing and printing work; look there in the preview.").with(n)),
    }
    let mut places: Vec<_> = r.unresolved.iter().take(200).map(|b| [p3(b.min), p3(b.max)]).collect();
    // the engine counted anew and came to another answer than the file's surface: a sample, so it may be nothing
    if let Some(at) = r.doubt {
        lines.push(Text::new("At one place the opened model may differ from the file. It is marked. Compare it in the preview before you print."));
        let half = vec3(1.0, 1.0, 1.0);
        places.push([p3(at - half), p3(at + half)]);
    }
    ShownReport { lines, largest_distance: r.largest_distance, places }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_may_be_as_large_as_the_device_allows() {
        assert_eq!(allowed(None), 1_200 << 20);
        assert_eq!(allowed(Some(1 << 30)), 1_200 << 20, "as it always was, also when little is free");
        assert_eq!(allowed(Some(9 << 30)), 3 << 30);
        assert_eq!(allowed(Some(100 << 30)), 6 << 30);
        assert!(limits(1).triangles >= 4_000_000);
    }
    #[test]
    fn places_that_are_left_are_said_and_marked_where_the_model_is() {
        let b = |x: f64| solidkit::Box3::of([vec3(x, 0.0, 0.0), vec3(x + 1.0, 2.0, 3.0)]);
        let none = in_words(&Report::default());
        assert!(none.places.is_empty() && !none.lines.iter().any(|l| l.to_string().contains("runs through itself")));
        let one = in_words(&Report { unresolved: vec![b(5.0)], ..Report::default() });
        assert!(one.lines.last().unwrap().to_string().starts_with("At one place the surface"));
        let two = in_words(&Report { unresolved: vec![b(5.0), b(9.0)], ..Report::default() });
        assert!(two.lines.last().unwrap().to_string().starts_with("At 2 places the surface"));
        assert_eq!(two.places[1], [[9.0, 0.0, 0.0], [10.0, 2.0, 3.0]]);
        let doubt = in_words(&Report { doubt: Some(vec3(4.0, 5.0, 6.0)), ..Report::default() });
        assert!(doubt.lines.last().unwrap().to_string().starts_with("At one place the opened model may differ"));
        assert_eq!(doubt.places, [[[3.0, 4.0, 5.0], [5.0, 6.0, 7.0]]]);
        // an object of two parts: the places of both
        let both = one.and(doubt);
        assert_eq!(both.places.len(), 2);
        assert_eq!(both.lines.iter().filter(|l| l.to_string().starts_with("At one place")).count(), 2);
        // moved along with the model
        let s = Session::new(|| {});
        let (c, t) = crate::teach::sample().unwrap();
        s.open(c, t, Source::default(), OpenOptions::default());
        s.settle(Duration::from_secs(60));
        s.0.lock().report = Some(two);
        let id = s.design().steps[0].id;
        s.select_step(id);
        s.set("by_x", "20").unwrap();
        s.settle(Duration::from_secs(60));
        let p = s.shown().report.unwrap().places;
        assert_eq!(p[1], [[29.0, 0.0, 0.0], [30.0, 2.0, 3.0]]);
    }
}
