//! What the screens ask about spools and prints, and what they get: every sentence is written here, for the app and the web page.
//! The [`Shelf`] holds both in memory; who has it writes the two files when `dirty` says so (store.rs in the app, the page in its
//! own storage). A question is `{"do": ..., ...}`; the time, the place and the units come with each one, because the page has
//! no clock of its own in here.
use crate::{cost::{self, Local, Money, clock}, days, join, prints::{self, History, Print, Reminder, State, Used}, spoolman, spools::{self, Spool, Stock}};
use serde_json::{Value, json};

pub struct Shelf {
    pub stock: Stock,
    pub history: History,
    /// what has to be written: the spools, the prints
    pub dirty: (bool, bool),
    seed: u32,
    /// how it was before the last change of the person's, and what that was
    undo: Option<(String, Stock, History)>,
}

struct Here { now: i64, tz: i32, today: i64, local: Local, money: Money, inches: bool, style: days::Style }
impl Here {
    fn of(q: &Value) -> Here {
        let now = q["now"].as_i64().unwrap_or(0); let tz = q["tz"].as_i64().unwrap_or(0).clamp(-1000, 1000) as i32; let local = Local::of(q["tag"].as_str().unwrap_or(""));
        Here { now, tz, today: days::day_of(now / 1000, tz), local, money: Money::named(q["currency"].as_str().unwrap_or(""), local), inches: q["inches"].as_bool().unwrap_or(false), style: days::Style::of(&q["when"], local.region()) }
    }
    fn grams(&self, g: f64) -> String {
        let t = if g >= 1000.0 { format!("{} kg", self.local.short(g / 1000.0, 2)) } else { format!("{} g", self.local.short(g, if g < 100.0 { 1 } else { 0 })) };
        if self.inches { format!("{t} ({})", crate::units::pounds(g, |v, n| self.local.short(v, n.min(1)))) } else { t }
    }
    fn money(&self, code: &str, v: f64) -> String { if code.is_empty() || code == self.money.code { self.money.say(v) } else { Money::named(code, self.local).say(v) } }
    fn day(&self, d: &str) -> String { days::read(d).map_or(String::new(), |n| self.style.day(n, self.today)) }
    fn when(&self, at: i64, tz: i32) -> String { self.style.time(at + i64::from(tz) * 60) }
}

/// A word for a color, so that it is never the color alone that says it.
pub fn color_word(hex: &str) -> &'static str {
    let Some([r, g, b]) = spools::color(hex) else { return "Unknown color" }; let (r, g, b) = (f64::from(r) / 255.0, f64::from(g) / 255.0, f64::from(b) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b)); let (d, l) = (max - min, (max + min) / 2.0);
    if d < 0.09 { return if l > 0.93 { "White" } else if l < 0.12 { "Black" } else if l > 0.6 { "Light gray" } else if l < 0.32 { "Dark gray" } else { "Gray" } }
    if max < 0.13 { return "Black" } if min > 0.93 { return "White" }
    let h = 60.0 * if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 }; let s = d / max;
    match h { h if h < 14.0 || h >= 345.0 => if l > 0.72 { "Pink" } else if s < 0.5 && l < 0.4 { "Brown" } else { "Red" }, h if h < 44.0 => if s < 0.35 && l > 0.6 { "Beige" } else if max < 0.62 { "Brown" } else { "Orange" }, h if h < 68.0 => if s < 0.35 { "Beige" } else { "Yellow" },
        h if h < 165.0 => if l < 0.25 { "Dark green" } else { "Green" }, h if h < 195.0 => "Teal", h if h < 255.0 => if l > 0.7 { "Light blue" } else if l < 0.22 { "Dark blue" } else { "Blue" }, h if h < 295.0 => "Purple", _ => "Pink" }
}
fn color_of(s: &Spool) -> &str { if s.color_name.is_empty() { color_word(&s.color) } else { &s.color_name } }
/// "Inland PLA+ @Creality K1C 0.4" of Inland is "PLA+"
fn name_of<'a>(preset: &'a str, brand: &str) -> &'a str { let n = preset.split(" @").next().unwrap_or("").trim(); n.strip_prefix(brand).unwrap_or(n).trim() }
fn apart(a: &str, b: &str) -> i32 { match (spools::color(a), spools::color(b)) { (Some(a), Some(b)) => a.iter().zip(b).map(|(x, y)| (i32::from(*x) - i32::from(y)).abs()).sum(), _ => 765 } }

/// Empty spools as they usually are, for those who never weighed one.
const USUAL: [(&str, f64); 3] = [("Cardboard", 170.0), ("Plastic", 230.0), ("A refill without a spool", 0.0)];

/// What came out of a file: "2 spools and 1 print added, 3 updated.", without what is none.
fn taken(new: &[(usize, &str)], changed: usize) -> String {
    let many = |n: usize, one: &str, more: &str| format!("{n} {}", if n == 1 { one } else { more }); let l: Vec<String> = new.iter().filter(|x| x.0 > 0).map(|(n, w)| many(*n, w, &format!("{w}s"))).collect();
    match (l.is_empty(), changed) {
        (true, 0) => "Nothing in this file is new.".into(),
        (true, n) => format!("{} updated.", match new { [(_, w)] => many(n, w, &format!("{w}s")), _ => many(n, "entry", "entries") }),
        (false, 0) => format!("{} added.", l.join(" and ")), (false, n) => format!("{} added, {n} updated.", l.join(" and ")),
    }
}
fn field(id: &str, label: &str, value: String, unit: &str, kind: &str, hint: &str) -> Value { json!({"id": id, "label": label, "value": value, "unit": unit, "kind": kind, "hint": hint}) }

impl Shelf {
    pub fn new(stock: Stock, history: History, seed: u32) -> Shelf { Shelf { stock, history, dirty: (false, false), seed, undo: None } }

    /// The person changes something: how it was is kept for one step back.
    fn mark(&mut self, what: &str) { self.undo = Some((what.into(), self.stock.clone(), self.history.clone())) }

    /// what other prints that run right now still need from a spool
    fn promised(&self, id: &str) -> f64 { self.history.prints.iter().rev().take(50).filter(|p| p.state == State::Printing).flat_map(|p| &p.used).filter(|u| u.spool.as_deref() == Some(id)).map(|u| u.grams - u.taken).sum::<f64>().max(0.0) }

    // ---- my spools ----------------------------------------------------------------------------------------------------------

    fn row(&self, s: &Spool, h: &Here, low: bool) -> Value {
        let share = if s.full > 0.0 { (s.left / s.full * 100.0).round() } else { 0.0 };
        json!({"id": s.id, "number": s.number, "title": s.title(), "color": s.color, "about": format!("{}{}", color_of(s), if s.kind.is_empty() || s.title().to_uppercase().contains(&s.kind.to_uppercase()) { String::new() } else { format!(", {}", s.kind) }),
            "left": if s.unsaid { "not known".into() } else { h.grams(s.left) }, "about_left": s.empty_usual && !s.unsaid, "of": if s.unsaid { String::new() } else { format!("of {}", h.grams(s.full)) }, "share": share, "low": low, "gone": s.gone, "place": self.stock.place(&s.id).map(|(p, n)| format!("{p}, filament {n}")), "note": s.note,
            "brand": s.brand, "name": s.name, "kind": s.kind, "preset": s.preset, "tags": s.tags})
    }

    /// `search`, `filter`: "all", "low", "gone" or a material; `sort`: "number", "name", "left"; `from`, `count`.
    fn spools(&self, q: &Value, h: &Here) -> Value {
        let sums = self.stock.sums(); let low = |s: &Spool| !s.gone && sums.get(&(s.brand.to_lowercase(), s.kind.to_lowercase(), s.name.to_lowercase(), s.color.as_str())).is_some_and(|g| *g < self.stock.limit(&s.kind));
        let words: Vec<String> = q["search"].as_str().unwrap_or("").to_lowercase().split_whitespace().map(str::to_string).collect();
        let filter = q["filter"].as_str().unwrap_or("all");
        let mut l: Vec<(&Spool, bool)> = self.stock.spools.iter().map(|s| (s, low(s))).filter(|(s, low)| match filter { "all" | "" => !s.gone, "low" => *low, "gone" => s.gone, k => !s.gone && s.kind.eq_ignore_ascii_case(k) })
            .filter(|(s, _)| words.is_empty() || { let t = format!("{} {} {} {} {} {} {}", s.number, s.brand, s.kind, s.name, color_of(s), s.color, s.note).to_lowercase(); words.iter().all(|w| t.contains(w)) }).collect();
        match q["sort"].as_str().unwrap_or("number") { "name" => l.sort_by_cached_key(|(s, _)| (s.title().to_lowercase(), color_of(s).to_lowercase(), s.number)), "left" => l.sort_by(|a, b| a.0.left.total_cmp(&b.0.left).then(a.0.number.cmp(&b.0.number))), _ => l.sort_by_key(|(s, _)| std::cmp::Reverse(s.number)) }
        let (from, count) = (q["from"].as_u64().unwrap_or(0) as usize, q["count"].as_u64().unwrap_or(200).min(2000) as usize);
        let mut kinds: Vec<(String, usize)> = Vec::new(); for s in self.stock.spools.iter().filter(|s| !s.gone && !s.kind.is_empty()) { let k = s.kind.to_uppercase(); match kinds.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 += 1, None => kinds.push((k, 1)) } } kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let here: Vec<&Spool> = self.stock.spools.iter().filter(|s| !s.gone).collect(); let lows = self.stock.spools.iter().filter(|s| low(s)).count(); let gone = self.stock.spools.len() - here.len();
        let worth: f64 = here.iter().filter(|s| s.currency.is_empty() || s.currency == h.money.code).filter_map(|s| Some(s.price? * s.left / s.full.max(1.0))).sum();
        let mut filters = vec![json!({"id": "all", "name": "All", "count": here.len()})]; if lows > 0 { filters.push(json!({"id": "low", "name": "Running low", "count": lows})) }
        if kinds.len() > 1 { filters.extend(kinds.iter().take(12).map(|(k, n)| json!({"id": k, "name": k, "count": n}))) } if gone > 0 { filters.push(json!({"id": "gone", "name": "Used up", "count": gone})) }
        json!({"rows": l.iter().skip(from).take(count).map(|(s, low)| self.row(s, h, *low)).collect::<Vec<_>>(), "total": l.len(), "filters": filters, "undo": self.undo.as_ref().map(|u| u.0.clone()), "newer": self.stock.newer() || self.history.newer(),
            "sum": if here.is_empty() { String::new() } else { format!("{} {}, {}{}", here.len(), if here.len() == 1 { "spool" } else { "spools" }, h.grams(here.iter().map(|s| s.left).sum()), if worth > 0.0 { format!(", worth about {}", h.money.say(worth)) } else { String::new() }) },
            "lows": std::iter::once(field(":low", "Every material", h.local.short(self.stock.low, 0), "g", "number", "All spools of the same filament and color together")).chain(kinds.iter().map(|(k, _)| field(&format!("{k}:low"), k, self.stock.lows.get(k).map(|v| h.local.short(*v, 0)).unwrap_or_default(), "g", "number", if self.stock.lows.contains_key(k) { "" } else { "As every material" }))).collect::<Vec<_>>(),
            "none": if self.stock.spools.is_empty() { "Nothing here yet. Add the filament you have at home. Before a print you then see whether a spool still has enough." } else if l.is_empty() { "No spool fits that." } else { "" }})
    }

    fn spool(&self, id: &str, h: &Here) -> Value {
        let Some(s) = self.stock.get(id) else { return json!({"none": "This spool is not there any more."}) };
        let sums = self.stock.sums(); let group = sums.get(&(s.brand.to_lowercase(), s.kind.to_lowercase(), s.name.to_lowercase(), s.color.as_str())).copied().unwrap_or(0.0); let others = self.stock.spools.iter().filter(|o| !o.gone && o.id != s.id && o.same(s)).count();
        let made: Vec<Value> = self.history.prints.iter().rev().filter(|p| p.used.iter().any(|u| u.spool.as_deref() == Some(id))).take(5).map(|p| json!([p.name, h.day(&days::text(days::day_of(p.at, p.tz))), h.grams(p.used.iter().filter(|u| u.spool.as_deref() == Some(id)).map(|u| u.taken).sum())])).collect();
        let money = Money::named(&s.currency, h.local); let at = |f: &str| format!("{id}:{f}");
        json!({"row": self.row(s, h, !s.gone && group < self.stock.limit(&s.kind)), "others": if s.gone { String::new() } else if others == 0 { "The only one of this filament and color".to_string() } else { format!("{others} more of the same, {} together", h.grams(group)) },
            "weigh": field(&at("weigh"), "Weigh it with the filament on", String::new(), "g", "number", &s.empty.map_or("Empty spool weight not known yet".to_string(), |e| if e == 0.0 { "Without a spool: all of it counts".into() } else { format!("{}{} is subtracted for the empty spool", if s.empty_usual { "About " } else { "" }, h.grams(e)) })),
            "usual": if s.empty.is_some() { json!(null) } else { json!({"text": "What is the empty spool made of? Weighing one is more accurate.", "list": USUAL.iter().map(|(n, g)| json!({"grams": h.local.short(*g, 0), "name": if *g > 0.0 { format!("{n}, about {}", h.grams(*g)) } else { n.to_string() }})).collect::<Vec<_>>()}) },
            "price": field(&at("price"), "What you paid", s.price.map(|p| h.local.number(p, money.places)).unwrap_or_default(), money.symbol, "number", "Used in \"What it costs\" while the spool is loaded"),
            "fields": [
                ("Weight", vec![field(&at("left"), "Filament left", h.local.short(s.left, 1), "g", "number", ""), field(&at("full"), "Weight when new", h.local.short(s.full, 0), "g", "number", ""), field(&at("empty"), "Empty spool weight", s.empty.map(|v| h.local.short(v, 0)).unwrap_or_default(), "g", "number", &if s.empty.is_none() { self.stock.empty_of(&s.brand).map(|v| format!("The last one of {}: {} g", s.brand, h.local.short(v, 0))).unwrap_or("Needed once, for weighing".into()) } else if s.empty_usual { "Typical weight, not measured".into() } else { String::new() })]),
                ("Filament", vec![field(&at("brand"), "Brand", s.brand.clone(), "", "text", ""), field(&at("name"), "Name", s.name.clone(), "", "text", ""), field(&at("kind"), "Material", s.kind.clone(), "", "text", ""), field(&at("color"), "Color", s.color.clone(), "", "color", ""), field(&at("color_name"), "Name of the color", s.color_name.clone(), "", "text", color_word(&s.color))]),
                ("Days and note", vec![field(&at("opened"), "Opened", s.opened.clone(), "", "day", &h.day(&s.opened)), field(&at("dried"), "Dried", s.dried.clone(), "", "day", &h.day(&s.dried)), field(&at("note"), "Note", s.note.clone(), "", "text", "")])],
            "from": s.spoolman.map(|n| format!("From Spoolman, number {n}{}{}", s.more.get("location").and_then(Value::as_str).map(|l| format!(", {l}")).unwrap_or_default(), if s.known_there() { "" } else { ". How much is left isn't known in Spoolman. What you enter here stays here." })), "prints": made})
    }

    /// One typed value: `field` is "ID:what", or "low". What is wrong, in a sentence.
    fn set(&mut self, q: &Value, h: &Here) -> Result<(), String> {
        let (f, text) = (q["field"].as_str().unwrap_or(""), q["text"].as_str().unwrap_or("").trim().to_string()); let (id, what) = f.rsplit_once(':').unwrap_or(("", f));
        let number = |low: f64, high: f64| -> Result<Option<f64>, String> { if text.is_empty() { return Ok(None) } match h.local.read(&text) { None => Err("That is not a number.".into()), Some(v) if v < low || v > high => Err(format!("From {} to {}.", h.local.short(low, 0), h.local.short(high, 0))), v => Ok(v) } };
        if what == "low" { let v = number(0.0, 100_000.0)?; self.mark("the limit for running low"); if id.is_empty() { self.stock.low = v.unwrap_or(spools::LOW) } else if let Some(v) = v { self.stock.lows.insert(id.to_uppercase(), v); } else { self.stock.lows.remove(&id.to_uppercase()); } return Ok(()) }
        let Some(s) = self.stock.get(id) else { return Err("This spool is not there any more.".into()) };
        // the server would write over it with the next list; what is left is another matter: the difference is reported
        if s.spoolman.is_some() && what != "left" && s.theirs.iter().any(|t| t == if what == "usual" { "empty" } else { what }) { return Err("This comes from Spoolman and is changed there.".into()) }
        let day = || -> Result<String, String> { if text.is_empty() { Ok(String::new()) } else if text == "today" { Ok(days::text(h.today)) } else { days::read(&text).map(days::text).ok_or("A day is written as 2026-12-31.".into()) } };
        type Do = Box<dyn FnOnce(&mut Spool)>;
        let act: Do = match what {
            "weigh" => { let Some(v) = number(0.0, 100_000.0)? else { return Ok(()) }; let mut try_ = self.stock.clone(); try_.weigh(id, v, h.now)?; let left = try_.get(id).map_or(0.0, |s| s.left); Box::new(move |s| { s.left = left; s.full = s.full.max(left); s.unsaid = false }) }
            "left" => { let v = number(0.0, 100_000.0)?.unwrap_or(0.0); Box::new(move |s| { s.left = v; s.unsaid = false }) }
            "full" => { let v = number(1.0, 100_000.0)?.unwrap_or(1000.0); Box::new(move |s| { let whole = s.left >= s.full; s.full = v; if whole || s.left > v { s.left = v } }) }
            "empty" => { let v = number(0.0, 10_000.0)?; Box::new(move |s| { s.empty = v; s.empty_usual = false }) }
            "usual" => { let v = number(0.0, 10_000.0)?; Box::new(move |s| { s.empty = v; s.empty_usual = v.is_some_and(|v| v > 0.0) }) }
            "price" => { let v = number(0.0, 1e8)?; let code = h.money.code; Box::new(move |s| { s.price = v; if s.currency.is_empty() { s.currency = code.into() } }) }
            "opened" => { let d = day()?; Box::new(move |s| s.opened = d) } "dried" => { let d = day()?; Box::new(move |s| s.dried = d) }
            "color" => { if spools::color(&text).is_none() { return Err("A color is written as #1A2B3C.".into()) } let t = format!("#{}", &text.trim_start_matches('#')[..6]); Box::new(move |s| s.color = t) }
            "brand" => Box::new(move |s| s.brand = text), "name" => Box::new(move |s| s.name = text), "kind" => Box::new(move |s| s.kind = text), "color_name" => Box::new(move |s| s.color_name = text), "note" => Box::new(move |s| s.note = text),
            _ => return Err("There is no such value.".into()),
        };
        let n = self.stock.get(id).map_or(0, |s| s.number); self.mark(&format!("the change of spool {n}")); self.stock.change(id, h.now, act); Ok(())
    }

    // ---- spools in the slots, and before a print ------------------------------------------------------------------------------

    fn wanted(f: &Value) -> (u32, &str, &str, &str, &str, f64) { let t = |k: &str| f[k].as_str().unwrap_or(""); (f["slot"].as_u64().unwrap_or(0) as u32, t("preset"), t("brand"), t("type"), t("color"), f["grams"].as_f64().unwrap_or(0.0)) }

    /// The spools that could hang in a slot, the likeliest first.
    fn choices(&self, f: &Value, h: &Here) -> Vec<Value> {
        let (_, preset, brand, kind, color, grams) = Shelf::wanted(f);
        let mut l: Vec<(i32, &Spool)> = self.stock.spools.iter().filter(|s| !s.gone).map(|s| (if s.kind.eq_ignore_ascii_case(kind) { 0 } else { 4000 } + if s.brand.eq_ignore_ascii_case(brand) { 0 } else { 900 } + if !preset.is_empty() && s.preset == preset { 0 } else { 300 } + apart(&s.color, color) + if s.left < grams { 200 } else { 0 }, s)).collect();
        l.sort_by_key(|(d, s)| (*d, s.number)); l.iter().take(60).map(|(_, s)| { let mut v = self.row(s, h, false); v["fits"] = json!(kind.is_empty() || s.kind.eq_ignore_ascii_case(kind)); v["enough"] = json!(s.left >= grams); v }).collect()
    }

    /// `printer`, `filaments`: [{slot, preset, brand, type, color, grams}]. What hangs there, whether it will do, and its price for the costs.
    fn slots(&self, q: &Value, h: &Here) -> Value {
        let printer = q["printer"].as_str().unwrap_or(""); let mut short = Vec::new(); let mut prices = serde_json::Map::new();
        let slots: Vec<Value> = q["filaments"].as_array().into_iter().flatten().map(|f| {
            let (n, _, _, kind, color, grams) = Shelf::wanted(f); let Some(s) = self.stock.in_slot(printer, n) else { return json!({"slot": n, "spool": null}) };
            let free = (s.left - self.promised(&s.id)).max(0.0); let enough = grams <= free + 0.05 || s.unsaid;
            if grams > 0.0 && !enough {
                let mut o: Vec<&Spool> = self.stock.spools.iter().filter(|o| !o.gone && o.id != s.id && o.kind.eq_ignore_ascii_case(&s.kind) && apart(&o.color, &s.color) < 60 && o.left - self.promised(&o.id) >= grams).collect(); o.sort_by(|a, b| b.same(s).cmp(&a.same(s)).then(a.left.total_cmp(&b.left)));
                short.push(json!({"slot": n, "id": s.id, "text": format!("Needs {}, {}{} left on spool {} ({}).", h.grams(grams), if s.empty_usual { "about " } else { "" }, h.grams(free), s.number, s.title()), "others": o.iter().take(4).map(|x| json!({"id": x.id, "number": x.number, "color": x.color, "text": format!("Spool {}: {}", x.number, h.grams(x.left))})).collect::<Vec<_>>(), "tip": if o.is_empty() { "No other spool of this color has enough." } else { "These have enough:" }}));
            }
            if let Some(p) = s.price && s.full > 0.0 && (s.currency.is_empty() || s.currency == h.money.code) { prices.insert(n.to_string(), json!({"id": s.id, "number": s.number, "price": p, "grams": s.full})); }
            json!({"slot": n, "spool": s.id, "number": s.number, "title": s.title(), "spoolman": s.spoolman, "text": if s.unsaid { format!("Spool {}, not known how much is left", s.number) } else { format!("Spool {}, {}{} left", s.number, if s.empty_usual { "about " } else { "" }, h.grams(s.left)) }, "enough": enough, "odd": !kind.is_empty() && !s.kind.is_empty() && !s.kind.eq_ignore_ascii_case(kind), "other_color": !color.is_empty() && apart(&s.color, color) > 90})
        }).collect();
        // what else is there: of each material the fullest spool, for "Take ASA" in Easy
        let mut owned: Vec<&Spool> = self.stock.spools.iter().filter(|s| !s.gone && !s.kind.is_empty() && s.left - self.promised(&s.id) >= 30.0).collect();
        owned.sort_by(|a, b| a.kind.cmp(&b.kind).then(b.left.total_cmp(&a.left)).then(a.number.cmp(&b.number)));
        owned.dedup_by(|a, b| a.kind == b.kind);
        let owned: Vec<Value> = owned.into_iter().map(|s| json!({"id": s.id, "number": s.number, "kind": s.kind})).collect();
        json!({"slots": slots, "short": short, "prices": prices, "any": self.stock.spools.iter().any(|s| !s.gone), "owned": owned})
    }

    /// The short form of "Add": color, price and weight, filled in with what is known already.
    /// `filament` as in "slots", `prices`: what the cost page keeps.
    fn new_one(&self, q: &Value, h: &Here) -> Value {
        let (_, preset, brand, kind, color, _) = Shelf::wanted(&q["filament"]); let name = name_of(preset, brand); let s = Spool { brand: brand.into(), kind: kind.into(), name: name.into(), color: color.into(), ..Spool::default() };
        // the last one of the same filament says it best, then the price for the brand and material, then a typical one
        let last = self.stock.spools.iter().rev().find(|o| o.price.is_some() && (o.currency.is_empty() || o.currency == h.money.code) && o.group().0 == s.group().0 && o.group().1 == s.group().1 && o.group().2 == s.group().2);
        let known = last.map(|o| (o.price.unwrap_or(0.0), o.full, true)).or_else(|| { let f = cost::Filament { preset: preset.into(), brand: brand.into(), kind: kind.into(), price: q["filament"]["price"].as_f64().unwrap_or(0.0), ..cost::Filament::default() }; cost::price_for(&serde_json::from_value(q["prices"].clone()).unwrap_or_default(), &f, h.local) });
        let full = known.map_or(1000.0, |k| k.1); let hint = match (last, known) { (Some(o), _) => format!("As for spool {}", o.number), (_, Some((_, _, true))) => "Your price for this filament".into(), (_, Some(_)) => "A typical price. What did you pay?".into(), _ => String::new() };
        let weights: Vec<Value> = [1000.0, 750.0, 500.0, 250.0].iter().map(|g| json!({"value": h.local.short(*g, 0), "name": h.grams(*g).split(" (").next()})).collect();
        json!({"title": if s.brand.is_empty() && s.kind.is_empty() { "Another filament".into() } else { s.title() }, "color": if color.is_empty() { "#808080" } else { color }, "word": color_word(&s.color), "price": field("price", "What you paid", known.map(|k| h.local.number(k.0, h.money.places)).unwrap_or_default(), h.money.symbol, "number", &hint),
            "full": field("full", "Filament on it", h.local.short(full, 0), "g", "number", ""), "weights": weights})
    }

    // ---- everything -----------------------------------------------------------------------------------------------------------

    pub fn ask(&mut self, q: &Value) -> Value {
        let h = Here::of(q); let t = |k: &str| q[k].as_str().unwrap_or(""); let id = t("id"); let was = self.dirty; self.dirty = (false, false);
        let what = t("do"); let look = matches!(what, "spools" | "spool" | "new" | "choices" | "slots" | "tag" | "prints" | "print" | "sums" | "machines" | "wear" | "spare" | "spoolman_owed" | "csv" | "prints_csv" | "backup");
        if !look && (self.stock.newer() || self.history.newer()) { self.dirty = was; return json!({"error": "This was written by a newer version of the program. It can be looked at here, but not changed."}) }
        let done = |ok: bool| if ok { json!({"ok": true}) } else { json!({"error": "It is not there any more."}) };
        let r = match what {
            "spools" => self.spools(q, &h), "spool" => self.spool(id, &h), "choices" => json!({"list": self.choices(&q["filament"], &h)}), "slots" => self.slots(q, &h),
            "set" => { self.dirty.0 = true; match self.set(q, &h) { Ok(()) => json!({"ok": true}), Err(e) => json!({"error": e}) } }
            "new" => self.new_one(q, &h),
            // `price`, `full`, `color`: as they were typed in the form; without them what the filament says
            "add" => {
                let f = &q["filament"]; let (_, preset, brand, kind, color, _) = Shelf::wanted(f); let name = name_of(preset, brand); let text = |k: &str| q[k].as_str().map(str::trim);
                let price = match text("price") { None => f["price"].as_f64(), Some("") => None, Some(t) => match h.local.read(t) { Some(v) if (0.0..=1e8).contains(&v) => Some(v), _ => { self.dirty = was; return json!({"error": "That is not a price.", "field": "price"}) } } };
                let full = match text("full") { None => f["full"].as_f64().unwrap_or(1000.0), Some(t) => match h.local.read(t) { Some(v) if (1.0..=100_000.0).contains(&v) => v, _ => { self.dirty = was; return json!({"error": "From 1 to 100,000 grams.", "field": "full"}) } } };
                let color = match text("color") { None => color, Some(t) if spools::color(t).is_some() => t, _ => { self.dirty = was; return json!({"error": "A color is written as #1A2B3C.", "field": "color"}) } }; let color = if color.is_empty() || color.starts_with('#') { color.to_string() } else { format!("#{color}") };
                let s = Spool { brand: brand.into(), kind: kind.into(), name: name.into(), color: if color.is_empty() { "#808080".into() } else { color.chars().take(7).collect() }, preset: preset.into(), full, left: full, price: price.filter(|p| *p > 0.0), currency: h.money.code.into(), empty: self.stock.empty_of(brand), density: f["density"].as_f64(), diameter: f["diameter"].as_f64(), ..Spool::default() };
                self.mark("the new spool"); self.dirty.0 = true; json!({"ids": self.stock.add(s, q["count"].as_u64().unwrap_or(1) as usize, h.now, self.seed)})
            }
            "copy" => { if self.stock.get(id).is_none() { done(false) } else { self.mark("the new spools"); self.dirty.0 = true; json!({"ids": self.stock.copies(id, q["count"].as_u64().unwrap_or(1) as usize, h.now, self.seed)}) } }
            "today" => { let d = days::text(h.today); let dried = t("what") == "dried"; self.mark("the date"); self.dirty.0 = true; done(self.stock.change(id, h.now, |s| if dried { s.dried = d } else { s.opened = d })) }
            "gone" => { let on = q["on"] == true; self.mark(if on { "\"used up\"" } else { "taking it back" }); self.dirty.0 = true; if on { for p in self.stock.slots.values_mut() { p.retain(|_, v| v != id) } } done(self.stock.change(id, h.now, |s| s.gone = on)) }
            "delete" => { self.mark("deleting the spool"); self.dirty.0 = true; done(self.stock.delete(id, h.now).is_some()) }
            // the tags on the spools: whose is this one, it belongs to that spool, it is taken off
            "tag" | "tag_set" | "tag_drop" => {
                let Some(uid) = spools::tag(t("uid")) else { self.dirty = was; return json!({"error": "This is not the number of a tag."}) };
                match what {
                    "tag" => json!({"spool": self.stock.tagged(&uid).map(|s| self.row(s, &h, false))}),
                    "tag_drop" => { self.mark("the tag"); self.dirty.0 = true; done(self.stock.untag(&uid, h.now).is_some()) }
                    _ => match self.stock.get(id) {
                        None => done(false),
                        Some(s) if s.tags.contains(&uid) => json!({"ok": true, "from": null}),
                        Some(s) if s.tags.len() >= spools::TAGS => json!({"error": format!("There are {} tags on this spool already.", spools::TAGS)}),
                        Some(_) => { self.mark("the tag"); self.dirty.0 = true; let from = self.stock.untag(&uid, h.now); self.stock.change(id, h.now, |s| s.tags.push(uid.clone())); json!({"ok": true, "from": from.and_then(|i| self.stock.get(&i)).map(|s| self.row(s, &h, false))}) }
                    },
                }
            }
            "hang" => { let slot = q["slot"].as_u64().unwrap_or(0) as u32; self.mark("the choice of the spool"); self.dirty.0 = true; let new = q["id"].as_str().filter(|i| !i.is_empty()).map(str::to_string);
                // slot 0: it is taken off, wherever it hangs
                if slot == 0 { let id = new.unwrap_or_default(); for p in self.stock.slots.values_mut() { p.retain(|_, v| *v != id) } self.stock.slots.retain(|_, p| !p.is_empty()); return self.closed(was, json!({"ok": true})) } self.stock.hang(t("printer"), slot, new.as_deref()); let s = new.and_then(|i| self.stock.get(&i)); json!({"ok": true, "color": s.map(|s| &s.color), "preset": s.map(|s| &s.preset).filter(|p| !p.is_empty())}) }
            "undo" => match self.undo.take() { Some((w, s, p)) => { self.stock = s; self.history = p; self.dirty = (true, true); json!({"ok": true, "text": format!("Taken back: {w}")}) } None => json!({"error": "There is nothing to take back."}) },
            // `spools`: their list; `their_currency`; `all`: also those that were deleted here (spoolman.rs)
            "spoolman" => {
                let Some(l) = q["spools"].as_array() else { return json!({"error": "The list of Spoolman is missing."}) };
                let r = spoolman::sync(&mut self.stock, l, q["their_currency"].as_str().unwrap_or(h.money.code), h.tz, q["all"] == true, h.now, self.seed); self.dirty.0 = r.new + r.changed > 0;
                if r.other { self.undo = None } else if let Some(u) = &mut self.undo { for (id, g) in &r.grams { if let Some(s) = u.1.at(id) { s.left = (s.left + g).max(0.0); s.set = h.now } } }
                json!({"ok": true, "new": r.new, "changed": r.changed})
            }
            "spoolman_owed" => json!({"list": spoolman::owed(&self.stock).iter().map(|(s, n, g)| { let mut o = json!({"spool": s.id, "spoolman": n, "grams": g}); if s.owed_set { o["set"] = json!(true) } if !s.registered.is_empty() { o["registered"] = json!(s.registered) } o }).collect::<Vec<_>>()}),
            // it was deleted there; the last step back must not bring its number back either
            "spoolman_gone" => { let ok = spoolman::gone(&mut self.stock, t("spool")); if let Some(u) = &mut self.undo { spoolman::gone(&mut u.1, t("spool")); } self.dirty.0 = ok; done(ok) }
            "spoolman_told" => { let g = q["grams"].as_f64().unwrap_or(0.0); let ok = spoolman::told(&mut self.stock, t("spool"), g); if let Some(u) = &mut self.undo { spoolman::told(&mut u.1, t("spool"), g); } self.dirty.0 = ok; done(ok) }
            "csv" => json!({"text": crate::csv::spools(&self.stock, h.local, h.money.code), "file": "spools.csv"}),
            "backup" => json!({"text": json!({"oneslicer": "spools and prints", "version": 1, "stock": self.stock, "history": self.history}).to_string(), "file": format!("spools-and-prints-{}.json", days::text(h.today))}),
            "import" => self.import(t("text"), &h),
            _ => self.about_prints(what, q, &h),
        };
        self.closed(was, r)
    }
    /** what went wrong changed nothing, so nothing has to be written for it */
    fn closed(&mut self, was: (bool, bool), r: Value) -> Value { if r["error"].is_string() { self.dirty = (false, false) } self.dirty = (self.dirty.0 || was.0, self.dirty.1 || was.1); r }

    /// A table of spools (ours, Spoolman's or one's own) or a whole copy of everything; it is added to what is there.
    fn import(&mut self, text: &str, h: &Here) -> Value {
        let text = text.trim_start_matches('\u{feff}').trim();
        if text.starts_with('{') {
            let v: Value = match serde_json::from_str(text) { Ok(v) => v, Err(_) => return json!({"error": "This file is damaged."}) };
            let (Ok(s), Ok(p)) = (Stock::read(&v["stock"].to_string()), History::read(&v["history"].to_string())) else { return json!({"error": "This is not a copy of spools and prints."}) };
            if v["stock"].is_null() { return json!({"error": "This is not a copy of spools and prints."}) } if s.newer() || p.newer() { return json!({"error": "This copy was written by a newer version of the program."}) }
            self.mark("the import"); let r = join::join(&mut self.stock, &mut self.history, &s, &p); self.dirty = (true, true);
            return json!({"ok": true, "text": taken(&[(r.spools, "spool"), (r.prints, "print")], r.changed)});
        }
        match crate::csv::read(text, h.local, h.money.code) {
            Err(e) => json!({"error": e}),
            Ok(l) => {
                self.mark("the import"); self.dirty.0 = true; let (mut new, mut changed) = (0, 0);
                for s in l {
                    // the same one as here: by our own mark, or by Spoolman's number
                    let known = self.stock.get(&s.id).or_else(|| s.spoolman.and_then(|n| self.stock.spools.iter().find(|o| s.id.is_empty() && o.spoolman == Some(n)))).map(|o| o.id.clone());
                    if let Some(id) = known { let n = s.clone(); self.stock.change(&id, h.now, |o| { let (more, spoolman, density, diameter) = (std::mem::take(&mut o.more), o.spoolman, o.density, o.diameter); let keep = (o.owed, o.owed_set, std::mem::take(&mut o.theirs), o.set); *o = n; o.more = more; o.spoolman = o.spoolman.or(spoolman); (o.owed, o.owed_set, o.theirs, o.set) = keep; o.density = o.density.or(density); o.diameter = o.diameter.or(diameter) }); changed += 1 } else { let (gone, left, spoolman) = (s.gone, s.left, s.spoolman); let ids = self.stock.add(s, 1, h.now, self.seed); self.stock.change(&ids[0], h.now, |o| { o.gone = gone; o.left = left; o.spoolman = spoolman }); new += 1 }
                }
                json!({"ok": true, "text": taken(&[(new, "spool")], changed)})
            }
        }
    }

    // ---- prints ---------------------------------------------------------------------------------------------------------------

    fn print_row(&self, p: &Print, h: &Here) -> Value {
        let (word, tone) = match p.state { State::Good => ("Good", "good"), State::Failed => ("Failed", "bad"), State::Stopped => ("Stopped", "warn"), State::Printing => ("Printing", "info"), State::Unknown => ("How did it go?", "ask") };
        let day = days::day_of(p.at, p.tz);
        json!({"id": p.id, "title": if p.name.is_empty() { "Print" } else { &p.name }, "day": h.style.day(day, h.today), "about": format!("{}, {}, {}", h.when(p.at, p.tz), p.printer, clock(p.time)), "pieces": match p.pieces() { Some((good, all)) => format!("{good} of {all} parts"), None if !p.skipped.is_empty() => format!("{} {} skipped", p.skipped.len(), if p.skipped.len() == 1 { "part" } else { "parts" }), None => String::new() }, "grams": h.grams(p.grams()), "cost": p.cost.map(|c| format!("{}{}", if p.cost_open { "from " } else { "" }, h.money(&p.currency, c))),
            "state": p.state.id(), "word": word, "tone": tone, "reason": prints::REASONS.iter().find(|r| r.0 == p.reason).map(|r| r.1), "colors": p.used.iter().take(8).map(|u| u.color.as_str()).collect::<Vec<_>>(), "picture": p.picture})
    }

    fn about_prints(&mut self, what: &str, q: &Value, h: &Here) -> Value {
        let t = |k: &str| q[k].as_str().unwrap_or(""); let id = t("id").to_string();
        match what {
            // `search`, `filter`: "all", "ask", "good", "failed", or "month:2026-12", "printer:X", "material:PLA"
            "prints" => {
                let words: Vec<String> = t("search").to_lowercase().split_whitespace().map(str::to_string).collect(); let (kind, of) = t("filter").split_once(':').unwrap_or((t("filter"), ""));
                let fits = |p: &&Print| (match kind { "ask" => p.state == State::Unknown, "good" => p.state == State::Good, "failed" => matches!(p.state, State::Failed | State::Stopped), "month" => days::text(days::day_of(p.at, p.tz)).starts_with(of), "printer" => p.printer == of, "material" => p.used.iter().any(|u| u.kind == of), _ => true })
                    && (words.is_empty() || { let t = format!("{} {} {} {}", p.name, p.printer, p.note, p.used.iter().map(|u| format!("{} {}", u.preset, u.kind)).collect::<Vec<_>>().join(" ")).to_lowercase(); words.iter().all(|w| t.contains(w)) });
                let total = self.history.prints.iter().filter(fits).count(); let (from, count) = (q["from"].as_u64().unwrap_or(0) as usize, q["count"].as_u64().unwrap_or(100).min(1000) as usize);
                let n = |s: &[State]| self.history.prints.iter().filter(|p| s.contains(&p.state)).count(); let mut filters = vec![json!({"id": "all", "name": "All", "count": self.history.prints.len()})];
                // a month, a printer or a material out of the totals
                if !of.is_empty() { let name = if kind == "month" { h.style.month(of.get(..4).unwrap_or(""), of.get(5..).and_then(|m| m.parse().ok()).unwrap_or(0)).unwrap_or(of.into()) } else { of.to_string() }; filters.push(json!({"id": t("filter"), "name": name, "count": total})) }
                for (id, name, c) in [("ask", "Not rated", n(&[State::Unknown])), ("good", "Good", n(&[State::Good])), ("failed", "Failed", n(&[State::Failed, State::Stopped]))] { if c > 0 { filters.push(json!({"id": id, "name": name, "count": c})) } }
                json!({"rows": self.history.prints.iter().rev().filter(fits).skip(from).take(count).map(|p| self.print_row(p, h)).collect::<Vec<_>>(), "total": total, "filters": filters, "undo": self.undo.as_ref().map(|u| u.0.clone()), "newer": self.history.newer(), "due": self.due(h),
                    "none": if self.history.prints.is_empty() { "Nothing printed yet. Each print that is started, and each print file that is saved, is written down here." } else if total == 0 { "No print fits that." } else { "" }})
            }
            "print" => {
                let Some(p) = self.history.get(&id) else { return json!({"none": "This print is not there any more."}) };
                let used: Vec<Value> = p.used.iter().map(|u| { let s = u.spool.as_deref().and_then(|i| self.stock.get(i)); json!({"slot": u.slot, "name": if u.preset.is_empty() { &u.kind } else { u.preset.split(" @").next().unwrap_or("") }, "color": u.color, "grams": h.grams(u.grams), "spool": s.map(|s| s.id.as_str()), "from": match s { Some(s) if u.taken > 0.0 => format!("{} taken from spool {}", h.grams(u.taken), s.number), Some(s) => format!("From spool {}, nothing taken yet", s.number), None if u.spool.is_some() => "From a spool that was deleted".into(), None => "Not from a spool of yours".to_string() }, "filament": {"slot": u.slot, "preset": u.preset, "brand": u.brand, "type": u.kind, "color": u.color, "grams": u.grams}}) }).collect();
                let day = days::day_of(p.at, p.tz); let mut facts = vec![
                    ["Printed".to_string(), format!("{}, {}", h.style.day(day, h.today), h.when(p.at, p.tz))], ["Printer".into(), if p.nozzle.is_empty() { p.printer.clone() } else { format!("{}, {} mm nozzle", p.printer, p.nozzle) }], ["Time".into(), clock(p.time)], ["Filament".into(), h.grams(p.grams())], ["Cost then".into(), p.cost.map_or("not known".to_string(), |c| format!("{}{}", h.money(&p.currency, c), if p.cost_open { ", a price was missing" } else { "" }))], ["How".into(), match p.how.as_str() { "sent" => "Sent to the printer", "station" => "Through the print station", "queue" => "From the queue", "card" => "Saved to a card or stick", _ => "Saved as a file" }.to_string()]];
                if !p.skipped.is_empty() { facts.push(["Skipped".into(), p.skipped.iter().map(|s| match s.part { Some(x) => format!("{} at {} %", s.name, h.local.number(x * 100.0, 0)), None => s.name.clone() }).collect::<Vec<_>>().join(", ")]) }
                // the whole print is paid by the parts that came out of it
                let good = p.pieces().map_or(p.parts, |x| x.0); if p.parts > 1 && good > 0 && !matches!(p.state, State::Failed | State::Stopped) && let Some(c) = p.cost { facts.push([if p.skipped.is_empty() { "Each part" } else { "Each good part" }.into(), format!("{} ({good} parts)", h.money(&p.currency, c / f64::from(good)))]) }
                json!({"row": self.print_row(p, h), "facts": facts,
                    "used": used, "part": (p.part.unwrap_or(0.5) * 100.0).round(), "reason": p.reason, "reasons": prints::REASONS, "note": field("note", "Note", p.note.clone(), "", "text", ""), "project": p.project, "plate": p.plate, "job": p.job})
            }
            // a print that started, or a file that was saved: `print` as in prints.rs; `filaments` as the cost facts say them
            "start" => {
                let mut p: Print = serde_json::from_value(q["print"].clone()).unwrap_or_default(); p.tz = h.tz; if p.at == 0 { p.at = h.now / 1000 }
                if p.used.is_empty() { p.used = q["filaments"].as_array().into_iter().flatten().map(|f| { let (slot, preset, brand, kind, color, grams) = Shelf::wanted(f); Used { slot, preset: preset.into(), brand: brand.into(), kind: kind.into(), color: color.into(), grams, spool: self.stock.in_slot(&p.printer, slot).map(|s| s.id.clone()), ..Used::default() } }).collect() }
                self.undo = None; self.dirty = (true, true); json!({"id": self.history.start(p, h.now, self.seed, &mut self.stock)})
            }
            // `by`: "printer" when a machine says it: then there is nothing to take back
            "state" => {
                let s = match t("state") { "good" => State::Good, "failed" => State::Failed, "stopped" => State::Stopped, "printing" => State::Printing, _ => State::Unknown }; let by_hand = t("by") != "printer";
                let Some(old) = self.history.get(&id) else { return json!({"error": "This print is not there any more."}) };
                // what the person said stands; the same message again changes nothing
                if !by_hand && (old.said == "person" || old.state == s && old.part == q["part"].as_f64()) { return json!({"ok": true}) }
                if by_hand { self.mark("how the print went") } else { self.undo = None } self.dirty = (true, true); self.history.set_state(&id, s, q["part"].as_f64(), h.now, &mut self.stock); self.history.change(&id, h.now, |p| p.said = if s == State::Unknown { "" } else if by_hand { "person" } else { "printer" }.into());
                if let Some(r) = q["reason"].as_str().filter(|r| prints::REASONS.iter().any(|x| x.0 == *r)) { let r = r.to_string(); self.history.change(&id, h.now, |p| if p.state == State::Failed { p.reason = r }); }
                let took: f64 = self.history.get(&id).map_or(0.0, |p| p.used.iter().map(|u| u.taken).sum()); json!({"ok": true, "text": if took > 0.0 { format!("{} taken off your spools.", h.grams(took)) } else { String::new() }})
            }
            // a printer or the person gave up parts of a print that goes on
            "skip" => { let l: Vec<&str> = q["names"].as_array().into_iter().flatten().filter_map(Value::as_str).collect(); self.undo = None; self.dirty.1 = true; if self.history.skip(&id, &l, q["at"].as_i64().unwrap_or(h.now / 1000), q["part"].as_f64(), h.now) { json!({"ok": true}) } else { json!({"error": "This print is not there any more."}) } }
            "print_spool" => { self.mark("the spool of the print"); self.dirty = (true, true); let ok = self.history.set_spool(&id, q["slot"].as_u64().unwrap_or(0) as u32, q["spool"].as_str().filter(|s| !s.is_empty()), h.now, &mut self.stock); if ok { json!({"ok": true}) } else { json!({"error": "It is not there any more."}) } }
            "print_set" => { let text = t("text").to_string(); self.mark("the note"); self.dirty.1 = true; match t("field") { "note" => { self.history.change(&id, h.now, |p| p.note = text); json!({"ok": true}) } "picture" => { self.undo = None; self.history.change(&id, h.now, |p| p.picture = text == "1"); json!({"ok": true}) } _ => json!({"error": "There is no such value."}) } }
            "print_delete" => { self.mark("deleting the print"); self.dirty.1 = true; if self.history.delete(&id, h.now) { json!({"ok": true}) } else { json!({"error": "It is not there any more."}) } }
            "prints_delete" => { self.mark("deleting all prints"); self.dirty.1 = true; self.history.delete_all(h.now); json!({"ok": true}) }
            "sums" => { let by = t("by"); json!({"rows": self.history.sums(by, h.money.code).iter().map(|s| json!({"id": format!("{}:{}", if by.is_empty() { "month" } else { by }, s.name), "name": if matches!(by, "printer" | "material") { if s.name == "?" { "Not known".to_string() } else { s.name.clone() } } else { h.style.month(s.name.get(..4).unwrap_or(""), s.name.get(5..).and_then(|m| m.parse().ok()).unwrap_or(0)).unwrap_or_default() }, "prints": s.prints, "about": format!("{} {}{}", s.prints, if s.prints == 1 { "print" } else { "prints" }, if s.failed > 0 { format!(", {} failed", s.failed) } else { String::new() }), "hours": format!("{} h", h.local.number(s.hours, if s.hours < 100.0 { 1 } else { 0 })), "grams": h.grams(s.grams), "cost": h.money.say(s.cost)})).collect::<Vec<_>>()}) }
            // hours of each printer and nozzle, and what is to be done
            "machines" => {
                let hours = |v: f64| format!("{} h", h.local.short(v, if v < 10.0 { 1 } else { 0 }));
                let mut l: Vec<&str> = Vec::new(); for p in self.history.prints.iter().rev() { if !p.printer.is_empty() && !l.contains(&p.printer.as_str()) { l.push(&p.printer) } } if !t("printer").is_empty() && !l.contains(&t("printer")) { l.insert(0, t("printer")) }
                json!({"rows": l.iter().map(|p| {
                    let mut z: Vec<&str> = Vec::new(); for x in self.history.prints.iter().rev().filter(|x| x.printer == *p && !x.nozzle.is_empty()) { if !z.contains(&x.nozzle.as_str()) { z.push(&x.nozzle) } }
                    json!({"name": p, "hours": hours(self.history.hours(p, None, 0)), "nozzles": z.iter().map(|n| { let since = self.history.nozzles.get(&format!("{p}|{n}")).copied().unwrap_or(0); json!({"size": n, "text": format!("{n} mm nozzle: {}{}", hours(self.history.hours(p, Some(n), since)), if since > 0 { format!(" since {}", h.style.day(days::day_of(since, h.tz), h.today)) } else { String::new() })}) }).collect::<Vec<_>>(),
                        "reminders": self.history.reminders.iter().filter(|r| r.printer == *p).map(|r| { let done = self.history.hours(p, None, r.done); json!({"id": r.id, "text": r.text, "hours": field(&format!("{}:hours", r.id), "Every", h.local.short(r.hours, 0), "h", "number", ""), "due": done >= r.hours, "about": if done >= r.hours { format!("{} h overdue", h.local.number(done - r.hours, 0)) } else { format!("Due in {} h", h.local.number((r.hours - done).max(0.0), 0)) }, "share": (done / r.hours.max(0.1) * 100.0).min(100.0).round()}) }).collect::<Vec<_>>()})
                }).collect::<Vec<_>>(), "ideas": [["Clean the nozzle", 200], ["Clean and grease the rods or rails", 500], ["Check the belts", 500], ["Change the nozzle", 1000]]})
            }
            "remind" => { let (text, hours) = (t("text").trim().to_string(), h.local.read(t("hours")).or(q["hours"].as_f64())); let Some(hours) = hours.filter(|v| (1.0..=100_000.0).contains(v)) else { return json!({"error": "From 1 to 100000."}) }; if text.is_empty() { return json!({"error": "What is to be done?"}) } self.mark("the reminder"); self.dirty.1 = true; let r = Reminder { id: spools::new_id(h.now, self.seed, self.history.reminders.len() as u32), printer: t("printer").into(), text, hours, done: h.now / 1000, ..Reminder::default() }; self.history.reminders.push(r); json!({"ok": true}) }
            "remind_set" => { let (rid, _) = t("field").split_once(':').unwrap_or((t("field"), "")); let Some(v) = h.local.read(t("text")).filter(|v| (1.0..=100_000.0).contains(v)) else { return json!({"error": "From 1 to 100000."}) }; let rid = rid.to_string(); self.mark("the reminder"); self.dirty.1 = true; for r in &mut self.history.reminders { if r.id == rid { r.hours = v } } json!({"ok": true}) }
            "remind_done" => { self.mark("\"done\""); self.dirty.1 = true; for r in &mut self.history.reminders { if r.id == id { r.done = h.now / 1000 } } json!({"ok": true}) }
            "remind_delete" => { self.mark("the reminder"); self.dirty.1 = true; self.history.reminders.retain(|r| r.id != id); json!({"ok": true}) }
            "nozzle_new" => { self.mark("the new nozzle"); self.dirty.1 = true; self.history.nozzles.insert(format!("{}|{}", t("printer"), t("nozzle")), h.now / 1000); json!({"ok": true}) }
            "prints_csv" => json!({"text": crate::csv::prints(&self.history, h.local), "file": "prints.csv"}),
            // arrange may spare the plate: where everything goes (wear.rs)
            "spare" => { let f = &q["facts"]; let s = |i: usize| f["plate"][i].as_f64().unwrap_or(0.0) as f32; crate::wear::answer(f, self.history.wear(t("printer"), [s(0), s(1)])) }
            "wear" => { let s = |i: usize| q["size"][i].as_f64().unwrap_or(0.0) as f32; let (w, d, m) = self.history.wear(t("printer"), [s(0), s(1)]); json!({"w": w, "d": d, "map": m, "any": m.iter().any(|v| *v > 0.0)}) }
            _ => json!({"error": format!("unknown: {what}")}),
        }
    }

    fn due(&self, h: &Here) -> Vec<Value> { self.history.due().iter().map(|(r, done)| json!({"id": r.id, "text": format!("{}: {}", r.printer, r.text), "about": format!("{} h since last time, due every {} h", h.local.number(*done, 0), h.local.short(r.hours, 0))})).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_798_696_800_000; // 2026-12-31, 06:00 in Greenwich, the evening before in Utah
    fn shelf() -> Shelf { Shelf::new(Stock::default(), History::default(), 7) }
    fn ask(s: &mut Shelf, q: Value) -> Value { let mut q = q; for (k, v) in [("now", json!(NOW)), ("tz", json!(-420)), ("tag", json!("en-US")), ("currency", json!("USD"))] { if q[k].is_null() { q[k] = v } } s.ask(&q) }
    fn pla(color: &str) -> Value { json!({"preset": "Inland PLA+ @Creality K1C 0.4", "brand": "Inland", "type": "PLA", "color": color, "price": 18.99, "full": 1000.0}) }
    fn add(s: &mut Shelf, f: Value, n: u32) -> Vec<String> { ask(s, json!({"do": "add", "filament": f, "count": n}))["ids"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect() }
    fn set(s: &mut Shelf, id: &str, what: &str, text: &str) -> Value { ask(s, json!({"do": "set", "field": format!("{id}:{what}"), "text": text})) }
    fn left(s: &Shelf, id: &str) -> f64 { s.stock.get(id).unwrap().left }

    #[test]
    fn what_a_file_brought() {
        for (new, changed, say) in [(vec![(2, "spool")], 0, "2 spools added."), (vec![(1, "spool")], 2, "1 spool added, 2 updated."), (vec![(0, "spool")], 1, "1 spool updated."), (vec![(0, "spool")], 0, "Nothing in this file is new."),
            (vec![(1, "spool"), (0, "print")], 0, "1 spool added."), (vec![(2, "spool"), (1, "print")], 3, "2 spools and 1 print added, 3 updated."), (vec![(0, "spool"), (0, "print")], 4, "4 entries updated."), (vec![(0, "spool"), (0, "print")], 1, "1 entry updated.")] { assert_eq!(taken(&new, changed), say) }
    }
    #[test]
    fn a_spool_from_the_shop_until_it_is_empty() {
        let mut s = shelf(); assert!(ask(&mut s, json!({"do": "spools"}))["none"].as_str().unwrap().starts_with("Nothing here yet"));
        let ids = add(&mut s, pla("#101010"), 2); assert!(s.dirty.0 && !s.dirty.1); let r = ask(&mut s, json!({"do": "spools"}));
        assert_eq!((r["rows"][0]["title"].as_str(), r["rows"][0]["about"].as_str(), r["rows"][0]["left"].as_str(), r["rows"][0]["number"].as_u64()), (Some("Inland PLA+"), Some("Black"), Some("1 kg"), Some(2))); assert_eq!(r["sum"], "2 spools, 2 kg, worth about $37.98");
        // weighed: the empty spool has to be known, and is known from then on for this maker
        let id = &ids[0]; assert!(set(&mut s, id, "weigh", "700")["error"].as_str().unwrap().contains("empty spool"));
        let u = ask(&mut s, json!({"do": "spool", "id": id}))["usual"].clone(); assert_eq!(u["list"][1]["name"], "Plastic, about 230 g"); set(&mut s, id, "usual", u["list"][1]["grams"].as_str().unwrap()); let d = ask(&mut s, json!({"do": "spool", "id": id})); assert_eq!((d["usual"].is_null(), d["weigh"]["hint"].as_str(), d["row"]["about_left"].as_bool()), (true, Some("About 230 g is subtracted for the empty spool"), Some(true))); assert_eq!(s.stock.empty_of("Inland"), None);
        assert_eq!(set(&mut s, id, "empty", "230")["ok"], true); assert_eq!(set(&mut s, id, "weigh", "700")["ok"], true); assert_eq!(left(&s, id), 470.0);
        assert!(set(&mut s, id, "weigh", "100")["error"].is_string()); assert_eq!(left(&s, id), 470.0); let more = add(&mut s, pla("#FFFFFF"), 1); assert_eq!(s.stock.get(&more[0]).unwrap().empty, Some(230.0));
        // days, wrong values, and a step back
        ask(&mut s, json!({"do": "today", "id": id, "what": "dried"})); assert_eq!(s.stock.get(id).unwrap().dried, "2026-12-30"); for (f, t) in [("opened", "30.12."), ("price", "cheap"), ("color", "blue"), ("full", "0"), ("left", "-5"), ("left", "NaN")] { assert!(set(&mut s, id, f, t)["error"].is_string(), "{f} {t}") }
        set(&mut s, id, "left", "1.5"); assert_eq!(left(&s, id), 1.5); let r = ask(&mut s, json!({"do": "undo"})); assert_eq!(r["text"], "Taken back: the change of spool 1"); assert_eq!(left(&s, id), 470.0); assert!(ask(&mut s, json!({"do": "undo"}))["error"].is_string());
        // running low counts all spools of the same filament and color
        set(&mut s, id, "left", "50"); assert_eq!(ask(&mut s, json!({"do": "spools", "filter": "low"}))["total"], 0); set(&mut s, &ids[1], "left", "60"); assert_eq!(ask(&mut s, json!({"do": "spools", "filter": "low"}))["total"], 2);
        // another limit for one material, and back to the common one
        ask(&mut s, json!({"do": "set", "field": "pla:low", "text": "100"})); assert_eq!(ask(&mut s, json!({"do": "spools", "filter": "low"}))["total"], 0); ask(&mut s, json!({"do": "set", "field": ":low", "text": "90"})); ask(&mut s, json!({"do": "set", "field": "PLA:low", "text": ""})); assert_eq!(s.stock.limit("PLA"), 90.0); let l = ask(&mut s, json!({"do": "spools"}))["lows"].clone(); assert_eq!((l[0]["value"].as_str(), l[1]["label"].as_str(), l[1]["value"].as_str(), l[1]["hint"].as_str()), (Some("90"), Some("PLA"), Some(""), Some("As every material"))); s.stock.low = 150.0;
        ask(&mut s, json!({"do": "gone", "id": id, "on": true})); let r = ask(&mut s, json!({"do": "spools"})); assert_eq!(r["total"], 2); assert_eq!(ask(&mut s, json!({"do": "spools", "filter": "gone"}))["rows"][0]["number"], 1);
        assert_eq!(ask(&mut s, json!({"do": "copy", "id": id, "count": 3}))["ids"].as_array().unwrap().len(), 3); assert_eq!(s.stock.spools.last().unwrap().left, 1000.0);
        let d = ask(&mut s, json!({"do": "spool", "id": id})); assert_eq!(d["fields"].as_array().unwrap().iter().map(|g| g[1].as_array().unwrap().len()).sum::<usize>(), 11); assert_eq!(d["price"]["value"], "18.99"); assert!(ask(&mut s, json!({"do": "spool", "id": "x"}))["none"].is_string());
        assert_eq!(ask(&mut s, json!({"do": "spools", "search": "inland white"}))["total"], 1);
    }

    #[test]
    fn a_new_spool_in_three_answers() {
        let mut s = shelf(); let f = json!({"preset": "Inland PLA+ @K1C", "brand": "Inland", "type": "PLA", "color": "#D32F2F", "price": 21.0}); let form = |s: &mut Shelf, prices: Value| { let r = ask(s, json!({"do": "new", "filament": f, "prices": prices})); (r["price"]["value"].as_str().unwrap().to_string(), r["price"]["hint"].as_str().unwrap().to_string(), r["full"]["value"].as_str().unwrap().to_string(), r["title"].as_str().unwrap().to_string()) };
        let is = |a: (String, String, String, String), b: [&str; 4]| assert_eq!((a.0.as_str(), a.1.as_str(), a.2.as_str(), a.3.as_str()), (b[0], b[1], b[2], b[3]));
        is(form(&mut s, json!({})), ["21.00", "A typical price. What did you pay?", "1000", "Inland PLA+"]); is(form(&mut s, json!({"kinds": {"Inland|PLA": {"price": 9.5, "grams": 500.0}}})), ["9.50", "Your price for this filament", "500", "Inland PLA+"]);
        // three with the typed values; then these are what is known best
        let r = ask(&mut s, json!({"do": "add", "filament": f, "color": "#112233", "price": "17.49", "full": "750", "count": 3})); assert_eq!(r["ids"].as_array().unwrap().len(), 3); let x = &s.stock.spools[2]; assert_eq!((x.color.as_str(), x.price, x.full, x.left, x.name.as_str(), x.number), ("#112233", Some(17.49), 750.0, 750.0, "PLA+", 3)); is(form(&mut s, json!({})), ["17.49", "As for spool 3", "750", "Inland PLA+"]);
        for (k, v) in [("price", "cheap"), ("full", "0"), ("full", ""), ("color", "red")] { s.dirty = (false, false); let mut q = json!({"do": "add", "filament": f}); q[k] = json!(v); let r = ask(&mut s, q); assert_eq!(r["field"], k); assert!(!s.dirty.0) } assert_eq!(s.stock.spools.len(), 3);
        // without a price, and of no filament at all
        ask(&mut s, json!({"do": "add", "filament": f, "price": ""})); assert_eq!(s.stock.spools[3].price, None); let r = ask(&mut s, json!({"do": "new", "filament": {}})); assert_eq!((r["title"].as_str(), r["price"]["value"].as_str()), (Some("Another filament"), Some(""))); assert_eq!(ask(&mut s, json!({"do": "add", "filament": {}, "color": "#FFFFFF"}))["ids"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn tags_on_spools() {
        let mut s = shelf(); let a = add(&mut s, pla("#101010"), 2); let old = serde_json::to_value(&s.stock).unwrap(); assert!(!old.to_string().contains("tags"), "a file without tags looks as before");
        assert_eq!(ask(&mut s, json!({"do": "tag", "uid": "04 a1:b2-c3"})), json!({"spool": null})); let r = ask(&mut s, json!({"do": "tag_set", "uid": "04:a1:b2:c3", "id": a[0]})); assert_eq!((r["ok"].as_bool(), &r["from"]), (Some(true), &Value::Null));
        let r = ask(&mut s, json!({"do": "tag", "uid": "04A1B2C3"})); assert_eq!((r["spool"]["id"].as_str(), r["spool"]["brand"].as_str(), r["spool"]["kind"].as_str(), &r["spool"]["tags"]), (Some(a[0].as_str()), Some("Inland"), Some("PLA"), &json!(["04A1B2C3"])));
        // it moves, and it is said from where; that can be taken back
        let r = ask(&mut s, json!({"do": "tag_set", "uid": "04A1B2C3", "id": a[1]})); assert_eq!(r["from"]["id"], a[0].as_str()); assert!(s.stock.spools[0].tags.is_empty()); ask(&mut s, json!({"do": "undo"})); assert_eq!(s.stock.tagged("04A1B2C3").unwrap().id, a[0]);
        for bad in ["", "04", "04A1B2C", "xyz", "04A1B2C304A1B2C304A1B2"] { assert!(ask(&mut s, json!({"do": "tag_set", "uid": bad, "id": a[0]}))["error"].is_string(), "{bad}"); } assert!(ask(&mut s, json!({"do": "tag_set", "uid": "04A1B2C3", "id": "nobody"}))["error"].is_string());
        for i in 1..8 { assert_eq!(ask(&mut s, json!({"do": "tag_set", "uid": format!("0400000{i}"), "id": a[0]}))["ok"], true); } assert!(ask(&mut s, json!({"do": "tag_set", "uid": "04FFFFFF", "id": a[0]}))["error"].is_string(), "eight are enough"); assert_eq!(ask(&mut s, json!({"do": "tag_set", "uid": "04A1B2C3", "id": a[0]}))["ok"], true);
        // one more of the same spool has no tag yet; the table that people share says nothing of tags, the backup does
        ask(&mut s, json!({"do": "copy", "id": a[0], "count": 1})); assert!(s.stock.spools.last().unwrap().tags.is_empty()); assert!(!ask(&mut s, json!({"do": "csv"}))["text"].as_str().unwrap().contains("04A1B2C3")); let back = ask(&mut s, json!({"do": "backup"}))["text"].as_str().unwrap().to_string(); assert!(back.contains("04A1B2C3"));
        // joined with an old copy where it was on the other spool: what was changed later is right
        let mut o = shelf(); ask(&mut o, json!({"do": "import", "text": back})); assert_eq!(o.stock.tagged("04A1B2C3").unwrap().id, a[0]); ask(&mut s, json!({"do": "tag_set", "uid": "04A1B2C3", "id": a[1]})); let later = ask(&mut s, json!({"do": "backup"}))["text"].clone(); ask(&mut o, json!({"do": "import", "text": later}));
        assert_eq!(o.stock.spools.iter().filter(|x| x.tags.iter().any(|t| t == "04A1B2C3")).map(|x| x.id.as_str()).collect::<Vec<_>>(), [a[1].as_str()]); assert_eq!(ask(&mut s, json!({"do": "tag_drop", "uid": "04A1B2C3"}))["ok"], true); assert_eq!(ask(&mut s, json!({"do": "tag", "uid": "04A1B2C3"}))["spool"], Value::Null);
    }

    #[test]
    fn what_is_missing_is_said_before_the_print() {
        let mut s = shelf(); let a = add(&mut s, pla("#101010"), 3); set(&mut s, &a[0], "left", "170"); set(&mut s, &a[1], "left", "400"); set(&mut s, &a[2], "left", "20");
        let q = |g: f64| json!({"do": "slots", "printer": "K1C", "filaments": [{"slot": 1, "type": "PLA", "brand": "Inland", "color": "#101010", "grams": g}, {"slot": 2, "type": "PETG", "color": "#FF0000", "grams": 5.0}]});
        assert_eq!(ask(&mut s, q(212.0))["short"], json!([])); let r = ask(&mut s, json!({"do": "hang", "printer": "K1C", "slot": 1, "id": a[0]})); assert_eq!(r["preset"], "Inland PLA+ @Creality K1C 0.4");
        let r = ask(&mut s, q(212.0)); assert_eq!(r["short"][0]["text"], "Needs 212 g, 170 g left on spool 1 (Inland PLA+)."); assert_eq!(r["short"][0]["others"], json!([{"id": a[1], "number": 2, "color": "#101010", "text": "Spool 2: 400 g"}])); assert_eq!(r["slots"][1]["spool"], Value::Null); assert_eq!(r["prices"]["1"], json!({"id": a[0], "number": 1, "price": 18.99, "grams": 1000.0}));
        assert_eq!(ask(&mut s, q(170.0))["short"], json!([]));
        // a print that runs has its grams promised already
        let p = json!({"name": "Benchy", "printer": "K1C", "state": "printing", "used": [{"slot": 1, "grams": 100.0, "spool": a[0]}]}); let id = ask(&mut s, json!({"do": "start", "print": p}))["id"].as_str().unwrap().to_string();
        assert_eq!(left(&s, &a[0]), 170.0); assert_eq!(ask(&mut s, q(90.0))["short"][0]["text"], "Needs 90 g, 70 g left on spool 1 (Inland PLA+)."); ask(&mut s, json!({"do": "state", "id": id, "state": "good", "by": "printer"})); assert_eq!(left(&s, &a[0]), 70.0); assert!(ask(&mut s, json!({"do": "undo"}))["error"].is_string());
        ask(&mut s, json!({"do": "hang", "printer": "", "slot": 0, "id": a[0]})); assert_eq!((s.stock.place(&a[0]), s.stock.slots.len()), (None, 0)); ask(&mut s, json!({"do": "undo"})); assert_eq!(s.stock.place(&a[0]), Some(("K1C", 1)));
        // the same in ounces beside, and the likeliest spool first in the choice
        let mut o = q(212.0); o["inches"] = json!(true); assert!(ask(&mut s, o)["short"][0]["text"].as_str().unwrap().starts_with("Needs 212 g (7.5 oz), 70 g (2.5 oz) left"));
        let red = add(&mut s, json!({"preset": "PETG HF", "brand": "Bambu Lab", "type": "PETG", "color": "#F00000"}), 1); let c = ask(&mut s, json!({"do": "choices", "filament": {"slot": 2, "type": "PETG", "color": "#FF0000", "grams": 5.0}})); assert_eq!(c["list"][0]["id"], json!(red[0]));
    }

    #[test]
    fn prints_are_listed_summed_and_taken_back() {
        let mut s = shelf(); let a = add(&mut s, pla("#101010"), 1); ask(&mut s, json!({"do": "hang", "printer": "K1C", "slot": 1, "id": a[0]}));
        let start = |s: &mut Shelf, name: &str, at: i64| ask(s, json!({"do": "start", "print": {"name": name, "printer": "K1C", "nozzle": "0.4", "how": "file", "time": 7200.0, "cost": 1.6, "currency": "USD", "parts": 8, "at": at}, "filaments": [pla("#101010").as_object().map(|o| { let mut o = o.clone(); o.insert("slot".into(), json!(1)); o.insert("grams".into(), json!(80.0)); Value::Object(o) })]}))["id"].as_str().unwrap().to_string();
        let one = start(&mut s, "Benchy", NOW / 1000); let two = start(&mut s, "Hook", NOW / 1000 - 40 * 86_400); assert_eq!(left(&s, &a[0]), 1000.0);
        let r = ask(&mut s, json!({"do": "prints"})); assert_eq!((r["rows"][0]["title"].as_str(), r["rows"][0]["day"].as_str(), r["rows"][0]["about"].as_str(), r["rows"][0]["word"].as_str()), (Some("Benchy"), Some("today"), Some("11:00 PM, K1C, 2 h"), Some("How did it go?")), "{r}"); assert_eq!(r["rows"][1]["day"], "November 20");
        // parts that were given up: said in the row, and the good ones pay for it
        ask(&mut s, json!({"do": "skip", "id": one, "names": ["Benchy (2)", "Benchy (2)"], "part": 0.4})); let r = ask(&mut s, json!({"do": "state", "id": one, "state": "good"})); assert_eq!(r["text"], "80 g taken off your spools."); assert_eq!(left(&s, &a[0]), 920.0);
        let d = ask(&mut s, json!({"do": "print", "id": one})); assert_eq!(d["row"]["pieces"], "7 of 8 parts"); let f = d["facts"].to_string(); assert!(f.contains("[\"Skipped\",\"Benchy (2) at 40 %\"]") && f.contains("[\"Each good part\",\"$0.23 (7 parts)\"]"), "{f}"); assert_eq!(d["used"][0]["from"], "80 g taken from spool 1");
        // failed halfway, with the reason; then the person thinks again
        ask(&mut s, json!({"do": "state", "id": two, "state": "failed", "part": 0.25, "reason": "clog"})); assert_eq!(left(&s, &a[0]), 900.0); assert_eq!(ask(&mut s, json!({"do": "print", "id": two}))["row"]["reason"], "Nothing came out"); ask(&mut s, json!({"do": "undo"})); assert_eq!(left(&s, &a[0]), 920.0);
        ask(&mut s, json!({"do": "state", "id": two, "state": "good"})); let m = ask(&mut s, json!({"do": "sums", "by": "month"})); assert_eq!((m["rows"][0]["name"].as_str(), m["rows"][0]["hours"].as_str(), m["rows"][0]["cost"].as_str(), m["rows"][1]["name"].as_str()), (Some("December 2026"), Some("2.0 h"), Some("$1.60"), Some("November 2026")));
        assert_eq!(ask(&mut s, json!({"do": "prints", "filter": "month:2026-11"}))["total"], 1); assert_eq!(ask(&mut s, json!({"do": "prints", "filter": "material:PETG"}))["total"], 0);
        // hours, and what is to be done after them
        assert!(ask(&mut s, json!({"do": "remind", "printer": "K1C", "text": "Clean the nozzle", "hours": "x"}))["error"].is_string()); ask(&mut s, json!({"do": "remind", "printer": "K1C", "text": "Clean the nozzle", "hours": "3", "now": NOW - 60 * 86_400_000})); let r = ask(&mut s, json!({"do": "prints"})); assert_eq!(r["due"][0]["text"], "K1C: Clean the nozzle"); let id = r["due"][0]["id"].clone();
        let m = ask(&mut s, json!({"do": "machines"})); assert_eq!((m["rows"][0]["hours"].as_str(), m["rows"][0]["nozzles"][0]["text"].as_str(), m["rows"][0]["reminders"][0]["about"].as_str()), (Some("4 h"), Some("0.4 mm nozzle: 4 h"), Some("1 h overdue"))); ask(&mut s, json!({"do": "remind_done", "id": id, "now": NOW + 1000})); assert_eq!(ask(&mut s, json!({"do": "prints"}))["due"], json!([]));
        ask(&mut s, json!({"do": "prints_delete"})); assert_eq!(ask(&mut s, json!({"do": "prints"}))["total"], 0); assert_eq!(left(&s, &a[0]), 840.0); ask(&mut s, json!({"do": "undo"})); assert_eq!(ask(&mut s, json!({"do": "prints"}))["total"], 2);
    }

    #[test]
    fn out_and_in_again() {
        let mut s = shelf(); let a = add(&mut s, pla("#101010"), 2); set(&mut s, &a[0], "note", "=1+1; \"dry\"\nbox"); set(&mut s, &a[0], "left", "333.25"); ask(&mut s, json!({"do": "gone", "id": a[1], "on": true}));
        for tag in ["en-US", "de-DE", "fr-FR", "de-CH"] {
            let t = ask(&mut s, json!({"do": "csv", "tag": tag}))["text"].as_str().unwrap().to_string(); assert!(t.contains("'=1+1"), "{t}");
            let mut n = shelf(); let r = ask(&mut n, json!({"do": "import", "text": t, "tag": tag})); assert_eq!(r["text"], "2 spools added."); let x = &n.stock.spools[0]; assert_eq!((x.left, x.price, x.note.as_str(), x.color.as_str(), n.stock.spools[1].gone), (333.25, Some(18.99), "=1+1; \"dry\"\nbox", "#101010", true), "{tag}");
            // into the same stock: nothing twice
            let r = ask(&mut s, json!({"do": "import", "text": t, "tag": tag})); assert_eq!(r["text"], "2 spools updated."); assert_eq!(s.stock.spools.len(), 2);
        }
        let theirs = "id,registered,filament.name,filament.vendor.name,filament.material,filament.price,filament.density,filament.diameter,filament.weight,filament.spool_weight,filament.color_hex,used_weight,archived\n7,2026-01-01,PolyTerra Charcoal,Polymaker,PLA,22.5,1.31,1.75,1000,140,3A3A3A,250.5,False\n";
        for (n, say) in [(1, "1 spool added."), (0, "1 spool updated.")] { let r = ask(&mut s, json!({"do": "import", "text": theirs})); assert_eq!(r["text"], say, "{n}"); } let x = s.stock.spools.last().unwrap(); assert_eq!((x.left, x.spoolman, x.empty, x.density, x.price, x.brand.as_str()), (749.5, Some(7), Some(140.0), Some(1.31), Some(22.5), "Polymaker"));
        let own = "Brand;Material;Color;Left\nNo name;PETG;blue;400\n"; ask(&mut s, json!({"do": "import", "text": own})); let x = s.stock.spools.last().unwrap(); assert_eq!((x.kind.as_str(), x.color.as_str(), x.left, x.full), ("PETG", "#1976D2", 400.0, 1000.0));
        for bad in ["", "hello", "{\"a\": 1}", "{", "{\"stock\": {\"version\": 9}, \"history\": {}}", "Brand,Color\n,\n"] { let n = s.stock.clone(); assert!(ask(&mut s, json!({"do": "import", "text": bad}))["error"].is_string(), "{bad}"); assert_eq!(s.stock, n) }
        let b = ask(&mut s, json!({"do": "backup"})); assert_eq!(b["file"], "spools-and-prints-2026-12-30.json"); let mut n = shelf(); let r = ask(&mut n, json!({"do": "import", "text": b["text"]})); assert_eq!(r["ok"], true); assert_eq!(n.stock.spools, s.stock.spools);
    }

    #[test]
    fn spools_of_spoolman() {
        let theirs = |left: f64| json!([{"id": 7, "registered": "2026-01-01T00:00:00Z", "first_used": "2026-12-04T03:00:00Z", "price": 22.5, "initial_weight": 1000.0, "spool_weight": 140.0, "remaining_weight": left, "used_weight": 1000.0 - left, "location": "Shelf 2", "comment": "dry", "archived": false, "filament": {"id": 3, "name": "PolyTerra Charcoal", "vendor": {"id": 1, "name": "Polymaker"}, "material": "PLA", "price": 20.0, "density": 1.31, "diameter": 1.75, "weight": 1000.0, "color_hex": "3a3a3a"}},
            {"id": 8, "filament": {"id": 4, "multi_color_hexes": "FF0000,00FF00"}}, {"id": 9, "archived": true, "filament": {}}, {"name": "no id"}]);
        let mut s = shelf(); let r = ask(&mut s, json!({"do": "spoolman", "spools": theirs(749.5)})); assert_eq!((r["new"].as_u64(), s.stock.spools.len(), s.dirty.0), (Some(2), 2, true)); let id = s.stock.spools[0].id.clone(); let owed = |s: &mut Shelf| ask(s, json!({"do": "spoolman_owed"}))["list"].clone();
        let x = &s.stock.spools[0]; assert_eq!((x.brand.as_str(), x.name.as_str(), x.kind.as_str(), x.color.as_str(), x.price, x.full, x.left, x.empty, x.opened.as_str(), x.note.as_str(), x.density), ("Polymaker", "PolyTerra Charcoal", "PLA", "#3A3A3A", Some(22.5), 1000.0, 749.5, Some(140.0), "2026-12-03", "dry", Some(1.31))); let y = s.stock.spools[1].clone(); assert_eq!((y.color.as_str(), y.unsaid), ("#FF0000", true)); assert_eq!(ask(&mut s, json!({"do": "spool", "id": id}))["from"], "From Spoolman, number 7, Shelf 2");
        // the same list again writes nothing
        s.dirty = (false, false); let r = ask(&mut s, json!({"do": "spoolman", "spools": theirs(749.5)})); assert_eq!((r["new"].as_u64(), r["changed"].as_u64(), s.dirty.0), (Some(0), Some(0), false));
        // a print takes its grams, they are owed, a list from before the report changes nothing, and a report clears it
        let start = |s: &mut Shelf, by: &str| ask(s, json!({"do": "start", "print": {"name": "x", "printer": "K1C", "state": "printing", "reported_by": by, "used": [{"slot": 1, "grams": 49.5, "spool": id}]}}))["id"].as_str().unwrap().to_string(); let p = start(&mut s, ""); ask(&mut s, json!({"do": "state", "id": p, "state": "good"})); assert_eq!((left(&s, &id), owed(&mut s)), (700.0, json!([{"spool": id, "spoolman": 7, "grams": 49.5, "registered": "2026-01-01T00:00:00Z"}])));
        ask(&mut s, json!({"do": "spoolman", "spools": theirs(749.5)})); assert_eq!(left(&s, &id), 700.0); assert_eq!(ask(&mut s, json!({"do": "spoolman_told", "spool": id, "grams": 49.5}))["ok"], true); assert_eq!(owed(&mut s), json!([])); ask(&mut s, json!({"do": "spoolman", "spools": theirs(700.0)})); assert_eq!(left(&s, &id), 700.0);
        // taken back after it was reported: Spoolman has to hear that too
        ask(&mut s, json!({"do": "undo"})); assert_eq!((left(&s, &id), owed(&mut s)[0]["grams"].as_f64()), (749.5, Some(-49.5))); ask(&mut s, json!({"do": "spoolman_told", "spool": id, "grams": -49.5}));
        // somebody else used 100 g meanwhile, after our last change: a step back does not give these back
        let p = start(&mut s, ""); ask(&mut s, json!({"do": "state", "id": p, "state": "good"})); ask(&mut s, json!({"do": "spoolman", "spools": theirs(649.5)})); assert_eq!(left(&s, &id), 600.0); ask(&mut s, json!({"do": "undo"})); assert_eq!((left(&s, &id), owed(&mut s)), (649.5, json!([])));
        // the printer reports by itself: nothing is owed
        let p = start(&mut s, "moonraker"); ask(&mut s, json!({"do": "state", "id": p, "state": "good", "by": "printer"})); assert_eq!((left(&s, &id), owed(&mut s)), (600.0, json!([]))); ask(&mut s, json!({"do": "spoolman", "spools": theirs(600.0)})); assert_eq!(left(&s, &id), 600.0);
        // weighed by hand: the difference is owed, whichever way
        set(&mut s, &id, "weigh", "720"); assert_eq!((left(&s, &id), owed(&mut s)[0]["grams"].as_f64()), (580.0, Some(20.0))); set(&mut s, &id, "left", "610"); assert_eq!(owed(&mut s)[0]["grams"].as_f64(), Some(-10.0)); ask(&mut s, json!({"do": "spoolman", "spools": theirs(600.0)})); assert_eq!(left(&s, &id), 610.0);
        // their values are changed there; what they do not say can be filled in here and stays
        assert!(set(&mut s, &id, "brand", "x")["error"].as_str().unwrap().contains("Spoolman")); let two = s.stock.spools[1].id.clone(); assert_eq!(set(&mut s, &two, "brand", "No name")["ok"], true); ask(&mut s, json!({"do": "spoolman", "spools": theirs(600.0)})); assert_eq!(s.stock.get(&two).unwrap().brand, "No name");
        // no weight there: it is said so, no print is held up, what is weighed here stays here, and what is printed is reported
        let d = ask(&mut s, json!({"do": "spool", "id": two})); assert_eq!((d["row"]["left"].as_str(), d["from"].as_str()), (Some("not known"), Some("From Spoolman, number 8. How much is left isn't known in Spoolman. What you enter here stays here."))); ask(&mut s, json!({"do": "hang", "printer": "K1C", "slot": 2, "id": two})); let q = json!({"do": "slots", "printer": "K1C", "filaments": [{"slot": 2, "type": "PLA", "grams": 5000.0}]}); assert_eq!(ask(&mut s, q.clone())["short"], json!([]));
        set(&mut s, &two, "left", "300"); assert!(owed(&mut s).as_array().unwrap().iter().all(|x| x["spool"] != two.as_str())); assert_eq!(ask(&mut s, q)["short"].as_array().unwrap().len(), 1); ask(&mut s, json!({"do": "spoolman", "spools": theirs(600.0)})); assert_eq!(left(&s, &two), 300.0); let p = ask(&mut s, json!({"do": "start", "print": {"name": "y", "printer": "K1C", "used": [{"slot": 2, "grams": 30.0, "spool": two}]}}))["id"].clone(); ask(&mut s, json!({"do": "state", "id": p, "state": "good"})); assert_eq!(left(&s, &two), 270.0); assert!(owed(&mut s).as_array().unwrap().iter().any(|x| x["spool"] == two.as_str() && x["grams"] == 30.0)); ask(&mut s, json!({"do": "spoolman_told", "spool": two, "grams": 30.0})); ask(&mut s, json!({"do": "hang", "slot": 0, "id": two}));
        // used up beyond the end there: nothing is left
        let mut l = theirs(0.0); l[0]["used_weight"] = json!(1200.0); let was = left(&s, &id); ask(&mut s, json!({"do": "spoolman", "spools": l})); assert_eq!(left(&s, &id), 10.0, "10 g that were weighed more are still owed: {was}"); ask(&mut s, json!({"do": "spoolman", "spools": theirs(600.0)}));
        // put away there, taken out again, deleted here, and all of them once more
        let mut l = theirs(600.0); l[0]["archived"] = json!(true); ask(&mut s, json!({"do": "hang", "printer": "K1C", "slot": 1, "id": id})); ask(&mut s, json!({"do": "spoolman", "spools": l})); assert!(s.stock.get(&id).unwrap().gone && s.stock.place(&id).is_none()); ask(&mut s, json!({"do": "spoolman", "spools": theirs(600.0)})); assert!(!s.stock.get(&id).unwrap().gone);
        ask(&mut s, json!({"do": "delete", "id": id})); assert_eq!(ask(&mut s, json!({"do": "spoolman", "spools": theirs(600.0)}))["new"], 0); assert_eq!(ask(&mut s, json!({"do": "spoolman", "spools": theirs(600.0), "all": true}))["new"], 1); assert!(ask(&mut s, json!({"do": "spoolman"}))["error"].is_string()); assert_eq!(Stock::read(&s.stock.write()).unwrap(), s.stock);
        // our own number counts for a spool of the same table that is read in again
        for v in [json!([{"id": 1, "remaining_weight": "nonsense", "initial_weight": -4.0, "price": {"a": 1}, "filament": null}]), json!([1, null, "x", []])] { assert!(ask(&mut s, json!({"do": "spoolman", "spools": v}))["error"].is_null()) }
    }

    #[test]
    fn a_word_of_the_person_is_told_apart_from_grams_of_a_print() {
        let l = json!([{"id": 7, "initial_weight": 1000.0, "remaining_weight": 100.0, "location": "Shelf 2", "filament": {"name": "Charcoal", "vendor": {"name": "Polymaker"}, "material": "PLA"}}, {"id": 8, "filament": {"material": "PETG"}}]); let mut s = shelf(); ask(&mut s, json!({"do": "spoolman", "spools": l})); let ids: Vec<String> = s.stock.spools.iter().map(|x| x.id.clone()).collect(); let id = ids[0].clone();
        let owed = |s: &mut Shelf| ask(s, json!({"do": "spoolman_owed"}))["list"].clone(); let told = |s: &mut Shelf, g: f64| ask(s, json!({"do": "spoolman_told", "spool": id, "grams": g})); let print = |s: &mut Shelf, g: f64| ask(s, json!({"do": "start", "print": {"name": "x", "printer": "K1C", "used": [{"slot": 1, "grams": g, "spool": id}]}}))["id"].clone();
        // beyond the end, told, then it failed: grams of a print, no word of anybody
        let p = print(&mut s, 150.0); ask(&mut s, json!({"do": "state", "id": p, "state": "good"})); assert_eq!(owed(&mut s), json!([{"spool": id, "spoolman": 7, "grams": 100.0}])); told(&mut s, 100.0); ask(&mut s, json!({"do": "state", "id": p, "state": "failed", "part": 0.2})); assert_eq!(owed(&mut s), json!([{"spool": id, "spoolman": 7, "grams": -70.0}])); told(&mut s, -70.0);
        // typed in, weighed: said so, also when a print comes on top and after the file was read again; told: over
        set(&mut s, &id, "left", "500"); assert_eq!(owed(&mut s), json!([{"spool": id, "spoolman": 7, "grams": -430.0, "set": true}])); assert_eq!(Stock::read(&s.stock.write()).unwrap(), s.stock); let p = print(&mut s, 30.0); ask(&mut s, json!({"do": "state", "id": p, "state": "good"})); assert_eq!(owed(&mut s)[0], json!({"spool": id, "spoolman": 7, "grams": -400.0, "set": true}));
        told(&mut s, -400.0); assert_eq!(owed(&mut s), json!([])); let p = print(&mut s, 10.0); ask(&mut s, json!({"do": "state", "id": p, "state": "good"})); assert_eq!(owed(&mut s)[0]["set"], Value::Null, "only grams of a print since then");
        // weighed again while the report was on its way: the rest still holds that word
        set(&mut s, &id, "empty", "200"); set(&mut s, &id, "weigh", "690"); assert_eq!(left(&s, &id), 490.0); told(&mut s, 10.0); assert_eq!(owed(&mut s)[0], json!({"spool": id, "spoolman": 7, "grams": -30.0, "set": true})); set(&mut s, &id, "note", "x"); assert_eq!(owed(&mut s)[0]["set"], true);
        // deleted there: an ordinary spool, everything else stays, and its values are the person's again; a step back does not bring the number back
        let was = s.stock.get(&id).unwrap().clone(); s.dirty = (false, false); assert_eq!(ask(&mut s, json!({"do": "spoolman_gone", "spool": id}))["ok"], true); assert!(s.dirty.0); assert_eq!(owed(&mut s), json!([])); assert_eq!(*s.stock.get(&id).unwrap(), Spool { spoolman: None, registered: String::new(), owed: 0.0, owed_set: false, theirs: Vec::new(), ..was }); ask(&mut s, json!({"do": "undo"})); let x = s.stock.get(&id).unwrap(); assert_eq!((x.spoolman, x.owed, x.note.as_str()), (None, 0.0, ""));
        assert_eq!(set(&mut s, &id, "brand", "Mine")["ok"], true); set(&mut s, &id, "left", "5"); assert_eq!(owed(&mut s), json!([])); assert_eq!(ask(&mut s, json!({"do": "spool", "id": id}))["from"], Value::Null); assert!(ask(&mut s, json!({"do": "spoolman_gone", "spool": "nobody"}))["error"].is_string());
        // one of which nobody knows what is left stays one of which nobody knows
        ask(&mut s, json!({"do": "spoolman_gone", "spool": ids[1]})); assert_eq!(ask(&mut s, json!({"do": "spool", "id": ids[1]}))["row"]["left"], "not known"); set(&mut s, &ids[1], "left", "1000"); assert_eq!(ask(&mut s, json!({"do": "spool", "id": ids[1]}))["row"]["left"], "1 kg");
    }

    #[test]
    fn a_number_that_spoolman_gives_again() {
        let one = |born: Value, brand: &str, left: f64| json!([{"id": 7, "registered": born, "initial_weight": 1000.0, "remaining_weight": left, "filament": {"name": "x", "vendor": {"name": brand}, "material": "PLA"}}]); let mut s = shelf(); ask(&mut s, json!({"do": "spoolman", "spools": one(json!("2026-01-01T10:00:00.123456Z"), "Old", 500.0)})); let old = s.stock.spools[0].id.clone(); ask(&mut s, json!({"do": "hang", "printer": "K1C", "slot": 1, "id": old})); set(&mut s, &old, "left", "450");
        let owed = ask(&mut s, json!({"do": "spoolman_owed"}))["list"].clone(); assert_eq!(owed, json!([{"spool": old, "spoolman": 7, "grams": 50.0, "set": true, "registered": "2026-01-01T10:00:00.123456Z"}]));
        // the same moment written in another way, or without a date: the same spool
        for born in [json!("2026-01-01T10:00:00Z"), json!("2026-01-01T10:00:00"), Value::Null, json!(5)] { let r = ask(&mut s, json!({"do": "spoolman", "spools": one(born, "Old", 500.0)})); assert_eq!((r["new"].as_u64(), s.stock.spools.len()), (Some(0), 1)) } assert_eq!(left(&s, &old), 450.0);
        // another moment: another spool. The old one is the person's own now, with everything it had, and owes nothing
        let r = ask(&mut s, json!({"do": "spoolman", "spools": one(json!("2026-06-05T08:00:00Z"), "New", 900.0)})); assert_eq!((r["new"].as_u64(), s.stock.spools.len()), (Some(1), 2)); let (o, n) = (s.stock.get(&old).unwrap(), &s.stock.spools[1]); assert_eq!((o.spoolman, o.brand.as_str(), o.left, o.registered.as_str(), s.stock.place(&old)), (None, "Old", 450.0, "", Some(("K1C", 1)))); assert_eq!((n.spoolman, n.brand.as_str(), n.left, n.number), (Some(7), "New", 900.0, 2)); assert_eq!(ask(&mut s, json!({"do": "spoolman_owed"}))["list"], json!([])); assert_eq!(Stock::read(&s.stock.write()).unwrap(), s.stock);
        // deleted here: that one stays away, also without a date; the next one with its number comes
        let new = s.stock.spools[1].id.clone(); ask(&mut s, json!({"do": "delete", "id": new})); for born in [json!("2026-06-05T08:00:00Z"), Value::Null] { assert_eq!(ask(&mut s, json!({"do": "spoolman", "spools": one(born, "New", 900.0)}))["new"], 0) } assert_eq!(ask(&mut s, json!({"do": "spoolman", "spools": one(json!("2026-07-01T08:00:00Z"), "Third", 1000.0)}))["new"], 1); assert_eq!(s.stock.spools.last().unwrap().brand, "Third");
        // two devices: the same number with another date is not joined
        let mut a = shelf(); ask(&mut a, json!({"do": "spoolman", "spools": one(json!("2026-01-01T10:00:00Z"), "Old", 500.0)})); let mut b = shelf(); b.seed = 9; ask(&mut b, json!({"do": "spoolman", "spools": one(json!("2026-07-01T08:00:00Z"), "Third", 1000.0)})); let text = ask(&mut b, json!({"do": "backup"}))["text"].clone(); ask(&mut a, json!({"do": "import", "text": text})); assert_eq!(a.stock.spools.len(), 2);
    }

    #[test]
    fn the_persons_word_stands_above_the_printers() {
        let mut s = shelf(); let a = add(&mut s, pla("#101010"), 1); let id = ask(&mut s, json!({"do": "start", "print": {"name": "x", "printer": "K1C", "job": "0123456789abcdef0123456789abcdef", "used": [{"slot": 1, "grams": 100.0, "spool": a[0]}]}}))["id"].clone(); let say = |s: &mut Shelf, st: &str, by: &str| ask(s, json!({"do": "state", "id": id, "state": st, "by": by}));
        say(&mut s, "failed", ""); assert_eq!(left(&s, &a[0]), 950.0); say(&mut s, "good", "printer"); assert_eq!((left(&s, &a[0]), s.history.prints[0].state), (950.0, State::Failed)); say(&mut s, "unknown", ""); say(&mut s, "good", "printer"); assert_eq!(left(&s, &a[0]), 900.0);
        // the same mark after a crash: the same print, and nothing is taken twice
        assert_eq!(ask(&mut s, json!({"do": "start", "print": {"name": "x", "printer": "other name", "job": "0123456789abcdef0123456789abcdef"}}))["id"], id); assert_eq!(s.history.prints.len(), 1);
    }

    #[test]
    fn a_newer_stock_is_only_looked_at() {
        let mut s = shelf(); add(&mut s, pla("#101010"), 1); s.stock.version = 2; s.dirty = (false, false); let was = s.stock.clone();
        assert_eq!(ask(&mut s, json!({"do": "spools"}))["newer"], true); for q in ["add", "undo", "start", "import", "prints_delete", "skip"] { assert!(ask(&mut s, json!({"do": q}))["error"].as_str().unwrap().contains("newer version"), "{q}") } assert_eq!(s.stock, was); assert_eq!(s.dirty, (false, false));
        assert!(ask(&mut shelf(), json!({"do": "dance"}))["error"].is_string());
    }

    #[test]
    fn colors_have_words() {
        for (c, w) in [("#000000", "Black"), ("#FFFFFF", "White"), ("#808080", "Gray"), ("#D32F2F", "Red"), ("#F57C00", "Orange"), ("#FFEB3B", "Yellow"), ("#2E7D32", "Green"), ("#1976D2", "Blue"), ("#00897B", "Teal"), ("#7B1FA2", "Purple"), ("#EC407A", "Pink"), ("#6D4C41", "Brown"), ("#D7CCB0", "Beige"), ("nothing", "Unknown color")] { assert_eq!(color_word(c), w, "{c}") }
    }

    #[test]
    fn two_thousand_spools_and_ten_thousand_prints_stay_quick() {
        let mut s = shelf(); for i in 0..20 { add(&mut s, pla(&format!("#{:06X}", i * 811_111 % 0xFFFFFF)), 100); } assert_eq!(s.stock.spools.len(), 2000);
        let ids: Vec<String> = s.stock.spools.iter().map(|x| x.id.clone()).collect(); for i in 0..10_000u32 { let p = Print { name: format!("Part {i}"), printer: "K1C".into(), at: NOW / 1000 - i64::from(i) * 3000, time: 3000.0, state: State::Good, used: vec![Used { slot: 1, grams: 1.0, kind: "PLA".into(), spool: Some(ids[i as usize % 2000].clone()), ..Used::default() }], ..Print::default() }; s.history.start(p, NOW + i64::from(i), 1, &mut s.stock); }
        let slow = if cfg!(debug_assertions) { 12 } else { 1 };
        for (q, most) in [(json!({"do": "spools"}), 40), (json!({"do": "spools", "search": "inland blue", "sort": "name"}), 60), (json!({"do": "prints"}), 40), (json!({"do": "sums", "by": "month"}), 40), (json!({"do": "set", "field": format!("{}:left", ids[1000]), "text": "5"}), 40), (json!({"do": "spool", "id": ids[1999]}), 40), (json!({"do": "machines"}), 40)] {
            let mut best = u128::MAX; for _ in 0..3 { let t = std::time::Instant::now(); assert!(ask(&mut s, q.clone())["error"].is_null()); best = best.min(t.elapsed().as_millis()) } assert!(best < most * slow, "{q}: {best} ms");
        }
    }
}
