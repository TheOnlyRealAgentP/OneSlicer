//! Which packages a plugin needs, and whether they are all here already. The slicer runs its package installer every time
//! a plugin is turned on; without the internet that fails even when nothing is missing. So this looks first.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// "Foo.Bar_baz" -> "foo-bar-baz"
fn plain_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        if matches!(c, '-' | '_' | '.') {
            if !out.ends_with('-') {
                out.push('-');
            }
        } else {
            out.push(c.to_ascii_lowercase());
        }
    }
    out
}

/// A version so that later ones are larger: epoch, numbers, (kind, number) of a preview, after, development.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Version(u64, Vec<u64>, i8, u64, u64, u64);

fn version(s: &str) -> Option<Version> {
    let s = s.trim().to_ascii_lowercase();
    let s = s.strip_prefix('v').unwrap_or(&s);
    let s = s.split('+').next()?;
    let (epoch, s) = s.split_once('!').map_or(Some((0, s)), |(e, r)| Some((e.parse().ok()?, r)))?;
    let end = s.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s.len());
    let mut numbers: Vec<u64> = s[..end].trim_end_matches('.').split('.').map(str::parse).collect::<Result<_, _>>().ok()?;
    while numbers.len() > 1 && numbers.last() == Some(&0) {
        numbers.pop();
    }
    let mut rest = &s[end..];
    let (mut kind, mut n, mut post, mut dev) = (3i8, 0, 0, u64::MAX);
    while !rest.is_empty() {
        rest = rest.trim_start_matches(['.', '-', '_']);
        let w = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let word = &rest[..w];
        rest = rest[w..].trim_start_matches(['.', '-', '_']);
        let d = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
        let number = if d == 0 { 0 } else { rest[..d].parse().ok()? };
        rest = &rest[d..];
        match word {
            "a" | "alpha" => (kind, n) = (0, number),
            "b" | "beta" => (kind, n) = (1, number),
            "rc" | "c" | "pre" | "preview" => (kind, n) = (2, number),
            "post" | "rev" | "r" => post = number + 1,
            "" if d > 0 => post = number + 1,
            "dev" => dev = number,
            _ => return None,
        }
    }
    if dev != u64::MAX && kind == 3 && post == 0 {
        kind = -1;
    }
    Some(Version(epoch, numbers, kind, n, post, dev))
}

/// Does this version fit to ">=1.2,<2"? None: not understood.
fn fits(have: &str, want: &str) -> Option<bool> {
    let v = version(have)?;
    let mut all = true;
    for w in want.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let n = w.find(|c| !matches!(c, '<' | '>' | '=' | '!' | '~')).unwrap_or(w.len());
        let (op, x) = (&w[..n], w[n..].trim());
        if op == "===" {
            all &= x == have.trim();
            continue;
        }
        if let Some(start) = x.strip_suffix(".*") {
            let s = version(start)?;
            let k = start.split('!').next_back()?.split('.').count();
            let same = s.0 == v.0 && (0..k).all(|i| s.1.get(i).unwrap_or(&0) == v.1.get(i).unwrap_or(&0));
            all &= match op { "==" => same, "!=" => !same, _ => return None };
            continue;
        }
        let y = version(x)?;
        let c = v.cmp(&y);
        all &= match op {
            "==" => c == Ordering::Equal,
            "!=" => c != Ordering::Equal,
            ">=" => c != Ordering::Less,
            "<=" => c != Ordering::Greater,
            ">" => c == Ordering::Greater,
            "<" => c == Ordering::Less && !(y.2 == 3 && v.1 == y.1), // "<2" does not mean 2.0rc1
            "~=" => {
                let k = x.split('.').filter(|p| p.starts_with(|c: char| c.is_ascii_digit())).count();
                c != Ordering::Less && k > 1 && (0..k - 1).all(|i| y.1.get(i).unwrap_or(&0) == v.1.get(i).unwrap_or(&0))
            }
            _ => return None,
        };
    }
    Some(all)
}

/// Is a condition like `python_version < "3.9" and extra == "x"` true here? None: not understood.
fn holds(marker: &str, extras: &[String]) -> Option<bool> {
    if marker.contains(['(', ')']) {
        return None;
    }
    let mut any = false;
    for part in marker.split(" or ") {
        let mut all = true;
        for t in part.split(" and ").map(str::trim) {
            let i = t.find(['<', '>', '=', '!', '~'])?;
            let name = t[..i].trim();
            let n = t[i..].find(|c| !matches!(c, '<' | '>' | '=' | '!' | '~'))?;
            let (op, value) = (&t[i..i + n], t[i + n..].trim().trim_matches(['"', '\'']));
            all &= match (name, op) {
                ("python_version" | "python_full_version" | "implementation_version", _) => fits("3.14", &format!("{op}{value}"))?,
                ("extra", "==") => extras.iter().any(|e| plain_name(e) == plain_name(value)),
                ("extra", "!=") => !extras.iter().any(|e| plain_name(e) == plain_name(value)),
                (_, "==" | "!=") => {
                    let have = match name { "sys_platform" => "android", "platform_system" => "Android", "os_name" => "posix", "implementation_name" => "cpython", "platform_python_implementation" => "CPython", "platform_machine" => std::env::consts::ARCH, _ => return None };
                    (have == value) == (op == "==")
                }
                _ => return None,
            };
        }
        any |= all;
    }
    Some(any)
}

struct Need {
    name: String,
    extras: Vec<String>,
    version: String,
    marker: String,
}

/// `requests[socks]>=2,<3; python_version > "3.8"`, `name @ https://…`, `name (>=1)`
fn read(line: &str) -> Need {
    let (what, marker) = line.split_once(';').unwrap_or((line, ""));
    let what = what.split(" @ ").next().unwrap_or(what).trim();
    let end = what.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))).unwrap_or(what.len());
    let (name, mut rest) = (&what[..end], what[end..].trim());
    let mut extras = Vec::new();
    if let Some((e, r)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
        extras = e.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        rest = r.trim();
    }
    Need { name: plain_name(name), extras, version: rest.trim_start_matches('(').trim_end_matches(')').replace(' ', ""), marker: marker.trim().into() }
}

struct There {
    version: String,
    needs: Vec<String>,
    whole: bool,
}

/// Looks into the folder where packages are installed. All files of a package have to be there in their full size: an
/// installation that was broken off counts as nothing.
fn there(folder: &Path, name: &str) -> Option<There> {
    for d in fs::read_dir(folder).ok()?.flatten() {
        let f = d.file_name().to_string_lossy().into_owned();
        let Some(stem) = f.strip_suffix(".dist-info") else { continue };
        if plain_name(stem.rsplit_once('-').map_or(stem, |s| s.0)) != name {
            continue;
        }
        let meta = fs::read_to_string(d.path().join("METADATA")).ok()?;
        let head = meta.split("\n\n").next().unwrap_or("").replace('\r', "");
        let all = |k: &str| head.lines().filter_map(|l| l.split_once(':')).filter(|l| l.0.eq_ignore_ascii_case(k)).map(|l| l.1.trim().to_string()).collect::<Vec<_>>();
        let record = fs::read_to_string(d.path().join("RECORD")).ok()?;
        let whole = record.lines().filter(|l| !l.starts_with(['"', '.', '/'])).all(|l| {
            let mut p = l.rsplitn(3, ',');
            let (size, _, file) = (p.next().unwrap_or(""), p.next(), p.next().unwrap_or(""));
            file.is_empty() || size.is_empty() || file.starts_with("bin/") || fs::metadata(folder.join(file)).is_ok_and(|m| Some(m.len()) == size.parse().ok())
        });
        return Some(There { version: all("Version").first()?.clone(), needs: all("Requires-Dist"), whole });
    }
    None
}

/// What is not there yet, of these requirements and of everything they need themselves. Empty: nothing to install.
pub fn missing(folder: &Path, wanted: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: BTreeSet<(String, Vec<String>)> = BTreeSet::new();
    let mut todo: Vec<(String, Vec<String>, bool)> = wanted.iter().map(|w| (w.clone(), Vec::new(), true)).collect();
    while let Some((line, extras, first)) = todo.pop() {
        let n = read(&line);
        // a condition that is not understood: asked for directly it counts, deeper down only the installer knows
        let applies = n.marker.is_empty() || holds(&n.marker, &extras).unwrap_or(first);
        if n.name.is_empty() || !applies || !seen.insert((n.name.clone(), n.extras.clone())) {
            continue;
        }
        match there(folder, &n.name) {
            Some(t) if t.whole && (n.version.is_empty() || fits(&t.version, &n.version) == Some(true)) => {
                todo.extend(t.needs.into_iter().map(|x| (x, n.extras.clone(), false)));
            }
            _ => out.push(n.name),
        }
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_in_order() {
        let order = ["1.0.dev1", "1.0a1", "1.0a2.dev3", "1.0a2", "1.0b1", "1.0rc1", "1.0", "1.0.post1", "1.0.1", "1.1", "1.10", "2", "2025.1", "1!0.1"];
        for w in order.windows(2) {
            assert!(version(w[0]).unwrap() < version(w[1]).unwrap(), "{w:?}");
        }
        assert_eq!(version("1.0"), version("1.0.0"));
        assert_eq!(version("v1.2-3"), version("1.2.post3"));
        assert!(version("nonsense").is_none() && version("").is_none());
    }

    #[test]
    fn what_fits() {
        for (have, want, yes) in [
            ("2.1.0", ">=1.2,<3", true), ("2.1.0", "", true), ("2.1.0", ">=2.2", false), ("2.1.0", "==2.1", true), ("2.1.3", "==2.1.*", true), ("2.10", "==2.1.*", false), ("2.1.3", "!=2.1.*", false),
            ("2.2.9", "~=2.2", true), ("2.9", "~=2.2", true), ("3.0", "~=2.2", false), ("2.2.9", "~=2.2.1", true), ("2.3.0", "~=2.2.1", false), ("2.0rc1", "<2", false), ("1.9", "<2", true), ("1.0+local", "==1.0", true), ("1.0", "===1.0", true),
        ] {
            assert_eq!(fits(have, want), Some(yes), "{have} {want}");
        }
        assert_eq!(fits("1.0", "?=3"), None);
        for (m, yes) in [("python_version >= \"3.8\"", Some(true)), ("python_version < '3.8'", Some(false)), ("extra == 'socks'", Some(true)), ("extra == \"other\"", Some(false)), ("sys_platform == 'win32' or os_name == 'posix'", Some(true)), ("sys_platform == 'win32' and os_name == 'posix'", Some(false)), ("(os_name == 'posix')", None), ("moon == 'full'", None)] {
            assert_eq!(holds(m, &["socks".into()]), yes, "{m}");
        }
        let n = read("Requests.Extra[socks, x] >= 2, < 3 ; python_version > \"3.8\"");
        assert_eq!((n.name.as_str(), n.version.as_str(), n.extras.len(), n.marker.as_str()), ("requests-extra", ">=2,<3", 2, "python_version > \"3.8\""));
        assert_eq!(read("a (>=1.0)").version, ">=1.0");
        assert_eq!(read("pkg @ https://example.org/pkg.whl").name, "pkg");
    }

    #[test]
    fn what_is_there() {
        let d = crate::files::temp("needs");
        let put = |name: &str, v: &str, needs: &str| {
            crate::files::write(&d.join(format!("{name}/__init__.py")), b"x = 1\n").unwrap();
            crate::files::write(&d.join(format!("{name}-{v}.dist-info/METADATA")), format!("Metadata-Version: 2.1\nName: {name}\nVersion: {v}\n{needs}\nRequires-Dist: not-this\n").as_bytes()).unwrap();
            crate::files::write(&d.join(format!("{name}-{v}.dist-info/RECORD")), format!("{name}/__init__.py,sha256=abc,6\n{name}-{v}.dist-info/RECORD,,\n../../bin/{name},sha256=x,99\n").as_bytes()).unwrap();
        };
        let ask = |w: &[&str]| missing(&d, &w.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(ask(&["numpy"]), ["numpy"]);
        assert!(ask(&[]).is_empty() && ask(&["x; python_version < \"3\""]).is_empty());
        put("numpy", "2.1.0", "Requires-Dist: helper>=1\nRequires-Dist: old; python_version < \"3.9\"\nRequires-Dist: socks_thing; extra == \"socks\"\n");
        assert_eq!(ask(&["numpy>=2"]), ["helper"], "what it needs itself counts too");
        put("helper", "1.5", "Requires-Dist: numpy\n");
        assert!(ask(&["numpy>=2", "NumPy"]).is_empty(), "two that need each other do not go round for ever");
        assert_eq!(ask(&["numpy<2"]), ["numpy"]);
        assert_eq!(ask(&["numpy[socks]"]), ["socks-thing"]);
        // broken off in the middle
        fs::write(d.join("numpy/__init__.py"), "x").unwrap();
        assert_eq!(ask(&["numpy"]), ["numpy"]);
        assert_eq!(missing(&d.join("nothing"), &["a".into()]), ["a"]);
        fs::remove_dir_all(d).unwrap();
    }
}
