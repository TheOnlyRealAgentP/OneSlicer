//! Lessons in the design tool. A lesson works on a design of its own; the user's is set aside and comes back untouched.

use crate::session::Session;
use crate::text::Text;
use lessons::{Lesson, Player};
use serde_json::{Value, json};
use solidkit::make::{Detail, Hole, cuboid, cylinder, hole};
use solidkit::{Job, combine, vec3};
use std::path::PathBuf;
use std::time::Duration;

pub const EASY: &str = include_str!("../lessons/easy.json");

pub fn all() -> Vec<Lesson> {
    lessons::read(EASY).unwrap_or_default()
}

/// The corners and triangles of a model.
pub type Triangles = (Vec<[f32; 3]>, Vec<[u32; 3]>);

/// A bracket as it could come from a model site: only triangles.
pub fn sample() -> Option<Triangles> {
    let job = Job::new();
    let d = Detail::NORMAL;
    let plate = cuboid(vec3(75.0, 50.0, 8.0), 0).ok()?.moved(vec3(-37.5, -25.0, 0.0)).ok()?;
    let part = combine::join(&plate, &cylinder(9.0, 14.0, d, 0).ok()?, &job).ok()?.solid;
    let drill = hole(&Hole { radius: 2.5, depth: 15.0, tip_angle: 0.0, countersink: None, counterbore: None }, 1.0, d, 0, &job).ok()?;
    let drills: Vec<_> = [(-30.0, -15.0), (30.0, -15.0), (-30.0, 15.0), (30.0, 15.0)].iter().filter_map(|(x, y)| drill.moved(vec3(*x, *y, 8.0)).ok()).collect();
    let m = combine::cut_all(&part, &drills, &job).ok()?.solid.slicer_mesh();
    Some((m.positions, m.triangles))
}

/// The running lesson and how far others were left.
#[derive(Default)]
pub struct Teacher {
    playing: Option<Player>,
    left: Vec<(String, usize)>,
    /// where that is written
    file: Option<PathBuf>,
}

impl Teacher {
    /// Remembers in this file how far the lessons are. A damaged one is as good as none.
    pub fn keep_in(&mut self, file: PathBuf) {
        if let Some(l) = std::fs::read(&file).ok().and_then(|d| serde_json::from_slice::<Vec<(String, usize)>>(&d).ok()) {
            self.left = l.into_iter().filter_map(|(id, at)| all().into_iter().find(|l| l.id == id).map(|l| (id, at.min(l.steps.len())))).collect();
        }
        self.file = Some(file);
    }
    pub fn list(&self) -> Value {
        all().iter().map(|l| json!({ "id": l.id, "title": l.title, "about": l.about, "minutes": l.minutes, "steps": l.steps.iter().map(|s| json!({ "title": s.title, "text": s.text, "target": s.target, "waits": s.until.is_some() })).collect::<Vec<_>>(), "at": self.at(&l.id) })).collect()
    }
    fn at(&self, id: &str) -> usize {
        self.left.iter().find(|l| l.0 == id).map_or(0, |l| l.1)
    }

    /// Starts a lesson, or goes on with step `at`: then the steps before it are done again by their own instructions, so
    /// that everything is there. `run` does a command of the lesson.
    pub fn start(&mut self, id: &str, at: usize, session: &Session, mut run: impl FnMut(&Value) -> Result<(), Text>) -> Result<(), Text> {
        let lesson = all().into_iter().find(|l| l.id == id).ok_or(Text::new("This lesson is not there."))?;
        if self.playing.is_none() {
            session.set_aside();
        } else {
            session.next_lesson();
        }
        // even when its stage can't be set the user's design is safe: `leave` brings it back
        let at = at.min(lesson.steps.len() - 1);
        let ready = lesson.start.iter().chain(lesson.steps[..at].iter().flat_map(|s| &s.show)).try_for_each(|c| {
            run(c)?;
            session.settle(Duration::from_secs(20));
            Ok(())
        });
        self.playing = Some(Player::new(lesson, at, &session.seen()));
        ready
    }
    /// On to the next step. One that was still waited for is skipped: then its work is done by the lesson, as when it is gone
    /// on with, because the steps after it build on it.
    pub fn next(&mut self, session: &Session, run: impl FnMut(&Value) -> Result<(), Text>) -> Result<(), Text> {
        let Some(p) = &mut self.playing else { return Ok(()) };
        let (at, last) = (p.at(), p.at() + 1 >= p.lesson.steps.len());
        if !last && p.step().is_some_and(|s| s.until.is_some()) {
            let id = p.lesson.id.clone();
            return self.start(&id, at + 1, session, run);
        }
        p.next(&session.seen());
        self.end_if_done(session);
        Ok(())
    }
    pub fn leave(&mut self, session: &Session) {
        if let Some(p) = self.playing.take() {
            let id = p.lesson.id.clone();
            self.left.retain(|l| l.0 != id);
            self.left.push((id, if p.is_done() { p.lesson.steps.len() } else { p.at() }));
            if let Some(f) = &self.file && let Ok(d) = serde_json::to_vec(&self.left) {
                let _ = std::fs::write(f, d);
            }
            session.bring_back();
        }
    }
    fn end_if_done(&mut self, session: &Session) {
        if self.playing.as_ref().is_some_and(Player::is_done) {
            self.leave(session);
        }
    }

    /// Looks at the design; what the screens show of the lesson, or null.
    pub fn see(&mut self, session: &Session) -> Value {
        if let Some(p) = &mut self.playing {
            p.see(&session.seen());
        }
        self.end_if_done(session);
        let Some(p) = &self.playing else { return Value::Null };
        let Some(s) = p.step() else { return Value::Null };
        json!({ "id": p.lesson.id, "title": p.lesson.title, "at": p.at(), "of": p.lesson.steps.len(), "name": s.title, "text": s.text, "target": s.target, "waits": s.until.is_some() })
    }
}
