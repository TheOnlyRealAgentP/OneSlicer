//! A switch that ends work in other threads at once: waits wake up and open sockets are shut.

use crate::error::{Error, Kind, Result};
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

#[derive(Default)]
struct State {
    stopped: bool,
    /// Counts the calls of [`Stop::nudge`].
    nudges: u64,
    next: u64,
    sockets: Vec<(u64, TcpStream)>,
    children: Vec<Weak<Inner>>,
}

#[derive(Default)]
struct Inner {
    state: Mutex<State>,
    wake: Condvar,
    /// Keeps the chain up to the first switch whole, even if nobody else holds the ones between.
    _parent: Option<Stop>,
}

/// Clones share the switch. Whoever stops a parent also stops its children.
#[derive(Clone, Default)]
pub struct Stop(Arc<Inner>);

impl Stop {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A switch of its own that also goes off with this one.
    pub fn child(&self) -> Self {
        let child = Self(Arc::new(Inner { _parent: Some(self.clone()), ..Inner::default() }));
        let mut state = self.lock();
        child.lock().stopped = state.stopped;
        state.children.retain(|c| c.strong_count() > 0);
        state.children.push(Arc::downgrade(&child.0));
        child
    }

    pub fn stop(&self) {
        let (sockets, children) = {
            let mut state = self.lock();
            state.stopped = true;
            (std::mem::take(&mut state.sockets), std::mem::take(&mut state.children))
        };
        self.0.wake.notify_all();
        for (_, socket) in sockets {
            // an error means that it is closed already
            let _ = socket.shutdown(Shutdown::Both);
        }
        for child in children.iter().filter_map(Weak::upgrade) {
            Stop(child).stop();
        }
    }

    pub fn is_stopped(&self) -> bool {
        self.lock().stopped
    }

    /// `Err(Canceled)` once stopped.
    pub fn check(&self) -> Result<()> {
        if self.is_stopped() { Err(Error::new(Kind::Canceled)) } else { Ok(()) }
    }

    /// Ends a [`wait`](Self::wait) early without stopping anything.
    pub fn nudge(&self) {
        self.lock().nudges += 1;
        self.0.wake.notify_all();
    }

    /// Sleeps for `time`, or until stopped (an error) or nudged.
    pub fn wait(&self, time: Duration) -> Result<()> {
        let end = Instant::now() + time;
        let mut state = self.lock();
        let nudges = state.nudges;
        loop {
            if state.stopped {
                return Err(Error::new(Kind::Canceled));
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() || state.nudges != nudges {
                return Ok(());
            }
            state = self.0.wake.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// The socket is shut when the switch goes off, for as long as the guard lives.
    pub fn guard(&self, socket: &TcpStream) -> Result<Guard> {
        let copy = socket.try_clone().map_err(Error::from)?;
        let mut state = self.lock();
        if state.stopped {
            return Err(Error::new(Kind::Canceled));
        }
        state.next += 1;
        let id = state.next;
        state.sockets.push((id, copy));
        Ok(Guard { stop: self.clone(), id })
    }
}

impl std::fmt::Debug for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Stop({})", self.is_stopped())
    }
}

pub struct Guard {
    stop: Stop,
    id: u64,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.stop.lock().sockets.retain(|(id, _)| *id != self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn wakes_sleepers_and_children() {
        let stop = Stop::new();
        let child = stop.child().child();
        let sleeper = {
            let child = child.clone();
            thread::spawn(move || {
                let start = Instant::now();
                (child.wait(Duration::from_secs(30)).unwrap_err().kind, start.elapsed())
            })
        };
        thread::sleep(Duration::from_millis(30));
        stop.stop();
        let (kind, time) = sleeper.join().unwrap();
        assert_eq!(kind, Kind::Canceled);
        assert!(time < Duration::from_secs(5));
        assert!(child.is_stopped() && stop.child().is_stopped());
        assert!(child.wait(Duration::ZERO).is_err());
    }

    #[test]
    fn a_child_does_not_stop_its_parent() {
        let stop = Stop::new();
        stop.child().stop();
        assert!(stop.check().is_ok());
    }

    #[test]
    fn a_nudge_only_wakes() {
        let stop = Stop::new();
        let other = stop.clone();
        let sleeper = thread::spawn(move || {
            let start = Instant::now();
            other.wait(Duration::from_secs(30)).unwrap();
            start.elapsed()
        });
        thread::sleep(Duration::from_millis(30));
        stop.nudge();
        assert!(sleeper.join().unwrap() < Duration::from_secs(5));
        assert!(stop.wait(Duration::from_millis(5)).is_ok());
    }

    #[test]
    fn shuts_open_sockets() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let stop = Stop::new();
        let guard = stop.guard(&socket).unwrap();
        let reader = thread::spawn(move || {
            let _guard = guard;
            socket.read(&mut [0; 8])
        });
        thread::sleep(Duration::from_millis(30));
        stop.stop();
        assert_eq!(reader.join().unwrap().unwrap(), 0);
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        assert_eq!(stop.guard(&socket).err().map(|e| e.kind), Some(Kind::Canceled));
    }

    #[test]
    fn a_dropped_guard_lets_go() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let stop = Stop::new();
        drop(stop.guard(&socket).unwrap());
        assert!(stop.lock().sockets.is_empty());
    }
}
