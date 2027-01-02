//! "Useful objects": the shelf of things to print. Each one is a folder `objects/<id>` with `entry.json`, the model as
//! it is printed (`model.stl` or `model.3mf`), a picture and, for the design tool, `design.json`.
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

/// The groups in the order they are shown.
pub const GROUPS: [(&str, &str); 8] = [
    ("maker", "Make your own"),
    ("home", "Home"),
    ("kitchen", "Kitchen and bath"),
    ("desk", "Desk and cables"),
    ("workshop", "Workshop"),
    ("garden", "Garden"),
    ("printer", "For the printer"),
    ("blocks", "Building blocks"),
];

/// No entry is larger than this.
const MOST_BYTES: u64 = 16 * 1024;
const MOST_OBJECTS: usize = 500;

fn plain(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// An entry as it is used, or nothing for one that is not whole.
fn sound(e: &Value) -> bool {
    e["id"].as_str().is_some_and(plain)
        && ["name", "line"].iter().all(|k| e[*k].as_str().is_some_and(|s| !s.is_empty()))
        && GROUPS.iter().any(|g| e["group"].as_str() == Some(g.0))
}

/// The makers: things made from a picture, a text or a few numbers (`makers/index.json`, the same list as in src/makers), with their pictures.
fn makers(resources: &Path) -> Vec<Value> {
    let dir = resources.join("makers");
    let list = fs::read(dir.join("index.json")).ok().and_then(|d| serde_json::from_slice::<Vec<Value>>(&d).ok()).unwrap_or_default();
    list.into_iter().filter(Value::is_object).enumerate().map(|(i, mut e)| {
        e["group"] = json!("maker");
        e["maker"] = json!(true);
        e["order"] = json!(i);
        e["picture"] = json!(Some(dir.join(format!("{}.png", e["id"].as_str().unwrap_or("")))).filter(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned()));
        e
    }).filter(sound).collect()
}

/// Reads the makers and the entries under `resources`/objects, with the paths of their files.
pub fn read(resources: &Path) -> Vec<Value> {
    let mut found = makers(resources);
    for dir in fs::read_dir(resources.join("objects")).into_iter().flatten().flatten().take(MOST_OBJECTS) {
        let dir = dir.path();
        let file = dir.join("entry.json");
        if !fs::metadata(&file).is_ok_and(|m| m.len() <= MOST_BYTES) {
            continue;
        }
        let Some(mut e) = fs::read(&file).ok().and_then(|d| serde_json::from_slice::<Value>(&d).ok()) else { continue };
        if !sound(&e) || dir.file_name().and_then(|n| n.to_str()) != e["id"].as_str() {
            continue;
        }
        let has = |name: &str| Some(dir.join(name)).filter(|p| p.is_file()).map(|p| p.to_string_lossy().into_owned());
        let Some(model) = has("model.stl").or_else(|| has("model.3mf")) else { continue };
        e["model"] = json!(model);
        e["picture"] = json!(has("picture.png"));
        e["design"] = json!(has("design.json"));
        found.push(e);
    }
    found
}

/// Every word of the search is found in the name, the line, the group or the words of the entry.
fn matches(e: &Value, search: &str) -> bool {
    let mut text = String::new();
    for k in ["name", "line", "group"] {
        text.push_str(e[k].as_str().unwrap_or(""));
        text.push(' ');
    }
    for w in e["words"].as_array().into_iter().flatten() {
        text.push_str(w.as_str().unwrap_or(""));
        text.push(' ');
    }
    let text = text.to_lowercase();
    search.to_lowercase().split_whitespace().all(|w| text.contains(w))
}

/// The shelf: the groups that hold something, and the objects of `group` (all without one) that match `search`,
/// in the order of the groups, then of their `order`, then of their names.
pub fn shelf(mut entries: Vec<Value>, group: &str, search: &str) -> Value {
    entries.retain(sound);
    let rank = |e: &Value| {
        let g = GROUPS.iter().position(|g| e["group"].as_str() == Some(g.0)).unwrap_or(GROUPS.len());
        (g, e["order"].as_i64().unwrap_or(1000), e["name"].as_str().unwrap_or("").to_string())
    };
    entries.sort_by_cached_key(rank);
    let groups: Vec<Value> = GROUPS
        .iter()
        .filter_map(|(id, name)| {
            let n = entries.iter().filter(|e| e["group"].as_str() == Some(id)).count();
            (n > 0).then(|| json!({"id": id, "name": name, "count": n}))
        })
        .collect();
    let all = entries.len();
    entries.retain(|e| (group.is_empty() || e["group"].as_str() == Some(group)) && matches(e, search));
    json!({"groups": groups, "all": all, "objects": entries})
}

/// The shelf with what is the person's own: makers they made (`own`, as the engine lists them), the things they marked (`favorites`) and the ones
/// they used last (`recent`, the latest first). The two last have a group of their own once there is something in them.
pub fn gallery(mut entries: Vec<Value>, q: &Value) -> Value {
    let ids = |k: &str| q[k].as_array().into_iter().flatten().filter_map(Value::as_str).take(MOST_OBJECTS).collect::<Vec<_>>();
    let (favorites, recent) = (ids("favorites"), ids("recent"));
    for (i, m) in q["own"].as_array().into_iter().flatten().filter(|m| m["own"] == true).take(MOST_OBJECTS).enumerate() {
        entries.push(json!({ "id": m["id"], "name": m["name"], "line": m["line"], "words": m["words"], "group": "maker", "maker": true, "own": true, "order": i as i64 - 1000, "picture": m["picture"].as_str() }));
    }
    for e in &mut entries {
        let id = e["id"].as_str().unwrap_or("").to_string();
        if favorites.contains(&id.as_str()) { e["favorite"] = json!(true) }
    }
    let (group, search) = (q["group"].as_str().unwrap_or(""), q["search"].as_str().unwrap_or(""));
    let mine: &[&str] = match group { "favorites" => &favorites, "recent" => &recent, _ => &[] };
    let picked = matches!(group, "favorites" | "recent");
    let mut shown = shelf(entries.clone(), if picked { "" } else { group }, search);
    if picked {
        let list = shown["objects"].as_array_mut().unwrap();
        list.retain(|e| e["id"].as_str().is_some_and(|id| mine.contains(&id)));
        if group == "recent" { list.sort_by_key(|e| recent.iter().position(|id| e["id"].as_str() == Some(id))) }
    }
    let there = |ids: &[&str]| entries.iter().filter(|e| sound(e) && e["id"].as_str().is_some_and(|id| ids.contains(&id))).count();
    let groups = shown["groups"].as_array_mut().unwrap();
    for (i, (id, name, n)) in [("favorites", "Favorites", there(&favorites)), ("recent", "Last used", there(&recent))].into_iter().filter(|g| g.2 > 0).enumerate() {
        groups.insert(i, json!({ "id": id, "name": name, "count": n }));
    }
    shown
}

/// What the design tool builds an object from with other values than it has: `{"about": {"path", "sizes", "texts"},
/// "changed"}`, or why the values will not do. `q`: id, resources, sizes: {name: number}, texts: {step: words}.
pub fn make(q: &Value) -> Value {
    let id = q["id"].as_str().unwrap_or("");
    let entries = read(Path::new(q["resources"].as_str().unwrap_or("")));
    let Some(e) = entries.iter().find(|e| e["id"].as_str() == Some(id)) else { return json!({"error": "no such object"}) };
    let Some(design) = e["design"].as_str() else { return json!({"error": "this object has no design"}) };
    let (mut sizes, mut texts, mut changed) = (Map::new(), Map::new(), false);
    for s in e["sizes"].as_array().into_iter().flatten() {
        let (Some(name), Some(value)) = (s["name"].as_str(), s["value"].as_f64()) else { continue };
        let given = q["sizes"][name].as_f64().unwrap_or(value);
        let (low, high) = (s["min"].as_f64().unwrap_or(value), s["max"].as_f64().unwrap_or(value));
        if !(low..=high).contains(&given) {
            return json!({"error": format!("{}: from {low} to {high}", s["label"].as_str().unwrap_or(name))});
        }
        changed |= (given - value).abs() > 1e-9;
        sizes.insert(name.into(), json!(given));
    }
    for t in e["texts"].as_array().into_iter().flatten() {
        let (Some(step), Some(value)) = (t["step"].as_u64(), t["value"].as_str()) else { continue };
        let given = q["texts"][step.to_string()].as_str().unwrap_or(value).trim();
        let most = t["max"].as_u64().unwrap_or(32) as usize;
        if given.is_empty() || given.chars().count() > most || given.chars().any(char::is_control) {
            return json!({"error": format!("{}: 1 to {most} letters", t["label"].as_str().unwrap_or("Text"))});
        }
        changed |= given != value;
        // (the same words can stand in several places)
        for step in t["also"].as_array().into_iter().flatten().filter_map(Value::as_u64).chain([step]) { texts.insert(step.to_string(), json!(given)); }
    }
    json!({"about": {"path": design, "sizes": sizes, "texts": texts}, "changed": changed})
}

/// The commands that put an object on a free plate, with its settings on the object alone, so that nothing of the
/// person's presets changes. `q`: id, resources, folder (for the copy that carries the name), objects (on the project).
pub fn place(q: &Value) -> Value {
    let id = q["id"].as_str().unwrap_or("");
    let entries = read(Path::new(q["resources"].as_str().unwrap_or("")));
    let Some(e) = entries.iter().find(|e| e["id"].as_str() == Some(id)) else { return json!({"error": "no such object"}) };
    // a model made with other sizes takes the place of the one that comes with it
    let model = Path::new(q["model"].as_str().unwrap_or_else(|| e["model"].as_str().unwrap_or("")));
    let name: String = e["name"].as_str().unwrap_or(id).chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let file = Path::new(q["folder"].as_str().unwrap_or("")).join(name).with_extension(model.extension().unwrap_or_default());
    if let Err(err) = fs::copy(model, &file) {
        return json!({"error": err.to_string()});
    }
    let objects = q["objects"].as_u64().unwrap_or(0);
    let mut commands = Vec::new();
    if objects > 0 {
        commands.push(json!(["plate.add", {}]));
    }
    commands.push(json!(["project.load", {"paths": [file.to_string_lossy()]}]));
    commands.push(json!(["object.rename", {"obj": objects, "name": e["name"]}]));
    let empty = Map::new();
    for (key, value) in e["settings"].as_object().unwrap_or(&empty) {
        commands.push(json!(["objconfig.set", {"obj": objects, "key": key, "value": value}]));
    }
    json!({ "commands": commands })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, group: &str, name: &str, order: i64) -> Value {
        json!({"id": id, "group": group, "name": name, "line": "A thing", "order": order, "words": ["tray"]})
    }

    #[test]
    fn grouped_sorted_and_searched() {
        let all = vec![entry("b", "blocks", "Box", 2), entry("a", "home", "Hook", 1), entry("c", "blocks", "Knob", 1), entry("x", "nowhere", "Lost", 1)];
        let r = shelf(all.clone(), "", "");
        let ids: Vec<&str> = r["objects"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["a", "c", "b"]);
        assert_eq!(r["all"], 3);
        assert_eq!(r["groups"].as_array().unwrap().len(), 2);
        assert_eq!(shelf(all.clone(), "blocks", "BOX tray")["objects"].as_array().unwrap().len(), 1);
        assert_eq!(shelf(all, "home", "box")["objects"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn read_and_placed() {
        let dir = std::env::temp_dir().join(format!("shelf-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let put = |id: &str, e: &str, model: bool| {
            let d = dir.join("objects").join(id);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("entry.json"), e).unwrap();
            if model {
                fs::write(d.join("model.stl"), b"solid").unwrap();
            }
        };
        let mut good = entry("box", "blocks", "Box: 1/2", 1);
        good["settings"] = json!({"wall_loops": "3"});
        put("box", &good.to_string(), true);
        put("broken", "{", true);
        put("no_model", &entry("no_model", "home", "N", 1).to_string(), false);
        put("wrong", &entry("other", "home", "N", 1).to_string(), true);
        put("huge", &" ".repeat(20_000), true);
        assert_eq!(read(&dir).len(), 1);
        assert_eq!(read(&dir).len(), 1);
        let q = json!({"id": "box", "resources": dir, "folder": dir, "objects": 2});
        let c = place(&q)["commands"].clone();
        assert_eq!(c[0][0], "plate.add");
        assert_eq!(c[2], json!(["object.rename", {"obj": 2, "name": "Box: 1/2"}]));
        assert_eq!(c[3], json!(["objconfig.set", {"obj": 2, "key": "wall_loops", "value": "3"}]));
        assert!(dir.join("Box_ 1_2.stl").is_file());
        assert!(place(&json!({"id": "../box", "resources": dir}))["error"].is_string());
        let mut sized = entry("tag", "home", "Tag", 1);
        sized["sizes"] = json!([{"name": "width", "label": "Width", "value": 60, "min": 20, "max": 100}]);
        sized["texts"] = json!([{"step": 3, "label": "Text", "value": "KEYS", "max": 8}]);
        put("tag", &sized.to_string(), true);
        fs::write(dir.join("objects/tag/design.json"), b"{}").unwrap();
        let ask = |sizes: Value, texts: Value| make(&json!({"id": "tag", "resources": dir, "sizes": sizes, "texts": texts}));
        assert_eq!(ask(json!({}), json!({}))["changed"], false);
        let r = ask(json!({"width": 80}), json!({"3": "HOME"}));
        assert_eq!((r["changed"].clone(), r["about"]["sizes"]["width"].clone(), r["about"]["texts"]["3"].clone()), (json!(true), json!(80.0), json!("HOME")));
        sized["texts"][0]["also"] = json!([5, 9]);
        put("tag", &sized.to_string(), true);
        assert_eq!(ask(json!({}), json!({"3": "HOME"}))["about"]["texts"], json!({"3": "HOME", "5": "HOME", "9": "HOME"}));
        for (s, t) in [(json!({"width": 101}), json!({})), (json!({"width": 19.9}), json!({})), (json!({}), json!({"3": ""})), (json!({}), json!({"3": "much too long"}))] {
            assert!(ask(s, t)["error"].is_string());
        }
        // the makers come first, and one that is not whole is left out
        fs::create_dir_all(dir.join("makers")).unwrap();
        fs::write(dir.join("makers/index.json"), r#"[{"id":"litho","name":"Lithophane","line":"A photo","words":["photo"]},{"id":"Bad Id","name":"x","line":"y"},7]"#).unwrap();
        fs::write(dir.join("makers/litho.png"), b"png").unwrap();
        let s = shelf(read(&dir), "", "");
        assert_eq!((s["objects"][0]["id"].as_str(), s["objects"][0]["maker"].as_bool(), s["groups"][0]["name"].as_str(), s["groups"][0]["count"].as_u64()), (Some("litho"), Some(true), Some("Make your own"), Some(1)));
        assert!(s["objects"][0]["picture"].as_str().unwrap().ends_with("litho.png"));
        assert_eq!(shelf(read(&dir), "", "photo")["objects"].as_array().unwrap().len(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
