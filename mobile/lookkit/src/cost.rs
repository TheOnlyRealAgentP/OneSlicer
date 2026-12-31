//! What a print costs. The engine says what a plate needs (core/src/Cost.cpp), the person says what they paid; this works
//! out every part of it, how it was worked out, and where each number is from. The app (bridge.rs, through easy.rs) and the
//! web page (pagekit) show the same answer, so the same plate costs the same in both, to the cent.
//!
//! A price nobody gave is never zero: it is a typical one that is called so, or it is missing and the total says without what.
//! Nothing here asks the network, and no currency is turned into another one.
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

// ---- what comes in ------------------------------------------------------------------------------------------------------

/// A number that may be missing, a text, negative or no number at all: then it is 0.
fn sane<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let v = Value::deserialize(d)?;
    let n = v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).unwrap_or(0.0);
    Ok(if n.is_finite() && n > 0.0 { n.min(1e9) } else { 0.0 })
}
fn maybe<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(v.as_f64().filter(|n| n.is_finite() && *n >= 0.0 && *n <= 1e9))
}
fn word<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> { Ok(Value::deserialize(d)?.as_str().unwrap_or_default().trim().to_string()) }

/// One filament of the plate: all of its grams, and how many of them are not the model.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Filament {
    /// its number in the list of filaments, from 1
    #[serde(deserialize_with = "sane")] pub slot: f64,
    #[serde(deserialize_with = "word")] pub preset: String,
    #[serde(deserialize_with = "word")] pub brand: String,
    #[serde(rename = "type", deserialize_with = "word")] pub kind: String,
    #[serde(deserialize_with = "word")] pub color: String,
    /// the preset's own price for a kilogram: money without a currency, often 0
    #[serde(deserialize_with = "sane")] pub price: f64,
    #[serde(deserialize_with = "sane")] pub grams: f64,
    #[serde(deserialize_with = "sane")] pub supports: f64,
    /// thrown out of the nozzle when the color changes
    #[serde(deserialize_with = "sane")] pub purge: f64,
    #[serde(deserialize_with = "sane")] pub tower: f64,
    #[serde(deserialize_with = "sane")] pub nozzle: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Printer {
    #[serde(deserialize_with = "word")] pub name: String,
    #[serde(deserialize_with = "word")] pub model: String,
    /// the preset's cost of an hour
    #[serde(deserialize_with = "sane")] pub time_cost: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Piece {
    #[serde(deserialize_with = "word")] pub name: String,
    #[serde(deserialize_with = "sane")] pub grams: f64,
    #[serde(deserialize_with = "sane")] pub supports: f64,
}

/// What the plate needs, as it was sliced.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Facts {
    /// counted from 0
    #[serde(deserialize_with = "sane")] pub plate: f64,
    /// seconds
    #[serde(deserialize_with = "sane")] pub time: f64,
    pub plate_size: Option<[f64; 2]>,
    #[serde(deserialize_with = "sane")] pub bed: f64,
    /// 0: not heated
    #[serde(deserialize_with = "sane")] pub chamber: f64,
    pub printer: Printer,
    pub filaments: Vec<Filament>,
    #[serde(deserialize_with = "sane")] pub brim: f64,
    #[serde(deserialize_with = "sane")] pub skirt: f64,
    /// every copy on the plate
    pub objects: Vec<Piece>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Spool {
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub price: Option<f64>,
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub grams: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Machine {
    /// the average while it prints, from a plug that measures
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub watts: Option<f64>,
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub price: Option<f64>,
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub hours: Option<f64>,
    /// nozzles, belts, plates: money for 1000 hours
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub parts: Option<f64>,
}

/// What the person told, kept on the device.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Prices {
    /// empty: the one of the device's country
    pub currency: String,
    /// By brand and material ("Inland|PLA"): one entry for all their colors. A price is kept here, unless the person wants
    /// one filament to have its own.
    pub kinds: BTreeMap<String, Spool>,
    /// the ones with a price of their own, by the name of the filament's preset; also while it is not entered yet
    pub spools: BTreeMap<String, Spool>,
    /// by the printer's model
    pub printers: BTreeMap<String, Machine>,
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub kwh: Option<f64>,
    /// percent
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub failed: Option<f64>,
    /// money for an hour of the person's own time, and how many minutes this print takes of it
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub hour: Option<f64>,
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub minutes: Option<f64>,
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub other: Option<f64>,
    /// percent on top of the total
    #[serde(deserialize_with = "maybe", skip_serializing_if = "Option::is_none")] pub profit: Option<f64>,
}

// ---- money and numbers of a country -------------------------------------------------------------------------------------

/// code, what stands beside a number, decimals, name
pub const CURRENCIES: &[(&str, &str, usize, &str)] = &[
    ("USD", "$", 2, "US dollar"), ("EUR", "€", 2, "Euro"), ("GBP", "£", 2, "British pound"), ("CAD", "$", 2, "Canadian dollar"), ("AUD", "$", 2, "Australian dollar"), ("NZD", "$", 2, "New Zealand dollar"),
    ("CHF", "CHF", 2, "Swiss franc"), ("SEK", "kr", 2, "Swedish krona"), ("NOK", "kr", 2, "Norwegian krone"), ("DKK", "kr.", 2, "Danish krone"), ("ISK", "kr", 0, "Icelandic krona"), ("PLN", "zł", 2, "Polish zloty"), ("CZK", "Kč", 2, "Czech koruna"),
    ("HUF", "Ft", 0, "Hungarian forint"), ("RON", "lei", 2, "Romanian leu"), ("BGN", "лв.", 2, "Bulgarian lev"), ("UAH", "₴", 2, "Ukrainian hryvnia"), ("TRY", "₺", 2, "Turkish lira"), ("ILS", "₪", 2, "Israeli shekel"), ("AED", "AED", 2, "UAE dirham"), ("SAR", "SAR", 2, "Saudi riyal"),
    ("INR", "₹", 2, "Indian rupee"), ("JPY", "¥", 0, "Japanese yen"), ("CNY", "¥", 2, "Chinese yuan"), ("HKD", "HK$", 2, "Hong Kong dollar"), ("TWD", "NT$", 0, "Taiwan dollar"), ("KRW", "₩", 0, "South Korean won"), ("SGD", "$", 2, "Singapore dollar"), ("MYR", "RM", 2, "Malaysian ringgit"),
    ("THB", "฿", 2, "Thai baht"), ("IDR", "Rp", 0, "Indonesian rupiah"), ("PHP", "₱", 2, "Philippine peso"), ("VND", "₫", 0, "Vietnamese dong"), ("ZAR", "R", 2, "South African rand"), ("BRL", "R$", 2, "Brazilian real"), ("MXN", "$", 2, "Mexican peso"), ("ARS", "$", 2, "Argentine peso"), ("CLP", "$", 0, "Chilean peso"), ("COP", "$", 0, "Colombian peso"),
];

fn currency_of(region: &str) -> &'static str {
    match region {
        "US" | "PR" | "EC" | "SV" | "PA" => "USD",
        "AT" | "BE" | "CY" | "DE" | "EE" | "ES" | "FI" | "FR" | "GR" | "HR" | "IE" | "IT" | "LT" | "LU" | "LV" | "MT" | "NL" | "PT" | "SI" | "SK" | "ME" | "XK" | "BG" => "EUR",
        "GB" => "GBP", "CA" => "CAD", "AU" => "AUD", "NZ" => "NZD", "CH" | "LI" => "CHF", "SE" => "SEK", "NO" => "NOK", "DK" => "DKK", "IS" => "ISK", "PL" => "PLN", "CZ" => "CZK", "HU" => "HUF", "RO" => "RON", "UA" => "UAH", "TR" => "TRY",
        "IL" => "ILS", "AE" => "AED", "SA" => "SAR", "IN" => "INR", "JP" => "JPY", "CN" => "CNY", "HK" => "HKD", "TW" => "TWD", "KR" => "KRW", "SG" => "SGD", "MY" => "MYR", "TH" => "THB", "ID" => "IDR", "PH" => "PHP", "VN" => "VND", "ZA" => "ZAR",
        "BR" => "BRL", "MX" => "MXN", "AR" => "ARS", "CL" => "CLP", "CO" => "COP", _ => "",
    }
}

/// How numbers are written where the person is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local { point: char, group: char, after: bool, region: [u8; 2] }

impl Local {
    /// `tag`: "de-DE", "en_US.UTF-8". What is not known is written as in English.
    pub fn of(tag: &str) -> Local {
        let t = tag.split(['.', '@']).next().unwrap_or("").replace('_', "-");
        let mut parts = t.split('-').take_while(|p| p.len() != 1);
        let lang = parts.next().unwrap_or("").to_ascii_lowercase();
        let region = parts.find(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_alphabetic())).map(|p| p.to_ascii_uppercase()).unwrap_or_default();
        let region = if region.is_empty() { match lang.as_str() { "de" => "DE", "fr" => "FR", "it" => "IT", "es" => "ES", "nl" => "NL", "pl" => "PL", "cs" => "CZ", "ja" => "JP", "ko" => "KR", "tr" => "TR", "uk" => "UA", "sv" => "SE", "da" => "DK", "nb" | "no" | "nn" => "NO", "fi" => "FI", "hu" => "HU", "pt" => "PT", "ro" => "RO", _ => "" }.to_string() } else { region };
        let comma = matches!(lang.as_str(), "de" | "fr" | "it" | "nl" | "pl" | "cs" | "sk" | "tr" | "uk" | "ru" | "sv" | "da" | "nb" | "no" | "nn" | "fi" | "hu" | "pt" | "ro" | "bg" | "hr" | "sl" | "sr" | "el" | "lt" | "lv" | "et" | "id" | "vi" | "ca" | "is" | "be" | "kk")
            || lang == "es" && !matches!(region.as_str(), "MX" | "US" | "PR" | "SV" | "PA" | "GT" | "HN" | "NI" | "DO" | "PE");
        let swiss = matches!(region.as_str(), "CH" | "LI") && matches!(lang.as_str(), "de" | "it");
        let r = region.as_bytes();
        Local {
            point: if comma && !swiss { ',' } else { '.' },
            group: if swiss { '’' } else if !comma { ',' } else if matches!(lang.as_str(), "de" | "it" | "nl" | "es" | "tr" | "da" | "pt" | "ro" | "id" | "vi" | "el" | "hr" | "sl" | "sr" | "ca" | "is") { '.' } else { '\u{202F}' },
            after: comma && !swiss && !matches!(lang.as_str(), "nl" | "tr" | "id") && region != "BR",
            region: [r.first().copied().unwrap_or(0), r.get(1).copied().unwrap_or(0)],
        }
    }
    /// the sign before the decimals
    pub fn point(&self) -> char { self.point }
    pub fn region(&self) -> &str { std::str::from_utf8(&self.region).unwrap_or("").trim_end_matches('\0') }

    pub fn number(&self, v: f64, places: usize) -> String {
        let s = format!("{:.places$}", cents(v, places));
        let (minus, s) = match s.strip_prefix('-') { Some(r) if r.bytes().any(|b| b != b'0' && b != b'.') => ("−", r), Some(r) => ("", r), None => ("", &s[..]) };
        let (whole, rest) = s.split_once('.').unwrap_or((s, ""));
        let mut w = String::new();
        for (i, c) in whole.chars().enumerate() { if i > 0 && (whole.len() - i) % 3 == 0 && whole.len() > 4 { w.push(self.group) } w.push(c) }
        if rest.is_empty() { format!("{minus}{w}") } else { format!("{minus}{w}{}{rest}", self.point) }
    }
    /// without zeros at the end
    pub fn short(&self, v: f64, places: usize) -> String {
        let s = self.number(v, places);
        if s.contains(self.point) { s.trim_end_matches('0').trim_end_matches(self.point).to_string() } else { s }
    }

    /// What was typed: "19,99", "19.99", "$ 1,250", "1.250,00 €". With one sign and three digits behind it, the place decides.
    pub fn read(&self, text: &str) -> Option<f64> {
        let t: String = text.trim().chars().filter(|c| !c.is_whitespace() && !matches!(c, '’' | '\'')).collect();
        let from = t.find(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '−'))?;
        let to = t.rfind(|c: char| c.is_ascii_digit())? + 1;
        if to <= from { return None }
        // beside the number only a currency or a unit may stand: "$", "kr", "€/kg"
        if t[..from].chars().chain(t[to..].chars()).any(|c| c.is_ascii_digit()) || t[..from].len() > 12 || t[to..].len() > 12 { return None }
        let n = &t[from..to];
        if !n.bytes().all(|b| b.is_ascii_digit() || b == b'.' || b == b',') { return None }
        let (dots, commas) = (n.matches('.').count(), n.matches(',').count());
        let groups = |s: &str, g: char| { let mut p = s.split(g); matches!(p.next().map(str::len), Some(1..=3)) && p.all(|x| x.len() == 3) };
        let plain = if dots + commas == 0 { n.to_string() }
            else if dots > 0 && commas > 0 {
                let point = if n.rfind('.') > n.rfind(',') { '.' } else { ',' }; let g = if point == '.' { ',' } else { '.' };
                let (w, r) = n.rsplit_once(point)?;
                if w.contains(point) || !groups(w, g) { return None }
                format!("{}.{r}", w.replace(g, ""))
            } else {
                let c = if dots > 0 { '.' } else { ',' };
                if dots + commas > 1 { if !groups(n, c) { return None } n.replace(c, "") }
                else if c != self.point && groups(n, c) && !n.starts_with('0') { n.replace(c, "") }
                else { n.replace(',', ".") }
            };
        plain.parse::<f64>().ok().filter(|v| v.is_finite())
    }
}

/// Halves away from zero, as people round money. The small push undoes what 0.145 loses as a binary number.
fn cents(v: f64, places: usize) -> f64 {
    let p = 10f64.powi(places as i32); let x = (v.abs() * p).min(1e15);
    ((x + 0.5 + x * 1e-12 + 1e-9).floor() / p).copysign(v)
}

/// money of one currency as it is written where the person is
pub struct Money { pub local: Local, pub code: &'static str, pub symbol: &'static str, pub places: usize }
impl Money {
    fn of(prices: &Prices, local: Local) -> Money { Money::named(&prices.currency, local) }
    /// a currency by its code; without one that of the country
    pub fn named(code: &str, local: Local) -> Money {
        let find = |c: &str| CURRENCIES.iter().find(|x| x.0 == c);
        let x = find(code).or_else(|| find(currency_of(local.region()))).unwrap_or(&CURRENCIES[0]);
        Money { local, code: x.0, symbol: x.1, places: x.2 }
    }
    fn round(&self, v: f64) -> f64 { cents(v, self.places) }
    fn with(&self, n: String) -> String {
        let wide = self.symbol.chars().count() > 1 && self.symbol.chars().all(|c| c.is_alphabetic() || c == '.');
        if self.local.after { format!("{n}\u{202F}{}", self.symbol) } else if wide { format!("{}\u{202F}{n}", self.symbol) } else { format!("{}{n}", self.symbol) }
    }
    pub fn say(&self, v: f64) -> String {
        let least = 10f64.powi(-(self.places as i32));
        if v > 0.0 && self.round(v) == 0.0 { format!("under {}", self.with(self.local.number(least, self.places))) } else { self.with(self.local.number(v, self.places)) }
    }
    /// prices of a kWh or a gram have more decimals than a coin
    fn fine(&self, v: f64) -> String {
        let more = (self.places + 2).max(3);
        let s = self.local.short(v, more); let have = s.split_once(self.local.point).map_or(0, |x| x.1.len());
        if have >= self.places { self.with(s) } else { self.with(self.local.number(v, self.places)) }
    }
}

// ---- energy -------------------------------------------------------------------------------------------------------------

/// The room the printer stands in.
const ROOM: f64 = 25.0;

/// What a printer draws on average while it prints, in watts: electronics and motors, the nozzle, and what the bed loses to
/// the air. Within about a third of what is published for whole prints: Bambu Lab A1 mini 80 W with PLA, A1 95 W, P1S and
/// X1C 105 W, with ABS 140 and 150 W; Prusa CORE One 90 W with PLA. Large printers with much electronics draw more.
pub fn watts(plate: [f64; 2], bed: f64, nozzle: f64, chamber: f64) -> f64 {
    let area = size(plate);
    let machine = 25.0 + 400.0 * area + 0.1 * (nozzle - ROOM).clamp(0.0, 500.0) + 15.0 * area * (bed - ROOM).clamp(0.0, 200.0);
    // a heated chamber loses its heat through its walls: all that is drawn inside has to make up for that
    let side = area.sqrt() + 0.15;
    if chamber > ROOM { machine.max(25.0 + 30.0 * side * side * (chamber - ROOM).min(150.0)) } else { machine }
}
/// Heating the bed and the nozzle before the first line, in watt hours.
pub fn heating(plate: [f64; 2], bed: f64, nozzle: f64) -> f64 { (size(plate) * 11_500.0 * (bed - ROOM).clamp(0.0, 200.0) + 25.0 * (nozzle - ROOM).clamp(0.0, 500.0)) / 3600.0 * 1.3 }
/// m²; without a size that makes sense, a usual plate
fn size(p: [f64; 2]) -> f64 { let a = p[0] * p[1] * 1e-6; if a.is_finite() && p[0] > 0.0 && (0.002..=4.0).contains(&a) { a } else { 0.0484 } }

/// The usual price of a kWh for homes in the US (Energy Information Administration, outlook for 2026).
const US_KWH: f64 = 0.18;
/// The spool that hangs there (spools.rs), when it has a price in this currency: it goes before the price for a brand and material.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Hung { pub id: String, #[serde(deserialize_with = "sane")] pub number: f64, #[serde(deserialize_with = "sane")] pub price: f64, #[serde(deserialize_with = "sane")] pub grams: f64 }

/// What the person pays for a spool of this filament, and how much is on it; else a typical price of its preset (the flag).
pub fn price_for(prices: &Prices, f: &Filament, local: Local) -> Option<(f64, f64, bool)> {
    let own = prices.spools.get(&spool_key(f)).or_else(|| prices.kinds.get(&kind_key(f)?)).and_then(|s| Some((s.price?, s.grams.filter(|g| *g >= 1.0).unwrap_or(1000.0), true)));
    own.or_else(|| Some((typical(f, Money::of(prices, local).code)?, 1000.0, false)))
}

/// how long a printer lasts, when nothing is said
const HOURS: f64 = 5000.0;

/// A preset's price that can be believed: they have no currency, and go from 0 to 1400.
fn typical(f: &Filament, code: &str) -> Option<f64> {
    let kind = f.kind.to_ascii_uppercase();
    let plain = ["PLA", "PETG", "PCTG", "PET", "ABS", "ASA", "HIPS", "TPU", "PP", "PE", "EVA", "SBS"].iter().any(|k| kind == *k);
    (matches!(code, "USD" | "EUR" | "GBP" | "CHF" | "CAD" | "AUD") && (5.0..=if plain { 100.0 } else { 400.0 }).contains(&f.price)).then_some(f.price)
}

// ---- the answer ---------------------------------------------------------------------------------------------------------

/// Where a number is from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum From { Own, Preset, Estimate, Missing, Off }
impl From { fn id(self) -> &'static str { match self { From::Own => "own", From::Preset => "preset", From::Estimate => "estimate", From::Missing => "missing", From::Off => "off" } } }

/// One part of the cost. `amount` nothing: there is no price for it, or it is off.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: String, pub group: &'static str, pub name: String, pub color: String, pub amount: Option<f64>,
    how: String, from: From, source: &'static str, lines: Vec<[String; 3]>, fields: Vec<Value>, note: String,
    /// one price for all of a brand and material; what a button in the row says while there is no price of the person's own
    all: Option<Value>, button: &'static str,
    /// the price is that of a spool of "My spools": its id, and what the button that leads there says
    spool: Option<(String, i64)>,
}
impl Item { fn said(&self) -> String { self.spool.as_ref().map_or_else(|| self.source.to_string(), |s| format!("price of spool {}", s.1)) } }

#[derive(Clone, Debug)]
pub struct Report { pub items: Vec<Item>, pub total: f64, pub missing: Vec<String>, pub grams: f64, pub supports: (f64, f64), pub changes: (f64, f64), pub kwh: f64 }

fn field(id: String, label: &str, value: Option<String>, unit: &str, hint: &str) -> Value { json!({"id": id, "label": label, "value": value.unwrap_or_default(), "unit": unit, "hint": hint}) }

fn machine_key(f: &Facts) -> String { if f.printer.model.is_empty() { f.printer.name.clone() } else { f.printer.model.clone() } }
/// "Inland|PLA"; nothing when the preset does not say it
fn kind_key(f: &Filament) -> Option<String> { (!f.brand.is_empty() && !f.kind.is_empty()).then(|| format!("{}|{}", f.brand, f.kind).replace(':', " ")) }
fn spool_key(f: &Filament) -> String { if f.preset.is_empty() { format!("{} {}", f.brand, f.kind).trim().to_string() } else { f.preset.clone() } }

pub fn clock(s: f64) -> String {
    let m = (s / 60.0).round() as i64;
    if m < 1 { "under a minute".into() } else if m < 60 { format!("{m} min") } else if m < 24 * 60 || m % (24 * 60) == 0 && m < 48 * 60 { format!("{} h {} min", m / 60, m % 60).replace(" 0 min", "") } else { format!("{} d {} h", m / 1440, m % 1440 / 60) }
}

fn work(facts: &Facts, prices: &Prices, hung: &BTreeMap<String, Hung>, m: &Money, inches: bool) -> Report {
    let l = m.local;
    let weight = |g: f64| { let places = if g < 100.0 { 1 } else { 0 }; let t = if g > 0.0 && g < 0.05 { format!("under {} g", l.number(0.1, 1)) } else { format!("{} g", l.number(g, places)) }; if inches { format!("{t} ({})", crate::units::pounds(g, |v, n| l.short(v, n))) } else { t } };
    let mut items = Vec::new(); let mut missing = Vec::new();
    let mut supports = (0.0, 0.0); let mut changes = (0.0, 0.0); let mut grams = 0.0;
    let many = facts.filaments.len() > 1;

    // --- filament
    for (i, f) in facts.filaments.iter().enumerate() {
        let key = spool_key(f);
        // "Generic PLA @K1C-all": what stands behind the @ is only which printer the preset is for
        let name = match key.split(" @").next().unwrap_or("").trim() { "" => format!("Filament {}", i + 1), n => n.to_string() };
        // "Inland, PLA+": two makers can have a filament of the same name
        // "Bambu PLA Basic" is of Bambu Lab: the first word is enough
        let maker = f.brand.split_whitespace().next().unwrap_or("").to_lowercase();
        let name = if maker.is_empty() || name.to_lowercase().contains(&maker) { name } else { format!("{}, {name}", f.brand) };
        // two colors of the same filament: their numbers tell them apart
        let name = if f.slot > 0.0 && facts.filaments.iter().filter(|x| spool_key(x) == key).count() > 1 { format!("{name} ({})", f.slot as i64) } else { name };
        let kind = kind_key(f); let alone = kind.is_none() || prices.spools.contains_key(&key);
        let spool = if alone { prices.spools.get(&key) } else { kind.as_ref().and_then(|k| prices.kinds.get(k)) }.cloned().unwrap_or_default();
        let at = if alone { format!("spool:{key}") } else { format!("kind:{}", kind.as_deref().unwrap_or("")) };
        let there = hung.get(&(f.slot as i64).to_string()).filter(|h| h.grams >= 1.0);
        let spool = there.map_or(spool, |h| Spool { price: Some(h.price), grams: Some(h.grams) });
        let on = spool.grams.filter(|g| *g >= 1.0).unwrap_or(1000.0);
        let (kg, from) = match spool.price { Some(p) => (Some(p / on * 1000.0), From::Own), None => match typical(f, m.code) { Some(p) => (Some(p), From::Preset), None => (None, From::Missing) } };
        let of = |g: f64| kg.map(|k| g * k / 1000.0);
        let waste = |g: f64| g.min(f.grams);
        let (sup, pur, tow) = (waste(f.supports), waste(f.purge), waste(f.tower));
        let model = (f.grams - sup - pur - tow).max(0.0);
        grams += f.grams; supports.0 += sup; changes.0 += pur + tow; supports.1 += of(sup).unwrap_or(0.0); changes.1 += of(pur + tow).unwrap_or(0.0);
        let mut lines: Vec<[String; 3]> = Vec::new();
        let mut line = |n: &str, g: f64| if g >= 0.005 { lines.push([n.into(), weight(g), of(g).map(|v| m.say(v)).unwrap_or_default()]) };
        // which filament the brim is made of is not counted when there are several
        let (brim, skirt) = if many { (0.0, 0.0) } else { (facts.brim.min(model), facts.skirt.min(model)) };
        line("Model", (model - brim - skirt).max(0.0)); line("Supports", sup); line("Brim", brim); line("Skirt", skirt); line("Purged at color changes", pur); line("Purge tower", tow);
        if lines.len() < 2 { lines.clear() }
        let how = match (kg, from) {
            (Some(_), From::Own) => format!("{} from a spool of {} for {}", weight(f.grams), if on >= 1000.0 { format!("{} kg", l.short(on / 1000.0, 2)) } else { format!("{} g", l.short(on, 0)) }, m.say(spool.price.unwrap_or(0.0))),
            (Some(k), _) => format!("{} at {} for 1 kg", weight(f.grams), m.say(k)),
            _ => weight(f.grams),
        };
        let amount = of(f.grams).map(|v| m.round(v));
        if amount.is_none() { missing.push(name.clone()) }
        items.push(Item {
            id: format!("filament:{i}"), group: "filament", name, color: f.color.clone(), amount, how, from, lines,
            source: match from { From::Own => "your price", From::Preset => "typical price", _ => "no price yet" },
            fields: if there.is_some() { Vec::new() } else { vec![field(format!("{at}:price"), "What did you pay for the spool?", spool.price.map(|p| l.number(p, m.places)), m.symbol, ""), field(format!("{at}:grams"), "Filament on the spool", Some(l.short(on, 0)), "g", "")] },
            spool: there.map(|h| (h.id.clone(), h.number as i64)),
            all: kind.filter(|_| there.is_none()).map(|k| json!({"id": format!("all:{k}:{key}"), "label": format!("For all {} {}", f.brand, f.kind), "on": !alone})), button: if from == From::Own { "" } else { "Enter what you paid" },
            note: match from { From::Preset => "This is a typical price from the filament's preset. What you really paid makes it exact.", From::Missing => "The preset has no price that can be used.", _ if there.is_some() => "This spool is loaded, so its own price is used.", _ => "Kept on this device." }.into(),
        });
    }

    // --- electricity
    let key = machine_key(facts); let own = prices.printers.get(&key).cloned().unwrap_or_default();
    let nozzle = facts.filaments.iter().map(|f| f.nozzle).fold(0.0, f64::max);
    let plate = facts.plate_size.unwrap_or([0.0; 2]);
    // estimated to 5 watts: more would only look exact
    let guess = (watts(plate, facts.bed, nozzle, facts.chamber) / 5.0).round() * 5.0;
    let hours = facts.time / 3600.0;
    // what a plug measured over whole prints has the heating in it
    let warm = if own.watts.is_some() { 0.0 } else { heating(plate, facts.bed, nozzle) / 1000.0 };
    let w = own.watts.unwrap_or(guess); let kwh = w * hours / 1000.0 + warm;
    let us = l.region() == "US" && m.code == "USD";
    let price = prices.kwh.or(us.then_some(US_KWH));
    let energy = |k: f64| format!("{} kWh", l.number(k, if k < 1.0 { 3 } else { 2 }));
    if price.is_none() { missing.push("electricity".into()) }
    items.push(Item {
        id: "power".into(), group: "power", name: "Electricity".into(), color: String::new(), amount: price.map(|p| m.round(p * kwh)),
        how: format!("{} at {} watts for {}{}", energy(kwh), l.number(w, 0), clock(facts.time), price.map(|p| format!(", {} per kWh", m.fine(p))).unwrap_or_default()),
        from: if price.is_none() { From::Missing } else if own.watts.is_some() && prices.kwh.is_some() { From::Own } else { From::Estimate },
        source: if price.is_none() { "no price yet" } else if own.watts.is_some() && prices.kwh.is_some() { "your values" } else if own.watts.is_some() { "your watts, usual US price" } else if prices.kwh.is_some() { "watts are an estimate" } else { "estimate" },
        lines: if warm > 0.0 { vec![["Heating up".into(), energy(warm), price.map(|p| m.say(p * warm)).unwrap_or_default()], ["Printing".into(), energy(kwh - warm), price.map(|p| m.say(p * (kwh - warm))).unwrap_or_default()]] } else { Vec::new() },
        fields: vec![field("kwh".into(), "What does a kWh cost you?", prices.kwh.map(|p| l.short(p, 5)).or(us.then(|| l.number(US_KWH, 2))), &format!("{} per kWh", m.symbol), "It is on the electricity bill"), field(format!("machine:{key}:watts"), "Average while printing", own.watts.map(|x| l.short(x, 0)), "W", &format!("Estimated: {}", l.number(guess, 0)))],
        all: None, button: if price.is_none() { "Enter your price" } else { "" }, spool: None,
        note: if own.watts.is_some() { "An average from a plug that measures has the heating up in it, when it was measured over a whole print.".into() } else { format!("The watts are estimated from the plate's size and the temperatures, and can be off by a third.{} A plug that measures, over one whole print, gives the real number.",
            // Bambu Lab's H2D with its 350 mm plate: 197 W with PLA instead of about 150
            if size(plate) >= 0.09 { " For a printer as large as this one they are probably too low, by a quarter or more." } else { "" }) },
    });

    // --- the printer itself
    let preset_hour = facts.printer.time_cost;
    let hour = own.price.map(|p| p / own.hours.filter(|h| *h >= 1.0).unwrap_or(HOURS)).unwrap_or(0.0) + own.parts.unwrap_or(0.0) / 1000.0;
    let wear = if preset_hour > 0.0 { Some(preset_hour * hours) } else if own.price.is_some() || own.parts.is_some() { Some(hour * hours) } else { None };
    items.push(Item {
        id: "wear".into(), group: "wear", name: "Wear of the printer".into(), color: String::new(), amount: wear.map(|v| m.round(v)),
        how: match wear { None => "Its price over the hours it lasts, and parts".into(), Some(_) => format!("{} an hour for {}", m.say(if preset_hour > 0.0 { preset_hour } else { hour }), clock(facts.time)) },
        from: if preset_hour > 0.0 { From::Preset } else if wear.is_some() { From::Own } else { From::Off }, source: if preset_hour > 0.0 { "from the printer's preset" } else if wear.is_some() { "your values" } else { "" }, lines: Vec::new(),
        fields: if preset_hour > 0.0 { Vec::new() } else { vec![field(format!("machine:{key}:price"), "What did the printer cost?", own.price.map(|p| l.number(p, m.places)), m.symbol, ""), field(format!("machine:{key}:hours"), "Hours it will print in its life", own.hours.map(|h| l.short(h, 0)), "h", &format!("Without a number: {}", l.number(HOURS, 0))), field(format!("machine:{key}:parts"), "Nozzles and other parts for 1000 hours", own.parts.map(|p| l.number(p, m.places)), m.symbol, "")] },
        note: if preset_hour > 0.0 { "The printer's preset has a cost for each hour (\"Time cost\"), which is taken instead of a calculation here." } else { "" }.into(), all: None, button: "", spool: None,
    });

    // --- failed prints: a share of what a print uses up
    let used: f64 = items.iter().filter_map(|i| i.amount).sum();
    items.push(Item {
        id: "failed".into(), group: "failed", name: "Failed prints".into(), color: String::new(), amount: prices.failed.map(|p| m.round(used * p / 100.0)),
        how: match prices.failed { Some(p) => format!("{} % of filament, electricity and wear", l.short(p, 1)), None => "A share for prints that go wrong".into() },
        from: if prices.failed.is_some() { From::Own } else { From::Off }, source: if prices.failed.is_some() { "your value" } else { "" }, lines: Vec::new(),
        fields: vec![field("failed".into(), "Added for failed prints", prices.failed.map(|p| l.short(p, 1)), "%", "")], note: String::new(), all: None, button: "", spool: None,
    });
    let time = prices.hour.zip(prices.minutes).map(|(h, min)| h * min / 60.0);
    items.push(Item {
        id: "time".into(), group: "time", name: "Your time".into(), color: String::new(), amount: time.map(|v| m.round(v)),
        how: match prices.hour.zip(prices.minutes) { Some((h, min)) => format!("{} min at {} an hour", l.short(min, 1), m.say(h)), None => "Preparing, taking off, cleaning up".into() },
        from: if time.is_some() { From::Own } else { From::Off }, source: if time.is_some() { "your values" } else { "" }, lines: Vec::new(),
        fields: vec![field("minutes".into(), "Your minutes for this print", prices.minutes.map(|x| l.short(x, 1)), "min", ""), field("hour".into(), "What an hour of yours is worth", prices.hour.map(|p| l.number(p, m.places)), m.symbol, "")], note: String::new(), all: None, button: "", spool: None,
    });
    items.push(Item {
        id: "other".into(), group: "other", name: "Other things".into(), color: String::new(), amount: prices.other.map(|v| m.round(v)),
        how: "Glue, screws, packing".into(), from: if prices.other.is_some() { From::Own } else { From::Off }, source: if prices.other.is_some() { "your value" } else { "" }, lines: Vec::new(),
        fields: vec![field("other".into(), "Everything else for this print", prices.other.map(|p| l.number(p, m.places)), m.symbol, "")], note: String::new(), all: None, button: "", spool: None,
    });
    let total = m.round(items.iter().filter_map(|i| i.amount).sum());
    Report { items, total, missing, grams, supports, changes, kwh }
}

/// Copies that are the same: one name, and the same weight within 2 %.
fn pieces(objects: &[Piece]) -> Vec<(String, usize, f64)> {
    let mut out: Vec<(String, usize, f64)> = Vec::new();
    for o in objects {
        let g = o.grams + o.supports; if !(g > 0.0) { continue }
        match out.iter_mut().find(|x| x.0 == o.name && (x.2 / x.1 as f64 - g).abs() <= 0.02 * g) { Some(x) => { x.1 += 1; x.2 += g } None => out.push((o.name.clone(), 1, g)) }
    }
    out
}

/// Whole percents that make 100 together: what is cut off goes to those that lost most.
fn whole(shares: &[f64]) -> Vec<i64> {
    let mut p: Vec<i64> = shares.iter().map(|s| s.floor() as i64).collect();
    let mut order: Vec<usize> = (0..p.len()).collect(); order.sort_by(|a, b| (shares[*b] - shares[*b].floor()).total_cmp(&(shares[*a] - shares[*a].floor())));
    let left = (shares.iter().sum::<f64>().round() as i64 - p.iter().sum::<i64>()).clamp(0, p.len() as i64) as usize;
    for i in &order[..left] { p[*i] += 1 }
    p
}
/// colors of the scheme for the bar: far apart for every eye; the same order as the list, which says everything in words
fn role(group: &str) -> &'static str { match group { "filament" => "pathInner", "power" => "pathSolid", "wear" => "pathInfill", "failed" => "pathBridge", "time" => "pathOuter", _ => "pathBrim" } }

fn join(l: &[String]) -> String { match l { [] => String::new(), [a] => a.clone(), [a, b] => format!("{a} and {b}"), [a @ .., z] => format!("{} and {z}", a.join(", ")) } }

/// The page "What it costs", ready to be shown: every text is written here, so that it reads the same everywhere.
/// `q`: `facts`, `prices`, `tag` (language and country of the device), `inches`, `old` (changed since it was sliced), `name` (of the project).
pub fn page(q: &Value) -> Value {
    let facts: Facts = serde_json::from_value(q["facts"].clone()).unwrap_or_default();
    let prices: Prices = serde_json::from_value(q["prices"].clone()).unwrap_or_default();
    let local = Local::of(q["tag"].as_str().unwrap_or("")); let m = Money::of(&prices, local);
    if facts.filaments.iter().all(|f| f.grams <= 0.0) { return json!({"none": "Slice the plate first. Then its cost can be worked out."}) }
    let hung: BTreeMap<String, Hung> = serde_json::from_value(q["hung"].clone()).unwrap_or_default();
    let r = work(&facts, &prices, &hung, &m, q["inches"].as_bool().unwrap_or(false));
    let share = |v: f64| if r.total > 0.0 { v / r.total * 100.0 } else { 0.0 };

    const GROUPS: [(&str, &str); 6] = [("filament", "Filament"), ("power", "Electricity"), ("wear", "Wear"), ("failed", "Failed prints"), ("time", "Your time"), ("other", "Other")];
    let sums: Vec<(&str, &str, f64)> = GROUPS.iter().map(|(g, n)| (*g, *n, share(r.items.iter().filter(|i| i.group == *g).filter_map(|i| i.amount).sum()))).filter(|x| x.2 > 0.0).collect();
    let bar: Vec<Value> = sums.iter().zip(whole(&sums.iter().map(|x| x.2).collect::<Vec<_>>())).map(|((g, n, s), p)| json!({"id": g, "name": n, "share": (s * 10.0).round() / 10.0, "percent": if p == 0 { "under 1 %".to_string() } else { format!("{p} %") }, "role": role(g)})).collect();
    let items: Vec<Value> = r.items.iter().map(|i| json!({
        "id": i.id, "group": i.group, "name": i.name, "color": i.color, "role": role(i.group), "amount": i.amount.map(|v| m.say(v)), "how": i.how, "from": i.from.id(), "source": i.said(),
        "lines": i.lines, "fields": i.fields, "note": i.note, "all": i.all, "button": i.button, "spool": i.spool.as_ref().map(|s| &s.0), "spool_button": i.spool.as_ref().map(|s| format!("Open spool {}", s.1)), "easy": matches!(i.group, "filament" | "power") || i.amount.is_some(),
    })).collect();

    // what Easy keeps behind "More"
    let hidden: Vec<String> = items.iter().filter(|i| i["easy"] == false).filter_map(|i| i["name"].as_str()).enumerate().map(|(k, n)| if k == 0 { n.to_string() } else { n.to_lowercase() }).collect();

    // one piece, and each object
    let set = pieces(&facts.objects); let all: usize = set.iter().map(|x| x.1).sum(); let weight: f64 = set.iter().map(|x| x.2).sum();
    let short = |n: &str| { let n = match n.rsplit_once('.') { Some((a, e)) if ["stl", "3mf", "obj", "step", "stp", "drc", "amf", "svg"].contains(&e.to_ascii_lowercase().as_str()) => a, _ => n }; let n = if n.is_empty() { "Part" } else { n }; if n.chars().count() > 60 { n.chars().take(59).chain(['…']).collect() } else { n.to_string() } };
    let each = (set.len() == 1 && all > 1).then(|| format!("{} for each of the {all} pieces", m.say(r.total / all as f64)));
    let objects: Vec<Value> = if set.len() < 2 { Vec::new() } else { set.iter().map(|(n, k, g)| { let v = r.total * g / weight; json!({"name": short(n), "count": k, "amount": m.say(v), "each": (*k > 1).then(|| format!("{} each", m.say(v / *k as f64))), "grams": format!("{} g", local.number(*g, 1))}) }).collect() };
    let several = facts.filaments.iter().filter(|f| f.grams > 0.0).count() > 1;
    let objects_note = if objects.is_empty() { "" } else if several { "The total, shared by the weight of each part with its supports. With several filaments that is only about right." } else { "The total, shared by the weight of each part with its supports." };

    // what wastes money, when it is much
    let mut waste = Vec::new();
    let mut say = |id: &str, (g, v): (f64, f64), text: &str, tip: &str, button: &str| if r.grams > 0.0 && g / r.grams > 0.2 && g >= 0.5 {
        waste.push(json!({"id": id, "text": format!("{text} {} % of the filament, {} g{}. {tip}", local.number(g / r.grams * 100.0, 0), local.number(g, 1), if v > 0.0 { format!(" or {}", m.say(v)) } else { String::new() }), "button": button}))
    };
    say("supports", r.supports, "Supports take", "Another side down, or supports from the plate only, often need less.", "Change the supports");
    say("colors", r.changes, "Color changes take", "Less can be purged at each change, and fewer changes help most.", "Change what is purged");

    // the same filament twice is missing once
    let mut names: Vec<String> = r.missing.iter().map(|n| match n.rsplit_once(" (") { Some((a, b)) if b.trim_end_matches(')').parse::<i64>().is_ok() => a.to_string(), _ => n.clone() }).collect(); names.dedup();
    let without = if r.missing.is_empty() { String::new() } else { format!("Without {}: no price yet.", join(&names)) };
    let sell = prices.profit.map(|p| r.total * (1.0 + p / 100.0));
    let name = q["name"].as_str().filter(|n| !n.is_empty()).unwrap_or("This plate");

    // as a table and as text
    let sep = if local.point == ',' { ';' } else { ',' };
    // a text that begins like a formula would be worked out by a spreadsheet
    let cell = |t: &str| { let t = if t.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{t}") } else { t.to_string() }; if t.contains([sep, '"', '\n', '\r']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t } };
    let number = |v: f64| format!("{:.*}", m.places, m.round(v)).replace('.', &local.point.to_string());
    let mut csv = format!("\u{feff}Item{sep}{}{sep}How{sep}Where the numbers are from\r\n", m.code);
    let mut text = format!("What it costs: {name}\n");
    for i in r.items.iter().filter(|i| i.from != From::Off) {
        csv += &format!("{}{sep}{}{sep}{}{sep}{}\r\n", cell(&i.name), i.amount.map(number).unwrap_or_default(), cell(&i.how), cell(&i.said()));
        text += &format!("{}: {} ({}; {})\n", i.name, i.amount.map(|v| m.say(v)).unwrap_or("no price yet".into()), i.how, i.said());
    }
    csv += &format!("Total{sep}{}{sep}{}{sep}\r\n", number(r.total), cell(&without));
    text += &format!("Total: {}{}\n", m.say(r.total), if without.is_empty() { String::new() } else { format!(". {without}") });
    if let Some(e) = &each { text += &format!("{e}\n") }
    if let Some(s) = sell { csv += &format!("Selling price{sep}{}{sep}{}{sep}\r\n", number(s), cell(&format!("{} % on top", local.short(prices.profit.unwrap_or(0.0), 1)))); text += &format!("Selling price: {}\n", m.say(s)) }

    // what it is for
    let about = [format!("Plate {}", facts.plate as i64 + 1), if facts.printer.model.is_empty() { facts.printer.name.clone() } else { facts.printer.model.clone() }, clock(facts.time), format!("{} g", local.number(r.grams, if r.grams < 100.0 { 1 } else { 0 }))].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
    json!({
        "about": about,
        "currency": m.code, "symbol": m.symbol, "total": m.say(r.total), "number": m.round(r.total), "missing": without, "each": each, "time": clock(facts.time), "bar": bar, "items": items, "more": hidden.join(", "),
        "objects": objects, "objects_note": objects_note, "waste": waste, "old": if q["old"].as_bool().unwrap_or(false) { "Something was changed since. Slice again for new numbers." } else { "" },
        "sell": {"amount": sell.map(|s| m.say(s)), "field": field("profit".into(), "On top of the total", prices.profit.map(|p| local.short(p, 1)), "%", "")},
        "currencies": CURRENCIES.iter().map(|c| json!([c.0, format!("{}, {}", c.3, c.0)])).collect::<Vec<_>>(), "csv": csv, "text": text, "file": format!("{} cost.csv", name.trim_end_matches(".3mf").replace(['/', '\\', ':'], " ").trim()),
        // for the line in the preview
        "line": if r.missing.is_empty() { m.say(r.total) } else if r.total > 0.0 { format!("from {}", m.say(r.total)) } else { "No price yet".into() },
    })
}

/// Takes one typed number. `q`: `prices`, `tag`, `field` (its id), `text`. The new prices, or what is wrong, in a sentence.
pub fn set(q: &Value) -> Value {
    let mut p: Prices = serde_json::from_value(q["prices"].clone()).unwrap_or_default();
    let (field, text) = (q["field"].as_str().unwrap_or(""), q["text"].as_str().unwrap_or("").trim());
    if field == "currency" { if CURRENCIES.iter().any(|c| c.0 == text) { p.currency = text.into() } return json!({"prices": p}) }
    if let Some(rest) = field.strip_prefix("all:") {
        let (kind, key) = rest.split_once(':').unwrap_or((rest, ""));
        // the number goes along, both ways
        if text == "1" { if let Some(s) = p.spools.remove(key).filter(|s| s.price.is_some()) { p.kinds.insert(kind.into(), s); } } else { let s = p.kinds.get(kind).cloned().unwrap_or_default(); p.spools.insert(key.into(), s); }
        return json!({"prices": p});
    }
    let local = Local::of(q["tag"].as_str().unwrap_or(""));
    let last = field.rsplit(':').next().unwrap_or("");
    let (low, high) = match last { "grams" => (1.0, 100_000.0), "watts" => (1.0, 5000.0), "hours" => (1.0, 1e6), "failed" => (0.0, 100.0), "profit" => (0.0, 1000.0), "minutes" => (0.0, 100_000.0), "kwh" => (0.0, 1e5), _ => (0.0, 1e8) };
    let v = if text.is_empty() { None } else { match local.read(text) {
        None => return json!({"error": "That is not a number."}),
        Some(v) if v < low || v > high => return json!({"error": format!("From {} to {}.", local.short(low, 0), local.short(high, 0))}),
        v => v,
    } };
    let mut parts = field.splitn(2, ':'); let first = parts.next().unwrap_or(""); let rest = parts.next().unwrap_or("");
    // names of presets may have a colon in them
    let key = rest.rsplit_once(':').map_or("", |x| x.0).to_string();
    match (first, last) {
        ("spool", "price") => p.spools.entry(key).or_default().price = v,
        ("spool", "grams") => p.spools.entry(key).or_default().grams = v,
        ("kind", "price") => p.kinds.entry(key).or_default().price = v,
        ("kind", "grams") => p.kinds.entry(key).or_default().grams = v,
        ("machine", "watts") => p.printers.entry(key).or_default().watts = v,
        ("machine", "price") => p.printers.entry(key).or_default().price = v,
        ("machine", "hours") => p.printers.entry(key).or_default().hours = v,
        ("machine", "parts") => p.printers.entry(key).or_default().parts = v,
        ("kwh", _) => p.kwh = v, ("failed", _) => p.failed = v, ("hour", _) => p.hour = v, ("minutes", _) => p.minutes = v, ("other", _) => p.other = v, ("profit", _) => p.profit = v,
        _ => return json!({"error": "There is no such number."}),
    }
    p.kinds.retain(|_, s| *s != Spool::default()); p.printers.retain(|_, s| *s != Machine::default());
    json!({"prices": p})
}

pub fn ask(q: &Value) -> Value { if q["field"].is_string() { set(q) } else { page(q) } }

#[cfg(test)]
mod tests {
    use super::*;

    /// Two colors on a Bambu Lab A1: 100 g of PLA with 20 g supports and 5 g purged, 50 g of another with 10 g purged; 10 hours.
    fn two() -> Value {
        json!({"time": 36000, "plate_size": [256, 256], "bed": 65, "printer": {"name": "Bambu Lab A1 0.4 nozzle", "model": "Bambu Lab A1", "time_cost": 0}, "filaments": [
            {"preset": "Generic PLA", "brand": "Generic", "type": "PLA", "color": "#FFFFFF", "price": 20, "grams": 100, "supports": 20, "purge": 5, "tower": 0, "nozzle": 220},
            {"preset": "Inland PLA+", "brand": "Inland", "type": "PLA", "color": "#112233", "price": 0, "grams": 50, "supports": 0, "purge": 10, "tower": 0, "nozzle": 215}]})
    }
    fn ask_with(facts: Value, prices: Value, tag: &str) -> Value { page(&json!({"facts": facts, "prices": prices, "tag": tag})) }
    fn item<'a>(r: &'a Value, id: &str) -> &'a Value { r["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap() }
    fn text(v: &Value) -> &str { v.as_str().unwrap_or("nothing") }

    #[test]
    fn two_filaments_worked_out_by_hand() {
        // 100 g of a spool of 1 kg for 25 $: 2.50. 50 g of 750 g for 15 $: 1.00. 100 W for 10 h at 0.20: 0.20. Printer 500 $ in 5000 h: 1.00.
        let p = json!({"spools": {"Generic PLA": {"price": 25}, "Inland PLA+": {"price": 15, "grams": 750}}, "kwh": 0.2, "printers": {"Bambu Lab A1": {"watts": 100, "price": 500, "hours": 5000}}, "failed": 10, "hour": 30, "minutes": 10, "other": 0.5, "profit": 50});
        let r = ask_with(two(), p, "en-US");
        for (id, amount) in [("filament:0", "$2.50"), ("filament:1", "$1.00"), ("power", "$0.20"), ("wear", "$1.00"), ("failed", "$0.47"), ("time", "$5.00"), ("other", "$0.50")] { assert_eq!(text(&item(&r, id)["amount"]), amount, "{id}") }
        // 2.50 + 1 + 0.20 + 1 = 4.70; 10 % of it 0.47; with 5.50: 10.67; half on top: 16.005
        assert_eq!((text(&r["total"]), text(&r["sell"]["amount"]), text(&r["missing"]), text(&r["line"])), ("$10.67", "$16.01", "", "$10.67"));
        assert_eq!(item(&r, "filament:0")["lines"], json!([["Model", "75.0 g", "$1.88"], ["Supports", "20.0 g", "$0.50"], ["Purged at color changes", "5.0 g", "$0.13"]]));
        assert_eq!(text(&item(&r, "filament:0")["how"]), "100 g from a spool of 1 kg for $25.00");
        assert_eq!(text(&item(&r, "power")["how"]), "1.00 kWh at 100 watts for 10 h, $0.20 per kWh");
        assert!(r["items"].as_array().unwrap().iter().all(|i| i["from"] == "own"));
        // the parts of the bar are the whole
        let sum: f64 = r["bar"].as_array().unwrap().iter().map(|b| b["share"].as_f64().unwrap()).sum(); assert!((sum - 100.0).abs() < 0.3, "{sum}");
        assert_eq!(r["bar"][0]["percent"], "33 %");
    }
    #[test]
    fn a_price_nobody_gave_is_never_free() {
        let r = ask_with(two(), json!({}), "en-US");
        assert_eq!((text(&item(&r, "filament:0")["amount"]), text(&item(&r, "filament:0")["source"])), ("$2.00", "typical price"));
        assert_eq!((&item(&r, "filament:1")["amount"], text(&item(&r, "filament:1")["source"])), (&Value::Null, "no price yet"));
        assert_eq!(text(&r["missing"]), "Without Inland PLA+: no price yet."); assert!(text(&r["line"]).starts_with("from $2."));
        // Germany: the preset's number may be euros, the electricity is asked for
        let r = ask_with(two(), json!({}), "de-DE");
        assert_eq!((text(&item(&r, "filament:0")["amount"]), text(&r["missing"])), ("2,00\u{202F}€", "Without Inland PLA+ and electricity: no price yet."));
        // Japan: 20 would be nonsense in yen
        let r = ask_with(two(), json!({}), "ja-JP");
        assert_eq!((text(&item(&r, "filament:0")["source"]), text(&r["total"]), text(&r["line"])), ("no price yet", "¥0", "No price yet"));
        // a gift was paid with nothing, and that is the person's own number
        let r = ask_with(two(), json!({"spools": {"Generic PLA": {"price": 0}, "Inland PLA+": {"price": 0}}}), "en-US");
        assert_eq!((text(&item(&r, "filament:0")["amount"]), text(&item(&r, "filament:0")["source"]), text(&r["missing"])), ("$0.00", "your price", ""));
        // prices no shop has are not believed
        for (kind, price, good) in [("PLA", 449.5, false), ("PLA", 1.0, false), ("PLA", 99.0, true), ("PPS-CF", 240.0, true), ("PPS-CF", 1400.0, false)] {
            let r = ask_with(json!({"filaments": [{"preset": "x", "type": kind, "grams": 10, "price": price}]}), json!({}), "en-US"); assert_eq!(item(&r, "filament:0")["from"] == "preset", good, "{kind} {price}");
        }
    }
    #[test]
    fn money_and_numbers_as_people_write_them() {
        let say = |tag: &str, v: f64| Money::of(&Prices::default(), Local::of(tag)).say(v);
        for (tag, v, t) in [("en-US", 1234.5, "$1234.50"), ("en-US", 12345.678, "$12,345.68"), ("de-DE", 12345.678, "12.345,68\u{202F}€"), ("fr-FR", 0.5, "0,50\u{202F}€"), ("ja-JP", 1234.5, "¥1235"), ("sv-SE", 3.0, "3,00\u{202F}kr"), ("de-CH", 12345.0, "CHF\u{202F}12’345.00"), ("nl-NL", 2.5, "€2,50"),
            ("pt-BR", 2.5, "R$2,50"), ("en_GB.UTF-8", 0.99, "£0.99"), ("es-MX", 1.5, "$1.50"), ("", 1.0, "$1.00"), ("C", 0.125, "$0.13"), ("en-US", 0.001, "under $0.01"), ("en-US", 0.0, "$0.00"), ("ko-KR", 0.3, "under ₩1"), ("en-US", 0.145, "$0.15"), ("en-US", 1.005, "$1.01"), ("en-DE", 2.0, "€2.00")] { assert_eq!(say(tag, v), t, "{tag} {v}") }
        let en = Local::of("en-US"); let de = Local::of("de-DE");
        for (t, a, b) in [("19.99", 19.99, 19.99), ("19,99", 19.99, 19.99), ("$ 1,250", 1250.0, 1.25), ("1.250 €", 1.25, 1250.0), ("1,250.50", 1250.5, 1250.5), ("1.250,50", 1250.5, 1250.5), ("0,125", 0.125, 0.125), ("0.125", 0.125, 0.125), ("1,234,567", 1234567.0, 1234567.0), (".5", 0.5, 0.5), ("kr 20", 20.0, 20.0), ("12 500", 12500.0, 12500.0), ("12’500", 12500.0, 12500.0)] {
            assert_eq!((en.read(t), de.read(t)), (Some(a), Some(b)), "{t}")
        }
        for t in ["", "abc", "-5", "1.2.3", "1,23,4", "5 6x7", "--", "1e5", "∞", "NaN", "1,2345.6", "$"] { assert_eq!(en.read(t).filter(|v| *v >= 0.0 && t != "5 6x7"), None, "{t}") }
        for tag in ["en-US", "de-DE", "fr-FR", "de-CH", "sv-SE", "es-MX", "pt-BR", "ja-JP"] { let l = Local::of(tag); for i in 0..3000 { let v = i as f64 * 7.77; assert_eq!(l.read(&l.number(v, 2)), Some(cents(v, 2)), "{tag} {v}") } }
    }
    #[test]
    fn typed_numbers_are_taken_or_told_what_is_wrong() {
        let s = |p: &Value, f: &str, t: &str| set(&json!({"prices": p, "tag": "en-US", "field": f, "text": t}));
        let p = s(&json!({}), "spool:Generic PLA @K1C: new:price", "19.99")["prices"].clone();
        assert_eq!(p["spools"]["Generic PLA @K1C: new"]["price"], 19.99);
        let p = s(&p, "machine:Bambu Lab A1:watts", "95 W")["prices"].clone(); assert_eq!(p["printers"]["Bambu Lab A1"]["watts"], 95.0);
        let p = s(&p, "spool:Generic PLA @K1C: new:price", "")["prices"].clone(); assert_eq!(p["spools"]["Generic PLA @K1C: new"], json!({}));
        let p = s(&p, "currency", "SEK")["prices"].clone(); assert_eq!(p["currency"], "SEK"); assert_eq!(s(&p, "currency", "XXX")["prices"]["currency"], "SEK");
        for (f, t) in [("kwh", "a lot"), ("spool:x:grams", "0"), ("machine:x:watts", "90000"), ("failed", "101"), ("nonsense", "1"), ("spool:x:nonsense", "1"), ("kwh", "-1")] { assert!(s(&p, f, t)["error"].is_string(), "{f} {t}") }
        assert_eq!(s(&p, "failed", "101")["error"], "From 0 to 100.");
        // what is kept is read again as it was
        let all: Prices = serde_json::from_value(p.clone()).unwrap(); assert_eq!(serde_json::to_value(&all).unwrap()["printers"], p["printers"]);
    }
    #[test]
    fn one_price_for_all_of_a_brand_and_material() {
        let f = |preset: &str, brand: &str, kind: &str| json!({"preset": preset, "brand": brand, "type": kind, "grams": 100, "price": 20});
        let plate = json!({"plate": 1, "time": 4140, "printer": {"model": "Creality K1C"}, "filaments": [f("Inland PLA+ @K1C", "Inland", "PLA"), f("PLA Matte", "Inland", "PLA"), f("Generic PETG", "Generic", "PETG"), f("mine", "", "")]});
        let look = |p: &Value| ask_with(plate.clone(), p.clone(), "en-US");
        let take = |p: &Value, f: &str, t: &str| set(&json!({"prices": p, "tag": "en-US", "field": f, "text": t}))["prices"].clone();
        let r = look(&json!({})); assert_eq!((text(&r["about"]), text(&item(&r, "filament:1")["name"]), text(&item(&r, "filament:0")["name"])), ("Plate 2, Creality K1C, 1 h 9 min, 400 g", "Inland, PLA Matte", "Inland PLA+"));
        let all = &item(&r, "filament:0")["all"]; assert_eq!((text(&all["label"]), &all["on"], text(&item(&r, "filament:0")["button"])), ("For all Inland PLA", &json!(true), "Enter what you paid")); assert_eq!(item(&r, "filament:3")["all"], Value::Null);
        // one entry, two filaments
        let p = take(&json!({}), text(&item(&r, "filament:0")["fields"][0]["id"]), "15"); let r = look(&p);
        assert_eq!((text(&item(&r, "filament:0")["amount"]), text(&item(&r, "filament:1")["amount"]), text(&item(&r, "filament:2")["amount"])), ("$1.50", "$1.50", "$2.00")); assert_eq!(item(&r, "filament:1")["button"], "");
        // one of them goes its own way, first with the same number
        let p = take(&p, text(&item(&r, "filament:1")["all"]["id"]), "0"); let r = look(&p); assert_eq!((text(&item(&r, "filament:1")["amount"]), &item(&r, "filament:1")["all"]["on"]), ("$1.50", &json!(false)));
        let p = take(&p, text(&item(&r, "filament:1")["fields"][0]["id"]), "30"); let r = look(&p); assert_eq!((text(&item(&r, "filament:0")["amount"]), text(&item(&r, "filament:1")["amount"])), ("$1.50", "$3.00"));
        // and takes the others along
        let p = take(&p, text(&item(&r, "filament:1")["all"]["id"]), "1"); let r = look(&p); assert_eq!((text(&item(&r, "filament:0")["amount"]), text(&item(&r, "filament:1")["amount"])), ("$3.00", "$3.00"));
        // chosen before there is a price: the choice stays, and what is typed is for this one only
        let p = take(&json!({}), text(&item(&r, "filament:0")["all"]["id"]), "0"); let r = look(&p); assert_eq!(item(&r, "filament:0")["all"]["on"], false); let p = take(&p, text(&item(&r, "filament:0")["fields"][0]["id"]), "10"); let r = look(&p);
        assert_eq!((text(&item(&r, "filament:0")["amount"]), text(&item(&r, "filament:1")["amount"])), ("$1.00", "$2.00"));
    }
    #[test]
    fn a_spool_that_hangs_there_brings_its_own_price() {
        let mut q = json!({"facts": {"time": 3600.0, "printer": {"model": "K1C"}, "filaments": [{"slot": 1.0, "preset": "Inland PLA+", "brand": "Inland", "type": "PLA", "grams": 50.0}, {"slot": 2.0, "preset": "Inland PLA+", "brand": "Inland", "type": "PLA", "grams": 50.0}]}, "prices": {"kinds": {"Inland|PLA": {"price": 20.0}}}, "tag": "en-US"});
        assert_eq!(item(&page(&q), "filament:0")["amount"], "$1.00"); q["hung"] = json!({"1": {"id": "abc", "number": 12, "price": 7.5, "grams": 500.0}});
        let r = page(&q); let i = item(&r, "filament:0"); assert_eq!((text(&i["amount"]), text(&i["source"]), text(&i["spool"]), text(&i["spool_button"]), i["from"].as_str()), ("$0.75", "price of spool 12", "abc", "Open spool 12", Some("own"))); assert_eq!(i["fields"], json!([])); assert_eq!(i["all"], Value::Null); assert!(text(&r["csv"]).contains("price of spool 12"));
        // the other slot keeps the price for the brand and material, and a broken answer does no harm
        assert_eq!(item(&r, "filament:1")["amount"], "$1.00"); q["hung"] = json!({"1": {"id": "abc", "number": 12, "price": "x", "grams": null}}); assert_eq!(item(&page(&q), "filament:0")["amount"], "$1.00"); q["hung"] = json!([1]); assert_eq!(item(&page(&q), "filament:0")["amount"], "$1.00");
        let f = Filament { preset: "Inland PLA+".into(), brand: "Inland".into(), kind: "PLA".into(), ..Filament::default() }; let l = Local::of("en-US"); let p: Prices = serde_json::from_value(q["prices"].clone()).unwrap();
        assert_eq!((price_for(&p, &f, l), price_for(&Prices::default(), &f, l), price_for(&Prices::default(), &Filament { price: 22.0, ..f.clone() }, l)), (Some((20.0, 1000.0, true)), None, Some((22.0, 1000.0, false))));
    }
    #[test]
    fn percents_make_a_hundred() {
        assert_eq!(whole(&[87.5, 12.5]), [88, 12]); assert_eq!(whole(&[33.33, 33.33, 33.34]), [33, 33, 34]); assert_eq!(whole(&[99.7, 0.3]), [100, 0]); assert_eq!(whole(&[]), Vec::<i64>::new()); assert_eq!(whole(&[100.0]), [100]);
        for i in 1..500 { let v: Vec<f64> = (1..=5).map(|k| ((i * k * 7919) % 1000 + 1) as f64).collect(); let s: f64 = v.iter().sum(); let v: Vec<f64> = v.iter().map(|x| x / s * 100.0).collect(); let p = whole(&v); assert_eq!(p.iter().sum::<i64>(), 100, "{v:?}"); assert!(p.iter().zip(&v).all(|(a, b)| (*a as f64 - b).abs() < 1.0)) }
    }
    #[test]
    fn two_colors_of_one_filament() {
        let f = |slot: i32, c: &str| json!({"slot": slot, "preset": "Generic PETG", "brand": "Generic", "type": "PETG", "color": c, "grams": 10, "price": 0});
        let r = ask_with(json!({"filaments": [f(1, "#FFFFFF"), f(3, "#000000")]}), json!({}), "en-US");
        assert_eq!(text(&item(&ask_with(json!({"filaments": [{"preset": "Bambu PLA Basic @BBL A1", "brand": "Bambu Lab", "grams": 1}]}), json!({}), "en-US"), "filament:0")["name"]), "Bambu PLA Basic");
        assert_eq!((text(&item(&r, "filament:0")["name"]), text(&item(&r, "filament:1")["name"]), text(&r["missing"])), ("Generic PETG (1)", "Generic PETG (3)", "Without Generic PETG: no price yet."));
    }
    #[test]
    fn broken_and_huge_numbers_do_no_harm() {
        for v in [json!(null), json!("x"), json!(-5), json!(1e300), json!({}), json!([1]), json!(true)] {
            let f = json!({"time": v, "bed": v, "chamber": v, "brim": v, "plate_size": null, "printer": {"time_cost": v}, "filaments": [{"preset": "a", "grams": 10, "price": v, "supports": v, "purge": v, "tower": v, "nozzle": v}], "objects": [{"name": v, "grams": v}, {"name": "b", "grams": 1}]});
            let p = json!({"kwh": v, "failed": v, "hour": v, "minutes": v, "spools": {"a": {"price": v, "grams": v}}, "printers": {"": {"watts": v, "price": v, "hours": v}}});
            let r = ask_with(f, p, "en-US"); assert!(r["total"].is_string(), "{v}"); let t = r.to_string(); assert!(!t.contains("NaN") && !t.contains("inf ") && !t.contains("null}\""), "{t}");
        }
        for f in [json!(null), json!({}), json!({"filaments": []}), json!({"filaments": [{"grams": 0}]}), json!("x")] { assert!(ask_with(f, json!(null), "en-US")["none"].is_string()) }
        // more supports than filament there is
        let r = ask_with(json!({"filaments": [{"preset": "a", "type": "PLA", "price": 20, "grams": 10, "supports": 50}]}), json!({}), "en-US"); assert_eq!(item(&r, "filament:0")["amount"], "$0.20");
    }
    #[test]
    fn copies_and_different_parts() {
        let one = |n: &str, g: f64, s: f64| json!({"name": n, "grams": g, "supports": s});
        let with = |o: Vec<Value>| ask_with(json!({"filaments": [{"preset": "a", "type": "PLA", "grams": 100}], "objects": o}), json!({"spools": {"a": {"price": 40}}, "kwh": 0}), "en-US");
        assert_eq!(text(&with(vec![one("clip", 20.0, 5.0); 4])["each"]), "$1.00 for each of the 4 pieces"); assert_eq!(with(vec![one("clip", 20.0, 5.0)])["each"], Value::Null);
        // 60 + 20 + 20: 2.40, and 1.60 for two
        let r = with(vec![one("box", 50.0, 10.0), one("lid", 20.0, 0.0), one("lid", 20.1, 0.0)]);
        assert_eq!(r["each"], Value::Null); assert_eq!(r["objects"][0]["amount"], "$2.40"); assert_eq!((&r["objects"][1]["count"], &r["objects"][1]["amount"], &r["objects"][1]["each"]), (&json!(2), &json!("$1.60"), &json!("$0.80 each")));
        // the same name, but another size, is another part
        assert_eq!(with(vec![one("lid", 20.0, 0.0), one("lid", 80.0, 0.0)])["objects"].as_array().unwrap().len(), 2);
    }
    #[test]
    fn the_presets_cost_of_an_hour_is_taken_instead_and_never_on_top() {
        let mut f = two(); f["printer"]["time_cost"] = json!(2); let r = ask_with(f, json!({"printers": {"Bambu Lab A1": {"price": 500, "hours": 5000, "parts": 100}}}), "en-US");
        assert_eq!((text(&item(&r, "wear")["amount"]), text(&item(&r, "wear")["source"])), ("$20.00", "from the printer's preset")); assert_eq!(item(&r, "wear")["fields"], json!([]));
        // without it: 500 / 5000 + 100 / 1000 = 0.20 an hour
        assert_eq!(text(&item(&ask_with(two(), json!({"printers": {"Bambu Lab A1": {"price": 500, "parts": 100}}}), "en-US"), "wear")["amount"]), "$2.00");
        let r = ask_with(two(), json!({}), "en-US"); assert_eq!(item(&r, "wear")["from"], "off"); assert_eq!(r["more"], "Wear of the printer, failed prints, your time, other things");
    }
    #[test]
    fn what_wastes_much_is_said() {
        let waste = |s: f64, p: f64| ask_with(json!({"filaments": [{"preset": "a", "type": "PLA", "price": 20, "grams": 100, "supports": s, "purge": p, "tower": 1}]}), json!({}), "en-US")["waste"].clone();
        assert_eq!(waste(20.0, 5.0), json!([])); let w = waste(30.0, 25.0);
        assert_eq!(text(&w[0]["text"]), "Supports take 30 % of the filament, 30.0 g or $0.60. Another side down, or supports from the plate only, often need less."); assert_eq!(w[1]["id"], "colors"); assert!(text(&w[1]["text"]).contains("26 %"));
    }
    #[test]
    fn watts_are_near_what_was_measured() {
        // published averages of whole prints: Bambu's wiki, Prusa's product page
        for (plate, bed, nozzle, real) in [([180.0, 180.0], 65.0, 220.0, 80.0), ([256.0, 256.0], 65.0, 220.0, 95.0), ([256.0, 256.0], 55.0, 220.0, 105.0), ([250.0, 220.0], 60.0, 215.0, 90.0), ([250.0, 210.0], 60.0, 215.0, 80.0), ([250.0, 220.0], 100.0, 255.0, 110.0), ([256.0, 256.0], 90.0, 270.0, 140.0), ([256.0, 256.0], 90.0, 270.0, 150.0)] {
            let w = watts(plate, bed, nozzle, 0.0); assert!((w / real - 1.0).abs() < 0.34, "{plate:?} {bed}: {w} instead of {real}");
        }
        assert!(watts([350.0, 350.0], 100.0, 260.0, 60.0) > watts([350.0, 350.0], 100.0, 260.0, 0.0)); assert!((5.0..15.0).contains(&heating([256.0, 256.0], 65.0, 220.0)));
        for p in [[0.0, 0.0], [f64::NAN, 1.0], [1e9, 1e9], [-5.0, -5.0]] { assert!((30.0..200.0).contains(&watts(p, 60.0, 220.0, 0.0))) }
    }
    #[test]
    fn a_table_other_programs_can_read() {
        let mut f = two(); f["filaments"][0]["preset"] = json!("=HYPERLINK(\"x\"); PLA"); f["filaments"][0]["brand"] = json!("");
        let csv = |tag: &str| ask_with(f.clone(), json!({"kwh": 0.3}), tag)["csv"].as_str().unwrap().to_string();
        let c = csv("de-DE"); assert!(c.starts_with("\u{feff}Item;EUR;How;Where the numbers are from\r\n\"'=HYPERLINK(\"\"x\"\"); PLA\";2,00;"), "{c}"); assert!(c.contains("\r\nTotal;")); assert!(csv("en-US").contains(",2.00,"));
        for l in c.trim_end().split("\r\n") { let mut q = false; assert_eq!(l.chars().filter(|x| { if *x == '"' { q = !q } *x == ';' && !q }).count(), 3, "{l}") }
        let t = ask_with(two(), json!({}), "en-US"); assert!(text(&t["text"]).contains("Generic PLA: $2.00 (100 g at $20.00 for 1 kg; typical price)")); assert_eq!(t["file"], "This plate cost.csv");
    }
}
