//! Opening meshes that were made elsewhere.

mod arrange;
mod find;
mod fit;
mod known;
mod read;
mod repair;
pub mod step;
pub(crate) mod shells;

use crate::body::{Patch, Raw, Solid};
use crate::error::{Error, Result};
use crate::geom::{Box3, Vec3, vec3};
use crate::job::{Job, Stage};
use crate::surface::Surface;
use crate::verify::{Part, Question};
pub use read::FileKind;
use repair::Soup;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Unit {
    /// Guess from the size, unless the file says it.
    #[default]
    Auto,
    Micron,
    Millimeter,
    Centimeter,
    Inch,
    Foot,
    Meter,
}

impl Unit {
    pub fn millimeters(self) -> f64 {
        match self {
            Unit::Auto | Unit::Millimeter => 1.0,
            Unit::Micron => 0.001,
            Unit::Centimeter => 10.0,
            Unit::Inch => 25.4,
            Unit::Foot => 304.8,
            Unit::Meter => 1000.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum UnitReason {
    /// Nothing speaks against millimeters.
    #[default]
    Usual,
    Asked,
    FromFile,
    /// The model would be too small to print.
    TooSmall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Repair {
    BadNumbers,
    ZeroTriangles,
    DoubleTriangles,
    Flipped,
    GapsClosed,
    SidesSplit,
    HolesFilled,
    ShellsTurned,
    CrossingsResolved,
}

/// Why a model stayed a mesh without recognized faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    NotAsked,
    NothingFound,
    /// Recognized faces would have moved the surface too far or damaged it.
    TooFarOff,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpenOptions {
    pub repair: bool,
    pub unit: Unit,
    /// How far recognition may move corners. `None`: from the accuracy of the model.
    pub tolerance: Option<f64>,
    pub find_faces: bool,
    /// Design step of the faces.
    pub step: u32,
}

impl Default for OpenOptions {
    fn default() -> Self {
        OpenOptions { repair: true, unit: Unit::Auto, tolerance: None, find_faces: true, step: 0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub unit: Unit,
    pub unit_reason: UnitReason,
    /// Kinds of repairs with their number; only those that were needed.
    pub repairs: Vec<(Repair, usize)>,
    /// Sides without a neighbor in the file.
    pub open_before: usize,
    /// Length around the largest hole that was filled, in millimeters.
    pub largest_hole: f64,
    pub pieces: usize,
    /// Share of the surface per kind of face, by `Kind as usize`.
    pub share: [f32; 8],
    /// Between the opened solid and the repaired mesh.
    pub largest_distance: f64,
    pub mean_distance: f64,
    /// Used for the recognition.
    pub tolerance: f64,
    pub kept_as_mesh: Option<Reason>,
    /// Places where the surface ran through itself and was left as it was in the file, because no better answer would have closed.
    /// The solid is closed there as well, but thinner than its tolerance or crossed by about that much.
    pub unresolved: Vec<Box3>,
    /// Rays through the file and through the solid disagree here: a piece is missing or too much.
    pub doubt: Option<Vec3>,
}

impl Report {
    fn add(&mut self, what: Repair, n: usize) {
        if n == 0 {
            return;
        }
        match self.repairs.iter_mut().find(|r| r.0 == what) {
            Some(r) => r.1 += n,
            None => self.repairs.push((what, n)),
        }
    }
    pub fn count(&self, what: Repair) -> usize {
        self.repairs.iter().find(|r| r.0 == what).map_or(0, |r| r.1)
    }
}

#[derive(Clone, Debug)]
pub struct Opened {
    pub solid: Solid,
    pub report: Report,
}

/// Opens a file from its bytes. The kind of file is seen from the content.
pub fn file_bytes(bytes: &[u8], options: &OpenOptions, job: &Job) -> Result<Opened> {
    job.stage(Stage::Reading, 0.0);
    job.check()?;
    let r = read::read(bytes, FileKind::guess(bytes), job)?;
    open(r.soup, r.unit, options, job)
}

/// Opens a list of triangles. Anything is allowed.
pub fn triangles(corners: &[[f32; 3]], triangles: &[[u32; 3]], options: &OpenOptions, job: &Job) -> Result<Opened> {
    job.triangles(triangles.len())?;
    job.room(corners.len(), 64)?;
    let pos = corners.iter().map(|p| vec3(p[0] as f64, p[1] as f64, p[2] as f64)).collect();
    open(Soup { pos, tri: triangles.to_vec(), patch: vec![0; triangles.len()] }, None, options, job)
}

/// The box around the corners that are in use and have a place.
fn used(tri: &[[u32; 3]], n: usize, at: impl Fn(usize) -> Vec3) -> Box3 {
    Box3::of(tri.iter().flatten().map(|&v| v as usize).filter(|&v| v < n).map(at).filter(|p| p.is_finite() && p.abs().largest() < 1e9))
}
/// What one is asked for, what the file says, or what fits to the size.
fn unit_for(asked: Unit, file: Option<Unit>, used: &Box3) -> (Unit, UnitReason) {
    match (asked, file) {
        (Unit::Auto, Some(u)) => (u, UnitReason::FromFile),
        (Unit::Auto, None) => match used.size().largest() {
            // Half a millimeter is no part, but half a meter is; 2 inches are more likely than 2 millimeters.
            x if x > 0.0 && x < 0.5 => (Unit::Meter, UnitReason::TooSmall),
            x if x > 0.0 && x < 2.5 => (Unit::Inch, UnitReason::TooSmall),
            _ => (Unit::Millimeter, UnitReason::Usual),
        },
        (u, _) => (u, UnitReason::Asked),
    }
}
/// The unit in which [`triangles`] would read these, for those who want to show them before.
pub fn unit_of(corners: &[[f32; 3]], triangles: &[[u32; 3]], asked: Unit) -> Unit {
    unit_for(asked, None, &used(triangles, corners.len(), |v| vec3(corners[v][0].into(), corners[v][1].into(), corners[v][2].into()))).0
}

fn open(mut s: Soup, unit: Option<Unit>, options: &OpenOptions, job: &Job) -> Result<Opened> {
    job.stage(Stage::Repairing, 0.0);
    let mut report = Report::default();
    let used = used(&s.tri, s.pos.len(), |v| s.pos[v]);
    (report.unit, report.unit_reason) = unit_for(options.unit, unit, &used);
    let by = report.unit.millimeters();
    if by != 1.0 {
        s.pos.iter_mut().for_each(|p| *p = *p * by);
    }
    let reach = used.reach() * by;
    // The numbers were rounded to 24 bits on the way.
    let grain = reach * (1.0 / 1_048_576.0);
    let patches = [Patch::new(options.step, 0, Surface::Free)];
    crate::watch::lap("");
    let (raw, before) = repair::repair(s, &patches, grain, options.repair, &mut report, job)?;
    crate::watch::lap("repair");
    finish(raw, before, grain, options, report, job)
}

/// Files have more such flakes than our own operations: this many tolerances thick, which is far below what can be printed.
pub(super) const CRUMB: f64 = 4.0;

fn without_flakes(s: Solid) -> Result<Solid> {
    let out = crate::combine::without_crumbs(s.clone(), CRUMB)?;
    // A single plate as thin as that is what the file is about.
    Ok(if out.is_empty() { s } else { out })
}

/// Rays through both: does the solid have material exactly where the surface went around? If not, a place.
fn compare(before: Part, solid: &Solid, slack: f64) -> Option<Vec3> {
    let place = Question { parts: &[before], want: &|w| w[0] > 0, slack }.place(solid.body(), &before.bounds, RAYS, RAYS);
    crate::watch::lap("compare");
    place
}
/// So many through the whole and as many through any of its triangles: what throws a shadow of 5 % is missed once in 100 times,
/// and small things are found by their triangles.
const RAYS: usize = 96;

fn finish(raw: Raw, before: Option<Soup>, grain: f64, options: &OpenOptions, mut report: Report, job: &Job) -> Result<Opened> {
    let mut solid = Solid::from_raw(raw)?;
    crate::watch::lap("finish: body");
    if solid.volume() <= solid.area() * solid.tolerance() {
        return Err(Error::new(
            crate::ErrorKind::NotPossible,
            format!("the surface encloses nothing: {} triangles, volume {}", solid.triangles().len(), solid.volume()),
        ));
    }
    // Flakes that are thinner than the tolerance: nobody can see or print them, but they can be inside out.
    if options.repair {
        solid = without_flakes(solid)?;
        crate::watch::lap("finish: flakes");
    }
    report.pieces = solid.body().shells().1;
    if let Some(s) = before {
        let bounds = Box3::of(s.pos.iter().copied());
        // Where three shells lie nearly on each other, the last attempts of the repair join corners over 100 times the grain. That
        // is less than 0.1 mm in any part that can be printed.
        // (two hundred rays along a million boxes take longer than sorting those into a tree)
        let tree = (s.tri.len() > crate::body::SMALL).then(|| crate::bvh::Bvh::new(&s.pos, &s.tri));
        report.doubt = compare(Part { pos: &s.pos, tri: &s.tri, tree: tree.as_ref(), boxes: None, bounds }, &solid, 512.0 * grain);
        job.check()?;
    }
    report.kept_as_mesh = Some(Reason::NotAsked);
    report.share[crate::Kind::Free as usize] = 1.0;
    let mesh = report.clone();
    if options.find_faces
        && let Some(s) = find::find(&solid, options.tolerance, options.step, &mut report, job)?
    {
        let s = if options.repair { without_flakes(s)? } else { s };
        if compare(Part::of(solid.body()), &s, 8.0 * report.tolerance).is_none() {
            solid = s;
        } else {
            report = Report { kept_as_mesh: Some(Reason::TooFarOff), ..mesh };
        }
    }
    // Shells were joined or crossings sorted out: does anything still run through itself? Then say where.
    if report.count(Repair::CrossingsResolved) > 0 {
        let b = solid.body();
        let all: Vec<u32> = (0..b.tri.len() as u32).collect();
        let mut boxes = std::mem::take(&mut report.unresolved);
        job.check()?;
        boxes.extend(b.running_into_or_stops(&all, job)?.iter().map(|&t| Box3::of(b.corners(t))));
        report.unresolved = shells::places(boxes, 8.0 * b.tol());
        job.check()?;
    }
    job.stage(Stage::Done, 1.0);
    Ok(Opened { solid, report })
}

/// A finished mesh with known surfaces, for example from OpenCASCADE. `faces` gives for each triangle a position in
/// `surfaces`. It has to be closed; corners may be doubled.
pub fn with_surfaces(corners: &[Vec3], triangles: &[[u32; 3]], faces: &[u32], surfaces: &[Patch], job: &Job) -> Result<Solid> {
    job.stage(Stage::Repairing, 0.0);
    job.triangles(triangles.len())?;
    if faces.len() != triangles.len()
        || surfaces.is_empty()
        || faces.iter().any(|&f| f as usize >= surfaces.len())
        || surfaces.iter().any(|s| !s.surface.is_finite())
    {
        return Err(Error::bad("faces and surfaces do not fit together"));
    }
    let s = Soup { pos: corners.to_vec(), tri: triangles.to_vec(), patch: faces.to_vec() };
    let reach = Box3::of(corners.iter().copied().filter(|p| p.is_finite())).reach();
    let (raw, _) = repair::repair(s, surfaces, reach * crate::GRAIN, true, &mut Report::default(), job)?;
    Solid::from_raw(raw)
}

#[cfg(test)]
mod tests;
