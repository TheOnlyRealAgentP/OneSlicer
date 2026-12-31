//! "Save to card or stick": the removable drives of a Linux desktop and a copy to one of them that never leaves half a
//! file under its name. When the answer is "ok", the file is on the drive (synced), so it can be taken out.
use serde_json::{Value, json};
use std::ffi::CString;
use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// Where Linux desktops mount cards and sticks.
const ROOTS: [&str; 2] = ["/run/media", "/media"];

/// `/proc/mounts` writes a space as `\040`.
fn unescape(field: &str) -> PathBuf {
    let (b, mut out, mut i) = (field.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let code = (b[i] == b'\\').then(|| b.get(i + 1..i + 4)).flatten();
        match code.and_then(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 8).ok()) {
            Some(c) => {
                out.push(c);
                i += 4;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    std::ffi::OsString::from_vec(out).into()
}

/// The mounted removable drives in the text of `/proc/mounts`.
fn drives(mounts: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = mounts
        .lines()
        .filter_map(|l| l.split(' ').nth(1))
        .map(unescape)
        .filter(|p| ROOTS.iter().any(|r| p.starts_with(r) && p != Path::new(r)))
        .collect();
    found.sort();
    found.dedup();
    found
}

/// The drives there are now. `ONESLICER_MEDIA`, for tests: a folder whose folders count as drives.
fn present() -> Vec<PathBuf> {
    match std::env::var_os("ONESLICER_MEDIA") {
        Some(dir) => {
            let mut l: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            l.sort();
            l
        }
        None => drives(&fs::read_to_string("/proc/mounts").unwrap_or_default()),
    }
}

/// Free bytes, or nothing for a folder that cannot be asked.
fn free(dir: &Path) -> Option<u64> {
    let path = CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: `path` is a C string and `s` has the size the call fills
    if unsafe { libc::statvfs(path.as_ptr(), s.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: the call succeeded, so it has filled `s`
    let s = unsafe { s.assume_init() };
    Some((s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

pub fn list() -> Value {
    json!({"cards": present().iter().map(|p| json!({"name": p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(), "dir": p.to_string_lossy(), "free": free(p)})).collect::<Vec<_>>()})
}

/// A name every card's file system takes (FAT is the strict one).
fn safe_name(name: &str) -> String {
    let n: String = name.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let n = n.trim_matches([' ', '.']);
    if n.is_empty() { "plate.gcode".into() } else { n.into() }
}

fn copy(from: &Path, part: &Path, to: &Path) -> io::Result<()> {
    let mut source = File::open(from)?;
    let mut target = File::create(part)?;
    io::copy(&mut source, &mut target)?;
    target.sync_all()?;
    drop(target);
    fs::rename(part, to)?;
    // the name too; some file systems cannot sync a folder and say so, which is fine
    match File::open(to.parent().unwrap_or(to)).and_then(|d| d.sync_all()) {
        Err(e) if e.raw_os_error() != Some(libc::EINVAL) => Err(e),
        _ => Ok(()),
    }
}

/// What the screens say: "full", "readonly", "gone" or "failed".
fn kind(e: &io::Error, there: bool) -> &'static str {
    match e.raw_os_error() {
        _ if !there => "gone",
        Some(libc::ENOSPC | libc::EDQUOT | libc::EFBIG) => "full",
        Some(libc::EROFS | libc::EACCES | libc::EPERM) => "readonly",
        Some(libc::ENOENT | libc::ENODEV | libc::ENXIO | libc::EIO) => "gone",
        _ => "failed",
    }
}

/// Copies `from` to the drive at `dir` as `name`, over a file of that name. Only to a drive that is there now: the folder
/// of a card that was pulled out may stay behind on the computer's own disk.
pub fn save(from: &Path, dir: &Path, name: &str) -> Value {
    if !present().iter().any(|p| p == dir) {
        return json!({"error": "gone"});
    }
    let name = safe_name(name);
    let (part, to) = (dir.join(format!(".oneslicer-{}.part", std::process::id())), dir.join(&name));
    // the source is ours: a failure to read it says nothing about the card
    if let Err(e) = File::open(from) {
        return json!({"error": "failed", "text": e.to_string()});
    }
    match copy(from, &part, &to) {
        Ok(()) => json!({"ok": true, "name": name}),
        Err(e) => {
            let _ = fs::remove_file(&part);
            json!({"error": kind(&e, present().iter().any(|p| p == dir)), "text": e.to_string()})
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_drives_of_the_media_folders() {
        let m = "/dev/sda1 /run/media/a/MY\\040CARD vfat rw 0 0\n/dev/sdb1 /media/stick exfat ro 0 0\n/dev/nvme0n1p3 / btrfs rw 0 0\ntmpfs /media tmpfs rw 0 0\n/dev/sdc1 /mnt/x ext4 rw 0 0\n";
        assert_eq!(drives(m), [PathBuf::from("/media/stick"), PathBuf::from("/run/media/a/MY CARD")]);
        assert!(drives("").is_empty());
    }

    #[test]
    fn names_a_card_takes() {
        assert_eq!(safe_name("a/b:c?.gcode"), "a_b_c_.gcode");
        assert_eq!(safe_name(" .. "), "plate.gcode");
    }

    /// Run by `tests/cards.sh`, which makes a small, a read-only and no drive under /media in a sandbox.
    #[test]
    #[ignore]
    fn on_real_drives() {
        let from = Path::new("/media/source.bin");
        let dirs = |d: &str| (PathBuf::from(format!("/media/{d}")), list()["cards"].as_array().unwrap().iter().any(|c| c["dir"] == format!("/media/{d}")));
        let ((small, a), (locked, b)) = (dirs("small"), dirs("locked"));
        assert!(a && b, "{}", list());
        fs::write(from, vec![7u8; 300_000]).unwrap();
        let r = save(from, &small, "cube:1.gcode");
        assert_eq!(r["name"], "cube_1.gcode", "{r}");
        assert_eq!(fs::read(small.join("cube_1.gcode")).unwrap(), fs::read(from).unwrap());
        // too big: the old file stays whole and nothing else is left
        fs::write(from, vec![9u8; 3_000_000]).unwrap();
        let r = save(from, &small, "cube:1.gcode");
        assert_eq!(r["error"], "full", "{r}");
        assert_eq!(fs::read(small.join("cube_1.gcode")).unwrap().len(), 300_000);
        assert_eq!(fs::read_dir(&small).unwrap().count(), 1);
        assert_eq!(save(from, &locked, "a.gcode")["error"], "readonly");
        assert_eq!(save(from, Path::new("/media/pulled"), "a.gcode")["error"], "gone");
        fs::create_dir_all("/media/left-behind").unwrap();
        assert_eq!(save(from, Path::new("/media/left-behind"), "a.gcode")["error"], "gone");
    }
}
