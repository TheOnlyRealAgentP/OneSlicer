//! Codes, keys and passwords: they never show up in logs, errors or debug output.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use zeroize::Zeroizing;

/// Text that must stay private. Wiped from memory when dropped.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    pub fn new(text: impl Into<String>) -> Self {
        Self(Zeroizing::new(text.into()))
    }

    /// The text itself, only for sending it to the printer it belongs to.
    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.is_empty() { "(none)" } else { "***" })
    }
}

/// Takes the secrets of one printer out of any text before it leaves the library.
#[derive(Clone, Default)]
pub struct Scrubber {
    needles: Vec<Zeroizing<String>>,
    short: Vec<Zeroizing<String>>,
}

const SHORT: usize = 4;

impl Scrubber {
    /// `user` is needed because sign-ins are often sent as "user:password" in base64.
    pub fn new<'a>(user: &str, secrets: impl IntoIterator<Item = &'a Secret>) -> Self {
        let mut out = Self::default();
        for secret in secrets {
            out.add(user, secret);
        }
        // longer ones first, so that a part of one is not replaced before the whole
        out.needles.sort_by_key(|n| std::cmp::Reverse(n.len()));
        out.needles.dedup();
        out
    }

    fn add(&mut self, user: &str, secret: &Secret) {
        let plain = secret.expose();
        if plain.is_empty() {
            return;
        }
        if plain.len() < SHORT {
            self.short.push(Zeroizing::new(plain.to_owned()));
        } else {
            self.needles.push(Zeroizing::new(plain.to_owned()));
        }
        for form in [
            crate::net::url::encode(plain),
            serde_json::Value::from(plain).to_string().trim_matches('"').to_owned(),
            STANDARD.encode(plain),
            STANDARD.encode(format!("{user}:{plain}")),
            STANDARD.encode(plain).trim_end_matches('=').to_owned(),
        ] {
            if form.len() >= SHORT && form != plain {
                self.needles.push(Zeroizing::new(form));
            }
        }
    }

    pub fn clean(&self, text: &str) -> String {
        // a secret of one or two letters cannot be cut out of a text without showing where it was
        if self.short.iter().any(|s| text.contains(s.as_str())) {
            return "(hidden)".into();
        }
        let mut out = text.to_owned();
        for needle in &self.needles {
            if out.contains(needle.as_str()) {
                out = out.replace(needle.as_str(), "***");
            }
        }
        out
    }

    pub fn error(&self, mut error: crate::Error) -> crate::Error {
        error.detail = self.clean(&error.detail);
        self.value(&mut error.extra);
        error
    }

    /// Cleans every text inside a JSON value.
    pub fn value(&self, value: &mut serde_json::Value) {
        match value {
            serde_json::Value::String(text) => *text = self.clean(text),
            serde_json::Value::Array(list) => list.iter_mut().for_each(|v| self.value(v)),
            serde_json::Value::Object(map) => map.values_mut().for_each(|v| self.value(v)),
            _ => {}
        }
    }
}

impl std::fmt::Debug for Scrubber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Scrubber({})", self.needles.len() + self.short.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_shows_it() {
        assert_eq!(format!("{:?}", Secret::new("12345678")), "***");
        assert_eq!(format!("{:?}", Secret::default()), "(none)");
        assert!(!format!("{:?}", Scrubber::new("bblp", [&Secret::new("12345678")])).contains("1234"));
    }

    #[test]
    fn every_form_is_taken_out() {
        let secret = Secret::new("p@ss\"wörd 1");
        let scrub = Scrubber::new("maker", [&secret]);
        for form in [
            secret.expose().to_owned(),
            crate::net::url::encode(secret.expose()),
            serde_json::json!({"key": secret.expose()}).to_string(),
            STANDARD.encode(secret.expose()),
            STANDARD.encode(format!("maker:{}", secret.expose())),
        ] {
            let out = scrub.clean(&format!("GET /x?k={form} failed"));
            assert!(!out.contains(&form) && out.contains("***"), "{out}");
        }
        assert_eq!(scrub.clean("nothing here"), "nothing here");
    }

    #[test]
    fn short_and_nested_secrets() {
        let scrub = Scrubber::new("", [&Secret::new("ab"), &Secret::new("abcdef"), &Secret::new("abcd"), &Secret::default()]);
        assert_eq!(scrub.clean("x ab y"), "(hidden)");
        let scrub = Scrubber::new("", [&Secret::new("abcd"), &Secret::new("abcdef")]);
        assert_eq!(scrub.clean("abcdef abcd"), "*** ***");
        let mut value = serde_json::json!({"a": ["see abcdef", 1], "b": {"c": "abcd"}});
        scrub.value(&mut value);
        assert_eq!(value, serde_json::json!({"a": ["see ***", 1], "b": {"c": "***"}}));
    }
}
