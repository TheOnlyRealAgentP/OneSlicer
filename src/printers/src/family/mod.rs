//! One module per family of printers. Each turns the words of its printers into the common model.

pub mod bambu;
pub mod creality;
#[cfg(feature = "later")]
pub mod creality_box;
#[cfg(feature = "later")]
pub mod duet;
#[cfg(feature = "later")]
pub mod elegoo_cc;
#[cfg(feature = "later")]
pub mod elegoo_cc2;
#[cfg(feature = "later")]
pub mod esp3d;
#[cfg(feature = "later")]
pub mod flashforge;
#[cfg(feature = "later")]
pub mod mks;
pub mod moonraker;
#[cfg(feature = "later")]
pub mod octoprint;
pub mod prusalink;
#[cfg(feature = "later")]
pub mod repetier;
pub mod usb;

use crate::camera::Camera;
use crate::error::{Error, Kind, Result};
use crate::model::{Action, Family, Info, Options, Status, Target};
use crate::net::Net;
use crate::net::http::unreadable;
use crate::parts::Plan;
use crate::spoolman::Ask;
use md5::{Digest, Md5};
use serde_json::Value;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Stops everything at once, past whatever the connection is busy with: it has a way of its own to the printer.
pub trait Stopper: Send + Sync {
    /// Once. True: the printer has confirmed it. It may be called again and again.
    fn stop(&self) -> Result<bool>;
}

/// A live connection to one printer.
pub trait Link: Send {
    fn info(&self) -> &Info;

    /// The newest state of things.
    fn status(&self) -> &Status;

    /// Waits a moment for news from printers that report by themselves, or asks the others. Returns how long the
    /// caller may do something else before the next call. An error means that the connection is over.
    fn step(&mut self) -> Result<Duration>;

    /// Does one thing and waits until the printer has agreed or refused.
    fn act(&mut self, action: &Action) -> Result<()>;

    /// For printers that can be stopped at once. Kept while the connection is broken, too.
    fn stopper(&self) -> Option<Arc<dyn Stopper>> {
        None
    }

    /// A person has looked at the printer and says that nothing is printed: the next order that moves or heats may go out although the printer
    /// can't tell that by itself. Only for the families that ask for it with `"ask": "nothing_prints"`.
    fn assured(&mut self) {}

    /// Something that sends files over a connection of its own while this one goes on.
    fn uploader(&self, net: Net) -> Result<Box<dyn Uploader>>;

    /// It must not be let go now, not even while nobody looks or the device has slept: the print comes from here.
    fn stays(&self) -> bool {
        false
    }

    /// Where the pictures come from. `net` belongs to the one who fetches them.
    fn camera(&mut self, net: Net) -> Result<Camera>;

    /// The parts of the running print and where they are. `net` belongs to the one who fetches them.
    fn parts(&mut self, _net: Net) -> Result<Layout> {
        Err(unsupported())
    }

    /// Klipper's own `bed_mesh`, with the range of its axes as `area`: left, front, right, back.
    fn mesh(&mut self) -> Result<Value> {
        Err(unsupported())
    }

    /// What lies on it. Only read.
    fn records(&mut self) -> Result<crate::records::Records> {
        Err(unsupported())
    }

    /// The filaments it has in a list of its own; what is told to a slot has to be one of them.
    fn filaments(&mut self) -> Result<Vec<crate::fill::Entry>> {
        Err(unsupported())
    }

    /// Asks the Spoolman that the printer reports to: status and body of its answer.
    fn spoolman(&mut self, _ask: &Ask) -> Result<(u16, Value)> {
        Err(unsupported())
    }

    fn close(self: Box<Self>) {}
}

/// The parts of a print, or the way to them.
pub enum Layout {
    Known(Plan),
    /// Takes a while and does not need the connection.
    Fetch(Box<dyn FnOnce() -> Result<Plan> + Send>),
}

/// The print goes on as it is, there is nothing to choose from.
pub fn no_parts() -> Error {
    Error::new(Kind::NotFound)
        .say("This print file does not name its parts.")
        .hint("Switch on \"Exclude objects\" in the print settings (Others) before you slice the next one.")
}

pub trait Uploader: Send {
    /// The name the file will get on the printer; not every printer takes every letter.
    fn name(&self, wanted: &str) -> String;

    /// Sends the file. With `start` it is printed at once if the printer can do both in one go; see [`Sent::started`].
    fn send(&mut self, file: &mut LocalFile, name: &str, start: Option<&Options>, told: &mut dyn FnMut(u64)) -> Result<Sent>;

    /// After a canceled upload: takes away what is left of the file, for printers that keep half a file. `net` is a fresh
    /// one, the old one was stopped.
    fn clean_up(&mut self, _net: &Net, _name: &str) {}
}

/// What became of an upload.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sent {
    /// The name for [`Action::Start`].
    pub file: String,
    pub started: bool,
}

/// Opens the connection, signs in and learns the first state.
pub fn open(target: &Target, net: &Net) -> Result<Box<dyn Link>> {
    Ok(match target.family {
        Family::Bambu => Box::new(bambu::Bambu::open(target, net)?),
        Family::Creality => Box::new(creality::Creality::open(target, net)?),
        #[cfg(feature = "later")]
        Family::CrealityBox => Box::new(creality_box::CrealityBox::open(target, net)?),
        Family::Moonraker => Box::new(moonraker::Moonraker::open(target, net)?),
        Family::Usb => Box::new(usb::Usb::open(target, net)?),
        #[cfg(feature = "later")]
        Family::OctoPrint => Box::new(octoprint::OctoPrint::open(target, net)?),
        Family::PrusaLink => Box::new(prusalink::PrusaLink::open(target, net)?),
        #[cfg(feature = "later")]
        Family::Duet => Box::new(duet::Duet::open(target, net)?),
        #[cfg(feature = "later")]
        Family::Repetier => Box::new(repetier::Repetier::open(target, net)?),
        #[cfg(feature = "later")]
        Family::ElegooCc => Box::new(elegoo_cc::ElegooCc::open(target, net)?),
        #[cfg(feature = "later")]
        Family::ElegooCc2 => Box::new(elegoo_cc2::ElegooCc2::open(target, net)?),
        #[cfg(feature = "later")]
        Family::Flashforge => Box::new(flashforge::Flashforge::open(target, net)?),
        #[cfg(feature = "later")]
        Family::Mks => Box::new(mks::Mks::open(target, net)?),
        #[cfg(feature = "later")]
        Family::Esp3d => Box::new(esp3d::Esp3d::open(target, net)?),
        #[cfg(not(feature = "later"))]
        _ => return Err(unsupported()),
    })
}

/// A file on this device that is going to be sent.
#[derive(Debug)]
pub struct LocalFile {
    pub file: File,
    pub size: u64,
    path: PathBuf,
}

impl LocalFile {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(unreadable)?;
        let facts = file.metadata().map_err(unreadable)?;
        if !facts.is_file() {
            return Err(Error::new(Kind::File).say("This is not a file."));
        }
        if facts.len() == 0 {
            return Err(Error::new(Kind::File).say("The file is empty."));
        }
        Ok(Self { file, size: facts.len(), path: path.to_owned() })
    }

    /// The same print file with what `change` writes in its place, in a file that is gone as soon as it is closed.
    /// `Ok(false)`: nothing was changed.
    pub fn rewrite(&mut self, change: impl FnOnce(&mut File, &mut File) -> std::io::Result<bool>) -> std::io::Result<bool> {
        let mut name = self.path.file_name().unwrap_or_default().to_owned();
        name.push(format!(".{}", crate::net::hex_id::<4>()));
        let path = self.path.with_file_name(name);
        let mut fresh = File::options().read(true).write(true).create_new(true).open(&path)?;
        // open files stay readable after this; nothing is left behind, whatever happens
        std::fs::remove_file(&path)?;
        let changed = change(&mut self.file, &mut fresh);
        self.file.seek(SeekFrom::Start(0))?;
        if !changed? {
            return Ok(false);
        }
        self.size = fresh.seek(SeekFrom::End(0))?;
        fresh.seek(SeekFrom::Start(0))?;
        self.file = fresh;
        Ok(true)
    }

    /// Goes through the whole file once. `goon` is asked now and then and may end it.
    fn digest<D: FnMut(&[u8])>(&mut self, net: &Net, mut feed: D) -> Result<()> {
        self.file.seek(SeekFrom::Start(0)).map_err(unreadable)?;
        let mut piece = vec![0; 256 * 1024];
        loop {
            net.stop.check()?;
            let count = self.file.read(&mut piece).map_err(unreadable)?;
            if count == 0 {
                break;
            }
            feed(&piece[..count]);
        }
        self.file.seek(SeekFrom::Start(0)).map_err(unreadable)?;
        Ok(())
    }

    /// MD5 as lower case hex.
    pub fn md5(&mut self, net: &Net) -> Result<String> {
        let mut hash = Md5::new();
        self.digest(net, |piece| hash.update(piece))?;
        Ok(crate::net::tls::hex(&hash.finalize()))
    }

    /// SHA-256 as lower case hex.
    pub fn sha256(&mut self, net: &Net) -> Result<String> {
        let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
        self.digest(net, |piece| hash.update(piece))?;
        Ok(crate::net::tls::hex(hash.finish().as_ref()))
    }

    /// The checksum of ZIP files, as eight lower case hex digits.
    pub fn crc32(&mut self, net: &Net) -> Result<String> {
        let mut crc = Crc32::default();
        self.digest(net, |piece| crc.update(piece))?;
        Ok(format!("{:08x}", crc.finish()))
    }

    /// The names of the files inside, if this is a ZIP file (3MF is one).
    pub fn zip_names(&mut self) -> Result<Option<Vec<String>>> {
        const TAIL: u64 = 66_000;
        const LIST_MAX: u64 = 16 << 20;
        let at = self.size.saturating_sub(TAIL);
        let tail = self.part(at, self.size - at)?;
        let Some((start, length)) = zip_list(&tail) else { return Ok(None) };
        if length > LIST_MAX || start.checked_add(length).is_none_or(|end| end > self.size) {
            return Ok(None);
        }
        let list = self.part(start, length)?;
        self.file.seek(SeekFrom::Start(0)).map_err(unreadable)?;
        Ok(Some(zip_entries(&list)))
    }

    fn part(&mut self, at: u64, length: u64) -> Result<Vec<u8>> {
        self.file.seek(SeekFrom::Start(at)).map_err(unreadable)?;
        let mut out = Vec::new();
        (&mut self.file).take(length).read_to_end(&mut out).map_err(unreadable)?;
        Ok(out)
    }
}

/// Where the list of files in a ZIP file is, from the last bytes of the file: start and length.
pub fn zip_list(tail: &[u8]) -> Option<(u64, u64)> {
    let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let number = |at: usize| Some(u32::from_le_bytes(tail.get(end + at..end + at + 4)?.try_into().ok()?));
    let (length, start) = (number(12)?, number(16)?);
    // files over 4 GB have the real numbers elsewhere; nobody prints those
    (length != u32::MAX && start != u32::MAX).then_some((u64::from(start), u64::from(length)))
}

/// The names in that list.
pub fn zip_entries(mut list: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    while out.len() < 10_000 && list.len() >= 46 && list.starts_with(b"PK\x01\x02") {
        let size = |at: usize| usize::from(u16::from_le_bytes([list[at], list[at + 1]]));
        let (name, extra, note) = (size(28), size(30), size(32));
        let Some(text) = list.get(46..46 + name) else { break };
        out.push(String::from_utf8_lossy(text).into_owned());
        list = list.get(46 + name + extra + note..).unwrap_or_default();
    }
    out
}

/// CRC-32 as ZIP files and Duet boards use it.
pub struct Crc32(u32);

impl Default for Crc32 {
    fn default() -> Self {
        Self(u32::MAX)
    }
}

const CRC: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 { crc >> 1 ^ 0xedb8_8320 } else { crc >> 1 };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

impl Crc32 {
    pub fn update(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = self.0 >> 8 ^ CRC[((self.0 ^ u32::from(*byte)) & 0xff) as usize];
        }
    }

    pub fn finish(self) -> u32 {
        !self.0
    }
}

/// Splits `a.gcode.3mf` into `a` and `.gcode.3mf`.
pub fn split_name(name: &str) -> (&str, &str) {
    let lower = name.to_ascii_lowercase();
    for end in [".gcode.3mf", ".gcode", ".3mf", ".bgcode", ".gco", ".gx", ".ufp", ".g"] {
        if lower.ends_with(end) && name.len() > end.len() {
            return name.split_at(name.len() - end.len());
        }
    }
    (name, "")
}

/// A file name every printer can live with: `good` letters stay, others become `_`; short enough and never hidden.
pub fn safe_name(wanted: &str, good: impl Fn(char) -> bool, max: usize) -> String {
    let name = wanted.rsplit(['/', '\\']).next().unwrap_or(wanted);
    let (stem, end) = split_name(name);
    let mut out = String::new();
    for c in stem.trim().chars() {
        let c = if good(c) && !c.is_control() { c } else { '_' };
        // no rows of underscores
        if c != '_' || !out.ends_with('_') {
            out.push(c);
        }
    }
    let mut out = out.trim_start_matches('.').trim_end_matches(['.', ' ']).to_owned();
    while out.len() + end.len() > max && !out.is_empty() {
        out.pop();
    }
    if out.trim_matches(['_', ' ']).is_empty() {
        out = "print".into();
    }
    out + &end.to_ascii_lowercase()
}

/// Letters and digits without accents, and what is harmless in names.
pub fn plain_letter(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-_.+()".contains(c)
}

fn unsupported() -> Error {
    Error::new(Kind::Unsupported)
}

/// This printer has no camera, or none that is switched on.
fn no_camera() -> Error {
    Error::new(Kind::Unsupported)
        .say("This printer shows no camera picture.")
        .hint("Check that it has a camera and that it is switched on.")
}

/// The file is of the wrong sort for the printer.
fn wrong_sort(text: &'static str) -> Error {
    Error::new(Kind::File).say(text).hint("Choose the right printer and slice the model again.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::io::Write;

    #[test]
    fn names_for_printers() {
        for (wanted, want) in [
            ("a b/c d.gcode.3mf", "c_d.gcode.3mf"),
            ("../../etc/passwd", "passwd"),
            ("Würfel #1?.GCODE", "W_rfel_1_.gcode"),
            (".gcode", "gcode"),
            ("...", "print"),
            ("", "print"),
            ("日本.gcode", "print.gcode"),
            ("a\r\nb.gcode", "a_b.gcode"),
        ] {
            assert_eq!(safe_name(wanted, plain_letter, 80), want, "{wanted}");
        }
        let long = safe_name(&format!("{}.gcode.3mf", "x".repeat(500)), plain_letter, 60);
        assert_eq!(long.len(), 60);
        assert!(long.ends_with("x.gcode.3mf"));
    }

    #[test]
    fn checksums() {
        let dir = std::env::temp_dir().join(format!("printers-sum-{}", std::process::id()));
        std::fs::write(&dir, "123456789").unwrap();
        let net = Net::new("t", crate::net::tls::Trust::in_memory(), crate::net::stop::Stop::new());
        let mut file = LocalFile::open(&dir).unwrap();
        assert_eq!(file.crc32(&net).unwrap(), "cbf43926");
        assert_eq!(file.md5(&net).unwrap(), "25f9e794323b453885f5181f1b624d0b");
        assert_eq!(file.sha256(&net).unwrap(), "15e2b0d3c33891ebb0f1ef609ec419420c20e320ce94c65fbc8c3312448eb225");
        assert_eq!(file.zip_names().unwrap(), None);
        net.stop.stop();
        assert_eq!(file.md5(&net).unwrap_err().kind, Kind::Canceled);
        std::fs::write(&dir, "").unwrap();
        assert_eq!(LocalFile::open(&dir).unwrap_err().kind, Kind::File);
        std::fs::remove_file(&dir).unwrap();
        assert_eq!(LocalFile::open(&dir).unwrap_err().kind, Kind::File);
        assert_eq!(LocalFile::open(&std::env::temp_dir()).unwrap_err().kind, Kind::File);
    }

    /// A ZIP file with empty files of these names.
    pub fn zip(names: &[&str]) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for name in names {
            let at = out.len() as u32;
            out.write_all(b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0").unwrap();
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&[0, 0]);
            out.extend_from_slice(name.as_bytes());
            list.extend_from_slice(b"PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0");
            list.extend_from_slice(&(name.len() as u16).to_le_bytes());
            list.extend_from_slice(&[0; 12]);
            list.extend_from_slice(&at.to_le_bytes());
            list.extend_from_slice(name.as_bytes());
        }
        let start = out.len() as u32;
        out.extend_from_slice(&list);
        out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        out.extend_from_slice(&[(names.len() as u16).to_le_bytes(), (names.len() as u16).to_le_bytes()].concat());
        out.extend_from_slice(&(list.len() as u32).to_le_bytes());
        out.extend_from_slice(&start.to_le_bytes());
        out.extend_from_slice(&[0, 0]);
        out
    }

    #[test]
    fn names_inside_a_zip() {
        let path = std::env::temp_dir().join(format!("printers-zip-{}", std::process::id()));
        std::fs::write(&path, zip(&["Metadata/plate_1.gcode", "3D/a.model"])).unwrap();
        let mut file = LocalFile::open(&path).unwrap();
        assert_eq!(file.zip_names().unwrap().unwrap(), ["Metadata/plate_1.gcode", "3D/a.model"]);
        std::fs::remove_file(&path).unwrap();
    }

    proptest! {
        #[test]
        fn any_name_becomes_a_good_one(wanted in ".{0,200}", max in 20usize..200) {
            let name = safe_name(&wanted, plain_letter, max);
            prop_assert!(!name.is_empty() && name.len() <= max && !name.starts_with('.'));
            prop_assert!(name.chars().all(plain_letter), "{}", name);
        }

        #[test]
        fn any_zip_is_handled(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
            zip_list(&bytes);
            zip_entries(&bytes);
            zip_entries(&[b"PK\x01\x02".as_slice(), &bytes].concat());
            zip_list(&[b"PK\x05\x06".as_slice(), &bytes].concat());
        }
    }
}
