//! Web addresses, read in one strict way. What different programs could read differently is refused.

use std::fmt;

/// An https address: a plain host name and what follows it, without a fragment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub host: String,
    /// path and query, starts with '/', only printable ASCII
    pub rest: String,
}

/// Longer addresses are no use to anybody.
const LONGEST: usize = 8192;

impl Address {
    /// Only https, no name or password, no other port, no odd characters in the host.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim_matches(' ');
        if text.len() > LONGEST || text.chars().any(char::is_control) {
            return None;
        }
        let rest = strip(text, "https://")?;
        let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
        let (host, rest) = rest.split_at(end);
        let host = strip_end(host, ":443").to_ascii_lowercase();
        let host = host.strip_suffix('.').unwrap_or(&host);
        let label = |l: &str| !l.is_empty() && l.len() < 64 && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        // an address of numbers is never one of the sites
        if rest.starts_with('\\')
            || host.len() > 253
            || !host.contains('.')
            || !host.split('.').all(label)
            || host.ends_with(|c: char| c.is_ascii_digit())
        {
            return None;
        }
        let rest = rest.split('#').next().unwrap_or_default();
        let mut out = String::from(if rest.starts_with('/') { "" } else { "/" });
        for b in rest.bytes() {
            match b {
                b'!'..=b'~' if !matches!(b, b'\\' | b'"' | b'<' | b'>' | b'`' | b'{' | b'}' | b'|' | b'^') => out.push(b as char),
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
        Some(Self { host: host.into(), rest: out })
    }

    pub fn path(&self) -> &str {
        self.rest.split('?').next().unwrap_or_default()
    }

    /// The last part of the path, decoded.
    pub fn file_name(&self) -> String {
        decode(self.path().rsplit('/').next().unwrap_or_default()).unwrap_or_default()
    }

    pub fn within(&self, domain: &str) -> bool {
        self.host.strip_suffix(domain).is_some_and(|front| front.is_empty() || front.ends_with('.'))
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "https://{}{}", self.host, self.rest)
    }
}

/// What follows `start`, whatever its letters' case.
pub fn strip<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    text.get(..start.len()).filter(|front| front.eq_ignore_ascii_case(start)).map(|_| &text[start.len()..])
}

fn strip_end<'a>(text: &'a str, end: &str) -> &'a str {
    text.strip_suffix(end).unwrap_or(text)
}

/// Resolves %XX. `None` if the result is no text.
pub fn decode(text: &str) -> Option<String> {
    let hex = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
    let (bytes, mut out, mut i) = (text.as_bytes(), Vec::with_capacity(text.len()), 0);
    while let Some(&b) = bytes.get(i) {
        match (b, bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(high), Some(low)) => {
                out.push(high * 16 + low);
                i += 3;
            }
            _ => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_one_way_only() {
        let read = |t: &str| Address::read(t).map(|a| a.to_string());
        assert_eq!(read("HTTPS://Files.Printables.COM/a b.stl#x").as_deref(), Some("https://files.printables.com/a%20b.stl"));
        assert_eq!(read("https://printables.com").as_deref(), Some("https://printables.com/"));
        assert_eq!(read("https://printables.com.:443?x=1").as_deref(), Some("https://printables.com/?x=1"));
        assert_eq!(read("https://printables.com/Schlüssel.stl").as_deref(), Some("https://printables.com/Schl%C3%BCssel.stl"));
        assert_eq!(read(r"https://printables.com/a\..\b").as_deref(), Some("https://printables.com/a%5C..%5Cb"));
        for bad in [
            "",
            "https://",
            "https:///x",
            "http://printables.com/x",
            "//printables.com",
            "printables.com",
            "https:printables.com",
            "ftp://printables.com",
            "https://user@printables.com/x",
            "https://printables.com:pw@evil.example/",
            r"https://evil.example\@printables.com/",
            r"https://printables.com\.evil.example/",
            "https://printables.com:8443/",
            "https://printables.com:/",
            "https://print\u{430}bles.com/",
            "https://127.0.0.1/x",
            "https://[::1]/x",
            "https://2130706433/",
            "https://localhost/",
            "https://printables..com/",
            "https://printables.com%2eevil.example/",
            "https://printables.com\n.evil.example/",
            "https://printables.com\0/",
            "https://a b.printables.com/",
            " \thttps://printables.com/",
        ] {
            assert_eq!(read(bad), None, "{bad:?}");
        }
        assert_eq!(read(&format!("https://printables.com/{}", "a".repeat(9000))), None);
    }

    #[test]
    fn decodes() {
        assert_eq!(decode("a%20b%2").as_deref(), Some("a b%2"));
        assert_eq!(decode("%C3%BC%zz").as_deref(), Some("ü%zz"));
        assert_eq!(decode("%FF"), None);
    }

    #[test]
    fn only_real_parts_of_a_domain() {
        let at = |t: &str| Address::read(t).unwrap();
        assert!(at("https://printables.com/").within("printables.com") && at("https://files.printables.com/").within("printables.com"));
        assert!(
            !at("https://notprintables.com/").within("printables.com")
                && !at("https://printables.com.evil.example/").within("printables.com")
        );
    }
}
