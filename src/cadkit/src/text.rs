//! Texts for people. A text is an English sentence with numbered gaps (`%1%`), as in the slicer's translation files:
//! the app looks the sentence up in its language and fills the gaps.

use serde::Serialize;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Text {
    pub msg: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
}

impl Text {
    pub const fn new(msg: &'static str) -> Self {
        Text { msg, args: Vec::new() }
    }

    /// A length in the next gap. It stays a number until somebody reads it, in millimeters or in inches: see `in_unit`.
    pub fn with_length(self, mm: f64) -> Self {
        self.with(format_args!("{LENGTH}{mm}"))
    }
    /// The same text with its lengths written out.
    pub fn in_unit(mut self, inches: bool) -> Self {
        for a in &mut self.args { if let Some(t) = written(a, inches) { *a = t } }
        self
    }

    /// Fills the next gap.
    pub fn with(mut self, arg: impl fmt::Display) -> Self {
        self.args.push(arg.to_string());
        self
    }
}

/// Marks an argument that is a length in millimeters.
const LENGTH: char = '\u{1}';
/// "3.2 mm" or "0.126 in" for an argument that is a length.
pub fn written(arg: &str, inches: bool) -> Option<String> {
    let mm = arg.strip_prefix(LENGTH)?.parse::<f64>().unwrap_or(f64::NAN);
    Some(if inches { format!("{} in", number(mm / 25.4)) } else { format!("{} mm", number(mm)) })
}
/// Writes out all lengths in something that is on its way to the screens.
pub fn write_out(v: &mut serde_json::Value, inches: bool) {
    match v {
        serde_json::Value::String(s) => if let Some(t) = written(s, inches) { *s = t },
        serde_json::Value::Array(a) => a.iter_mut().for_each(|v| write_out(v, inches)),
        serde_json::Value::Object(o) => o.values_mut().for_each(|v| write_out(v, inches)),
        _ => {}
    }
}

/// The English text, with lengths in millimeters.
impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut rest = self.msg;
        while let Some(start) = rest.find('%') {
            f.write_str(&rest[..start])?;
            let after = &rest[start + 1..];
            let gap = after.find('%').and_then(|end| Some((end, after[..end].parse::<usize>().ok()?)));
            match gap.and_then(|(end, n)| Some((end, self.args.get(n.checked_sub(1)?)?))) {
                Some((end, arg)) => {
                    match written(arg, false) { Some(t) => f.write_str(&t)?, None => f.write_str(arg)? }
                    rest = &after[end + 1..];
                }
                None => {
                    f.write_str("%")?;
                    rest = after;
                }
            }
        }
        f.write_str(rest)
    }
}

/// 1/16 inch is 0.0625: people write 0.063 for it, while `format!` goes to the even digit.
pub(crate) fn half_up(value: f64, parts: f64) -> f64 {
    if value.abs() > 1e9 { return value }
    ((value.abs() * parts + 1e-6).round() / parts).copysign(value)
}

/// A length or an angle the way people write it: at most three decimals, no zeros at the end, never "-0".
pub fn number(value: f64) -> String {
    if !value.is_finite() {
        return "?".into();
    }
    let s = format!("{:.3}", half_up(value, 1000.0));
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaps_are_filled_in_any_order() {
        let t = Text::new("%2% is larger than %1%.").with(3).with("Width");
        assert_eq!(t.to_string(), "Width is larger than 3.");
    }

    #[test]
    fn a_percent_sign_and_a_missing_gap_stay() {
        assert_eq!(Text::new("100 % of %1% and %2%").with("a").to_string(), "100 % of a and %2%");
        assert_eq!(Text::new("%0%, %, %%, 50%").to_string(), "%0%, %, %%, 50%");
    }

    #[test]
    fn numbers_are_short() {
        for (v, s) in [(4.0, "4"), (4.2, "4.2"), (0.1 + 0.2, "0.3"), (-0.0001, "0"), (1234.5678, "1234.568"), (-2.5, "-2.5"), (100.0, "100"), (f64::NAN, "?")] {
            assert_eq!(number(v), s);
        }
    }
}
