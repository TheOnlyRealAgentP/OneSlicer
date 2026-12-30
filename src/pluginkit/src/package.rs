//! Plugin files from strangers: one `.py`, or a `.whl` (a zip archive with several files). Everything is read and
//! judged before a single byte of it is written anywhere.

use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};
use miniz_oxide::inflate::TINFLStatus;
use std::collections::HashSet;

/// Limits. Real plugins are far below; an archive that pretends to be small and is not is stopped here.
pub const MOST_TEXT: usize = 2 << 20;
pub const MOST_PACKED: u64 = 64 << 20;
pub const MOST_UNPACKED: u64 = 256 << 20;
pub const MOST_FILES: usize = 4000;
const MOST_NAME: usize = 400;

#[derive(Debug)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    pub size: u64,
    method: u16,
    crc: u32,
    /// where the packed bytes are
    from: usize,
    to: usize,
}

#[derive(Debug)]
pub struct Zip<'a> {
    bytes: &'a [u8],
    pub entries: Vec<Entry>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// CRC-32 as zip uses it.
pub fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *e = c;
        }
        t
    });
    !data.iter().fold(!0u32, |c, b| t[((c ^ u32::from(*b)) & 0xff) as usize] ^ (c >> 8))
}

const BROKEN: &str = "The file is damaged or not a plugin package.";

/// A name inside the archive that stays inside the folder it is unpacked to, on every system.
fn safe_name(name: &str) -> Result<(), String> {
    let bad = |why: &str| Err(format!("The package wants to write outside its own folder or has a file name that is not allowed ({why}): “{}”.", name.chars().take(60).filter(|c| !c.is_control()).collect::<String>()));
    if name.is_empty() || name.len() > MOST_NAME {
        return bad("length");
    }
    if name.starts_with('/') || name.contains('\\') || name.contains(':') {
        return bad("path");
    }
    if name.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200b}'..='\u{200f}')) {
        return bad("hidden signs");
    }
    let parts: Vec<&str> = name.strip_suffix('/').unwrap_or(name).split('/').collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.len() > 200) {
        return bad("path");
    }
    if parts.len() > 20 {
        return bad("too deep");
    }
    if parts[0] == ".install_state.json" || parts.iter().any(|p| p.eq_ignore_ascii_case(".install_state.json")) {
        return bad("reserved");
    }
    Ok(())
}

impl<'a> Zip<'a> {
    /// Reads the table at the end of the archive and compares it with what stands in front of every file.
    pub fn open(bytes: &'a [u8]) -> Result<Zip<'a>, String> {
        let broken = || BROKEN.to_string();
        // the end record: at most a 64 kB comment behind it
        let low = bytes.len().saturating_sub(22 + 65535);
        let end = (low..=bytes.len().checked_sub(22).ok_or_else(broken)?).rev()
            .find(|i| bytes[*i..].starts_with(b"PK\x05\x06") && u16_at(bytes, i + 20).is_some_and(|c| i + 22 + c as usize == bytes.len())).ok_or_else(broken)?;
        let (disk, here, all) = (u16_at(bytes, end + 4).ok_or_else(broken)?, u16_at(bytes, end + 8).ok_or_else(broken)?, u16_at(bytes, end + 10).ok_or_else(broken)?);
        let (size, at) = (u32_at(bytes, end + 12).ok_or_else(broken)? as usize, u32_at(bytes, end + 16).ok_or_else(broken)? as usize);
        if disk != 0 || here != all || all == 0xffff || at == 0xffff_ffff {
            return Err("This kind of archive (split or very large) cannot be a plugin.".into());
        }
        if all as usize > MOST_FILES {
            return Err(format!("The package has more than {MOST_FILES} files."));
        }
        if at.checked_add(size) != Some(end) {
            return Err(broken());
        }
        let mut entries: Vec<Entry> = Vec::with_capacity(all as usize);
        let mut seen: HashSet<String> = HashSet::new();
        let mut files: HashSet<String> = HashSet::new();
        let mut folders: HashSet<String> = HashSet::new();
        let mut spans: Vec<(usize, usize)> = Vec::new();
        let mut total = 0u64;
        let mut p = at;
        for _ in 0..all {
            let h = bytes.get(p..p + 46).ok_or_else(broken)?;
            if !h.starts_with(b"PK\x01\x02") {
                return Err(broken());
            }
            let g16 = |o| u16_at(h, o).unwrap();
            let g32 = |o| u32_at(h, o).unwrap();
            let (made_by, flags, method, crc) = (g16(4), g16(8), g16(10), g32(16));
            let (packed, size) = (g32(20) as u64, g32(24) as u64);
            let (n, x, c) = (g16(28) as usize, g16(30) as usize, g16(32) as usize);
            let (mode, local) = (g32(38) >> 16, g32(42) as usize);
            let raw = bytes.get(p + 46..p + 46 + n).ok_or_else(broken)?;
            p += 46 + n + x + c;
            if flags & 1 != 0 || flags & 0x40 != 0 {
                return Err("The package is locked with a password.".into());
            }
            let name = std::str::from_utf8(raw).map_err(|_| "A file name in the package cannot be read.".to_string())?.to_string();
            safe_name(&name)?;
            // on systems that keep it, the kind of file: only plain files and folders
            if made_by >> 8 == 3 && !matches!(mode & 0o170000, 0 | 0o100000 | 0o040000) {
                return Err(format!("The package has a link or a special file in it: “{name}”."));
            }
            if packed == 0xffff_ffff || size == 0xffff_ffff || local == 0xffff_ffff {
                return Err("This kind of archive (split or very large) cannot be a plugin.".into());
            }
            let folder = name.ends_with('/');
            let plain = name.strip_suffix('/').unwrap_or(&name).to_string();
            // "A.py" and "a.py" are one file on many systems
            if !seen.insert(plain.to_lowercase()) {
                return Err(format!("The package has the same file twice: “{plain}”."));
            }
            let mut above = plain.to_lowercase();
            while let Some(i) = above.rfind('/') {
                above.truncate(i);
                folders.insert(above.clone());
            }
            if !folder {
                files.insert(plain.to_lowercase());
            }
            if !matches!(method, 0 | 8) {
                return Err("The package is packed in a way that is not supported.".into());
            }
            total += size;
            if packed > MOST_PACKED || total > MOST_UNPACKED {
                return Err(format!("The package is larger than {} MB when unpacked.", MOST_UNPACKED >> 20));
            }
            // nothing packs program text or pictures a thousand times smaller
            if size > 1 << 20 && size / packed.max(1) > 200 {
                return Err("The package looks like a trap: a small file that unpacks to a huge one.".into());
            }
            // the same facts in front of the file itself
            let l = bytes.get(local..local + 30).ok_or_else(broken)?;
            if !l.starts_with(b"PK\x03\x04") || u16_at(l, 8) != Some(method) || u16_at(l, 6).unwrap() & 1 != 0 {
                return Err(broken());
            }
            let (ln, lx) = (u16_at(l, 26).unwrap() as usize, u16_at(l, 28).unwrap() as usize);
            if bytes.get(local + 30..local + 30 + ln) != Some(raw) {
                return Err("The package says two different things about its files.".into());
            }
            let streamed = flags & 8 != 0;
            if !streamed && (u32_at(l, 14) != Some(crc) || u32_at(l, 18) != Some(packed as u32) || u32_at(l, 22) != Some(size as u32)) {
                return Err("The package says two different things about its files.".into());
            }
            let from = local + 30 + ln + lx;
            let to = from.checked_add(packed as usize).filter(|e| *e <= at).ok_or_else(broken)?;
            if folder && size != 0 {
                return Err(broken());
            }
            spans.push((local, to));
            entries.push(Entry { name, folder, size, method, crc, from, to });
        }
        if p != end {
            return Err(broken());
        }
        if files.intersection(&folders).next().is_some() {
            return Err("The package uses one name for a file and for a folder.".into());
        }
        // files that share their bytes are another way to make much out of little
        spans.sort_unstable();
        if spans.windows(2).any(|w| w[0].1 > w[1].0) {
            return Err("The package looks like a trap: its files lie on top of each other.".into());
        }
        Ok(Zip { bytes, entries })
    }

    /// The content of one file, checked against its size and sum.
    pub fn read(&self, e: &Entry) -> Result<Vec<u8>, String> {
        let damaged = || format!("“{}” in the package is damaged.", e.name);
        let packed = &self.bytes[e.from..e.to];
        let data = if e.method == 0 {
            packed.to_vec()
        } else {
            let mut out = vec![0u8; e.size as usize];
            let mut d = Box::<DecompressorOxide>::default();
            // the buffer has exactly the promised size: more cannot come out
            let (status, used, got) = decompress(&mut d, packed, &mut out, 0, inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF);
            if status != TINFLStatus::Done || got as u64 != e.size || used != packed.len() {
                return Err(damaged());
            }
            out
        };
        if data.len() as u64 != e.size || crc32(&data) != e.crc {
            return Err(damaged());
        }
        Ok(data)
    }

    pub fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }
}

/// Packs files into a zip archive (for packages with pictures in them).
pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut table = Vec::new();
    for (name, data) in files {
        let crc = crc32(data);
        let small = miniz_oxide::deflate::compress_to_vec(data, 6);
        let (method, body): (u16, &[u8]) = if small.len() < data.len() { (8, &small) } else { (0, data) };
        let at = out.len() as u32;
        // version, flags (UTF-8 names), method, time and date (1980-01-01: the same input gives the same file)
        let mut head = Vec::new();
        for v in [20u16, 0x800, method, 0, 0x21] {
            head.extend(v.to_le_bytes());
        }
        for v in [crc, body.len() as u32, data.len() as u32] {
            head.extend(v.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend(0u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(body);
        table.extend(b"PK\x01\x02");
        table.extend((3u16 << 8 | 20).to_le_bytes());
        table.extend(&head);
        table.extend([0u8; 6]); // comment, disk, inner marks
        table.extend((0o100644u32 << 16).to_le_bytes());
        table.extend(at.to_le_bytes());
        table.extend(name.as_bytes());
    }
    let at = out.len() as u32;
    out.extend(&table);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((table.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

/// A name for the plugin's file that Python can import and that takes nobody's place. The slicer imports a plugin by
/// the name of its file: "json.py" would become everybody's json, "my.plugin.py" would not be found at all.
pub fn file_stem(wanted: &str) -> String {
    let mut s = String::new();
    for c in wanted.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            s.push(c);
        } else if !s.ends_with('_') && !s.is_empty() {
            s.push('_');
        }
        if s.len() >= 60 {
            break;
        }
    }
    let s = s.trim_matches('_');
    let low = s.to_lowercase();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit()) || is_taken(&low) { format!("plugin_{s}").trim_end_matches('_').to_string() } else { s.to_string() }
}

/// Names that belong to Python, to the slicer or to packages other plugins need.
pub fn is_taken(low: &str) -> bool {
    const PACKAGES: [&str; 12] = ["orca", "numpy", "pip", "packages", "site", "pillow", "pil", "scipy", "requests", "setuptools", "pybind11_builtins", "usercustomize"];
    crate::names::is_library_module(low) || crate::names::is_word_of_the_language(low) || PACKAGES.contains(&low) || ["true", "false", "none", "__main__"].contains(&low)
        // "nt" and "_winapi" are only on some systems, the names count everywhere
        || low.starts_with("__")
}

/// Is this file name fine as it is? The reason when not.
pub fn name_problem(stem: &str) -> Option<String> {
    if stem.is_empty() || stem.starts_with('.') || !stem.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || stem.starts_with(|c: char| c.is_ascii_digit()) {
        return Some(format!("The slicer cannot load a file called “{stem}.py”: the name may only have letters, digits and “_”."));
    }
    is_taken(&stem.to_lowercase()).then(|| format!("The name “{stem}” belongs to Python or to the slicer. A plugin with this name would break other plugins."))
}

/// Why a file that is already in the plugin folder under this name must not be loaded. (Spaces and brackets are fine for
/// Python here, a dot is not.)
pub fn cannot_load(stem: &str) -> Option<String> {
    if stem.contains('.') {
        return Some(format!("The slicer cannot load a file called “{stem}.py”: there must be no dot in the name. Install it from the plugin list, that gives it a better name."));
    }
    is_taken(&stem.to_lowercase()).then(|| name_problem(stem).unwrap_or_default())
}

/// Text of a `.py` file: UTF-8 (with or without mark), not too long, no zero bytes.
pub fn plugin_text(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MOST_TEXT {
        return Err(format!("The file is too large for a plugin (more than {} MB).", MOST_TEXT >> 20));
    }
    let b = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let t = std::str::from_utf8(b).map_err(|_| "This is not a text file, so it is not a plugin.".to_string())?;
    if t.contains('\0') {
        return Err("This is not a text file, so it is not a plugin.".into());
    }
    Ok(t.to_string())
}

#[derive(Debug, Default)]
pub struct Package {
    pub wheel: bool,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub icon: String,
    pub dependencies: Vec<String>,
    /// the program text: of the `.py`, or all of the package's own files one after the other
    pub sources: Vec<(String, String)>,
    pub files: usize,
    pub size: u64,
    /// what it is safe to call the file
    pub stem: String,
}

fn meta(text: &str, key: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in text.lines() {
        if l.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = l.split_once(':') && k.eq_ignore_ascii_case(key) {
            out.push(v.trim().chars().filter(|c| !c.is_control()).take(400).collect());
        }
    }
    out
}

/// Reads a plugin file completely, without installing or running anything of it.
pub fn inspect(file_name: &str, bytes: &[u8]) -> Result<Package, String> {
    let low = file_name.to_lowercase();
    let stem = file_name.rsplit('/').next().unwrap_or("").rsplit_once('.').map_or(file_name, |s| s.0);
    if low.ends_with(".py") {
        let text = plugin_text(bytes)?;
        let h = crate::header::read(&text);
        if h.name.is_empty() {
            return Err("This Python file is not a plugin: the title block with the name is missing at its top.".into());
        }
        return Ok(Package {
            wheel: false, name: h.name, author: h.author, version: h.version, description: h.description, icon: h.icon, dependencies: h.dependencies,
            size: bytes.len() as u64, files: 1, stem: file_stem(stem), sources: vec![(format!("{}.py", file_stem(stem)), text)],
        });
    }
    if !low.ends_with(".whl") {
        return Err("A plugin is a file that ends in .py or .whl.".into());
    }
    if bytes.len() as u64 > MOST_PACKED {
        return Err(format!("The file is too large for a plugin (more than {} MB).", MOST_PACKED >> 20));
    }
    let z = Zip::open(bytes)?;
    let info: Vec<&str> = z.entries.iter().filter_map(|e| e.name.split_once(".dist-info/").filter(|p| !p.0.contains('/')).map(|p| p.0)).collect();
    let first = info.first().copied().ok_or("The package does not say what it is (no .dist-info folder).")?;
    if info.iter().any(|i| *i != first) {
        return Err("The package says twice what it is.".into());
    }
    let read = |n: &str| -> Result<String, String> {
        let e = z.find(&format!("{first}.dist-info/{n}")).ok_or(format!("The package is not complete: {n} is missing."))?;
        if e.size > MOST_TEXT as u64 {
            return Err(BROKEN.into());
        }
        String::from_utf8(z.read(e)?).map_err(|_| BROKEN.to_string())
    };
    let m = read("METADATA")?;
    read("WHEEL")?;
    let record = read("RECORD")?;
    if record.trim().is_empty() {
        return Err("The package is not complete: its list of files is empty.".into());
    }
    // every file is read once: damaged ones are found now, not while the plugin runs
    let mut p = Package { wheel: true, files: z.entries.iter().filter(|e| !e.folder).count(), size: z.entries.iter().map(|e| e.size).sum(), ..Package::default() };
    let mut text_size = 0;
    for e in z.entries.iter().filter(|e| !e.folder) {
        let data = z.read(e)?;
        if e.name.ends_with(".py") {
            let t = plugin_text(&data).map_err(|_| format!("“{}” in the package is not a readable program text.", e.name))?;
            text_size += t.len();
            if text_size < 4 * MOST_TEXT {
                p.sources.push((e.name.clone(), t));
            }
            let top = e.name.split('/').next().unwrap_or("").trim_end_matches(".py").to_string();
            if is_taken(&top.to_lowercase()) {
                return Err(name_problem(&top).unwrap_or_default());
            }
        }
        if e.name.ends_with(".pth") {
            return Err("The package wants to change how Python starts (.pth file).".into());
        }
    }
    let one = |k: &str| meta(&m, k).into_iter().next().unwrap_or_default();
    p.name = one("Name");
    p.version = one("Version");
    if p.name.is_empty() || p.version.is_empty() {
        return Err("The package does not say its name and version.".into());
    }
    p.author = one("Author");
    if p.author.is_empty() {
        p.author = one("Author-email");
    }
    p.description = one("Summary");
    p.dependencies = meta(&m, "Requires-Dist").into_iter().filter(|d| !d.contains("extra ==")).collect();
    // the entry of a wheel keeps its file name: it says for which system it is
    p.stem = stem.to_string();
    if stem.is_empty() || stem.starts_with('.') || !stem.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+')) {
        p.stem = format!("{}-{}-py3-none-any", file_stem(&p.name), p.version.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect::<String>());
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wheel(extra: &[(&str, &[u8])]) -> Vec<u8> {
        let mut f: Vec<(String, Vec<u8>)> = vec![
            ("waves/__init__.py".into(), b"import orca\n".to_vec()),
            ("waves/big.bin".into(), (0..60000u32).flat_map(|i| (i % 251).to_le_bytes()).collect()),
            ("waves-1.0.dist-info/METADATA".into(), b"Metadata-Version: 2.1\nName: waves\nVersion: 1.0\nSummary: Makes waves\nAuthor: Kim\nRequires-Dist: numpy>=1\nRequires-Dist: x; extra == 'y'\n\nName: other\n".to_vec()),
            ("waves-1.0.dist-info/WHEEL".into(), b"Wheel-Version: 1.0\nTag: py3-none-any\n".to_vec()),
            ("waves-1.0.dist-info/RECORD".into(), b"waves/__init__.py,,\n".to_vec()),
        ];
        f.extend(extra.iter().map(|(n, d)| (n.to_string(), d.to_vec())));
        zip(&f)
    }

    #[test]
    fn a_good_package() {
        let p = inspect("waves-1.0-py3-none-any.whl", &wheel(&[])).unwrap();
        assert_eq!((p.name.as_str(), p.version.as_str(), p.author.as_str(), p.dependencies.as_slice()), ("waves", "1.0", "Kim", &["numpy>=1".to_string()][..]));
        assert_eq!((p.files, p.stem.as_str(), p.sources.len()), (5, "waves-1.0-py3-none-any", 1));
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn names_that_break_out() {
        for n in ["../evil.py", "/etc/passwd", "a/../../b", "C:\\x", "C:x", "a\\b", "a//b", "./a", "a\nb", "a\u{202e}b", ".install_state.json", "a/.INSTALL_STATE.json", &"d/".repeat(30), &"x".repeat(500)] {
            let e = inspect("w.whl", &wheel(&[(n, b"x")])).unwrap_err();
            assert!(e.contains("not allowed"), "{n:?}: {e}");
        }
        assert!(inspect("w.whl", &wheel(&[("json.py", b"")])).unwrap_err().contains("belongs to Python"));
        assert!(inspect("w.whl", &wheel(&[("orca/__init__.py", b"")])).is_err());
        assert!(inspect("w.whl", &wheel(&[("x.pth", b"import os")])).is_err());
        assert!(inspect("w.whl", &wheel(&[("WAVES/__init__.py", b"")])).unwrap_err().contains("twice"));
        assert!(inspect("w.whl", &wheel(&[("waves", b"")])).unwrap_err().contains("folder"));
        assert!(inspect("w.whl", &wheel(&[("b-2.dist-info/METADATA", b"")])).unwrap_err().contains("twice"));
    }

    #[test]
    fn traps() {
        // 300 MB of zeros in a small file, and a table that lies about it
        let bomb = zip(&[("a.py".into(), vec![0; 80 << 20])]);
        assert!(bomb.len() < 1 << 20);
        assert!(Zip::open(&bomb).unwrap_err().contains("trap"));
        let mut lie = zip(&[("a.py".into(), vec![b'x'; 900 << 10])]);
        for at in [22, lie.windows(4).position(|w| w == b"PK\x01\x02").unwrap() + 24] {
            lie[at..at + 4].copy_from_slice(&5u32.to_le_bytes());
        }
        let z = Zip::open(&lie).unwrap();
        assert!(z.read(&z.entries[0]).is_err());
        // a link
        let mut link = zip(&[("a".into(), b"/data/data".to_vec())]);
        let t = link.windows(4).position(|w| w == b"PK\x01\x02").unwrap() + 38;
        link[t..t + 4].copy_from_slice(&(0o120777u32 << 16).to_le_bytes());
        assert!(Zip::open(&link).unwrap_err().contains("link"));
        // a name in front of the file that differs from the one in the table
        let mut two = zip(&[("good.py".into(), b"x".to_vec())]);
        two[30] = b'f';
        assert!(Zip::open(&two).unwrap_err().contains("two different"));
        // two entries that share their bytes
        let z = zip(&[("a.py".into(), b"xxxxxxxx".to_vec()), ("a.pz".into(), b"xxxxxxxx".to_vec())]);
        let mut o = z.clone();
        let t2 = o.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap();
        o[t2 + 42..t2 + 46].copy_from_slice(&0u32.to_le_bytes());
        assert!(Zip::open(&o).is_err());
    }

    #[test]
    fn every_damage_is_noticed_or_harmless() {
        let good = wheel(&[]);
        let whole: Vec<Vec<u8>> = { let z = Zip::open(&good).unwrap(); z.entries.iter().map(|e| z.read(e).unwrap()).collect() };
        // cut off anywhere
        for n in (0..good.len()).step_by(7) {
            assert!(inspect("w.whl", &good[..n]).is_err(), "cut at {n}");
        }
        // every byte turned around: an error, or exactly the same content
        for i in 0..good.len() {
            let mut b = good.clone();
            b[i] ^= 0x41;
            if let Ok(z) = Zip::open(&b) {
                for (e, w) in z.entries.iter().zip(&whole) {
                    if let Ok(d) = z.read(e) {
                        assert_eq!(&d, w, "byte {i}");
                    }
                }
            }
            let _ = inspect("w.whl", &b);
        }
        // pure noise
        let mut r = 7u64;
        for n in 0..300 {
            let noise: Vec<u8> = (0..n * 3).map(|_| { r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (r >> 40) as u8 }).collect();
            assert!(inspect("w.whl", &noise).is_err());
        }
    }

    #[test]
    fn file_names() {
        let cases = [("Twist", "Twist"), ("my plugin (1)", "my_plugin_1"), ("json", "plugin_json"), ("orca", "plugin_orca"), ("", "plugin"), ("...", "plugin"), ("3d", "plugin_3d"), ("a.b", "a_b"),
                     ("../../x", "x"), ("\u{1f600}", "plugin"), ("Numpy", "plugin_Numpy"), ("class", "plugin_class"), ("m\u{fc}ller", "m_ller"), ("__init__", "init"), ("con", "con")];
        for (a, b) in cases {
            assert_eq!(file_stem(a), b, "{a}");
            assert!(name_problem(&file_stem(a)).is_none(), "{a}");
        }
        assert!(file_stem(&"x".repeat(999)).len() <= 67);
        assert!(name_problem("os").is_some() && name_problem("a b").is_some() && name_problem(".x").is_some() && name_problem("").is_some() && name_problem("Twist").is_none());
    }

    #[test]
    fn single_files() {
        let good = "# /// script\n# [tool.orcaslicer.plugin]\n# name = \"T\"\n# ///\nimport orca\n";
        assert_eq!(inspect("json.py", good.as_bytes()).unwrap().stem, "plugin_json");
        assert_eq!(inspect("a.PY", format!("\u{feff}{good}").as_bytes()).unwrap().name, "T");
        assert!(inspect("a.py", b"print(1)").unwrap_err().contains("title block"));
        assert!(inspect("a.py", b"\xff\xfe").unwrap_err().contains("not a text"));
        assert!(inspect("a.py", b"a\0b").is_err() && inspect("a.py", b"").is_err() && inspect("a.exe", b"").is_err() && inspect("", b"").is_err());
        assert!(inspect("a.py", &vec![b' '; MOST_TEXT + 1]).unwrap_err().contains("too large"));
    }
}
