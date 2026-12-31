//! Files with presets that somebody opens: one preset as JSON, a printer or a material with everything that belongs to it, ZIP files of all these. The
//! engine alone would put a packed printer into a folder of its own, where its presets can be used but neither changed nor deleted. So the files are
//! taken apart here, and the engine gets one preset after the other (`configs.import`): they become presets like all others. What does not fit because
//! it is for another printer is not lost: `said` names that printer, and one press takes it. The same in every version of the program.
use serde_json::{Value, json};

/// What preset files hold: the presets, each after the one it builds on, because the engine takes them in one by one; and the pictures and models of plates.
#[derive(Debug, Default)]
pub struct Found {
    pub presets: Vec<Value>,
    pub plates: Vec<(String, Vec<u8>)>,
}
/// No presets are larger, all together and unpacked.
const MOST: usize = 100 << 20;
/// The settings that name a file for the plate, what the file is called here, and how it may end.
pub const PLATE: [(&str, &str, &[&str]); 2] = [("bed_custom_texture", "picture", &[".png", ".svg"]), ("bed_custom_model", "model", &[".stl"])];

/// Presets as JSON, packed ones of this program, OrcaSlicer and its relatives, and ZIP files of all these. `folder`: where the files of plates lie in
/// this program, with a / at the end; `own`: the same, or the folder above it: what a preset names in there is a file of this device. An error is one
/// sentence for the person.
pub fn open(files: Vec<(String, Vec<u8>)>, folder: &str, own: &str) -> Result<Found, String> {
    let (mut found, mut left) = (Found::default(), MOST);
    for (name, data) in files { one_file(&name, data, (folder, own), 0, &mut left, &mut found)?; }
    let kind = |v: &Value| ["printer_settings_id", "filament_settings_id", "print_settings_id"].iter().position(|k| v.get(k).is_some()).unwrap_or(3);
    found.presets.sort_by_key(kind);
    let (mut rest, mut done) = (std::mem::take(&mut found.presets), Vec::<Value>::new());
    while !rest.is_empty() {
        // two that build on each other are left as they are: the engine refuses them
        let i = rest.iter().position(|p| !rest.iter().any(|q| q["name"] == p["inherits"] && q["name"] != p["name"] && kind(q) == kind(p))).unwrap_or(0);
        done.push(rest.remove(i));
    }
    found.presets = done;
    Ok(found)
}
fn one_file(name: &str, data: Vec<u8>, (folder, own): (&str, &str), depth: usize, left: &mut usize, found: &mut Found) -> Result<(), String> {
    if !data.starts_with(b"PK") {
        let v: Value = serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&data)).unwrap_or_default();
        if !v["name"].is_string() { return if depth == 0 { Err(format!("{name} is no file with presets.")) } else { Ok(()) } }
        found.presets.push(plain(v, None, own));
        return Ok(())
    }
    let Some(l) = crate::unzip::all(&data, *left) else { return Err(format!("{name} could not be unpacked: it is damaged, or far too large for presets.")) };
    *left -= l.iter().map(|f| f.1.len()).sum::<usize>();
    let about: Value = l.iter().find(|f| f.0 == "bundle_structure.json").and_then(|f| serde_json::from_slice(&f.1).ok()).unwrap_or_default();
    let before = found.presets.len();
    for (at, data) in &l {
        let base = at.rsplit('/').next().unwrap_or(at);
        if base == "bundle_structure.json" || base.starts_with('.') || at.starts_with("__MACOSX/") { continue }
        if data.starts_with(b"PK") && depth == 0 { one_file(base, data.clone(), (folder, own), 1, left, found)?; continue }
        if !base.to_lowercase().ends_with(".json") { continue }
        let Some(v) = serde_json::from_slice::<Value>(data).ok().filter(|v| v["name"].is_string()) else { continue };
        let mut its = vec![];
        for (key, what, ends) in PLATE {
            let Some(file) = about["printer_asset"][at][key].as_str() else { continue };
            let (Some(data), Some(end)) = (l.iter().find(|f| f.0 == file), ends.iter().find(|e| file.to_lowercase().ends_with(*e))) else { continue };
            let title: String = v["name"].as_str().unwrap_or("").chars().map(|c| if c.is_alphanumeric() || " .-_()+,&".contains(c) { c } else { '_' }).collect();
            let name = format!("{title}, {what}{end}");
            its.push((key, format!("{folder}{name}")));
            found.plates.push((name, data.1.clone()));
        }
        found.presets.push(plain(v, Some(its), own));
    }
    if found.presets.len() == before { return Err(format!("There are no presets in {name}.")) }
    Ok(())
}
/// The files of its plate are those that came along, or that are here already. A place on somebody else's computer means nothing here.
fn plain(mut v: Value, its: Option<Vec<(&str, String)>>, own: &str) -> Value {
    for (key, ..) in PLATE {
        if let Some((_, path)) = its.iter().flatten().find(|i| i.0 == key) { v[key] = path.as_str().into(); }
        else if v[key].as_str().is_some_and(|p| !p.is_empty() && !p.starts_with(own)) { v[key] = "".into(); }
    }
    v
}
/// What the presets are made for that nobody here has: the names they build on, without those in the same files.
pub fn missing(l: &[Value], new: &[String]) -> Vec<String> {
    let mut out: Vec<String> = l.iter().filter(|p| !new.iter().any(|n| p["name"] == n.as_str())).filter_map(|p| p["inherits"].as_str()).filter(|b| !b.is_empty() && !l.iter().any(|p| p["name"] == *b)).map(str::to_string).collect();
    out.sort();
    out.dedup();
    out
}

/// (the engine's name of the maker, the model, its nozzles with the usual one first)
pub type Model = (String, String, Vec<String>);
/// The printer of the list that presets are made for: (brand, model, nozzle).
pub fn made_for(l: &[Value], models: &[Model]) -> Option<(String, String, String)> {
    let find = |model: &str, nozzle: &str| models.iter().find(|m| m.1 == model).map(|m| (m.0.clone(), m.1.clone(), m.2.iter().find(|n| *n == nozzle).or(m.2.first()).cloned().unwrap_or_default()));
    l.iter().find_map(|p| find(p["printer_model"].as_str()?, p["printer_variant"].as_str().unwrap_or("0.4"))).or_else(|| {
        let after = |t: &str| { let (model, nozzle) = printer_name(t.rsplit('@').next().unwrap_or(t)); find(&model, &nozzle.to_string()) };
        l.iter().find_map(|p| p["compatible_printers"].as_array().into_iter().flatten().chain([&p["inherits"]]).filter_map(Value::as_str).find_map(after))
    })
}
/// "Bambu Lab A1 0.4 nozzle" -> ("Bambu Lab A1", 0.4)
pub fn printer_name(full: &str) -> (String, f64) {
    let t = full.trim().trim_end_matches(')').trim_end_matches("nozzle").trim_end_matches(' ').trim_end_matches("mm").trim_end();
    if t.len() < full.trim().len() {
        if let Some((head, last)) = t.rsplit_once([' ', '(']) {
            if let Ok(n) = last.parse::<f64>() {
                return (head.trim_end_matches(['(', ' ']).to_string(), n);
            }
        }
    }
    (full.trim().to_string(), 0.4)
}
/// "a, b and c"
pub fn and(l: &[String]) -> String {
    match l { [] => String::new(), [one] => one.clone(), [most @ .., last] => format!("{} and {last}", most.join(", ")) }
}

/// A preset of the person's own that is here: its kind (print, filament, printer), its name, and a mark that is another one when its content is.
pub type Here = [String; 3];
pub fn mark(text: &str) -> String {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    BuildHasherDefault::<DefaultHasher>::default().hash_one(text).to_string()
}
fn kind_of(p: &Value) -> &'static str {
    [("printer_settings_id", "printer"), ("filament_settings_id", "filament")].iter().find(|k| p.get(k.0).is_some()).map_or("print", |k| k.1)
}
/// Which of the presets are taken in when the files are opened again on the printer they are for: what is not here yet, and what came a moment ago
/// (`came`). A material may have come without the maker's preset it builds on; the engine then took a general one, with other temperatures of the
/// plate. What was here before the files were opened is left alone.
pub fn again(presets: &[Value], here: &[Here], came: &[[String; 2]]) -> Vec<usize> {
    let is = |p: &Value, l: &[String]| p["name"] == l[1].as_str() && kind_of(p) == l[0];
    (0..presets.len()).filter(|i| !here.iter().any(|h| is(&presets[*i], h)) || came.iter().any(|c| is(&presets[*i], c))).collect()
}
/// What is told after the files were opened.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub title: &'static str,
    pub text: String,
    /// nothing came of it
    pub warn: bool,
    /// the way to the rest: the printer it is for (maker, model, nozzle), and what the button says
    pub to: Option<(String, String, String)>,
    pub button: String,
    /// the printer in the files, which is taken after that
    pub printer: Option<String>,
    /// what came or was renewed: kind and name, for `again`
    pub came: Vec<[String; 2]>,
}
/// `now`: the model and the nozzle that are set. `first`: false when the files are opened again after such a press.
pub fn said(presets: &[Value], before: &[Here], after: &[Here], models: &[Model], now: (&str, &str), first: bool) -> Said {
    let new: Vec<&Here> = after.iter().filter(|p| !before.contains(p)).collect();
    let missing = missing(presets, &after.iter().map(|p| p[1].clone()).collect::<Vec<_>>());
    let to = if missing.is_empty() || !first { None } else { made_for(presets, models).filter(|t| (t.1.as_str(), t.2.as_str()) != now) };
    let printer = presets.iter().find(|p| p.get("printer_settings_id").is_some()).and_then(|p| p["name"].as_str()).map(str::to_string);
    let who = if new.is_empty() { "They" } else { "The others" };
    let rest = match (&to, missing.len()) {
        (_, 0) => String::new(),
        (Some(t), _) => format!("{who} are for a {} with a {} mm nozzle.", t.1, t.2),
        (None, 1) => format!("What is based on {} was left out: that is not here. Choose the printer it belongs to, then open the file again.", missing[0]),
        (None, _) => format!("What is based on {} was left out: those are not here. Choose the printer they belong to, then open the file again.", and(&missing)),
    };
    let names = new.iter().map(|p| p[1].as_str()).collect::<Vec<_>>().join(", ");
    let button = to.as_ref().map_or(String::new(), |t| printer.as_ref().map_or_else(|| format!("Choose {}", t.1), |p| format!("Use {p}")));
    let (title, text, warn) = if new.is_empty() {
        ("No new preset", if rest.is_empty() { "They were here already, just as they are in the file.".into() } else { rest }, true)
    } else {
        (if new.iter().all(|n| before.iter().any(|b| b[..2] == n[..2])) { "Presets renewed" } else { "Presets added" }, format!("{names}. {rest}").trim_end().to_string(), false)
    };
    let came = new.iter().map(|n| [n[0].clone(), n[1].clone()]).collect();
    Said { title, text, warn, to, button, printer, came }
}

/// For the app (`Lookkit.ask("presets", ...)`), which has its files on the disk:
/// - `{"do": "open", "files": [{"name", "path"}], "out": folder, "plates": folder, "own": folder}` takes them apart: `{"paths": [...]}` for `configs.import`, and
///   `"presets"` for the next question. The files of plates lie in `plates` then; `own` is the program's data folder, `plates` when it is not said. `{"error": sentence}` when it is no such file.
/// - `{"do": "here", "root": folder}`: the person's own presets below user/default, for `before` and `after`.
/// - `{"do": "said", "presets", "before", "after", "models": [[maker, model, [nozzles]]], "now": [model, nozzle], "first": true}`: what is told.
/// - `{"do": "again", "presets", "here", "came"}`: which of `presets` (their places) are taken in the second time; `came` out of `said`.
pub fn ask(q: &Value) -> Value {
    let text = |k: &str| q[k].as_str().unwrap_or("").to_string();
    let list = |v: &Value| serde_json::from_value::<Vec<Here>>(v.clone()).unwrap_or_default();
    match q["do"].as_str() {
        Some("open") => take_apart(q["files"].as_array().map_or(&[], |l| l), &text("out"), &text("plates"), q["own"].as_str()).unwrap_or_else(|e| json!({"error": e})),
        Some("here") => json!(here(std::path::Path::new(&text("root")))),
        Some("again") => json!(again(q["presets"].as_array().map_or(&[], |l| l), &list(&q["here"]), &serde_json::from_value::<Vec<[String; 2]>>(q["came"].clone()).unwrap_or_default())),
        Some("said") => {
            let models = serde_json::from_value::<Vec<Model>>(q["models"].clone()).unwrap_or_default();
            let s = said(q["presets"].as_array().map_or(&[], |l| l), &list(&q["before"]), &list(&q["after"]), &models, (q["now"][0].as_str().unwrap_or(""), q["now"][1].as_str().unwrap_or("")), q["first"] != false);
            json!({"title": s.title, "text": s.text, "warn": s.warn, "to": s.to, "button": s.button, "printer": s.printer, "came": s.came})
        }
        _ => json!({"error": "unknown question"}),
    }
}
fn take_apart(files: &[Value], out: &str, plates: &str, own: Option<&str>) -> Result<Value, String> {
    let mut l = vec![];
    for f in files {
        let name = f["name"].as_str().unwrap_or("The file");
        let path = f["path"].as_str().unwrap_or("");
        if std::fs::metadata(path).map_or(0, |m| m.len()) > MOST as u64 { return Err(format!("{name} is far too large for presets.")) }
        l.push((name.to_string(), std::fs::read(path).map_err(|_| format!("{name} could not be read."))?));
    }
    let plates = format!("{}/", plates.trim_end_matches('/'));
    let own = own.map_or(plates.clone(), |o| format!("{}/", o.trim_end_matches('/'))); let mut found = open(l, &plates, &own)?;
    let written = |to: &std::path::Path, d: &[u8]| std::fs::create_dir_all(to.parent().unwrap_or(to)).and_then(|_| std::fs::write(to, d));
    // without its picture a plate is still a plate
    for (name, data) in &found.plates { let _ = written(std::path::Path::new(&format!("{plates}{name}")), data); }
    for p in &mut found.presets { for (key, ..) in PLATE { if p[key].as_str().is_some_and(|f| !f.is_empty() && !std::path::Path::new(f).is_file()) { p[key] = "".into(); } } }
    let mut paths = vec![];
    for (i, p) in found.presets.iter().enumerate() {
        let path = std::path::Path::new(out).join(format!("preset {i}.json"));
        written(&path, p.to_string().as_bytes()).map_err(|_| "There is no room for the presets on this device.".to_string())?;
        paths.push(path.to_string_lossy().into_owned());
    }
    Ok(json!({"paths": paths, "presets": found.presets}))
}
fn here(root: &std::path::Path) -> Vec<Here> {
    let mut out = vec![];
    for (folder, kind) in [("process", "print"), ("filament", "filament"), ("machine", "printer")] {
        let mut dirs = vec![root.join(folder)];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() { dirs.push(p); continue }
                if p.extension().is_none_or(|x| x != "json") { continue }
                let Ok(t) = std::fs::read_to_string(&p) else { continue };
                let Some(name) = serde_json::from_str::<Value>(&t).ok().and_then(|v| v["name"].as_str().map(str::to_string)).filter(|n| !n.is_empty()) else { continue };
                out.push([kind.to_string(), name, mark(&t)]);
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unzip::tests::zip;

    fn open_(l: Vec<(String, Vec<u8>)>) -> Result<Found, String> { open(l, "/data/plates/", "/data/plates/") }
    fn file(name: &str, v: Value) -> (String, Vec<u8>) { (name.into(), v.to_string().into_bytes()) }
    fn names(f: &Found) -> Vec<&str> { f.presets.iter().map(|p| p["name"].as_str().unwrap()).collect() }
    #[test]
    fn a_printer_with_everything_comes_apart() {
        let packed = zip(&[
            file("bundle_structure.json", json!({"bundle_id": "x", "printer_asset": {"printer/Mine.json": {"bed_custom_texture": "bed/0/texture.svg", "bed_custom_model": "../../etc/passwd"}}})),
            file("process/Fine.json", json!({"name": "Fine", "print_settings_id": "Fine", "inherits": "Good"})),
            file("process/Good.json", json!({"name": "Good", "print_settings_id": "Good", "inherits": "0.20mm Standard"})),
            file("printer/Mine.json", json!({"name": "Mi/ne", "printer_settings_id": "Mine", "inherits": "K1C", "bed_custom_texture": "/home/a/x.png", "bed_custom_model": "C:\\x.stl"})),
            ("bed/0/texture.svg".into(), b"<svg/>".to_vec()),
            ("__MACOSX/printer/._Mine.json".into(), vec![0, 1, 2]),
        ]);
        let f = open_(vec![("Mine.orca_printer".into(), packed.clone())]).unwrap();
        assert_eq!(names(&f), ["Mi/ne", "Good", "Fine"]);
        assert_eq!((f.presets[0]["bed_custom_texture"].as_str(), f.presets[0]["bed_custom_model"].as_str()), (Some("/data/plates/Mi_ne, picture.svg"), Some("")));
        assert_eq!(f.plates, [("Mi_ne, picture.svg".to_string(), b"<svg/>".to_vec())]);
        assert_eq!(missing(&f.presets, &["Mi/ne".into()]), ["0.20mm Standard"]);
        assert!(missing(&f.presets, &["Mi/ne".into(), "Good".into(), "Fine".into()]).is_empty());
        // and the printer they are for is found in the list, by what each says about it
        let brands: Vec<Model> = vec![("Creality".into(), "Creality K1C".into(), vec!["0.4".into(), "0.6".into()])];
        let to = |v: Value| made_for(&[v], &brands).map(|t| format!("{} {} {}", t.0, t.1, t.2));
        assert_eq!(to(json!({"printer_model": "Creality K1C", "printer_variant": "0.6"})).as_deref(), Some("Creality Creality K1C 0.6"));
        assert_eq!(to(json!({"inherits": "0.20mm Standard @Creality K1C 0.4 nozzle"})).as_deref(), Some("Creality Creality K1C 0.4"));
        assert_eq!(to(json!({"compatible_printers": ["X", "Creality K1C 0.6 nozzle"]})).as_deref(), Some("Creality Creality K1C 0.6"));
        assert_eq!((to(json!({"inherits": "0.20mm Standard @BBL A1"})), to(json!({}))), (None, None));
        assert_eq!([and(&[]), and(&["a".into()]), and(&["a".into(), "b".into(), "c".into()])], ["", "a", "a, b and c"]);
        // several of them in one ZIP file, and a single preset beside it
        let f = open_(vec![("all.zip".into(), zip(&[("Mine.orca_printer".into(), packed.clone())])), file("One.json", json!({"name": "One", "filament_settings_id": ["One"], "bed_custom_texture": "/data/plates/mine.png"}))]).unwrap();
        assert_eq!(names(&f), ["Mi/ne", "One", "Good", "Fine"]);
        assert_eq!(f.presets[1]["bed_custom_texture"], "/data/plates/mine.png");
        // every shortened or changed file is an answer, not a stop
        for i in 0..packed.len() { let _ = open_(vec![("x".into(), packed[..i].to_vec())]); let mut p = packed.clone(); p[i] ^= 0xff; let _ = open_(vec![("x".into(), p)]); }
    }
    #[test]
    fn what_is_no_preset_is_said() {
        let e = |name: &str, d: &[u8]| open_(vec![(name.into(), d.to_vec())]).unwrap_err();
        assert_eq!(e("cube.json", b"[1]"), "cube.json is no file with presets.");
        assert_eq!(e("cube.zip", &zip(&[("cube.stl".into(), b"solid".to_vec())])), "There are no presets in cube.zip.");
        assert!(e("cube.zip", b"PK\x03\x04").contains("could not be unpacked"));
        // two that build on each other
        assert_eq!(open_(vec![file("a", json!({"name": "a", "inherits": "b"})), file("b", json!({"name": "b", "inherits": "a"}))]).unwrap().presets.len(), 2);
    }
    #[test]
    fn what_is_told() {
        let h = |k: &str, n: &str, m: &str| [k, n, m].map(String::from);
        let models: Vec<Model> = vec![("Creality".into(), "Creality K1C".into(), vec!["0.4".into()])];
        let l = [json!({"name": "Mine", "printer_settings_id": "Mine", "printer_model": "Creality K1C", "inherits": "Creality K1C 0.4 nozzle"}), json!({"name": "My PLA", "filament_settings_id": ["My PLA"], "inherits": ""})];
        let (none, pla, all) = (vec![], vec![h("filament", "My PLA", "1")], vec![h("filament", "My PLA", "1"), h("printer", "Mine", "1")]);
        // on another printer only the material comes; one press leads to the rest
        let s = said(&l, &none, &pla, &models, ("Bambu Lab A1", "0.4"), true);
        assert_eq!((s.title, s.text.as_str(), s.button.as_str(), s.warn), ("Presets added", "My PLA. The others are for a Creality K1C with a 0.4 mm nozzle.", "Use Mine", false));
        assert_eq!((s.to.map(|t| t.1), s.printer), (Some("Creality K1C".into()), Some("Mine".into())));
        assert_eq!(said(&l[..1], &none, &none, &models, ("Bambu Lab A1", "0.4"), true).text, "They are for a Creality K1C with a 0.4 mm nozzle.");
        // after that press, and when everything was here
        let s = said(&l, &pla, &all, &models, ("Creality K1C", "0.4"), false);
        assert_eq!((s.title, s.text.as_str(), s.to), ("Presets added", "Mine.", None));
        let s = said(&l, &all, &all, &models, ("Creality K1C", "0.4"), true);
        assert_eq!((s.title, s.text.as_str(), s.warn), ("No new preset", "They were here already, just as they are in the file.", true));
        assert_eq!(said(&l, &all, &[h("filament", "My PLA", "2"), h("printer", "Mine", "1")], &models, ("Creality K1C", "0.4"), true).title, "Presets renewed");
        // the second time: the printer that is missing, and the material once more, now that the maker's preset for it is there
        let came = said(&l, &none, &pla, &models, ("Bambu Lab A1", "0.4"), true).came;
        assert_eq!(came, [["filament".to_string(), "My PLA".to_string()]]);
        assert_eq!((again(&l, &pla, &came), again(&l, &pla, &[]), again(&l, &all, &[]), again(&l, &none, &[])), (vec![0, 1], vec![0], vec![], vec![0, 1]));
        assert_eq!(again(&l, &[h("print", "Mine", "1")], &[]), [0, 1], "the same name of another kind");
        assert_eq!(ask(&json!({"do": "again", "presets": l, "here": pla, "came": came})), json!([0, 1]));
        // a printer nobody knows
        assert!(said(&[json!({"name": "a", "inherits": "0.2 @X"})], &none, &none, &models, ("", ""), true).text.starts_with("What is based on 0.2 @X was left out"));
    }
    #[test]
    fn from_the_disk_and_back() {
        let d = std::env::temp_dir().join(format!("preset-files-{}", std::process::id()));
        let at = |n: &str| d.join(n).to_string_lossy().into_owned();
        std::fs::create_dir_all(d.join("user/machine/base")).unwrap();
        std::fs::write(d.join("in.zip"), zip(&[file("bundle_structure.json", json!({"printer_asset": {"printer/M.json": {"bed_custom_texture": "bed/0/texture.png"}}})), file("printer/M.json", json!({"name": "M", "printer_settings_id": "M", "bed_custom_model": at("plates/gone.stl")})), ("bed/0/texture.png".into(), vec![7; 9])])).unwrap();
        let r = ask(&json!({"do": "open", "files": [{"name": "M.orca_printer", "path": at("in.zip")}], "out": at("out"), "plates": at("plates")}));
        let one: Value = serde_json::from_str(&std::fs::read_to_string(r["paths"][0].as_str().unwrap()).unwrap()).unwrap();
        assert_eq!((one["bed_custom_texture"].as_str(), one["bed_custom_model"].as_str()), (Some(at("plates/M, picture.png").as_str()), Some("")));
        assert_eq!(std::fs::read(at("plates/M, picture.png")).unwrap(), [7; 9]);
        std::fs::write(d.join("user/machine/base/M.json"), one.to_string()).unwrap();
        let after = ask(&json!({"do": "here", "root": at("user")}));
        assert_eq!((after.as_array().unwrap().len(), after[0][0].as_str(), after[0][1].as_str()), (1, Some("printer"), Some("M")));
        assert_eq!(ask(&json!({"do": "said", "presets": r["presets"], "before": [], "after": after, "models": [], "now": ["", ""]}))["title"], "Presets added");
        assert_eq!(ask(&json!({"do": "open", "files": [{"name": "x.zip", "path": at("nothing")}], "out": at("out"), "plates": at("plates")}))["error"], "x.zip could not be read.");
        // what somebody chose here before lies in another folder of the program: it stays when the preset is opened again, and only then
        std::fs::create_dir_all(d.join("bed_models")).unwrap(); std::fs::write(d.join("bed_models/mine.stl"), b"solid").unwrap();
        for (own, stays) in [(at(""), true), (at("plates"), false)] {
            std::fs::write(d.join("mine.json"), json!({"name": "Mine", "bed_custom_model": at("bed_models/mine.stl")}).to_string()).unwrap();
            let r = ask(&json!({"do": "open", "files": [{"name": "mine.json", "path": at("mine.json")}], "out": at("out"), "plates": at("plates"), "own": own}));
            assert_eq!(r["presets"][0]["bed_custom_model"].as_str() == Some(&at("bed_models/mine.stl")), stays);
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}
