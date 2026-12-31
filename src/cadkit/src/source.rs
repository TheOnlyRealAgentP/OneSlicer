//! What the maker of a model allows, in plain words.

use crate::text::Text;

/// What a license says, for the ones model sites use. None for others: then only its name is shown.
pub fn allows(license: &str) -> Option<Text> {
    let l = license.to_uppercase().replace(['_', '–', '—'], "-");
    let has = |w: &str| l.split(|c: char| !c.is_ascii_alphanumeric()).any(|p| p == w);
    let t = if has("CC0") || l.contains("PUBLIC DOMAIN") {
        "Free for everything."
    } else if l.contains("STANDARD DIGITAL FILE") {
        "For you alone: the file, changed versions and prints of it may not be passed on or sold."
    } else if has("BY") || l.contains("ATTRIBUTION") {
        let nc = has("NC") || l.contains("NONCOMMERCIAL") || l.contains("NON-COMMERCIAL");
        let nd = has("ND") || l.contains("NODERIV") || l.contains("NO DERIV") || l.contains("NO-DERIV");
        let sa = has("SA") || l.contains("SHAREALIKE") || l.contains("SHARE ALIKE") || l.contains("SHARE-ALIKE");
        match (nc, nd, sa) {
            (false, true, _) => "You may print and sell it. Changed versions are for you alone. Name the author.",
            (true, true, _) => "You may print it, but not sell it. Changed versions are for you alone. Name the author.",
            (false, false, true) => "You may print, change and sell it. Name the author, and pass changed versions on under the same license.",
            (true, false, true) => "You may print and change it, but not sell it. Name the author, and pass changed versions on under the same license.",
            (false, false, false) => "You may print, change and sell it. Name the author.",
            (true, false, false) => "You may print and change it, but not sell it. Name the author.",
        }
    } else if l.split(|c: char| !c.is_ascii_alphabetic()).any(|p| ["GPL", "GPLV", "LGPL", "AGPL", "MIT", "BSD", "APACHE"].contains(&p)) {
        "You may print and change it. Whoever gets it from you gets this license too."
    } else {
        return None;
    };
    Some(Text::new(t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn licenses_in_plain_words() {
        let says = |l: &str| allows(l).map(|t| t.to_string()).unwrap_or_default();
        for (l, part) in [
            ("CC0", "everything"),
            ("BY-NC-SA", "not sell it. Name the author, and pass"),
            ("CC BY-NC-ND 4.0", "not sell it. Changed versions are for you alone"),
            ("Creative Commons - Attribution - NonCommercial - NoDerivatives", "not sell it. Changed versions are for you alone"),
            ("Creative Commons Attribution-ShareAlike 4.0", "change and sell it. Name the author, and"),
            ("cc_by", "change and sell it. Name the author."),
            ("BY-ND", "print and sell it. Changed versions"),
            ("Standard Digital File License", "For you alone"),
            ("GPLv3", "gets this license too"),
        ] {
            assert!(says(l).contains(part), "{l}: {}", says(l));
        }
        for l in ["", "All rights reserved", "ask me", "BYE"] { assert!(allows(l).is_none(), "{l}") }
    }
}
