//! Reading JSON from printers without trusting it: numbers may be texts, fields may be missing, of another type, new or huge.

use crate::error::{Error, Kind, Result};
use serde_json::Value;

/// Texts from a printer are shown to people, nobody needs more than this.
pub const TEXT_MAX: usize = 300;

static NOTHING: Value = Value::Null;

/// Parses an answer. The size was limited while it was read; `serde_json` limits the nesting.
pub fn parse(bytes: &[u8]) -> Result<Value> {
    serde_json::from_slice(bytes).map_err(|e| Error::new(Kind::Protocol).detail(format!("not JSON: {e}")))
}

/// Forgiving access to the fields of a [`Value`].
pub trait Look {
    /// The value at a path such as `print.ams.ams` or `0.name`; `Null` when there is none.
    fn at(&self, path: &str) -> &Value;
    /// The value of exactly this key, for keys that have dots or spaces in them.
    fn key(&self, key: &str) -> &Value;
    fn num(&self, path: &str) -> Option<f64>;
    fn int(&self, path: &str) -> Option<i64>;
    /// Clean text for people; numbers become text.
    fn text(&self, path: &str) -> Option<String>;
    /// Exactly what was sent, for ids and file names that are sent back later.
    fn raw(&self, path: &str) -> Option<&str>;
    fn flag(&self, path: &str) -> Option<bool>;
    fn list(&self, path: &str) -> &[Value];
    fn has(&self, path: &str) -> bool;
}

impl Look for Value {
    fn at(&self, path: &str) -> &Value {
        if path.is_empty() {
            return self;
        }
        path.split('.').fold(self, |value, step| match value {
            Value::Array(list) => step.parse::<usize>().ok().and_then(|i| list.get(i)).unwrap_or(&NOTHING),
            _ => value.key(step),
        })
    }

    fn key(&self, key: &str) -> &Value {
        self.as_object().and_then(|map| map.get(key)).unwrap_or(&NOTHING)
    }

    fn num(&self, path: &str) -> Option<f64> {
        number(self.at(path))
    }

    fn int(&self, path: &str) -> Option<i64> {
        integer(self.at(path))
    }

    fn text(&self, path: &str) -> Option<String> {
        let out = match self.at(path) {
            Value::String(text) => clean(text),
            Value::Number(number) => number.to_string(),
            _ => return None,
        };
        (!out.is_empty()).then_some(out)
    }

    fn raw(&self, path: &str) -> Option<&str> {
        self.at(path).as_str()
    }

    fn flag(&self, path: &str) -> Option<bool> {
        match self.at(path) {
            Value::Bool(flag) => Some(*flag),
            Value::Number(number) => number.as_f64().map(|n| n != 0.0),
            Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
                "1" | "true" | "on" | "yes" | "open" | "enabled" => Some(true),
                "0" | "false" | "off" | "no" | "close" | "closed" | "disabled" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    fn list(&self, path: &str) -> &[Value] {
        self.at(path).as_array().map_or(&[], Vec::as_slice)
    }

    fn has(&self, path: &str) -> bool {
        !self.at(path).is_null()
    }
}

/// A finite number, also when it was sent as text.
pub fn number(value: &Value) -> Option<f64> {
    let number = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        _ => return None,
    };
    number.is_finite().then_some(number)
}

pub fn integer(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().and_then(whole)),
        Value::String(text) => text.trim().parse::<i64>().ok().or_else(|| text.trim().parse::<f64>().ok().and_then(whole)),
        Value::Bool(flag) => Some(i64::from(*flag)),
        _ => None,
    }
}

fn whole(number: f64) -> Option<i64> {
    (number.is_finite() && number.abs() < 9.0e15).then_some(number as i64)
}

/// Text that is fit to be shown: no control characters or direction switches, single spaces, not endless.
pub fn clean(text: &str) -> String {
    clean_to(text, TEXT_MAX)
}

pub fn clean_to(text: &str, max: usize) -> String {
    let mut out = String::with_capacity(text.len().min(max));
    let mut gap = false;
    let mut count = 0;
    for c in text.chars() {
        let hidden = matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{fffd}');
        if c.is_whitespace() || c.is_control() {
            gap = !out.is_empty();
        } else if !hidden {
            if count >= max {
                out.push('…');
                break;
            }
            if gap {
                out.push(' ');
                count += 1;
                gap = false;
            }
            out.push(c);
            count += 1;
        }
    }
    out
}

/// Puts the changes a printer sends into what is known: objects are merged, everything else is replaced.
/// Never grows without end: a printer has no use for more than `KEYS_MAX` keys in one object.
pub fn merge(base: &mut Value, change: Value) {
    const KEYS_MAX: usize = 4096;
    match (base, change) {
        (Value::Object(base), Value::Object(change)) => {
            for (key, value) in change {
                let room = base.len() < KEYS_MAX;
                match base.get_mut(&key) {
                    Some(old) => merge(old, value),
                    None if room => {
                        base.insert(key, value);
                    }
                    None => {}
                }
            }
        }
        (base, change) => *base = change,
    }
}

/// A color as `#RRGGBB`, from the many ways printers write them (`RRGGBBAA`, `#0RRGGBB`, `0xRRGGBB`, `#RRGGBB`).
pub fn color(text: &str) -> Option<String> {
    let text = text.trim();
    let digits = text.strip_prefix('#').or_else(|| text.strip_prefix("0x")).or_else(|| text.strip_prefix("0X")).unwrap_or(text);
    if !digits.is_ascii() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let six = match digits.len() {
        6 | 8 => &digits[..6],
        // Creality puts a 0 in front
        7 if digits.starts_with('0') => &digits[1..],
        _ => return None,
    };
    Some(format!("#{}", six.to_ascii_uppercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    #[test]
    fn numbers_in_every_form() {
        let v =
            json!({"a": 1, "b": "31.030000", "c": 2.9, "d": "x", "e": null, "f": true, "g": "NaN", "h": 1e300, "i": " 7 ", "j": "1e400"});
        assert_eq!(v.num("a"), Some(1.0));
        assert_eq!(v.num("b"), Some(31.03));
        assert_eq!((v.int("b"), v.int("c")), (Some(31), Some(2)));
        assert_eq!((v.num("d"), v.num("e"), v.num("g"), v.num("zz")), (None, None, None, None));
        assert_eq!(v.num("f"), Some(1.0));
        assert_eq!(v.int("h"), None);
        assert_eq!(v.int("i"), Some(7));
        assert_eq!(v.num("j"), None);
        assert_eq!(json!(18446744073709551615u64).int(""), None);
    }

    #[test]
    fn paths_never_fail() {
        let v = json!({"print": {"ams": {"ams": [{"id": "0"}, 5]}}, "a.b": 3});
        assert_eq!(v.raw("print.ams.ams.0.id"), Some("0"));
        assert_eq!(v.at("print.ams.ams.7.id"), &Value::Null);
        assert_eq!(v.at("print.ams.ams.x"), &Value::Null);
        assert_eq!(v.at("print.ams.ams.1.id.more"), &Value::Null);
        assert_eq!(v.list("print.ams.ams").len(), 2);
        assert!(v.list("print").is_empty());
        assert_eq!(v.key("a.b"), 3);
        assert!(v.has("print.ams") && !v.has("print.amx"));
    }

    #[test]
    fn flags() {
        let v = json!({"a": 1, "b": "off", "c": false, "d": "open", "e": "maybe", "f": []});
        assert_eq!([v.flag("a"), v.flag("b"), v.flag("c"), v.flag("d")], [Some(true), Some(false), Some(false), Some(true)]);
        assert_eq!([v.flag("e"), v.flag("f"), v.flag("g")], [None, None, None]);
    }

    #[test]
    fn texts_are_made_fit() {
        assert_eq!(clean("  a\n\tb\0  c  "), "a b c");
        assert_eq!(clean("evil\u{202e}gpj.exe\u{200b}"), "evilgpj.exe");
        assert_eq!(clean_to("abcdef", 3), "abc…");
        assert_eq!(clean_to("ab ", 2), "ab");
        assert_eq!(json!({"a": 5}).text("a").as_deref(), Some("5"));
        assert_eq!(json!({"a": " \n "}).text("a"), None);
    }

    #[test]
    fn colors() {
        for (text, want) in [
            ("FF8800FF", Some("#FF8800")),
            ("#0ff8800", Some("#FF8800")),
            ("0xff8800", Some("#FF8800")),
            ("#ff8800", Some("#FF8800")),
            ("#FF88", None),
            ("", None),
            ("#1234567", None),
            ("red", None),
            ("ééé", None),
        ] {
            assert_eq!(color(text).as_deref(), want, "{text}");
        }
    }

    #[test]
    fn changes_are_merged() {
        let mut base = json!({"a": {"x": 1, "y": 2}, "b": [1, 2], "c": 1});
        merge(&mut base, json!({"a": {"y": 3, "z": 4}, "b": [9], "c": {"d": 1}, "e": null}));
        assert_eq!(base, json!({"a": {"x": 1, "y": 3, "z": 4}, "b": [9], "c": {"d": 1}, "e": null}));
        let mut small = json!({});
        for i in 0..5000 {
            merge(&mut small, json!({i.to_string(): 1}));
        }
        assert_eq!(small.as_object().unwrap().len(), 4096);
    }

    proptest! {
        #[test]
        fn clean_is_short_and_stable(text in "\\PC*|.*") {
            let once = clean(&text);
            prop_assert!(once.chars().count() <= TEXT_MAX + 1);
            prop_assert!(!once.chars().any(char::is_control));
            prop_assert_eq!(clean(&once), once);
        }

        #[test]
        fn color_never_panics(text in ".{0,12}") {
            if let Some(c) = color(&text) {
                prop_assert_eq!(c.len(), 7);
                let again = color(&c);
                prop_assert_eq!(again.as_deref(), Some(c.as_str()));
            }
        }
    }
}
