//! The addresses people type in, and safe text inside addresses.

use crate::error::{Error, Kind, Result};

/// Where something in the network is: `http://host:port/path`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub tls: bool,
    /// A name or an address, IPv6 without the brackets.
    pub host: String,
    pub port: Option<u16>,
    /// Empty, or starts with `/` and does not end with it.
    pub path: String,
}

fn wrong(why: &str) -> Error {
    Error::new(Kind::Argument)
        .say("This is not a usable address.")
        .hint("Type the address the printer shows in its network settings, for example 192.168.1.20.")
        .detail(why.to_owned())
}

impl Place {
    /// Understands `192.168.1.20`, `printer.local:7125`, `https://host/path/`, `[fe80::1]:80`.
    pub fn parse(text: &str) -> Result<Self> {
        let text = text.trim();
        if text.is_empty() {
            return Err(wrong("empty"));
        }
        if text.len() > 1000 {
            return Err(wrong("too long"));
        }
        let (tls, rest) = match text.split_once("://") {
            Some((scheme, rest)) => match scheme.to_ascii_lowercase().as_str() {
                "http" | "ws" => (false, rest),
                "https" | "wss" => (true, rest),
                _ => return Err(wrong("unknown scheme")),
            },
            None => (false, text),
        };
        // what follows ? or # belongs to a page, not to the printer
        let rest = rest.split(['?', '#']).next().unwrap_or_default();
        let (place, path) = rest.split_once('/').unwrap_or((rest, ""));
        if place.contains('@') {
            return Err(wrong("name or password inside the address").hint("Put the name and the password into their own fields."));
        }
        let (host, port) = if let Some(inner) = place.strip_prefix('[') {
            let (host, after) = inner.split_once(']').ok_or_else(|| wrong("missing ]"))?;
            host.split('%').next().unwrap_or_default().parse::<std::net::Ipv6Addr>().map_err(|_| wrong("bad IPv6 address"))?;
            match after.strip_prefix(':') {
                Some(port) => (host, Some(port)),
                None if after.is_empty() => (host, None),
                None => return Err(wrong("text after ]")),
            }
        } else if place.matches(':').count() > 1 {
            // an IPv6 address without brackets
            place.split('%').next().unwrap_or_default().parse::<std::net::Ipv6Addr>().map_err(|_| wrong("bad IPv6 address"))?;
            (place, None)
        } else {
            match place.split_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (place, None),
            }
        };
        let host = host.trim_end_matches('.').to_ascii_lowercase();
        // behind the % of an IPv6 address stands the name of a network, such as wlan0
        let (bare, zone) = host.split_once('%').unwrap_or((&host, ""));
        let plain = |text: &str| text.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
        let fits = !bare.is_empty()
            && host.len() <= 253
            && plain(zone)
            && (host.contains(':') || (plain(&host) && !host.split('.').any(str::is_empty)));
        if !fits {
            return Err(wrong("bad name"));
        }
        let port = match port {
            Some(port) => match port.parse::<u16>() {
                Ok(port) if port > 0 => Some(port),
                _ => return Err(wrong("bad port")),
            },
            None => None,
        };
        let path: String = path.trim_end_matches('/').to_owned();
        if path.bytes().any(|b| b <= b' ' || b == 0x7f || b >= 0x80) || path.split('/').any(|p| p == ".." || p == ".") {
            return Err(wrong("bad path"));
        }
        let path = if path.is_empty() { path } else { format!("/{path}") };
        Ok(Self { tls, host, port, path })
    }

    pub fn port_or(&self, port: u16) -> u16 {
        self.port.unwrap_or(port)
    }

    /// The same place seen from the root, with another port.
    pub fn with_port(&self, tls: bool, port: u16) -> Self {
        Self { tls, host: self.host.clone(), port: Some(port), path: String::new() }
    }

    /// The host as it is written inside addresses and `Host:` lines.
    pub fn host_text(&self) -> String {
        host_text(&self.host)
    }

    /// `http://host:port/path`, without a port that goes without saying.
    pub fn text(&self) -> String {
        let scheme = if self.tls { "https" } else { "http" };
        let usual = if self.tls { 443 } else { 80 };
        match self.port {
            Some(port) if port != usual => format!("{scheme}://{}:{port}{}", self.host_text(), self.path),
            _ => format!("{scheme}://{}{}", self.host_text(), self.path),
        }
    }
}

pub fn host_text(host: &str) -> String {
    if host.contains(':') { format!("[{host}]") } else { host.to_owned() }
}

/// Percent encoding for one part of a path or a query (everything but letters, digits and `-._~`).
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Like [`encode`], but leaves the slashes between folders.
pub fn encode_path(path: &str) -> String {
    path.split('/').map(encode).collect::<Vec<_>>().join("/")
}

/// The reverse of [`encode`]; wrong codes stay as they are.
pub fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let code = (bytes[i] == b'%').then(|| bytes.get(i + 1..i + 3)).flatten().and_then(|hex| std::str::from_utf8(hex).ok());
        match code.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) if !code.unwrap_or_default().starts_with('+') => {
                out.push(byte);
                i += 3;
            }
            _ => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A query such as `a=1&b=x%20y`.
pub fn query(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(key, value)| format!("{}={}", encode(key), encode(value))).collect::<Vec<_>>().join("&")
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn what_people_type() {
        for (text, want) in [
            ("192.168.1.20", "http://192.168.1.20"),
            (" 192.168.1.20 ", "http://192.168.1.20"),
            ("printer.local:7125", "http://printer.local:7125"),
            ("Printer.Local.", "http://printer.local"),
            ("https://Octopi.local/octoprint/", "https://octopi.local/octoprint"),
            ("https://host:443", "https://host"),
            ("http://host:80/a/b?x=1#y", "http://host/a/b"),
            ("[fe80::1]:81", "http://[fe80::1]:81"),
            ("fe80::1", "http://[fe80::1]"),
            ("[fe80::1%wlan0]", "http://[fe80::1%wlan0]"),
            ("ws://1.2.3.4:9999/", "http://1.2.3.4:9999"),
        ] {
            assert_eq!(Place::parse(text).unwrap().text(), want, "{text}");
        }
    }

    #[test]
    fn what_cannot_be_used() {
        for text in [
            "",
            " ",
            "http://",
            "ftp://x",
            "a b",
            "x:0",
            "x:70000",
            "x:",
            "user:pw@host",
            "http://user@host",
            "[fe80::1",
            "[::1]x",
            "1:2:3",
            "a..b",
            "host/../x",
            "host/a b",
            "häst",
            "host/\r\nX: y",
            "-/ä",
            "::%\0\n//",
            "[fe80::1%a b]",
        ] {
            let error = Place::parse(text).expect_err(text);
            assert_eq!(error.kind, Kind::Argument, "{text}");
        }
        assert!(Place::parse(&"a".repeat(2000)).is_err());
    }

    #[test]
    fn encoding() {
        assert_eq!(encode("a b/ä&=.gcode"), "a%20b%2F%C3%A4%26%3D.gcode");
        assert_eq!(encode_path("a b/ä.gcode"), "a%20b/%C3%A4.gcode");
        assert_eq!(decode("a%20b%2f%zz%4"), "a b/%zz%4");
        assert_eq!(decode("%+1"), "%+1");
        assert_eq!(query(&[("name", "0:/a b"), ("x", "")]), "name=0%3A%2Fa%20b&x=");
    }

    proptest! {
        #[test]
        fn encoded_text_comes_back(text in ".*") {
            let coded = encode(&text);
            prop_assert!(coded.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~%".contains(&b)));
            prop_assert_eq!(decode(&coded), text);
        }

        #[test]
        fn any_address_is_handled(text in ".{0,80}") {
            if let Ok(place) = Place::parse(&text) {
                prop_assert_eq!(Place::parse(&place.text()).unwrap().text(), place.text());
                prop_assert!(!place.text().bytes().any(|b| b <= b' '));
            }
        }

        #[test]
        fn decode_never_panics(text in "[%a-f0-9+é]{0,20}") {
            decode(&text);
        }
    }
}
