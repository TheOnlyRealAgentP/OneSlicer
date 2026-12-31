//! Stopwatch for developers, only with the feature `watch`: where does the time go?

#[cfg(feature = "watch")]
use std::{cell::RefCell, sync::Mutex, time::Instant};

#[cfg(feature = "watch")]
static ALL: Mutex<Vec<(&'static str, f64, u32)>> = Mutex::new(Vec::new());
#[cfg(feature = "watch")]
thread_local!(static LAST: RefCell<Option<Instant>> = const { RefCell::new(None) });

/// Time since the last call on this thread goes to `name`; an empty name only starts the watch.
#[inline]
pub fn lap(_name: &'static str) {
    #[cfg(feature = "watch")]
    LAST.with(|l| {
        let now = Instant::now();
        if let (Some(t), false) = (l.replace(Some(now)), _name.is_empty()) {
            let ms = (now - t).as_secs_f64() * 1e3;
            let mut all = ALL.lock().unwrap();
            match all.iter_mut().find(|a| a.0 == _name) {
                Some(a) => (a.1, a.2) = (a.1 + ms, a.2 + 1),
                None => all.push((_name, ms, 1)),
            }
        }
    });
}

/// Between two questions whether to stop more than 20 ms have passed: here is where the second one was asked.
#[cfg(feature = "watch")]
#[track_caller]
pub(crate) fn asked() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let now = Instant::now();
    if let Some(t) = LAST.lock().unwrap().replace(now)
        && (now - t).as_millis() > 20
    {
        eprintln!("no question for {} ms before {}", (now - t).as_millis(), std::panic::Location::caller());
    }
}

/// Prints and forgets all times.
pub fn report() {
    #[cfg(feature = "watch")]
    for (n, ms, k) in ALL.lock().unwrap().drain(..) {
        println!("      {n:28} {:8.3} ms x {k}", ms / k as f64);
    }
}
