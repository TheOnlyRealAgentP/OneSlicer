//! A USB cable to the board of a printer. On Linux the system makes a serial port of it ([`tty`]); on Android the app gets
//! the USB device itself and has to know the chip on the board ([`usb`], [`chips`]).

pub mod chips;
#[cfg(any(target_os = "linux", target_os = "android"))]
pub mod tty;
#[cfg(any(target_os = "linux", target_os = "android"))]
pub mod usb;

use std::io;
use std::time::Duration;

/// An open cable. An error means that it is gone.
pub trait Cable: Send {
    /// Waits at most so long. 0: nothing came.
    fn read(&mut self, out: &mut [u8], wait: Duration) -> io::Result<usize>;
    fn write(&mut self, bytes: &[u8]) -> io::Result<()>;
    /// Bits in a second.
    fn speed(&mut self, speed: u32) -> io::Result<()>;
    /// A chip that is a part of the board's processor has no speed of its own: any will do.
    fn any_speed(&self) -> bool {
        false
    }
}

/// Something that is plugged in and could be a printer.
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    /// What to connect to. Stays the same when it is plugged in again, if the system knows such a name.
    pub address: String,
    /// `USB Serial`, `Original Prusa i3 MK3`
    pub name: String,
}

/// The speeds boards are built with, the most frequent first.
pub const SPEEDS: [u32; 7] = [115_200, 250_000, 500_000, 1_000_000, 57_600, 38_400, 9_600];
