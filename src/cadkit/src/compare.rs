//! What was changed on an opened model: what is still as it came, what was added, and what was taken away, as solids.

use crate::design::{Computer, Design, State, Store, What};
use crate::text::Text;
use solidkit::{Box3, ErrorKind, Job, Solid, combine};

#[derive(Clone, Default)]
pub struct Compared {
    pub kept: Vec<Solid>,
    pub added: Vec<Solid>,
    pub removed: Vec<Solid>,
    /// the models as they came
    pub size: Option<Box3>,
    pub volume: f64,
}

/// The models of the design where they lie now, with nothing done to them: moving, turning and another unit are no change.
fn as_opened(design: &Design, store: &Store, job: &Job) -> Option<State> {
    let opened = |b: u32| design.steps.iter().any(|s| s.id == b && matches!(s.what, What::Open { .. }));
    let mut d = design.clone();
    d.steps.retain(|s| match s.what {
        What::Open { .. } => true,
        What::Move { body, .. } | What::Scale { body, .. } => opened(body),
        _ => false,
    });
    Computer::default().compute(&d, store, job)
}

/// None when the job was canceled.
pub fn compare(design: &Design, now: &State, store: &Store, job: &Job) -> Option<Result<Compared, Text>> {
    let before = as_opened(design, store, job)?;
    if before.bodies.is_empty() {
        return Some(Err(Text::new("There is no opened model to compare with.")));
    }
    let mut c = Compared::default();
    for b in &before.bodies {
        c.size = Some(c.size.map_or(b.solid.bounds(), |s| s.union(b.solid.bounds())));
        c.volume += b.solid.volume();
    }
    let same = |a: &Solid, b: &Solid| a.fingerprint() == b.fingerprint();
    // a solid without all the others; None when nothing of it is left
    let without = |a: &Solid, all: &[&Solid]| -> solidkit::Result<Option<Solid>> {
        if all.iter().any(|b| same(a, b)) {
            return Ok(None);
        }
        let tools: Vec<Solid> = all.iter().map(|s| (*s).clone()).collect();
        let s = combine::cut_all(a, &tools, job)?.solid;
        Ok((!s.is_empty()).then_some(s))
    };
    let old: Vec<&Solid> = before.bodies.iter().map(|b| &b.solid).collect();
    let new: Vec<&Solid> = now.bodies.iter().map(|b| &b.solid).collect();
    let mut work = || -> solidkit::Result<()> {
        for n in &new {
            c.added.extend(without(n, &old)?);
            for o in &old {
                if same(n, o) {
                    c.kept.push((*n).clone());
                } else if n.bounds().touches(&o.bounds()) {
                    let k = combine::common(n, o, job)?.solid;
                    if !k.is_empty() { c.kept.push(k) }
                }
            }
        }
        for o in &old {
            c.removed.extend(without(o, &new)?);
        }
        Ok(())
    };
    match work() {
        Ok(()) => Some(Ok(c)),
        Err(e) if e.kind == ErrorKind::Canceled => None,
        Err(_) => Some(Err(Text::new("The difference can't be shown for this model."))),
    }
}
