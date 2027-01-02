//! What stands on the tag of a spool: OpenPrintTag (Prusa and others), OpenSpool and TigerTag. All three are published for everybody to
//! use, and none needs a key. Tags that their makers have locked (Bambu Lab, Creality) are not read: of those only the number of the chip
//! counts, which every tag shows to everybody.
//!
//! In goes what a phone got from the tag: the NDEF message, or the memory of the chip. This needs nothing else of the crate, so the page can
//! take it in, too. Whatever comes, it answers; a tag is something anybody can write.
//!
//! Sources: specs.openprinttag.org (MIT, `data/*.yaml`, `docs_src/nfc_data_format.md`), github.com/spuder/OpenSpool (README),
//! github.com/TigerTag-Project/TigerTag-RFID-Guide (text CC-BY-4.0, the lists in `tag/tigertag.txt` CC0).

use serde_json::{Value, json};

/// The filament a tag tells of. What it does not say is empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tag {
    /// `OpenPrintTag`, `OpenSpool`, `TigerTag`
    pub format: &'static str,
    pub brand: String,
    /// `PLA`, `PETG-CF`
    pub material: String,
    pub name: String,
    /// `#RRGGBB`
    pub colors: Vec<String>,
    /// of the nozzle
    pub temps: Option<(u16, u16)>,
    pub bed: Option<(u16, u16)>,
    /// Grams of filament when it was new, and now.
    pub full: Option<f64>,
    pub left: Option<f64>,
    /// Grams of the empty spool.
    pub empty: Option<f64>,
    pub density: Option<f64>,
    pub diameter: Option<f64>,
    /// The number under the barcode.
    pub gtin: Option<u64>,
}

impl Tag {
    pub fn json(&self) -> Value {
        let pair = |p: Option<(u16, u16)>| p.map(|(a, b)| json!([a, b]));
        json!({"format": self.format, "brand": self.brand, "material": self.material, "name": self.name, "colors": self.colors, "temps": pair(self.temps),
            "bed": pair(self.bed), "full": self.full, "left": self.left, "empty": self.empty, "density": self.density, "diameter": self.diameter, "gtin": self.gtin})
    }
}

/// From the NDEF message of a tag, as a phone or a browser gives it.
pub fn message(bytes: &[u8]) -> Option<Tag> {
    records(bytes).into_iter().find_map(|r| match r.kind {
        b"application/vnd.openprinttag" => open_print_tag(r.payload),
        b"application/json" => open_spool(r.payload),
        _ => None,
    })
}

/// From the memory of the chip, beginning with its first page for users (page 4 of an NTAG, block 0 of an ICODE).
pub fn memory(bytes: &[u8]) -> Option<Tag> {
    tiger_tag(bytes).or_else(|| message(message_in(bytes)?))
}

fn text(bytes: &[u8]) -> String {
    let all = String::from_utf8_lossy(bytes);
    all.chars().filter(|c| !c.is_control()).take(80).collect::<String>().trim().to_owned()
}

fn hex(rgb: &[u8]) -> String {
    rgb.iter().take(3).fold("#".to_owned(), |out, v| format!("{out}{v:02X}"))
}

/// A range that makes sense; some tags have one end only, or zeros.
fn range(low: Option<f64>, high: Option<f64>, most: f64) -> Option<(u16, u16)> {
    let fine = |t: &f64| (1.0..=most).contains(t);
    let (low, high) = (low.filter(fine), high.filter(fine));
    let (a, b) = (low.or(high)?, high.or(low)?);
    (a <= b).then_some((a as u16, b as u16))
}

fn grams(value: Option<f64>) -> Option<f64> {
    value.filter(|g| (0.1..=100_000.0).contains(g))
}

// ---- NDEF --------------------------------------------------------------------------------------------------------------------------------------

struct Record<'a> {
    kind: &'a [u8],
    payload: &'a [u8],
}

fn records(mut rest: &[u8]) -> Vec<Record<'_>> {
    let mut out = Vec::new();
    while let Some((record, more, last)) = record(rest) {
        out.push(record);
        rest = more;
        if last || out.len() == 32 {
            break;
        }
    }
    out
}

/// One record, what follows it, and whether it is the last one. Records in several pieces are not allowed for our formats.
fn record(bytes: &[u8]) -> Option<(Record<'_>, &[u8], bool)> {
    let (head, rest) = bytes.split_first()?;
    let (kind, rest) = rest.split_first()?;
    let (size, rest) = if head & 0x10 != 0 {
        let (size, rest) = rest.split_first()?;
        (usize::from(*size), rest)
    } else {
        let (size, rest) = rest.split_at_checked(4)?;
        (u32::from_be_bytes(size.try_into().ok()?) as usize, rest)
    };
    let (name, rest) = if head & 0x08 != 0 { rest.split_first().map(|(n, r)| (usize::from(*n), r))? } else { (0, rest) };
    let (word, rest) = rest.split_at_checked(usize::from(*kind))?;
    let (_, rest) = rest.split_at_checked(name)?;
    let (payload, rest) = rest.split_at_checked(size)?;
    // 2: the kind is a MIME type
    let mime = head & 0x07 == 2 && head & 0x20 == 0;
    Some((Record { kind: if mime { word } else { b"" }, payload }, rest, head & 0x40 != 0))
}

/// The NDEF message among the other blocks in the memory.
fn message_in(bytes: &[u8]) -> Option<&[u8]> {
    // the card of an ICODE begins with its abilities
    let mut rest =
        if matches!(bytes.first(), Some(0xE1 | 0xE2)) { bytes.get(if bytes.get(2) == Some(&0) { 8 } else { 4 }..)? } else { bytes };
    loop {
        let (kind, more) = rest.split_first()?;
        match kind {
            0 => {
                rest = more;
                continue;
            }
            0xFE => return None,
            _ => {}
        }
        let (size, more) = more.split_first()?;
        let (size, more) = if *size == 0xFF {
            let (size, more) = more.split_at_checked(2)?;
            (usize::from(size[0]) << 8 | usize::from(size[1]), more)
        } else {
            (usize::from(*size), more)
        };
        if *kind == 3 {
            // a phone may have read less than all of it
            return Some(&more[..size.min(more.len())]);
        }
        rest = more.get(size..)?;
    }
}

// ---- OpenSpool ---------------------------------------------------------------------------------------------------------------------------------

fn open_spool(payload: &[u8]) -> Option<Tag> {
    let value: Value = serde_json::from_slice(payload).ok()?;
    let word = |key: &str| value[key].as_str().map(|t| text(t.as_bytes())).unwrap_or_default();
    let number = |key: &str| value[key].as_f64().or_else(|| value[key].as_str()?.trim().parse().ok());
    if !word("protocol").eq_ignore_ascii_case("openspool") {
        return None;
    }
    let color = |t: &str| {
        let digits = t.trim().trim_start_matches('#');
        (digits.len() >= 6 && digits.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{}", digits[..6].to_ascii_uppercase()))
    };
    Some(Tag {
        format: "OpenSpool",
        brand: word("brand"),
        material: word("type"),
        name: word("subtype"),
        colors: color(&word("color_hex")).into_iter().collect(),
        temps: range(number("min_temp"), number("max_temp"), 500.0),
        bed: range(number("bed_min_temp"), number("bed_max_temp"), 200.0),
        ..Tag::default()
    })
}

// ---- TigerTag ----------------------------------------------------------------------------------------------------------------------------------

/// `b|50604|Polymaker`, `m|38219|PLA|PLA`, `a|104|Basic`
const LISTS: &str = include_str!("tag/tigertag.txt");

fn listed(list: &str, number: u32) -> Option<(&'static str, &'static str)> {
    let start = format!("{list}|{number}|");
    let words = LISTS.lines().find_map(|line| line.strip_prefix(start.as_str()))?;
    Some(words.split_once('|').unwrap_or((words, "")))
}

fn tiger_tag(bytes: &[u8]) -> Option<Tag> {
    let bytes = bytes.get(..80)?;
    let number = |at: usize, size: usize| bytes[at..at + size].iter().fold(0u32, |n, b| n << 8 | u32::from(*b));
    // TigerTag and TigerTag+; 0x8E: a filament
    if !matches!(number(0, 4), 0x5BF5_9264 | 0xBC0F_CB97) || bytes[12] != 0x8E {
        return None;
    }
    let brand = listed("b", number(14, 2)).map_or("", |(name, _)| name);
    let (label, material) = listed("m", number(8, 2)).unwrap_or_default();
    let mut name = label.to_owned();
    for look in [bytes[10], bytes[11]] {
        let word = listed("a", u32::from(look)).map_or("", |(name, _)| name);
        // "Tricolor" and the like tell how the colors lie
        if !word.is_empty() && !word.ends_with("color") && !label.contains(word) {
            name = format!("{name} {word}");
        }
    }
    let many = [(16, true), (36, false), (40, false)].into_iter().filter(|(at, first)| *first || bytes[*at..at + 3] != [0; 3]);
    let weight = |at: usize| {
        let value = f64::from(number(at, 3));
        grams(match bytes[23] {
            10 => Some(value / 1000.0),
            21 => Some(value),
            35 => Some(value * 1000.0),
            _ => None,
        })
    };
    let degrees = |at: usize, size: usize| Some(f64::from(number(at, size)));
    Some(Tag {
        format: "TigerTag",
        brand: brand.to_owned(),
        material: material.to_owned(),
        name,
        colors: many.map(|(at, _)| hex(&bytes[at..at + 3])).collect(),
        temps: range(degrees(24, 2), degrees(26, 2), 500.0),
        bed: range(degrees(30, 1), degrees(31, 1), 200.0),
        full: weight(20),
        left: weight(76),
        diameter: match bytes[13] {
            56 => Some(1.75),
            221 => Some(2.85),
            _ => None,
        },
        ..Tag::default()
    })
}

// ---- OpenPrintTag ------------------------------------------------------------------------------------------------------------------------------

/// `data/material_type_enum.yaml`; the places are their numbers.
const MATERIALS: [&str; 43] = [
    "PLA", "PETG", "TPU", "ABS", "ASA", "PC", "PCTG", "PP", "PA6", "PA11", "PA12", "PA66", "CPE", "TPE", "HIPS", "PHA", "PET", "PEI",
    "PBT", "PVB", "PVA", "PEKK", "PEEK", "BVOH", "TPC", "PPS", "PPSU", "PVC", "PEBA", "PVDF", "PPA", "PCL", "PES", "PMMA", "POM", "PPE",
    "PS", "PSU", "TPI", "SBS", "OBC", "EVA", "PA612",
];

/// What a CBOR map can hold, as far as it is needed here.
#[derive(Clone, Debug, PartialEq)]
enum Cbor<'a> {
    Number(f64),
    Bytes(&'a [u8]),
    Text(&'a [u8]),
    List(Vec<Cbor<'a>>),
    Map(Vec<(f64, Cbor<'a>)>),
    Other,
    /// The end of something that did not say how long it is.
    End,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, size: usize) -> Option<&'a [u8]> {
        let (out, rest) = self.0.split_at_checked(size)?;
        self.0 = rest;
        Some(out)
    }

    /// `deep`: nobody nests like this, so what does is broken.
    fn next(&mut self, deep: u8) -> Option<Cbor<'a>> {
        let deep = deep.checked_sub(1)?;
        let head = self.take(1)?[0];
        let (kind, more) = (head >> 5, head & 31);
        let size = match more {
            0..=23 => Some(u64::from(more)),
            24..=27 => Some(self.take(1 << (more - 24))?.iter().fold(0u64, |n, b| n << 8 | u64::from(*b))),
            31 => None,
            _ => return None,
        };
        let count = |most: usize| size.map_or(Some(usize::MAX), |n| usize::try_from(n).ok().filter(|n| *n <= most));
        Some(match kind {
            0 => Cbor::Number(size? as f64),
            1 => Cbor::Number(-1.0 - size? as f64),
            2 => Cbor::Bytes(self.take(usize::try_from(size?).ok()?)?),
            3 => Cbor::Text(self.take(usize::try_from(size?).ok()?)?),
            4 => {
                let mut list = Vec::new();
                for _ in 0..count(256)? {
                    match self.next(deep)? {
                        Cbor::End if size.is_none() => break,
                        value => list.push(value),
                    }
                }
                Cbor::List(list)
            }
            5 => {
                let mut map = Vec::new();
                for _ in 0..count(256)? {
                    let key = match self.next(deep)? {
                        Cbor::End if size.is_none() => break,
                        Cbor::Number(key) => key,
                        _ => f64::NAN,
                    };
                    map.push((key, self.next(deep)?));
                }
                Cbor::Map(map)
            }
            6 => self.next(deep)?,
            _ => match (more, size) {
                (31, _) => Cbor::End,
                (25, Some(n)) => Cbor::Number(half(n as u16)),
                (26, Some(n)) => Cbor::Number(f64::from(f32::from_bits(n as u32))),
                (27, Some(n)) => Cbor::Number(f64::from_bits(n)),
                _ => Cbor::Other,
            },
        })
    }

    fn map(&mut self) -> Option<Vec<(f64, Cbor<'a>)>> {
        match self.next(6)? {
            Cbor::Map(map) => Some(map),
            _ => None,
        }
    }
}

/// A number in two bytes.
fn half(bits: u16) -> f64 {
    let (sign, power, rest) = (if bits >> 15 == 1 { -1.0 } else { 1.0 }, i32::from(bits >> 10 & 31), f64::from(bits & 1023));
    sign * match power {
        0 => rest * 2f64.powi(-24),
        31 => f64::NAN,
        _ => (1.0 + rest / 1024.0) * 2f64.powi(power - 15),
    }
}

fn open_print_tag(payload: &[u8]) -> Option<Tag> {
    let mut reader = Reader(payload);
    let meta = reader.map()?;
    let region =
        |key: f64| meta.iter().find(|(k, _)| *k == key).and_then(|(_, v)| if let Cbor::Number(n) = v { Some(*n as usize) } else { None });
    let main = Reader(region(0.0).map_or(Some(reader.0), |at| payload.get(at..))?).map()?;
    // what was used since; a printer writes it there
    let used = region(2.0).and_then(|at| payload.get(at..)).and_then(|part| Reader(part).map()).and_then(|map| number(&map, 0.0));
    let word = |key: f64| match find(&main, key) {
        Some(Cbor::Text(t)) => text(t),
        _ => String::new(),
    };
    let value = |key: f64| number(&main, key);
    // 1 would be a resin
    if value(8.0).is_some_and(|class| class != 0.0) {
        return None;
    }
    let kind = value(9.0).and_then(|n| {
        MATERIALS.get(match n as usize {
            42 => 42,
            n if n < 42 => n,
            _ => return None,
        })
    });
    let colors = [19.0, 20.0, 21.0, 22.0, 23.0, 24.0].into_iter().filter_map(|key| match find(&main, key) {
        Some(Cbor::Bytes(rgb)) if rgb.len() >= 3 => Some(hex(rgb)),
        _ => None,
    });
    let full = grams(value(17.0).or(value(16.0)));
    let short = word(52.0);
    Some(Tag {
        format: "OpenPrintTag",
        brand: word(11.0),
        // the short form says more: "PA6-CF"
        material: if short.is_empty() { kind.map_or(String::new(), |k| (*k).to_owned()) } else { short },
        name: word(10.0),
        colors: colors.collect(),
        temps: range(value(34.0), value(35.0), 500.0),
        bed: range(value(37.0), value(38.0), 200.0),
        full,
        left: full.zip(used.filter(|u| *u >= 0.0)).map(|(full, used)| (full - used).max(0.0)),
        empty: grams(value(18.0)),
        density: value(29.0).filter(|d| (0.3..=10.0).contains(d)),
        diameter: value(30.0).filter(|d| (1.0..=4.0).contains(d)),
        gtin: value(4.0).filter(|g| (1.0..1e14).contains(g)).map(|g| g as u64),
    })
}

fn find<'a, 'b>(map: &'b [(f64, Cbor<'a>)], key: f64) -> Option<&'b Cbor<'a>> {
    map.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
}

fn number(map: &[(f64, Cbor)], key: f64) -> Option<f64> {
    match find(map, key)? {
        Cbor::Number(n) if n.is_finite() => Some(*n),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The examples of the OpenPrintTag project (MIT): the whole memory of the chip.
    const EXAMPLES: [&[u8]; 3] = [
        include_bytes!("../tests/tags/openprinttag-01.bin"),
        include_bytes!("../tests/tags/openprinttag-02.bin"),
        include_bytes!("../tests/tags/openprinttag-04.bin"),
    ];

    #[test]
    fn the_examples_of_open_print_tag() {
        let black = memory(EXAMPLES[0]).unwrap();
        assert_eq!(
            (black.format, black.brand.as_str(), black.material.as_str(), black.name.as_str()),
            ("OpenPrintTag", "Prusament", "PLA", "PLA Prusa Galaxy Black")
        );
        assert_eq!(
            (black.colors.as_slice(), black.temps, black.bed),
            (["#3D3E3D".to_owned()].as_slice(), Some((205, 225)), Some((40, 60)))
        );
        assert_eq!((black.full, black.empty, black.gtin), (Some(1012.0), Some(280.0), Some(8_594_173_675_001)));
        assert!((black.density.unwrap() - 1.24).abs() < 0.001, "{:?}", black.density);
        // nothing was used yet, or nobody says so
        assert!(black.left.is_none_or(|l| l == 1012.0), "{:?}", black.left);
        let petg = memory(EXAMPLES[1]).unwrap();
        assert_eq!((petg.material.as_str(), petg.name.as_str(), petg.colors[0].as_str()), ("PETG", "PETG Jet Black", "#24292A"));
        assert_eq!((petg.temps, petg.full), (Some((240, 260)), Some(1050.0)));
        let other = memory(EXAMPLES[2]).unwrap();
        assert_eq!((other.brand.as_str(), other.format), ("3DXTech", "OpenPrintTag"));
        assert!(other.material.starts_with("PEKK"), "{other:?}");
    }

    fn mime(kind: &str, payload: &[u8]) -> Vec<u8> {
        let mut out = vec![0xD2, kind.len() as u8, payload.len() as u8];
        out.extend(kind.as_bytes());
        out.extend(payload);
        out
    }

    #[test]
    fn open_spool_as_its_readme_has_it() {
        let text = br#"{"protocol": "openspool", "version": "1.0", "type": "PLA", "color_hex": "FFAABB", "brand": "Generic", "min_temp": "220", "max_temp": "240"}"#;
        let tag = message(&mime("application/json", text)).unwrap();
        let want = Tag {
            format: "OpenSpool",
            brand: "Generic".into(),
            material: "PLA".into(),
            colors: vec!["#FFAABB".into()],
            temps: Some((220, 240)),
            ..Tag::default()
        };
        assert_eq!(tag, want);
        // the same in the memory of an NTAG, after an empty block and with the end mark
        let inside = mime("application/json", text);
        let mut pages = vec![0, 3, inside.len() as u8];
        pages.extend(&inside);
        pages.extend([0xFE, 0, 0]);
        assert_eq!(memory(&pages), Some(want));
        // JSON of somebody else
        assert_eq!(message(&mime("application/json", br#"{"protocol": "other", "type": "PLA"}"#)), None);
        assert_eq!(message(&mime("text/plain", text)), None);
    }

    fn tiger() -> Vec<u8> {
        let mut out = vec![0; 80];
        out[0..4].copy_from_slice(&0x5BF5_9264u32.to_be_bytes());
        out[4..8].fill(0xFF);
        out[8..10].copy_from_slice(&38219u16.to_be_bytes());
        out[12..14].copy_from_slice(&[0x8E, 0x38]);
        out[14..16].copy_from_slice(&45670u16.to_be_bytes());
        out[16..20].copy_from_slice(&[0x7A, 0x92, 0xAC, 0xFF]);
        out[20..24].copy_from_slice(&[0, 3, 0xE8, 21]);
        out[24..28].copy_from_slice(&[0, 190, 0, 230]);
        out[30..32].copy_from_slice(&[25, 60]);
        out
    }

    #[test]
    fn tiger_tag_by_its_numbers() {
        let mut bytes = tiger();
        let look = LISTS.lines().find_map(|l| l.strip_prefix("a|")?.strip_suffix("|Matt")).expect("the list has it").parse().unwrap();
        bytes[10] = look;
        let tag = memory(&bytes).unwrap();
        assert_eq!((tag.brand.as_str(), tag.material.as_str(), tag.name.as_str()), ("Panchroma", "PLA", "PLA Matt"));
        assert_eq!((tag.colors.as_slice(), tag.temps, tag.bed), (["#7A92AC".to_owned()].as_slice(), Some((190, 230)), Some((25, 60))));
        assert_eq!((tag.full, tag.left, tag.diameter), (Some(1000.0), None, Some(1.75)));
        bytes[76..79].copy_from_slice(&[0, 1, 0xF4]);
        bytes[36..39].copy_from_slice(&[1, 2, 3]);
        let tag = memory(&bytes).unwrap();
        assert_eq!((tag.left, tag.colors.len()), (Some(500.0), 2));
        // a resin, an empty one, and numbers that are not in the list
        bytes[12] = 0xAD;
        assert_eq!(memory(&bytes), None);
        assert_eq!(memory(&[0; 80]), None);
        let mut unknown = tiger();
        unknown[14..16].copy_from_slice(&[0, 9]);
        unknown[8..10].copy_from_slice(&[0, 9]);
        let tag = memory(&unknown).unwrap();
        assert_eq!((tag.brand.as_str(), tag.material.as_str(), tag.colors.len()), ("", "", 1));
    }

    #[test]
    fn halves() {
        for (bits, want) in [(0x3C00, 1.0), (0xC000, -2.0), (0x3CF6, 1.240_234_375), (0x0001, 2f64.powi(-24)), (0x7BFF, 65504.0)] {
            assert_eq!(half(bits), want);
        }
    }

    #[test]
    fn what_was_used_is_taken_off() {
        // {2: 9} {8: 0, 16: 1000} and behind it {0: 250}
        let payload = [&[0xA1, 2, 9][..], &[0xA2, 8, 0, 16, 0x19, 3, 0xE8], &[0xA1, 0, 0x18, 250]].concat();
        let payload = [&[0xA1u8, 2, 10][..], &payload[3..]].concat();
        let tag = open_print_tag(&payload).unwrap();
        assert_eq!((tag.full, tag.left), (Some(1000.0), Some(750.0)));
    }

    proptest! {
        #[test]
        fn anything_is_answered(bytes in proptest::collection::vec(any::<u8>(), 0..400), which in 0usize..3, at in 0usize..312) {
            memory(&bytes);
            message(&bytes);
            open_print_tag(&bytes);
            // a good one with one wrong byte, and one that was cut off
            let mut example = EXAMPLES[which].to_vec();
            if let (Some(place), Some(new)) = (example.get_mut(at), bytes.first()) {
                *place = *new;
            }
            memory(&example);
            memory(&example[..at.min(example.len())]);
        }
    }
}
