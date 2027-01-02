//! A running job: cancel, progress and limits. A clone is the same job, so another thread can watch or stop it.

use crate::error::{Error, ErrorKind, Result};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::time::Duration;

/// Time that also works where the system has no clock (WebAssembly without a browser interface): there it stands still.
#[derive(Clone, Copy, Debug)]
struct Clock {
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    start: std::time::Instant,
}

impl Clock {
    fn now() -> Clock {
        Clock {
            #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
            start: std::time::Instant::now(),
        }
    }
    fn passed(&self) -> Duration {
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        return self.start.elapsed();
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        return Duration::ZERO;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Most triangles a result or an intermediate step may have.
    pub triangles: usize,
    /// Most memory one operation may ask for, in bytes. An estimate made before memory is reserved.
    pub bytes: usize,
    pub time: Option<Duration>,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { triangles: 20_000_000, bytes: 3 << 30, time: None }
    }
}

/// What a job is doing. The caller turns it into a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Stage {
    Waiting = 0,
    Reading,
    Repairing,
    LookingForFlatFaces,
    LookingForRoundFaces,
    Making,
    Combining,
    Checking,
    Measuring,
    Done,
}

const STAGES: [Stage; 10] = [
    Stage::Waiting,
    Stage::Reading,
    Stage::Repairing,
    Stage::LookingForFlatFaces,
    Stage::LookingForRoundFaces,
    Stage::Making,
    Stage::Combining,
    Stage::Checking,
    Stage::Measuring,
    Stage::Done,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub stage: Stage,
    /// 0 to 1 within the stage.
    pub part: f32,
}

#[derive(Debug)]
struct Shared {
    canceled: AtomicBool,
    stage: AtomicU32,
    part: AtomicU32,
    limits: Limits,
    clock: Clock,
    asked: AtomicUsize,
    /// For tests: cancel by itself after this many checks.
    trip: AtomicUsize,
}

#[derive(Clone, Debug)]
pub struct Job(Arc<Shared>, Way);

/// How the work is done, see [`Job::quickly`] and [`Job::first_leads`].
#[derive(Clone, Copy, Debug, Default)]
struct Way {
    quick: bool,
    first_leads: bool,
}

impl Default for Job {
    fn default() -> Self {
        Job::new()
    }
}

impl Job {
    pub fn new() -> Job {
        Job::with_limits(Limits::default())
    }
    pub fn with_limits(limits: Limits) -> Job {
        Job(Arc::new(Shared {
            canceled: AtomicBool::new(false),
            stage: AtomicU32::new(0),
            part: AtomicU32::new(0),
            limits,
            clock: Clock::now(),
            asked: AtomicUsize::new(0),
            trip: AtomicUsize::new(usize::MAX),
        }), Way::default())
    }
    /// The same job for something that is only looked at for a moment, until the real result is there: second opinions are left out (do rays find material where
    /// it has to be, does a new face lie on another one), which takes more than half of the time. What comes out is nearly always the same, but nobody has
    /// made sure of it: never keep it.
    pub fn quickly(&self) -> Job {
        Job(self.0.clone(), Way { quick: true, ..self.1 })
    }
    pub(crate) fn is_quick(&self) -> bool {
        self.1.quick
    }
    /// The same job for two solids of which the first counts as the larger one, however many triangles they have. Where faces of both lie on each other,
    /// the larger one decides whose face stays. Several tools put together can have more triangles than the part, though each of them has fewer: with
    /// this the result has the same faces as with one tool after the other.
    pub fn first_leads(&self) -> Job {
        Job(self.0.clone(), Way { first_leads: true, ..self.1 })
    }
    pub(crate) fn first_is_larger(&self) -> bool {
        self.1.first_leads
    }
    pub fn cancel(&self) {
        self.0.canceled.store(true, Relaxed);
    }
    pub fn is_canceled(&self) -> bool {
        self.0.canceled.load(Relaxed)
    }
    pub fn progress(&self) -> Progress {
        let s = self.0.stage.load(Relaxed) as usize;
        Progress { stage: STAGES[s.min(STAGES.len() - 1)], part: f32::from_bits(self.0.part.load(Relaxed)) }
    }
    pub fn limits(&self) -> Limits {
        self.0.limits
    }
    /// Test helper: the job cancels itself at the n-th check, so that every place that can stop is tried.
    #[doc(hidden)]
    pub fn cancel_after_checks(&self, n: usize) {
        self.0.trip.store(n, Relaxed);
    }
    #[doc(hidden)]
    pub fn checks(&self) -> usize {
        self.0.asked.load(Relaxed)
    }

    pub(crate) fn stage(&self, stage: Stage, part: f32) {
        self.0.stage.store(stage as u32, Relaxed);
        self.0.part.store(part.clamp(0.0, 1.0).to_bits(), Relaxed);
    }
    /// Call this about every millisecond of work.
    #[inline]
    #[cfg_attr(feature = "watch", track_caller)]
    pub(crate) fn check(&self) -> Result<()> {
        #[cfg(feature = "watch")]
        crate::watch::asked();
        let n = self.0.asked.fetch_add(1, Relaxed);
        if n >= self.0.trip.load(Relaxed) {
            self.cancel();
        }
        if self.is_canceled() {
            return Err(Error::new(ErrorKind::Canceled, "canceled"));
        }
        if let Some(t) = self.0.limits.time
            && self.0.clock.passed() > t
        {
            return Err(Error::new(ErrorKind::TimeUp, format!("longer than {t:?}")));
        }
        Ok(())
    }
    /// Before memory for `count` things of `size` bytes is reserved.
    pub(crate) fn room(&self, count: usize, size: usize) -> Result<()> {
        match count.checked_mul(size) {
            Some(b) if b <= self.0.limits.bytes => Ok(()),
            _ => Err(Error::new(ErrorKind::TooLarge, format!("{count} x {size} bytes, allowed are {}", self.0.limits.bytes))),
        }
    }
    pub(crate) fn triangles(&self, count: usize) -> Result<()> {
        // Halfedge numbers are 32 bit with one bit to spare.
        let most = self.0.limits.triangles.min((1 << 31) / 3 - 1);
        if count <= most {
            Ok(())
        } else {
            Err(Error::new(ErrorKind::TooLarge, format!("{count} triangles, allowed are {most}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_and_cancel() {
        let j = Job::with_limits(Limits { triangles: 10, bytes: 1000, time: Some(Duration::ZERO) });
        assert_eq!(j.triangles(11).unwrap_err().kind, ErrorKind::TooLarge);
        assert_eq!(j.room(usize::MAX, 8).unwrap_err().kind, ErrorKind::TooLarge);
        assert!(j.room(10, 100).is_ok());
        std::thread::sleep(Duration::from_millis(2));
        assert_eq!(j.check().unwrap_err().kind, ErrorKind::TimeUp);
        let j = Job::new();
        assert!(j.check().is_ok());
        j.clone().cancel();
        assert_eq!(j.check().unwrap_err().kind, ErrorKind::Canceled);
    }
}
