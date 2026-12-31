//! The simulated board on a pseudo terminal: for the program it is a serial port like any other.

use super::marlin::{Board, Cable};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, OptionalActions, OutputModes, tcgetattr, tcsetattr};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

pub struct Plug {
    /// `/dev/pts/7`
    pub address: String,
    board: Arc<Mutex<Board>>,
    wire: Arc<Mutex<(Cable, Cable)>>,
    pulled: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Plug {
    /// `speed`: at another one there is only rubbish.
    pub fn new(speed: u32) -> io::Result<Self> {
        let line = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
        rustix::fs::fcntl_setfl(&line, rustix::fs::OFlags::NONBLOCK)?;
        grantpt(&line)?;
        unlockpt(&line)?;
        let address = ptsname(&line, Vec::new())?.to_string_lossy().into_owned();
        // nothing is echoed before anybody has opened it
        let mut mode = tcgetattr(&line)?;
        mode.local_modes = LocalModes::empty();
        mode.output_modes = OutputModes::empty();
        tcsetattr(&line, OptionalActions::Now, &mode)?;
        // kept open, or the terminal ends whenever the program closes it
        let own = rustix::fs::open(address.as_str(), rustix::fs::OFlags::RDWR | rustix::fs::OFlags::NOCTTY, rustix::fs::Mode::empty())?;
        let mut board = Board::new();
        board.start();
        let board = Arc::new(Mutex::new(board));
        let wire: Arc<Mutex<(Cable, Cable)>> = Arc::default();
        let pulled = Arc::new(AtomicBool::new(false));
        let (inside, through, off) = (board.clone(), wire.clone(), pulled.clone());
        let thread = thread::spawn(move || {
            let begin = Instant::now();
            let mut last = 0;
            let mut buf = [0; 512];
            while !off.load(Ordering::Relaxed) {
                let right = tcgetattr(&line).is_ok_and(|m| m.output_speed() == speed);
                let now = begin.elapsed().as_millis() as u64;
                let mut board = lock(&inside);
                if let Ok(count) = rustix::io::read(&line, &mut buf[..]) {
                    let bytes: Vec<u8> =
                        if right { lock(&through).0.carry(&buf[..count]) } else { buf[..count].iter().map(|b| b ^ 0x9c).collect() };
                    board.hear(&bytes);
                }
                board.tick(now, now - last);
                last = now;
                let said = std::mem::take(&mut board.out);
                drop(board);
                if !said.is_empty() {
                    let bytes: Vec<u8> = if right { lock(&through).1.carry(&said) } else { said.iter().map(|b| b | 0x80).collect() };
                    let _ = rustix::io::write(&line, &bytes);
                }
                thread::sleep(Duration::from_millis(1));
            }
            drop(own);
        });
        Ok(Self { address, board, wire, pulled, thread: Some(thread) })
    }

    pub fn board(&self) -> MutexGuard<'_, Board> {
        lock(&self.board)
    }

    /// What happens to bytes on the way there and back.
    pub fn wire(&self) -> MutexGuard<'_, (Cable, Cable)> {
        lock(&self.wire)
    }

    /// Pulls it out.
    pub fn pull(&mut self) {
        self.pulled.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Plug {
    fn drop(&mut self) {
        self.pull();
    }
}
