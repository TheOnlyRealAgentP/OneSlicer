//! Every print that this browser starts over the network comes into "Prints", once, with how it went. The station keeps the list and tells it again
//! when the page comes back; a printer that is used directly is looked at while the page is open.
use crate::{state::State, stock_box::ask};
use serde_json::{Value, json};
use station::wire::{Print, Printer};

/// What a print file says about itself, in the words of "My spools" and of the costs.
pub fn facts(p: &Print) -> Value {
    let f = &p.facts;
    let filaments: Vec<Value> = f["filaments"].as_array().into_iter().flatten().enumerate().filter(|(_, x)| x["grams"].as_f64().is_some_and(|g| g > 0.0))
        .map(|(i, x)| json!({"slot": i + 1, "preset": x["preset"], "brand": x["brand"], "type": x["material"], "color": x["color"], "grams": x["grams"]})).collect();
    json!({"filaments": filaments, "printer": {"model": f["model"]}, "time": f["seconds"]})
}

/// The question "start" for a print that is not on the plate any more, or never was: out of the queue, or from before the page was loaded again.
pub fn start(s: &State, p: &Print) -> Value {
    let x = facts(p);
    let hung = ask(s, json!({"do": "slots", "printer": x["printer"]["model"], "filaments": x["filaments"]}));
    let c = crate::costs::of(s, &x, &hung["prices"]);
    let open = c["missing"].as_str().is_some_and(|t| !t.is_empty());
    let name = [".gcode.3mf", ".gcode", ".3mf"].iter().find_map(|e| p.name.strip_suffix(e)).unwrap_or(&p.name);
    let number = |v: &Value| v.as_str().map(str::to_string).or(v.as_f64().map(|n| n.to_string())).unwrap_or_default();
    json!({"do": "start", "filaments": x["filaments"], "print": {"name": name, "at": p.at, "how": p.how, "job": p.mark, "state": "printing", "own_printer": p.printer, "reported_by": p.reported_by,
        "printer": x["printer"]["model"], "nozzle": number(&p.facts["nozzle"]), "time": p.facts["seconds"].as_f64().unwrap_or(0.0), "parts": p.facts["parts"].as_u64().unwrap_or(0),
        "cost": c["number"].as_f64().filter(|v| *v > 0.0 || !open), "currency": c["currency"], "cost_open": open}})
}

/// What has happened to it since: parts that were left out, and the end.
pub fn after(p: &Print, id: &str) -> Vec<Value> {
    let mut out: Vec<Value> = p.skipped.iter().map(|(name, part)| json!({"do": "skip", "id": id, "names": [name], "part": part})).collect();
    if p.state != "printing" { out.push(json!({"do": "state", "id": id, "state": p.state, "part": p.part, "by": "printer"})); }
    out
}
/// So much of it is known already; the same again says nothing new.
pub fn stand(p: &Print) -> String { format!("{}:{}:{}", p.mark, p.state, p.skipped.len()) }

/// A print that was given to a printer directly: what the page has seen of it.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Followed {
    /// its number in "Prints", and the name of its file
    pub id: String,
    pub file: String,
    /// when it was given, in seconds since 1970
    pub at: i64,
    /// it was seen printing, and how far
    pub seen: bool,
    pub part: Option<f64>,
}
/// A printer may still tell of the print before for so many seconds.
const DOUBT: i64 = 45;
/// What the printer says now. The state to be written down when it is over; `Some(None)`: over, and nobody knows how it went.
pub fn look(f: &mut Followed, p: &Printer, now: i64) -> Option<Option<(&'static str, Option<f64>)>> {
    let stem = |n: &str| [".gcode.3mf", ".gcode"].iter().find_map(|e| n.strip_suffix(e)).unwrap_or(n).to_lowercase();
    if let Some(j) = &p.job {
        if stem(&j.name) != stem(&f.file) { return Some(None) }
        f.seen = true;
        f.part = j.percent.map(|v| (v / 100.0).clamp(0.0, 1.0)).or(f.part);
        return None;
    }
    if !p.online || !f.seen && (!p.is_free() || now - f.at < DOUBT) { return None }
    // a print that nobody watched may have been any
    if !f.seen { return Some(None) }
    match p.state.as_str() { "finished" => Some(Some(("good", None))), "stopped" => Some(Some(("stopped", f.part))), "failed" => Some(Some(("failed", f.part))), "attention" => None, _ => Some(None) }
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{given, looked, sending, told};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{render, window, with}, prints_box::{Sent, started}, state::Dialog, stock_box::{What, keep}};
    use std::{cell::{Cell, RefCell}, collections::VecDeque};
    use wasm_bindgen_futures::spawn_local;

    const KNOWN: &str = "oneslicer-web.prints";
    const FOLLOWED: &str = "oneslicer-web.printing";
    /// more than a station remembers
    const MOST: usize = 300;
    thread_local! {
        static LINE: RefCell<VecDeque<Print>> = const { RefCell::new(VecDeque::new()) };
        static BUSY: Cell<bool> = const { Cell::new(false) };
        /// the file that was just handed over, and the plate as it was then
        static SENDING: RefCell<Option<(String, Option<Sent>)>> = const { RefCell::new(None) };
    }
    fn read<T: serde::de::DeserializeOwned>(key: &str) -> Option<T> { serde_json::from_str(&window().local_storage().ok()??.get_item(key).ok()??).ok() }
    fn store<T: serde::Serialize>(key: &str, v: Option<&T>) { if let Ok(Some(s)) = window().local_storage() { let _ = match v { Some(v) => s.set_item(key, &serde_json::to_string(v).unwrap_or_default()), None => s.remove_item(key) }; } }
    fn shown() { if with(|a| matches!(a.s.dialog, Some(Dialog::Stock(What::Prints | What::Spools)))) { render() } }

    pub fn sending(name: Option<String>, of: Option<Sent>) { SENDING.replace(name.map(|n| (n, of))); }
    /// The station tells of a print of this browser.
    pub fn told(p: Print) {
        LINE.with_borrow_mut(|l| l.push_back(p));
        if BUSY.replace(true) { return }
        spawn_local(async {
            while let Some(p) = LINE.with_borrow_mut(VecDeque::pop_front) {
                let mut known: Vec<String> = read(KNOWN).unwrap_or_default();
                if known.contains(&stand(&p)) { continue }
                let new = !known.iter().any(|k| k.starts_with(&p.mark));
                let ours = new && p.how == "station" && SENDING.with_borrow(|s| s.as_ref().is_some_and(|s| s.0 == p.name));
                let id = if ours { let of = SENDING.take().and_then(|s| s.1); started(&p.how, &p.name, &p.mark, "printing", &p.reported_by, of).await } else { None };
                let id = id.or_else(|| with(|a| { let q = start(&a.s, &p); ask(&a.s, q) })["id"].as_str().map(str::to_string));
                let Some(id) = id else { continue };
                for q in after(&p, &id) { with(|a| ask(&a.s, q)); }
                keep();
                known.retain(|k| !k.starts_with(&p.mark));
                known.push(stand(&p));
                let surplus = known.len().saturating_sub(MOST);
                known.drain(..surplus);
                store(KNOWN, Some(&known));
                crate::spoolman_box::soon();
                shown();
            }
            BUSY.set(false);
        });
    }

    /// A printer has taken the file directly and prints it.
    pub fn given(name: String, reported_by: &'static str, of: Option<Sent>) {
        let mark: String = (0..4).map(|_| format!("{:08x}", (js_sys::Math::random() * 4_294_967_296.0) as u32)).collect();
        spawn_local(async move { if let Some(id) = started("sent", &name, &mark, "printing", reported_by, of).await { store(FOLLOWED, Some(&Followed { id, file: name, at: (js_sys::Date::now() / 1000.0) as i64, ..Followed::default() })); shown(); } });
    }
    /// That printer was looked at.
    pub fn looked(p: &Printer) {
        let Some(mut f) = read::<Followed>(FOLLOWED) else { return };
        let was = f.clone();
        match look(&mut f, p, (js_sys::Date::now() / 1000.0) as i64) {
            None => if f != was { store(FOLLOWED, Some(&f)) },
            Some(end) => {
                store::<Followed>(FOLLOWED, None);
                let (state, part) = end.unwrap_or(("unknown", None));
                with(|a| ask(&a.s, json!({"do": "state", "id": f.id, "state": state, "part": part, "by": "printer"}))); keep();
                crate::spoolman_box::soon();
                shown();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stock_box::{list, tests::at};

    fn print(state: &str) -> Print {
        serde_json::from_value(json!({"mark": "0123456789abcdef0123456789abcdef", "at": 1_798_600_000, "name": "box.gcode", "how": "queue", "printer": "The one by the window", "model": "K2 Plus", "state": state,
            "facts": {"model": "Creality K2 Plus", "nozzle": "0.4", "seconds": 960, "parts": 2, "filaments": [{"material": "PLA", "color": "#FF0000", "grams": 0.0}, {"preset": "Generic PETG", "brand": "Generic", "material": "PETG", "color": "#00FF00", "grams": 6.4}]}})).unwrap()
    }

    #[test]
    fn written_down_once() {
        let s = at(1);
        let id = ask(&s, start(&s, &print("printing")))["id"].as_str().unwrap().to_string();
        assert_eq!(ask(&s, start(&s, &print("good")))["id"], id.as_str(), "the same mark is the same print");
        let mut p = print("stopped");
        (p.part, p.skipped) = (Some(0.4), vec![("Lid".into(), Some(0.2))]);
        for _ in 0..2 { for q in after(&p, &id) { assert_eq!(ask(&s, q)["ok"], true); } }
        let l = ask(&s, json!({"do": "prints", "count": 9}));
        let r = &list(&l["rows"])[0];
        assert_eq!((list(&l["rows"]).len(), r["title"].as_str(), r["state"].as_str()), (1, Some("box"), Some("stopped")), "{r}");
        assert!(after(&print("printing"), &id).is_empty());
        assert_ne!(stand(&p), stand(&print("stopped")));
        // what the plate does not need is in no list
        assert_eq!(facts(&p)["filaments"], json!([{"slot": 2, "preset": "Generic PETG", "brand": "Generic", "type": "PETG", "color": "#00FF00", "grams": 6.4}]));
    }

    #[test]
    fn a_printer_that_is_only_looked_at() {
        let p = |state: &str, job: Option<(&str, f64)>| -> Printer { serde_json::from_value(json!({"id": "direct", "name": "Voron", "family": "moonraker", "takes": "gcode", "online": true, "state": state, "job": job.map(|(n, v)| json!({"name": n, "percent": v}))})).unwrap() };
        let new = || Followed { id: "x".into(), file: "box.gcode".into(), ..Followed::default() };
        let mut f = new();
        assert_eq!(look(&mut f, &p("printing", Some(("box.gcode", 40.0))), 1), None);
        assert_eq!((f.seen, f.part), (true, Some(0.4)));
        assert_eq!(look(&mut f.clone(), &p("finished", None), 1), Some(Some(("good", None))));
        assert_eq!(look(&mut f.clone(), &p("stopped", None), 1), Some(Some(("stopped", Some(0.4)))));
        assert_eq!(look(&mut f.clone(), &p("failed", None), 1), Some(Some(("failed", Some(0.4)))));
        // Klipper has a fault and may still come back; another print; switched off and on again
        assert_eq!(look(&mut f.clone(), &p("attention", None), 1), None);
        assert_eq!(look(&mut f.clone(), &p("printing", Some(("lid.gcode", 1.0))), 1), Some(None));
        assert_eq!(look(&mut f.clone(), &p("idle", None), 1), Some(None));
        // the page was closed all the time: nobody knows whether this was it
        assert_eq!(look(&mut new(), &p("finished", None), 100), Some(None));
        assert_eq!(look(&mut new(), &p("finished", None), 5), None, "that is the print before");
        assert_eq!(look(&mut Followed { seen: true, ..new() }, &Printer { online: false, ..p("idle", None) }, 100), None);
    }
}
