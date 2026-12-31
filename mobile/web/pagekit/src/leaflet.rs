//! What a project says about itself, and the pictures, lists and guides that lie beside its models: read, written, and saved with it in the 3MF. The
//! engine keeps them (`projectinfo.aux*`), so files of OrcaSlicer and Bambu Studio show theirs here, and the other way round.
use crate::{draw::icon, state::State, words::escape as esc};
use serde_json::Value;
use std::{collections::BTreeMap, fmt::Write};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leaflet {
    /// as the engine says it: name, designer, license, description, and the files of each folder
    pub v: Value,
    /// path -> where the browser has the picture
    pub seen: BTreeMap<String, String>,
    /// a file that gets another name now, and a picture that is looked at: (folder, number)
    pub naming: Option<(usize, usize)>,
    pub large: Option<(usize, usize)>,
    /// a description with a layout of its own is shown as text until the person wants to write
    pub write: bool,
    pub said: String,
    /// it is about the parts that are on the plate, or were: when all of them are gone and something else comes, it goes too
    pub about_parts: bool,
}
/// (the engine's folder, its heading, the button)
const FOLDERS: [(&str, &str, &str); 4] = [
    ("Model Pictures", "Pictures", "Add pictures"),
    ("Assembly Guide", "How it is put together", "Add a guide"),
    ("Bill of Materials", "What else is needed", "Add a list"),
    ("Others", "Other files", "Add a file"),
];
fn text<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn files(v: &Value, folder: usize) -> &[Value] {
    v["folders"].as_array().into_iter().flatten().find(|f| f["folder"] == FOLDERS[folder].0).and_then(|f| f["files"].as_array()).map_or(&[], |l| l)
}
pub fn file(v: &Value, at: (usize, usize)) -> Option<&Value> { files(v, at.0.min(FOLDERS.len() - 1)).get(at.1) }
/// Is there anything to read?
pub fn any(v: &Value) -> bool {
    !text(v, "description").trim().is_empty() || (0..FOLDERS.len()).any(|i| !files(v, i).is_empty())
}
/// Is it more than the empty form?
pub fn says(v: &Value) -> bool { any(v) || ["model_name", "designer", "license"].iter().any(|k| !text(v, k).is_empty()) }
/// A name no other file of the folder has: phones call every photo "image.jpg", and the engine would put one in the place of the other.
pub fn free_name(name: &str, have: &[String]) -> String {
    let same = |n: &str| have.iter().any(|h| h.to_lowercase() == n.to_lowercase());
    if !same(name) { return name.into() }
    let (stem, end) = name.rsplit_once('.').map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    (2..).map(|i| format!("{stem} {i}{end}")).find(|n| !same(n)).unwrap()
}
/// Has it a layout of its own, as the descriptions of the model sites have?
pub fn laid_out(t: &str) -> bool {
    t.match_indices('<').any(|(i, _)| { let r = t[i + 1..].trim_start_matches('/'); ["p>", "p ", "br", "div", "span", "li>", "ul>", "ol>", "h1", "h2", "h3", "h4", "strong", "b>", "em>", "a ", "img", "figure", "table"].iter().any(|k| r.get(..k.len()).is_some_and(|s| s.eq_ignore_ascii_case(k))) })
}
/// Only its words, line by line.
pub fn words(t: &str) -> String {
    let (mut o, mut rest) = (String::new(), t);
    while let Some(i) = rest.find('<') {
        o += &rest[..i].replace(['\n', '\r'], " ");
        let Some(end) = rest[i..].find('>') else { rest = &rest[i..]; break };
        let tag = rest[i + 1..i + end].trim().to_lowercase();
        let name: String = tag.trim_start_matches('/').chars().take_while(char::is_ascii_alphanumeric).collect();
        rest = &rest[i + end + 1..];
        match name.as_str() {
            "script" | "style" if !tag.starts_with('/') => { let close = format!("</{name}"); rest = rest.to_ascii_lowercase().find(&close).map_or("", |k| &rest[k..]); }
            "li" if !tag.starts_with('/') => o += "\n\u{2022} ",
            "br" | "p" | "div" | "tr" | "ul" | "ol" | "figure" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => o.push('\n'),
            "td" | "th" => o.push(' '),
            _ => {}
        }
    }
    o += rest;
    let mut out = String::new();
    let mut rest = o.as_str();
    while let Some(i) = rest.find('&') {
        out += &rest[..i];
        rest = &rest[i..];
        let end = rest.char_indices().take(10).find(|c| c.1 == ';').map(|c| c.0);
        let c = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''), "nbsp" => Some(' '),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        });
        match (c, end) { (Some(c), Some(e)) => { out.push(c); rest = &rest[e + 1..]; } _ => { out.push('&'); rest = &rest[1..]; } }
    }
    out += rest;
    let mut lines: Vec<String> = vec![];
    for l in out.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")) {
        if !l.is_empty() || lines.last().is_some_and(|p| !p.is_empty()) { lines.push(l) }
    }
    while lines.last().is_some_and(String::is_empty) { lines.pop(); }
    lines.join("\n")
}

pub fn dialog(s: &State) -> (String, String) {
    let (l, v) = (&s.leaflet, &s.leaflet.v);
    let mut o = String::from(r#"<div class="for leaflet">"#);
    if let Some((f, at)) = l.large.and_then(|at| Some((file(v, at)?, at))) {
        let _ = write!(o, r#"<img class="large" src="{}" alt="{}"><p class="answers"><button id="leaf-save" data-do="leaflet:save:{}:{}">{}<span>Save the picture</span></button><button id="leaf-back" data-do="leaflet:back">Back</button></p></div>"#, l.seen.get(text(f, "path")).map_or("", |u| u), esc(text(f, "name")), at.0, at.1, icon("save"));
        return (esc(text(f, "stem")), o)
    }
    let field = |id: &str, name: &str, value: &str| format!(r#"<label class="line">{name}<input id="leaf-{id}" data-do="leaflet:{id}" value="{}" maxlength="200" autocomplete="off"></label>"#, esc(value));
    o += &field("name", "Name", text(v, "model_name"));
    o += r#"<div class="two">"#;
    o += &field("maker", "Made by", text(v, "designer"));
    let now = text(v, "license");
    let list: Vec<&str> = v["licenses"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let _ = write!(o, r#"<label class="line">License<select id="leaf-license" data-do="leaflet:license"><option value=""{}>Nothing said</option>{}</select></label></div>"#, if now.is_empty() { " selected" } else { "" },
        list.iter().copied().chain((!now.is_empty() && !list.contains(&now)).then_some(now)).map(|n| format!(r#"<option{}>{}</option>"#, if n == now { " selected" } else { "" }, esc(n))).collect::<String>());
    let about = text(v, "description");
    if laid_out(about) && !l.write {
        let _ = write!(o, r#"<div class="line"><span id="leaf-said">Description</span><div class="read" tabindex="0" role="group" aria-labelledby="leaf-said">{}</div></div><p class="answers"><button id="leaf-write" data-do="leaflet:write">Change the text</button></p>"#, esc(&words(about)).replace('\n', "<br>"));
    } else {
        let _ = write!(o, "<label class=\"line\">Description<textarea id=\"leaf-text\" data-do=\"leaflet:text\" rows=\"5\" placeholder=\"What it is, how to print it, what to look out for\">\n{}</textarea></label>", esc(about));
    }
    for (n, (folder, title, add)) in FOLDERS.iter().enumerate() {
        let (l_, pictures) = (files(v, n), n == 0);
        let _ = write!(o, r#"<h3>{title}</h3>"#);
        let mut rows = String::new();
        for (i, f) in l_.iter().enumerate() {
            let (name, id, cover) = (esc(text(f, "name")), format!("{n}-{i}"), f["cover"] == true);
            let seen = l.seen.get(text(f, "path"));
            let title = if l.naming == Some((n, i)) {
                format!(r#"<input id="leaf-as" data-do="leaflet:as:{n}:{i}" value="{}" aria-label="New name for {name}" maxlength="120" autocomplete="off">"#, esc(text(f, "stem")))
            } else { format!("<span class=\"name\">{name}</span>") };
            let acts = format!(r#"{}<button class="quiet square" id="leaf-name-{id}" data-do="leaflet:rename:{n}:{i}" aria-label="Another name for {name}">{}</button><button class="quiet square" id="leaf-save-{id}" data-do="leaflet:save:{n}:{i}" aria-label="Save {name} on this device">{}</button><button class="quiet square" id="leaf-del-{id}" data-do="leaflet:remove:{n}:{i}" aria-label="Take {name} out">{}</button>"#,
                if pictures { format!(r#"<button class="quiet" id="leaf-cover-{id}" data-do="leaflet:cover:{n}:{i}" aria-pressed="{cover}">Cover</button>"#) } else { String::new() }, icon("pencil"), icon("save"), icon("trash"));
            let _ = match seen {
                Some(u) => write!(rows, r#"<li{}><button class="look" id="leaf-look-{id}" data-do="leaflet:look:{n}:{i}" aria-label="Look at {name}"><img src="{u}" alt="" loading="lazy" decoding="async"></button>{title}<span class="acts">{acts}</span></li>"#, if cover { " class=\"on\"" } else { "" }),
                None => write!(rows, r#"<li class="plain">{title}<span class="acts">{acts}</span></li>"#),
            };
        }
        if !rows.is_empty() { let _ = write!(o, r#"<ul class="leaves">{rows}</ul>"#); }
        let _ = write!(o, r#"<button class="wide" id="leaf-add-{n}" data-do="leaflet:add:{n}" title="{}">{}<span>{add}</span></button>"#, esc(folder), icon("plus"));
    }
    let _ = write!(o, r#"<p class="said" role="status">{}</p><p class="q">They belong to the project and go along when you save it as a 3MF file. Print files do not have them.</p>{}</div>"#, esc(&l.said).replace('\n', " "),
        if s.parts().is_empty() { String::new() } else { format!(r#"<p class="answers"><button id="leaf-project" data-do="leaflet:project">{}<span>Save the project</span></button></p>"#, icon("folder")) });
    ("Notes and pictures".into(), o)
}

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, arrived, forget, fresh};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{extra::run::{choose, file_name, write}, page::{act as order, ask, call, dialog as show, doc, download, el, get, job, later, render, sleep, with, with_note}, state::Dialog, words::{Notice, Tone}};
    use js_sys::{Array, Function, Uint8Array};
    use serde_json::json;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    /// No file beside the models is larger.
    const MOST: f64 = 50e6;

    async fn content(path: &str) -> Result<JsValue, String> { Ok(Uint8Array::new(&ask(vec![("type", "read".into()), ("path", path.into())], None).await?).into()) }
    /// What the engine says now; pictures that are new are fetched out of it, those that are gone are let go. What is being typed stays.
    async fn take(mut v: Value) -> Result<(), String> {
        with(|a| { let old = &a.s.leaflet.v; if old.is_object() { for k in ["model_name", "designer", "description"] { v[k] = old[k].clone(); } } });
        let want: Vec<String> = (0..FOLDERS.len()).flat_map(|i| files(&v, i).to_vec()).filter(|f| f["image"] == true).map(|f| text(&f, "path").to_string()).collect();
        for p in &want {
            if with(|a| a.s.leaflet.seen.contains_key(p)) { continue }
            let blob = web_sys::Blob::new_with_u8_array_sequence(&Array::of1(&content(p).await?)).map_err(|_| "The picture could not be read.")?;
            if let Ok(u) = web_sys::Url::create_object_url_with_blob(&blob) { with(|a| a.s.leaflet.seen.insert(p.clone(), u)); }
        }
        with(|a| {
            a.s.leaflet.seen.retain(|p, u| { let keep = want.contains(p); if !keep { let _ = web_sys::Url::revoke_object_url(u); } keep });
            a.s.leaflet.said = text(&v, "notice").to_string();
            a.s.leaflet.v = v;
        });
        render();
        Ok(())
    }
    /// The box is closed: the pictures need no room any more.
    pub fn forget() {
        with(|a| {
            let about_parts = a.s.leaflet.about_parts;
            for u in std::mem::replace(&mut a.s.leaflet, Leaflet { about_parts, ..Leaflet::default() }).seen.values() { let _ = web_sys::Url::revoke_object_url(u); }
        });
    }
    /// Something is put on the plate. What was said about parts that are gone does not belong to it.
    pub async fn fresh() {
        if with(|a| a.s.parts().is_empty() && std::mem::take(&mut a.s.leaflet.about_parts)) { let _ = call("projectinfo.aux_set", json!({"what": "clear"})).await; }
    }
    /// The engine writes it down.
    async fn put(what: Value) -> Result<Value, String> {
        with(|a| if !a.s.parts().is_empty() { a.s.leaflet.about_parts = true });
        call("projectinfo.aux_set", what).await
    }
    /// A project was opened: when it has something to say, the way to it is shown.
    pub async fn arrived(name: &str) {
        let Ok(v) = call("projectinfo.aux", json!({})).await else { return };
        with(|a| a.s.leaflet.about_parts = says(&v));
        if any(&v) && name != crate::page::KEPT_NAME { with_note(Notice::new(Tone::Info, "This project has something to read", format!("{name} brings along what its maker wrote about it, or pictures and guides."), &[("leaflet:open", "Notes and pictures")])); }
    }
    /// Typed words go to the engine when the person pauses.
    fn typed(key: &'static str, value: &str) {
        let value = value.to_string();
        with(|a| a.s.leaflet.v[key] = json!(value));
        spawn_local(async move {
            sleep(350).await;
            if with(|a| a.s.leaflet.v.is_object() && a.s.leaflet.v[key] != value.as_str()) { return }
            let _ = put(json!({"what": key, "value": value})).await;
        });
    }
    /// The cover in the sizes that programs, file managers and printers show: filled, and cut evenly at the sides.
    async fn covers(v: &Value) -> Option<()> {
        let blob = web_sys::Blob::new_with_u8_array_sequence(&Array::of1(&content(text(v, "source")).await.ok()?)).ok()?;
        let picture = later(&crate::page::window(), "createImageBitmap", &Array::of1(&blob)).await?;
        let (w, h) = (get(&picture, "width").as_f64()?, get(&picture, "height").as_f64()?);
        for t in v["thumbnails"].as_array()? {
            let (tw, th) = (t["width"].as_f64()?, t["height"].as_f64()?);
            let by = (tw / w).max(th / h);
            let c = web_sys::OffscreenCanvas::new(tw as u32, th as u32).ok()?;
            let g: JsValue = c.get_context("2d").ok()??.into();
            js_sys::Reflect::set(&g, &"imageSmoothingQuality".into(), &"high".into()).ok()?;
            let a: Array = [(tw - w * by) / 2., (th - h * by) / 2., w * by, h * by].iter().map(|n| JsValue::from_f64(*n)).collect();
            a.unshift(&picture);
            get(&g, "drawImage").dyn_into::<Function>().ok()?.apply(&g, &a).ok()?;
            let png: web_sys::Blob = later(&c, "convertToBlob", &Array::new()).await?.dyn_into().ok()?;
            let data = JsFuture::from(png.array_buffer()).await.ok()?;
            ask(vec![("type", "write".into()), ("path", text(t, "path").into()), ("data", data.clone())], Some(data)).await.ok()?;
        }
        Some(())
    }
    pub fn act(rest: &str, value: &str) {
        let (verb, rest) = rest.split_once(':').unwrap_or((rest, ""));
        let at = rest.split_once(':').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
        let one = at.and_then(|at| with(|a| file(&a.s.leaflet.v, at).cloned()));
        let path = one.as_ref().map(|f| text(f, "path").to_string()).unwrap_or_default();
        let set = |what: Value| job("", async move { let v = put(what).await?; take(v).await });
        match verb {
            "open" => job("", async { let v = call("projectinfo.aux", json!({})).await?; forget(); show(Some(Dialog::Leaflet)); take(v).await }),
            "name" => typed("model_name", value),
            "maker" => typed("designer", value),
            "text" => typed("description", value),
            "license" => set(json!({"what": "license", "value": value})),
            "write" => {
                with(|a| { let l = &mut a.s.leaflet; l.write = true; l.v["description"] = json!(words(text(&l.v, "description"))); });
                render();
                if let Some(e) = el("leaf-text") { let _ = e.unchecked_into::<web_sys::HtmlElement>().focus(); }
            }
            "look" => { with(|a| a.s.leaflet.large = at); render() }
            "back" => { with(|a| a.s.leaflet.large = None); render() }
            "rename" => {
                with(|a| a.s.leaflet.naming = if a.s.leaflet.naming == at { None } else { at });
                render();
                if let Some(e) = el("leaf-as") { let e: web_sys::HtmlInputElement = e.unchecked_into(); let _ = e.focus(); e.select(); }
            }
            "as" => {
                with(|a| a.s.leaflet.naming = None);
                if one.is_none_or(|f| f["stem"] == value) { return render() }
                set(json!({"what": "rename", "path": path, "name": value.trim()}))
            }
            "remove" => set(json!({"what": "delete", "path": path})),
            "cover" => job("", async move {
                let v = put(json!({"what": "cover", "path": path})).await?;
                let done = covers(&v).await.is_some();
                take(v).await?;
                if !done { with(|a| a.s.leaflet.said = "This picture could not be read, so it cannot be the cover.".into()); render(); }
                Ok(())
            }),
            "save" => if let Some(f) = one { job("Writing the file", async move { download(&content(&path).await?, text(&f, "name")) }) },
            "add" => {
                let Some(n) = rest.parse::<usize>().ok().filter(|n| *n < FOLDERS.len()) else { return };
                choose(if n == 0 { ".png,.jpg,.jpeg,.webp,.bmp" } else { "" }, true, "Adding the files", move |l| async move {
                    let mut have: Vec<String> = with(|a| files(&a.s.leaflet.v, n).iter().map(|f| text(f, "name").to_string()).collect());
                    let (mut paths, mut names, mut large) = (vec![], vec![], vec![]);
                    for f in &l {
                        if f.size() > MOST { large.push(f.name()); continue }
                        let name = free_name(&file_name(f), &have);
                        paths.push(write(f, &format!("leaf {} ", have.len())).await?);
                        have.push(name.clone());
                        names.push(name);
                    }
                    let r = put(json!({"what": "add", "folder": FOLDERS[n].0, "paths": paths, "names": names})).await;
                    for p in &paths { crate::extra::run::forget(p).await; }
                    take(r?).await?;
                    if !large.is_empty() { with(|a| a.s.leaflet.said = format!("{} is larger than 50 MB, too much to lie in a project.", large.join(", "))); render(); }
                    Ok(())
                });
            }
            "project" => { show(None); order("save-project", "", &doc().document_element().unwrap()) }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{state::tests::sample, view::tests::sound};
    use serde_json::json;

    fn some() -> Value {
        let f = |name: &str, image: bool, cover: bool| json!({"path": format!("/tmp/{name}"), "name": name, "stem": name.split('.').next(), "image": image, "cover": cover});
        json!({"model_name": "Box <1>", "designer": "A & B", "license": "BY-NC", "licenses": ["MIT License"], "description": "two\nlines",
            "folders": [{"folder": "Model Pictures", "files": [f("a.png", true, true), f("b<.jpg", true, false)]}, {"folder": "Bill of Materials", "files": [f("list.pdf", false, false)]}, {"folder": "Assembly Guide", "files": []}, {"folder": "Others", "files": []}]})
    }
    #[test]
    fn every_file_has_its_place() {
        let mut s = sample();
        s.leaflet.v = some();
        s.leaflet.seen = [("/tmp/a.png".to_string(), "blob:1".to_string()), ("/tmp/b<.jpg".into(), "blob:2".into())].into();
        let (_, o) = dialog(&s);
        sound(&o);
        for t in [r#"id="leaf-look-0-0""#, r#"id="leaf-cover-0-1" data-do="leaflet:cover:0:1" aria-pressed="false""#, r#"data-do="leaflet:remove:2:0""#, "<option selected>BY-NC</option>", "Box &lt;1&gt;", "two\nlines</textarea>"] { assert!(o.contains(t), "{t}"); }
        assert!(!o.contains("b<.jpg") && !o.contains("leaf-cover-2-0"));
        s.leaflet.naming = Some((2, 0));
        assert!(dialog(&s).1.contains(r#"id="leaf-as" data-do="leaflet:as:2:0" value="list""#));
        s.leaflet.large = Some((0, 1));
        sound(&dialog(&s).1);
        assert!(dialog(&s).1.contains("blob:2"));
        assert!(says(&json!({"designer": "A"})) && !any(&json!({"designer": "A"})) && !says(&json!({})));
        assert!(any(&some()) && !any(&json!({"folders": [{"folder": "Others", "files": []}], "description": " "})));
        assert_eq!((file(&some(), (9, 9)), file(&some(), (2, 0)).map(|f| text(f, "name"))), (None, Some("list.pdf")));
    }
    #[test]
    fn a_description_from_a_model_site_is_readable() {
        let t = "<p>Fits <b>two</b> hooks &amp; a&nbsp;key.</p><p><br></p><ul><li>PETG</li><li>4 walls</li></ul><style>p { color: red }</style>\n<script>alert(1)</script><p>&#8226; 0.2&#x20;mm &unknown; &lt;b&gt;</p>";
        assert!(laid_out(t) && !laid_out("3 < 4, 5 > 2 & <3") && !laid_out("a <b"));
        assert_eq!(words(t), "Fits two hooks & a key.\n\n\u{2022} PETG\n\u{2022} 4 walls\n\n\u{2022} 0.2 mm &unknown; <b>");
        assert_eq!(words("plain < text"), "plain < text");
        assert_eq!(words("<style>never closed"), "");
        assert_eq!(words("\u{fc}<p>\u{20ac}&\u{fc};"), "\u{fc}\n\u{20ac}&\u{fc};");
    }
    #[test]
    fn photos_with_one_name() {
        let have = ["image.jpg".to_string(), "Image 2.JPG".into()];
        assert_eq!((free_name("image.jpg", &have).as_str(), free_name("b.png", &have).as_str(), free_name("x", &["x".into()]).as_str()), ("image 3.jpg", "b.png", "x 2"));
    }
}
