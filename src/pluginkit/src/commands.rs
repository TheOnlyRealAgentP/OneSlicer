//! The commands of the app: a name and a JSON object in, a JSON value or a sentence about what went wrong out.
//! PluginMaker.cpp passes them on as "maker.<name>"; those that need Python have a part there too.

use crate::api::{Api, help};
use crate::guard::{self, Why};
use crate::store::Store;
use crate::{check, color, diff, edit, explain, header, knobs, output, package, reach, session, suggest, templates};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{RwLock, RwLockReadGuard};
use std::time::Duration;

struct Context {
    store: Option<Store>,
    api: Api,
}

static CONTEXT: RwLock<Option<Context>> = RwLock::new(None);

fn context() -> RwLockReadGuard<'static, Option<Context>> {
    CONTEXT.read().unwrap_or_else(|e| e.into_inner())
}

fn change(f: impl FnOnce(&mut Context)) {
    f(CONTEXT.write().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(|| Context { store: None, api: Api::default() }))
}

fn with_api<T>(f: impl FnOnce(&Api) -> T) -> T {
    match context().as_ref() { Some(c) => f(&c.api), None => f(&Api::default()) }
}

fn store<T>(f: impl FnOnce(&Store) -> Result<T, String>) -> Result<T, String> {
    f(context().as_ref().and_then(|c| c.store.as_ref()).ok_or("The app is still starting.")?)
}

struct Args<'a>(&'a Value);

impl<'a> Args<'a> {
    fn text(&self, k: &str) -> Result<&'a str, String> {
        self.0[k].as_str().ok_or_else(|| format!("“{k}” is missing"))
    }
    fn maybe(&self, k: &str) -> &'a str {
        self.0[k].as_str().unwrap_or("")
    }
    fn number(&self, k: &str) -> Result<u64, String> {
        self.0[k].as_u64().ok_or_else(|| format!("“{k}” is missing"))
    }
    fn size(&self, k: &str) -> usize {
        self.0[k].as_u64().unwrap_or(0) as usize
    }
    fn yes(&self, k: &str) -> bool {
        self.0[k] == true
    }
}

fn spans(text: &str) -> Value {
    color::flat(text, &color::spans(text, crate::parse(text).tokens())).into()
}

fn session_state(id: &str) -> Result<Value, String> {
    session::with(id, |s| json!({"text": s.text, "from": s.sel.0, "to": s.sel.1, "can_undo": s.can_undo(), "can_redo": s.can_redo(), "spans": spans(&s.text)})).ok_or_else(|| "This plugin is not open.".into())
}

fn header_json(text: &str) -> Value {
    let h = header::read(text);
    json!({"found": h.found, "name": h.name, "description": h.description, "author": h.author, "version": h.version, "kind": h.kind, "icon": h.icon, "dependencies": h.dependencies})
}

fn knobs_json(text: &str) -> Value {
    Value::Array(knobs::find(text).into_iter().map(|k| {
        let (kind, value) = match k.value {
            knobs::Value::Whole(i) => ("whole", json!(i)),
            knobs::Value::Number(f) => ("number", json!(f)),
            knobs::Value::Text(t) => ("text", json!(t)),
            knobs::Value::Switch(b) => ("switch", json!(b)),
        };
        json!({"name": k.name, "kind": kind, "value": value, "note": k.note, "min": k.range.map(|r| r.0), "max": k.range.map(|r| r.1), "choices": k.choices})
    }).collect())
}

fn python_error(a: &Value) -> Option<check::Python> {
    let p = a.get("python")?;
    Some(check::Python { line: p["line"].as_u64()? as usize, col: p["col"].as_u64().unwrap_or(1) as usize, message: p["message"].as_str().unwrap_or("").into() })
}

fn read_file(path: &str) -> Result<Vec<u8>, String> {
    let n = std::fs::metadata(path).map_err(|_| "The file is not there.".to_string())?.len();
    if n > package::MOST_PACKED {
        return Err(format!("The file is too large for a plugin (more than {} MB).", package::MOST_PACKED >> 20));
    }
    std::fs::read(path).map_err(|e| format!("The file cannot be read ({e})."))
}

/// Everything about a plugin file that somebody wants to install.
fn inspect(path: &str, name: &str) -> Result<Value, String> {
    let bytes = read_file(path)?;
    let name = if name.is_empty() { Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("") } else { name };
    let mut p = package::inspect(name, &bytes)?;
    if !p.wheel {
        p.stem = store(|s| Ok(s.stem_for_others(&p.stem))).unwrap_or(p.stem);
    }
    let files: Vec<String> = if p.wheel { package::Zip::open(&bytes)?.entries.iter().map(|e| e.name.clone()).collect() } else { Vec::new() };
    let r = with_api(|api| reach::reach(&p.sources, &p.dependencies, &files, api));
    let first = p.sources.first().map(|s| s.1.clone()).unwrap_or_default();
    Ok(json!({"name": p.name, "author": p.author, "version": p.version, "description": p.description, "icon": p.icon, "wheel": p.wheel, "files": p.files, "size": p.size, "stem": p.stem,
              "key": crate::files::plugin_key(&p.stem), "dependencies": p.dependencies, "reach": r.to_json(), "sha256": crate::files::sha256(&bytes), "text": if p.wheel { Value::Null } else { first.into() }}))
}

/// Puts a plugin file under a safe name into a folder of its own, from where the slicer installs it.
fn prepare(path: &str, name: &str, folder: &Path) -> Result<Value, String> {
    let bytes = read_file(path)?;
    let name = if name.is_empty() { Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("") } else { name };
    let mut p = package::inspect(name, &bytes)?;
    if !p.wheel {
        p.stem = store(|s| Ok(s.stem_for_others(&p.stem))).unwrap_or(p.stem);
    }
    let file = folder.join(format!("{}.{}", p.stem, if p.wheel { "whl" } else { "py" }));
    let out = if p.wheel { bytes } else { p.sources[0].1.clone().into_bytes() };
    crate::files::write(&file, &out)?;
    Ok(json!({"path": file, "key": crate::files::plugin_key(&p.stem), "name": p.name}))
}

/// May this installed plugin be turned on? `{"allow": true}`, or what has to be asked first, or a reason why not.
/// `ready`: all packages it needs are there, the installer does not have to run.
fn gate(a: &Args) -> Result<Value, String> {
    let (key, path) = (a.text("key")?, a.text("path")?);
    let needs: Vec<String> = a.0["needs"].as_array().map(|n| n.iter().filter_map(|x| x.as_str().map(Into::into)).collect()).unwrap_or_default();
    // the last time a package was not found although everything seemed to be there: the installer looks again
    let ready = needs.is_empty() || (!a.maybe("error").contains("ModuleNotFoundError") && !a.maybe("packages").is_empty() && crate::needs::missing(Path::new(a.maybe("packages")), &needs).is_empty());
    let file = Path::new(path);
    if file.extension().is_some_and(|e| e == "py") && let Some(why) = package::cannot_load(&file.file_stem().unwrap_or_default().to_string_lossy()) {
        return Err(why);
    }
    let known = store(|s| Ok(s.trusted(key)))?;
    if known == "yes" {
        return Ok(json!({"allow": true, "ready": ready}));
    }
    let mut v = inspect(path, "")?;
    v["ready"] = ready.into();
    v["key"] = key.into();
    v["changed"] = (known == "changed").into();
    Ok(v)
}

/// All installed plugins as their files say it. The slicer adds how they are right now.
fn shelf() -> Result<Value, String> {
    type Seen = std::collections::HashMap<PathBuf, ((u64, Option<std::time::SystemTime>), Value)>;
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let old = seen.take().unwrap_or_default();
    let mut new = Seen::new();
    let mut rows = Vec::new();
    for i in store(|s| Ok(s.installed()))? {
        let stamp = std::fs::metadata(&i.file).map_or((0, None), |m| (m.len(), m.modified().ok()));
        // looking through a large package takes a moment: only when the file changed
        let mut row = match old.get(&i.file) {
            Some((s, v)) if *s == stamp => v.clone(),
            _ => {
                let mut v = inspect(&i.file.to_string_lossy(), "").unwrap_or_else(|why| json!({"broken": why, "name": i.file.file_stem().unwrap_or_default().to_string_lossy()}));
                v["text"].take();
                v
            }
        };
        new.insert(i.file.clone(), (stamp, row.clone()));
        row["key"] = i.key.clone().into();
        row["file"] = i.file.to_string_lossy().into();
        row["mine"] = store(|s| Ok(s.has(&i.key)))?.into();
        row["trusted"] = store(|s| Ok(s.trusts(&i.key, row["sha256"].as_str())))?.into();
        rows.push(row);
    }
    *seen = Some(new);
    rows.sort_by_key(|r| r["name"].as_str().unwrap_or("").to_lowercase());
    Ok(rows.into())
}

fn guard() -> Result<&'static guard::Guard, String> {
    guard::the().ok_or_else(|| "The app is still starting.".into())
}

pub fn call(cmd: &str, args: &Value) -> Result<Value, String> {
    let a = Args(args);
    Ok(match cmd {
        // ---- start
        "init" => {
            let data = PathBuf::from(a.text("data")?);
            let s = Store::new(&data);
            let off = s.before_start(a.maybe("why"), a.number("ended").unwrap_or(0));
            if let Some(g) = guard::the() {
                g.keep_marks(&s.marks()).map_err(|e| e.to_string())?;
            }
            if let Some(l) = args["log"].as_str() {
                output::log_to(Path::new(l));
            }
            change(|c| c.store = Some(s));
            json!({"off": off})
        }
        "api_set" => {
            let api = Api::from_json(args);
            let n = api.items().count();
            change(|c| c.api = api);
            n.into()
        }

        // ---- the text
        "color" => spans(a.text("text")?),
        "check" => {
            let t = a.text("text")?;
            with_api(|api| json!({"problems": check::to_json(t, &check::check(t, api, python_error(args).as_ref())), "outline": check::outline(t), "kinds": check::kinds(t, api)}))
        }
        "suggest" => with_api(|api| Ok::<_, String>(suggest::to_json(a.text("text")?, a.size("at"), api)))?,
        "key" => edit::key(a.text("text")?, a.text("key")?, (a.size("from"), a.size("to"))).map_or(Value::Null, |e| e.to_json()),
        "typed" => edit::typed(a.text("old")?, (a.size("from"), a.size("to")), a.text("new")?, a.size("cursor")).map_or(Value::Null, |e| e.to_json()),
        "find" => session::find(a.text("text")?, a.text("what")?, a.yes("exact")).into(),
        "header" => header_json(a.text("text")?),
        "set_header" => {
            let (t, k, v) = (a.text("text")?, a.text("key")?, a.text("value")?);
            json!({"text": if k == "name" { templates::rename(t, v) } else { header::set(t, k, v) }})
        }
        "knobs" => knobs_json(a.text("text")?),
        "set_knob" => json!({"text": knobs::set(a.text("text")?, a.text("name")?, a.text("value")?)?}),
        "help" => with_api(|api| help(api, a.maybe("words"))),
        "explain" => explain::explain(a.text("text")?, a.maybe("file")).to_json(a.maybe("name")),

        // ---- an open file
        "edit_open" => {
            let id = a.text("id")?;
            let o = store(|s| s.open(id))?;
            // what was typed before a crash comes first; the saved text is one step back
            session::open(id, o["text"].as_str().unwrap_or(""));
            if let Some(d) = o["draft"].as_str() {
                session::with(id, |s| s.change(d, (0, 0), 0));
            }
            let mut v = session_state(id)?;
            v["saved"] = o["text"].clone();
            v["had_draft"] = o["draft"].is_string().into();
            v["info"] = o["info"].clone();
            v["file"] = o["file"].clone();
            v
        }
        "edit_change" => {
            let (id, t) = (a.text("id")?, a.text("text")?);
            session::with(id, |s| { s.change(t, (a.size("from"), a.size("to")), a.number("ms").unwrap_or_else(|_| crate::files::now_ms())); json!({"can_undo": s.can_undo(), "can_redo": s.can_redo(), "spans": spans(&s.text)}) }).ok_or("This plugin is not open.")?
        }
        "edit_undo" | "edit_redo" => {
            let id = a.text("id")?;
            session::with(id, |s| if cmd == "edit_undo" { s.undo() } else { s.redo() });
            session_state(id)?
        }
        "edit_close" => {
            session::close(a.text("id")?);
            Value::Null
        }

        // ---- own plugins
        "templates" => templates::list(),
        "make" => {
            let id = a.text("template")?;
            let wanted = header::read(&templates::make(id, a.maybe("name"), "")?).name;
            let t = templates::make(id, &store(|s| Ok(s.free_name(&wanted)))?, a.maybe("author"))?;
            json!({"id": store(|s| s.create(&t, &format!("template:{}", a.maybe("template"))))?})
        }
        "create" => json!({"id": store(|s| s.create(a.text("text")?, a.maybe("from")))?}),
        "list" => store(|s| Ok(s.list()))?,
        "open" => store(|s| s.open(a.text("id")?))?,
        "save" => json!({"version": store(|s| s.save(a.text("id")?, a.text("text")?, a.maybe("note")))?}),
        "draft" => store(|s| s.draft(a.text("id")?, a.text("text")?)).map(|()| Value::Null)?,
        "versions" => store(|s| s.versions(a.text("id")?))?,
        "version" => json!({"text": store(|s| s.version_text(a.text("id")?, a.number("n")?))?}),
        "restore" => json!({"text": store(|s| s.restore(a.text("id")?, a.number("n")?, args["unsaved"].as_str()))?}),
        "mark" => store(|s| s.mark(a.text("id")?, a.number("n")?, args["note"].as_str(), args["keep"].as_bool())).map(|()| Value::Null)?,
        "copy" => json!({"id": store(|s| {
            let id = a.text("id")?;
            let t = s.text(id)?;
            let name = header::read(&t).name;
            s.create(&templates::rename(&t, &s.free_name(&format!("{} (copy)", if name.is_empty() { id } else { &name }))), &format!("copy:{id}"))
        })?}),
        "delete" => json!({"trash": store(|s| s.delete(a.text("id")?))?}),
        "undelete" => json!({"id": store(|s| s.undelete(a.text("trash")?))?}),
        "export" => {
            let t = store(|s| s.text(a.text("id")?))?;
            let h = header::read(&t);
            if h.name.is_empty() {
                return Err("The plugin needs a name before it can be given to others.".into());
            }
            crate::files::write(Path::new(a.text("path")?), t.as_bytes())?;
            Value::Null
        }
        "import" => {
            let b = read_file(a.text("path")?)?;
            let name = a.maybe("name");
            let name = if name.is_empty() { a.text("path")? } else { name };
            if name.to_lowercase().ends_with(".whl") {
                return Err("This is a package with several files. It can be installed, but not be changed here.".into());
            }
            let t = package::plugin_text(&b)?;
            json!({"id": store(|s| s.create(&t, &format!("file:{}", Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or(""))))?})
        }

        // ---- plugin files and who may run
        "inspect" => inspect(a.text("path")?, a.maybe("name"))?,
        "reach" => {
            let t = a.text("text")?;
            let h = header::read(t);
            with_api(|api| reach::reach(&[("plugin.py".into(), t.into())], &h.dependencies, &[], api)).to_json()
        }
        "prepare" => prepare(a.text("path")?, a.maybe("name"), &PathBuf::from(a.text("folder")?))?,
        "install_file" => json!({"path": store(|s| s.file_to_install(a.text("id")?))?, "key": crate::files::plugin_key(a.text("id")?)}),
        "gate" => gate(&a)?,
        "shelf" => shelf()?,
        "is_mine" => store(|s| Ok(s.has(a.text("key")?)))?.into(),
        "trusted" => store(|s| Ok(s.trusted(a.text("key")?)))?.into(),
        "trust" => store(|s| s.trust(a.text("key")?, a.yes("own"))).map(|()| Value::Null)?,
        "notes" => store(|s| Ok(s.notes()))?,
        "note_add" => store(|s| { s.add_note(a.text("kind")?, a.maybe("plugin"), a.text("title")?, a.maybe("text")); Ok(Value::Null) })?,
        "note_done" => store(|s| { s.drop_note(a.number("id")?); Ok(Value::Null) })?,

        // ---- post-processing scripts of the settings
        "script_trusted" => store(|s| Ok(crate::scripts::trusted(&s.scripts(), a.text("text")?)))?.into(),
        "script_trust" => store(|s| crate::scripts::trust(&s.scripts(), a.text("text")?, a.yes("yes"))).map(|()| Value::Null)?,
        "script_run" => {
            let command = a.text("command")?;
            let r = crate::scripts::run(guard::the(), command, a.text("file")?, args["env"].as_object().unwrap_or(&Default::default()), guard::Lane::from(a.size("lane") as i32), a.number("thread")?);
            crate::scripts::to_json(r, command)?
        }

        // ---- running plugins
        "running" => guard()?.running(),
        "keep" => { guard()?.keep(a.number("id")?); Value::Null }
        "stop" => guard()?.stop(a.number("id")?, Why::Asked).into(),
        "stop_plugin" => guard()?.stop_plugin(a.text("key")?).into(),
        "cancel_slicing" => { guard()?.cancel_slicing(); Value::Null }
        "limits" => {
            // for tests: milliseconds; what is not given stays
            let g = guard()?;
            let mut l = g.limits();
            let ms = |k: &str, d: Duration| args[k].as_u64().map_or(d, Duration::from_millis);
            l.show = ms("show", l.show);
            for (i, k) in ["engine", "slicing", "loading", "other"].iter().enumerate() {
                l.ask[i] = ms(k, l.ask[i]);
            }
            l.grace = ms("grace", l.grace);
            l.stuck = ms("stuck", l.stuck);
            g.set_limits(l);
            if let Some(m) = args["memory"].as_u64() {
                guard::set_memory(m as usize, 0);
            }
            Value::Null
        }
        "memory" => guard::memory(),
        "output" => output::with(|o| o.since(a.maybe("plugin"), a.number("since").unwrap_or(0))),
        "output_clear" => { output::with(|o| o.clear(a.maybe("plugin"))); Value::Null }
        "diff" => diff::compare_files(Path::new(a.text("old")?), Path::new(a.text("new")?))?.to_json(),
        _ => return Err(format!("unknown command {cmd}")),
    })
}

/// All names, for the list in PluginMaker.cpp.
pub const NAMES: [&str; 60] = [
    "init", "api_set", "color", "check", "suggest", "key", "typed", "find", "header", "set_header", "knobs", "set_knob", "help", "explain", "edit_open",
    "edit_change", "edit_undo", "edit_redo", "edit_close", "templates", "make", "create", "list", "open", "save", "draft", "versions", "version", "restore", "mark",
    "copy", "delete", "undelete", "export", "import", "inspect", "reach", "prepare", "install_file", "gate", "shelf", "is_mine", "trusted", "trust", "notes", "note_add", "note_done", "script_trusted", "script_trust", "script_run",
    "running", "keep", "stop", "stop_plugin", "cancel_slicing", "limits", "memory", "output", "output_clear", "diff",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_at_work() {
        let d = crate::files::temp("commands");
        let c = |n: &str, a: Value| call(n, &a);
        assert!(c("nothing", json!({})).is_err());
        c("init", json!({"data": d})).unwrap();
        let n = c("api_set", serde_json::from_str(include_str!("../tests/data/api.json")).unwrap()).unwrap();
        assert!(n.as_u64().unwrap() > 40);
        let id = c("make", json!({"template": "pause", "name": "Magnet", "author": "Kim"})).unwrap()["id"].as_str().unwrap().to_string();
        assert_eq!(id, "Magnet");
        // the same template again: another name, so both can be on
        let two: Vec<String> = (0..2).map(|_| {
            let id = c("make", json!({"template": "pause"})).unwrap()["id"].as_str().unwrap().to_string();
            let t = c("open", json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string();
            c("delete", json!({"id": if id.ends_with("_2") { id.clone() } else { "nothing".into() }})).ok();
            t
        }).collect();
        assert!(two[0].contains("return \"Pause at a height\"") && two[1].contains("return \"Pause at a height 2\"") && two[1].contains("name = \"Pause at a height 2\""));
        c("delete", json!({"id": "Pause_at_a_height"})).unwrap();
        let o = c("edit_open", json!({"id": id})).unwrap();
        let t = o["text"].as_str().unwrap().to_string();
        assert!(o["spans"].as_array().unwrap().len() > 100 && o["can_undo"] == false);
        // a value in the form, a letter in the text, back again
        let k = c("knobs", json!({"text": t})).unwrap();
        assert_eq!((k[0]["name"].as_str(), k[0]["max"].as_f64()), (Some("HEIGHT_MM"), Some(500.0)));
        let t2 = c("set_knob", json!({"text": t, "name": "HEIGHT_MM", "value": "25"})).unwrap()["text"].as_str().unwrap().to_string();
        assert!(c("edit_change", json!({"id": id, "text": t2, "from": 1, "to": 1})).unwrap()["can_undo"] == true);
        assert_eq!(c("edit_undo", json!({"id": id})).unwrap()["text"], t.as_str());
        assert_eq!(c("edit_redo", json!({"id": id})).unwrap()["text"], t2.as_str());
        c("draft", json!({"id": id, "text": t2})).unwrap();
        // the app is gone and comes back: the typed text is there, the saved one is one step back
        c("edit_close", json!({"id": id})).unwrap();
        let o = c("edit_open", json!({"id": id})).unwrap();
        assert!(o["had_draft"] == true && o["text"] == t2.as_str() && o["saved"] == t.as_str());
        assert_eq!(c("edit_undo", json!({"id": id})).unwrap()["text"], t.as_str());
        assert_eq!(c("save", json!({"id": id, "text": t2})).unwrap()["version"], 2);
        let copy = c("copy", json!({"id": id})).unwrap()["id"].as_str().unwrap().to_string();
        let ct = c("open", json!({"id": copy})).unwrap()["text"].as_str().unwrap().to_string();
        assert!(ct.contains("return \"Magnet (copy)\""), "both can be on at the same time");
        let f = d.join("out/Magnet.py");
        c("export", json!({"id": id, "path": f})).unwrap();
        let i = c("inspect", json!({"path": f})).unwrap();
        assert_eq!((i["name"].as_str(), i["author"].as_str(), i["reach"]["kinds"][0]["id"].as_str()), (Some("Magnet"), Some("Kim"), Some("slicing-pipeline")));
        assert_eq!(c("import", json!({"path": f})).unwrap()["id"], "Magnet_2");
        let p = c("prepare", json!({"path": f, "name": "json.py", "folder": d.join("x")})).unwrap();
        assert!(p["path"].as_str().unwrap().ends_with("plugin_json.py") && Path::new(p["path"].as_str().unwrap()).is_file());
        assert_eq!(c("trusted", json!({"key": "Magnet"})).unwrap(), "no");
        // somebody else's file with the name of an own plugin gets another one
        let p = c("prepare", json!({"path": f, "folder": d.join("x")})).unwrap();
        assert_eq!(p["key"], "Magnet_3");
        assert_eq!(c("inspect", json!({"path": f})).unwrap()["key"], "Magnet_3");
        // installed: asked about once, and again when the file changes
        let there = d.join("orca_plugins/Magnet_3.py/Magnet_3.py");
        crate::files::write(&there, &std::fs::read(p["path"].as_str().unwrap()).unwrap()).unwrap();
        crate::files::write(&d.join("orca_plugins/x.whl/x.whl"), b"PK nonsense").unwrap();
        let ask = || c("gate", json!({"key": "Magnet_3", "path": there}));
        let g = ask().unwrap();
        assert!(g["allow"].is_null() && g["changed"] == false && g["author"] == "Kim" && g["reach"]["kinds"][0]["id"] == "slicing-pipeline");
        c("trust", json!({"key": "Magnet_3"})).unwrap();
        assert_eq!(ask().unwrap(), json!({"allow": true, "ready": true}));
        assert_eq!(c("gate", json!({"key": "Magnet_3", "path": there, "needs": ["numpy"], "packages": d.join("none")})).unwrap()["ready"], false);
        let s = c("shelf", json!({})).unwrap();
        let s = s.as_array().unwrap();
        assert!(s[0]["key"] == "Magnet_3" && s[0]["trusted"] == "yes" && s[0]["mine"] == false && s[0]["text"].is_null() && s[1]["key"] == "x" && s[1]["broken"].is_string(), "{s:#?}");
        crate::files::write(&there, t.as_bytes()).unwrap();
        assert!(ask().unwrap()["changed"] == true && c("shelf", json!({})).unwrap()[0]["trusted"] == "changed");
        for n in ["json", "my.plugin", "orca", "Numpy"] {
            let f = d.join(format!("orca_plugins/{n}.py/{n}.py"));
            assert!(c("gate", json!({"key": n, "path": f})).is_err(), "{n}");
        }
        let trash = c("delete", json!({"id": copy})).unwrap()["trash"].clone();
        assert!(c("undelete", json!({"trash": trash})).is_ok());
        assert_eq!(c("list", json!({})).unwrap().as_array().unwrap().len(), 3);
        // whatever is left out gives a sentence, never a crash
        for n in NAMES {
            for a in [json!({}), json!(null), json!([]), json!({"id": "..", "text": 5, "path": "/", "n": -1, "key": "x"}), json!({"text": "", "id": "", "path": "", "key": "", "value": "", "name": "", "old": "", "new": "", "what": "", "folder": "", "data": ""})] {
                if n != "init" && n != "api_set" {
                    let _ = call(n, &a);
                }
            }
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_list_is_complete() {
        let me = include_str!("commands.rs");
        let body = &me[me.find("pub fn call(").unwrap()..me.find("/// All names").unwrap()];
        for n in NAMES {
            assert!(body.contains(&format!("\"{n}\"")), "{n}");
        }
        let arms: Vec<&str> = body.lines().filter_map(|l| l.strip_prefix("        \"")).filter(|l| l.contains("=>")).flat_map(|l| l.split("=>").next().unwrap().split(" | ").map(|p| p.trim().trim_matches('"').trim_end_matches("\""))).collect();
        for a in arms {
            assert!(NAMES.contains(&a), "{a} is not in the list");
        }
    }
}
