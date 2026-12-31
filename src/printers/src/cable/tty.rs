//! A serial port of the system.

use super::{Cable, Port};
use crate::error::{Error, Kind, Result};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{Mode, OFlags};
use rustix::io::Errno;
use rustix::termios::{self, ControlModes, InputModes, LocalModes, OptionalActions, OutputModes, SpecialCodeIndex, Termios};
use std::fs;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::time::{Duration, Instant};

pub struct Tty {
    line: OwnedFd,
    native: bool,
}

/// What it takes to use it. The names of groups differ, but this one is the usual one.
fn trouble(path: &str, e: Errno) -> Error {
    match e {
        Errno::ACCESS | Errno::PERM => Error::new(Kind::Locked).say("This user may not use the cable.").hint(
            "Add the user to the group that may, then log in again: sudo usermod -aG dialout $USER (on Arch Linux the group is uucp).",
        ),
        Errno::BUSY => Error::new(Kind::Busy)
            .say("Another program uses the cable.")
            .hint("Close it, for example OctoPrint, Klipper or another slicer, and try again."),
        Errno::NOENT | Errno::NODEV | Errno::NXIO => {
            Error::new(Kind::Unreachable).say("The printer is not plugged in.").hint("Check the cable and whether the printer is on.")
        }
        _ => Error::new(Kind::Unreachable).say("The cable cannot be opened.").hint("Unplug it, plug it in again and try once more."),
    }
    .detail(format!("{path}: {e}"))
}

impl Tty {
    pub fn open(path: &str) -> Result<Self> {
        let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let line = rustix::fs::open(path, flags, Mode::empty()).map_err(|e| trouble(path, e))?;
        // nobody else gets in while a print runs
        termios::ioctl_tiocexcl(&line).map_err(|e| trouble(path, e))?;
        let real = fs::canonicalize(path).unwrap_or_default();
        let native = real.file_name().is_some_and(|n| n.to_string_lossy().starts_with("ttyACM"));
        let mut out = Self { line, native };
        out.set(115_200).map_err(|e| trouble(path, e))?;
        Ok(out)
    }

    fn set(&mut self, speed: u32) -> std::result::Result<(), Errno> {
        let mut mode: Termios = termios::tcgetattr(&self.line)?;
        // bytes as they are: 8 bits, no parity, nothing translated, nothing echoed, no signals
        mode.input_modes = InputModes::empty();
        mode.output_modes = OutputModes::empty();
        mode.local_modes = LocalModes::empty();
        mode.control_modes
            .remove(ControlModes::CSIZE | ControlModes::PARENB | ControlModes::CSTOPB | ControlModes::CRTSCTS | ControlModes::HUPCL);
        mode.control_modes.insert(ControlModes::CS8 | ControlModes::CREAD | ControlModes::CLOCAL);
        mode.special_codes[SpecialCodeIndex::VMIN] = 0;
        mode.special_codes[SpecialCodeIndex::VTIME] = 0;
        mode.set_speed(speed)?;
        termios::tcsetattr(&self.line, OptionalActions::Now, &mode)
    }

    fn ready(&self, what: PollFlags, wait: Duration) -> io::Result<bool> {
        let time = Timespec { tv_sec: wait.as_secs() as i64, tv_nsec: i64::from(wait.subsec_nanos()) };
        let mut list = [PollFd::new(&self.line, what)];
        match poll(&mut list, Some(&time)) {
            Ok(0) | Err(Errno::INTR) => Ok(false),
            Ok(_) if list[0].revents().intersects(what) => Ok(true),
            // hung up: the cable was pulled
            Ok(_) => Err(io::ErrorKind::BrokenPipe.into()),
            Err(e) => Err(e.into()),
        }
    }
}

impl Cable for Tty {
    fn read(&mut self, out: &mut [u8], wait: Duration) -> io::Result<usize> {
        if !self.ready(PollFlags::IN, wait)? {
            return Ok(0);
        }
        match rustix::io::read(&self.line, out) {
            // the system said that there is something, and then there is the end
            Ok(0) => Err(io::ErrorKind::BrokenPipe.into()),
            Ok(count) => Ok(count),
            Err(Errno::AGAIN | Errno::INTR) => Ok(0),
            Err(e) => Err(e.into()),
        }
    }

    fn write(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        let end = Instant::now() + Duration::from_secs(5);
        while !bytes.is_empty() {
            match rustix::io::write(&self.line, bytes) {
                Ok(count) => bytes = &bytes[count..],
                Err(Errno::AGAIN | Errno::INTR) if Instant::now() < end => {
                    self.ready(PollFlags::OUT, Duration::from_millis(200))?;
                }
                Err(Errno::AGAIN) => return Err(io::ErrorKind::TimedOut.into()),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    fn speed(&mut self, speed: u32) -> io::Result<()> {
        Ok(self.set(speed)?)
    }

    fn any_speed(&self) -> bool {
        self.native
    }
}

fn line(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|t| crate::json::clean_to(t.trim(), 80)).filter(|t| !t.is_empty())
}

/// Serial ports that belong to something on a USB cable. Looks into lists of the system only; nothing is opened.
pub fn ports() -> Vec<Port> {
    ports_in(Path::new("/sys/class/tty"), Path::new("/dev"))
}

fn ports_in(list: &Path, dev: &Path) -> Vec<Port> {
    // names that stay the same when it is plugged in again, or into another socket
    let lasting: Vec<_> = fs::read_dir(dev.join("serial/by-id"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some((fs::canonicalize(e.path()).ok()?.file_name()?.to_owned(), e.path())))
        .collect();
    let mut out = Vec::new();
    for entry in fs::read_dir(list).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let text = name.to_string_lossy();
        if !text.starts_with("ttyUSB") && !text.starts_with("ttyACM") {
            continue;
        }
        // tty -> port or interface -> interface -> device
        let start = fs::canonicalize(entry.path().join("device")).unwrap_or_default();
        let device = start.ancestors().take(4).find(|p| p.join("idVendor").is_file());
        let words = |what: &str| device.and_then(|d| line(&d.join(what)));
        let called = match (words("manufacturer"), words("product")) {
            (Some(maker), Some(product)) if !product.contains(&maker) => format!("{maker} {product}"),
            (_, Some(product)) => product,
            (Some(maker), None) => maker,
            _ => "USB".into(),
        };
        let path = lasting.iter().find(|(n, _)| *n == name).map_or_else(|| dev.join(&name), |(_, path)| path.clone());
        out.push(Port { address: path.to_string_lossy().into_owned(), name: called });
    }
    out.sort_by(|a, b| a.address.cmp(&b.address));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn what_is_plugged_in() {
        let root = std::env::temp_dir().join(format!("ports-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (list, dev) = (root.join("class"), root.join("dev"));
        let device = root.join("usb1/1-2");
        fs::create_dir_all(device.join("1-2:1.0/ttyUSB0")).unwrap();
        fs::create_dir_all(dev.join("serial/by-id")).unwrap();
        for (file, text) in [("idVendor", "1a86\n"), ("product", "USB Serial\n"), ("manufacturer", "QinHeng\n")] {
            fs::write(device.join(file), text).unwrap();
        }
        for name in ["ttyUSB0", "ttyS0"] {
            fs::create_dir_all(list.join(name)).unwrap();
            fs::write(dev.join(name), "").unwrap();
        }
        symlink(device.join("1-2:1.0/ttyUSB0"), list.join("ttyUSB0/device")).unwrap();
        let port = |address: &Path| vec![Port { address: address.to_string_lossy().into_owned(), name: "QinHeng USB Serial".into() }];
        assert_eq!(ports_in(&list, &dev), port(&dev.join("ttyUSB0")));
        let lasting = dev.join("serial/by-id/usb-1a86_USB_Serial-if00-port0");
        symlink("../../ttyUSB0", &lasting).unwrap();
        assert_eq!(ports_in(&list, &dev), port(&lasting));
        fs::remove_dir_all(&root).unwrap();
        assert!(ports_in(&list, &dev).is_empty());
    }

    #[test]
    fn what_cannot_be_opened() {
        let kind = |path: &str| Tty::open(path).err().map(|e| e.kind);
        assert_eq!(kind("/dev/ttyUSB-that-is-not-there"), Some(Kind::Unreachable));
        assert_eq!(kind("/dev/null"), Some(Kind::Unreachable), "no serial port");
        assert_eq!((trouble("x", Errno::ACCESS).kind, trouble("x", Errno::BUSY).kind), (Kind::Locked, Kind::Busy));
    }
}
