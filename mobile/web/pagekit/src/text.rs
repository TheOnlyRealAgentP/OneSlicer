//! Text on a part: the box of the app's text tool (`TextPanel.kt`), with the engine's own words.
use crate::{extra::*, state::State};
use serde_json::Value;
use std::fmt::Write;

pub fn view(s: &State) -> String {
    let i = &s.info;
    if !b(i, "active") { return format!(r#"<p class="q" role="status">{}</p>"#, crate::words::escape(if t(i, "error").is_empty() { "Press Done, choose a part or nothing, and press Text." } else { t(i, "error") })) }
    let l = &i["labels"];
    let mut o = format!(r#"<textarea id="text-now" class="said" data-do="x:text:text" rows="2" maxlength="500" aria-label="Text">{}</textarea>"#, crate::words::escape(t(i, "text")));
    for w in strings(&i["warnings"]) { o += &warning(&w); }
    if !t(i, "error").is_empty() { o += &warning(t(i, "error")); }
    let styles = strings(&i["styles"]);
    let index = i["style_index"].as_i64().unwrap_or(-1);
    o += &select("text-style", "x:text:style", t(l, "style"), &styles, index);
    let _ = write!(o, r#"<div class="two">{}{}{}{}</div>"#,
        button("text-save", "x:text:save", t(l, "save"), b(i, "modified")), button("text-save-as", "x:text:ask:save_as", t(l, "save_as"), true),
        button("text-rename", "x:text:ask:rename", t(l, "rename"), index >= 0), button("text-remove", "x:text:remove", t(l, "remove"), styles.len() > 1 && index >= 0));
    let faces = strings(&i["faces"]);
    let face = faces.iter().position(|f| f == t(i, "face")).map_or(-1, |n| n as i64);
    o += &select("text-face", "x:text:face", t(l, "font"), &faces, face);
    let _ = write!(o, r#"<div class="two">{}{}</div>"#, check("text-bold", "x:text:bold", "Bold", b(i, "bold"), true), check("text-italic", "x:text:italic", "Italic", b(i, "italic"), true));
    o += &length(s, "text-height", "x:text:height", t(l, "height"), f(i, "height"));
    o += &length(s, "text-depth", "x:text:depth", t(l, "depth"), f(i, "depth"));
    o += &check("text-surface", "x:text:use_surface", t(l, "use_surface"), b(i, "use_surface"), b(i, "can_use_surface"));
    o += &check("text-glyph", "x:text:per_glyph", t(l, "per_glyph"), b(i, "per_glyph"), b(i, "can_per_glyph"));
    let pick = |names: [&str; 3]| names.iter().enumerate().map(|(k, n)| (k.to_string(), n.to_string())).collect::<Vec<_>>();
    o += &seg("text-align-h", t(l, "alignment"), "x:text:align_h", &pick(["Left", "Center", "Right"]), &i["align_h"].as_i64().unwrap_or(1).to_string());
    o += &seg("text-align-v", t(l, "alignment"), "x:text:align_v", &pick(["Top", "Middle", "Bottom"]), &i["align_v"].as_i64().unwrap_or(1).to_string());
    let _ = write!(o, r#"<details class="more"{}><summary id="text-more" data-do="x:text:more">{}</summary><div class="box">"#, if b(i, "more") { " open" } else { "" }, crate::words::escape(t(l, "advanced")));
    let range = |k: &str, d: (f64, f64)| (i[k][0].as_f64().unwrap_or(d.0), i[k][1].as_f64().unwrap_or(d.1));
    let points = t(l, "points");
    let whole = |k: &str| format!("{} {points}", f(i, k).round());
    let gap = range("gap_range", (-500., 500.));
    o += &slider("text-char-gap", "x:text:char_gap", t(l, "char_gap"), &whole("char_gap"), (gap.0, gap.1, 1.), f(i, "char_gap"), true);
    o += &slider("text-line-gap", "x:text:line_gap", t(l, "line_gap"), &whole("line_gap"), (gap.0, gap.1, 1.), f(i, "line_gap"), b(i, "multiline"));
    let bold = range("boldness_range", (-200., 200.));
    o += &slider("text-boldness", "x:text:boldness", t(l, "boldness"), &whole("boldness"), (bold.0, bold.1, 1.), f(i, "boldness"), true);
    o += &slider("text-skew", "x:text:skew", t(l, "skew"), &crate::words::number(f(i, "skew"), 2), (-1., 1., 0.01), f(i, "skew"), true);
    let d = range("distance_range", (-10., 10.));
    o += &slider("text-distance", "x:text:distance", t(l, "from_surface"), &crate::units::said(f(i, "distance"), s.unit(), 2), (d.0, d.1, 0.01), f(i, "distance"), b(i, "can_distance"));
    o += &slider("text-rotation", "x:text:rotation", t(l, "rotation"), &format!("{} \u{b0}", crate::words::number(f(i, "rotation"), 1)), (-180., 180., 1.), f(i, "rotation"), true);
    if b(i, "show_keep_up") { o += &check("text-keep-up", "x:text:keep_up", t(l, "keep_up"), b(i, "keep_up"), true); }
    if f(i, "collections") > 1. { o += &select("text-collection", "x:text:collection", t(l, "collection"), &(1..=f(i, "collections") as usize).map(|n| n.to_string()).collect::<Vec<_>>(), i["collection"].as_i64().unwrap_or(0)); }
    o += &button("text-face-camera", "x:text:face_camera", t(l, "face_camera"), true);
    o += "</div></details>";
    if b(i, "show_type") { o += &kind(l, i, "text"); }
    o += &button("text-reset", "x:text:reset", t(l, "reset"), b(i, "modified") && index >= 0);
    o
}
/// Raised, cut in, or only there to set other values.
pub fn kind(l: &Value, i: &Value, tool: &str) -> String {
    let items: Vec<(String, String)> = [("part", "join"), ("negative", "cut"), ("modifier", "modifier")].iter().map(|(v, k)| (v.to_string(), t(l, k).to_string())).collect();
    seg(&format!("{tool}-type"), t(l, "operation"), &format!("x:{tool}:type"), &items, t(i, "type"))
}

#[cfg(target_arch = "wasm32")]
pub mod run {
    use crate::{extra::*, page::*, units};
    use serde_json::{Value, json};
    use std::cell::{Cell, RefCell};

    thread_local! {
        static TYPED: Cell<u32> = const { Cell::new(0) };
        static MORE: Cell<bool> = const { Cell::new(false) };
        /// (face, family, bold, the file that has it), as `make_page.py` lists them
        static LIST: RefCell<Vec<(String, String, bool, String)>> = const { RefCell::new(Vec::new()) };
    }
    /// One file of fonts, when it is not there yet.
    async fn fetch(key: &str) -> Result<(), String> {
        if with(|a| a.packs.iter().any(|p| p == key)) { return Ok(()) }
        ask(vec![("type", "pack".into()), ("name", key.into())], None).await.map_err(|_| "The font could not be fetched. Check the network and try again.".to_string())?;
        with(|a| a.packs.push(key.into()));
        keep_offline();
        Ok(())
    }
    /// Before the engine first looks for fonts: the names of all of them, and the usual one as a whole. The others follow when chosen.
    pub async fn fonts() -> Result<(), String> {
        if LIST.with_borrow(Vec::is_empty) {
            let url = with(|a| format!("{}fonts.json", a.base));
            let list = own_file(&url).await.and_then(|b| serde_json::from_slice(&js_sys::Uint8Array::new(&b).to_vec()).ok()).ok_or("The list of fonts could not be fetched. Check the network and try again.")?;
            LIST.set(list);
        }
        // the stand-ins never after a real file: they would take its place
        if with(|a| !a.packs.iter().any(|p| p.starts_with("font"))) { fetch("fontnames").await?; }
        fetch("letters").await
    }
    /// The files of the faces that `pick` names, before the engine is told to write with them.
    async fn need(pick: impl Fn(&str, &str, bool) -> bool) -> Result<(), String> {
        let keys: Vec<String> = LIST.with_borrow(|l| l.iter().filter(|x| pick(&x.0, &x.1, x.2)).map(|x| x.3.clone()).collect());
        for k in keys { fetch(&k).await?; }
        Ok(())
    }
    /// The state with the list of fonts, which the engine tells apart from it.
    pub async fn with_faces(mut v: Value) -> Result<Value, String> {
        if v["active"] == true {
            // a text of an opened project can be in a font that was not fetched yet
            let face = v["face"].as_str().unwrap_or("").to_string();
            need(|f, _, _| f == face).await?;
            v["faces"] = json!(strings(&call("text.fonts", json!({})).await?));
            v["more"] = json!(MORE.get());
        }
        Ok(v)
    }
    fn set(mut q: Value, done: bool) {
        if !done { q["final"] = json!(false); }
        job("", async move {
            let r = call("text.set", q).await?;
            if done { finish(r).await } else { look(json!({"do": "redraw"})); Ok(()) }
        });
    }
    async fn finish(r: Value) -> Result<(), String> {
        let r = with_faces(r).await?;
        with(|a| { if a.s.tool == "Text shape" && r.is_object() { a.s.info = r; } a.files.clear(); });
        refresh().await
    }
    pub fn style(q: Value) {
        job("", async move {
            let mut r = call("text.style", q.clone()).await?;
            // a style in a font that is not there yet is chosen again once it is
            let face = r["face"].as_str().unwrap_or("").to_string();
            if q["what"] == "select" && LIST.with_borrow(|l| l.iter().any(|x| x.0 == face)) && with(|a| !LIST.with_borrow(|l| l.iter().filter(|x| x.0 == face).all(|x| a.packs.contains(&x.3)))) {
                need(|f, _, _| f == face).await?;
                r = call("text.style", q).await?;
            }
            finish(r).await
        });
    }
    pub fn act(verb: &str, rest: &str, value: &str, done: bool) {
        let n = || value.parse::<f64>().unwrap_or(0.);
        match verb {
            // the last thing typed counts
            "text" => {
                let t = value.to_string();
                let k = TYPED.get() + 1;
                TYPED.set(k);
                if done { return set(json!({"text": t}), true) }
                wasm_bindgen_futures::spawn_local(async move { sleep(500).await; if TYPED.get() == k { set(json!({"text": t}), true) } });
            }
            "style" => style(json!({"what": "select", "index": n() as i64})),
            "save" | "remove" | "reset" => style(json!({"what": verb})),
            "ask" => {
                let what = rest.to_string();
                let (title, now) = with(|a| (a.s.info["labels"][what.as_str()].as_str().unwrap_or("Name").to_string(), a.s.info["style_name"].as_str().unwrap_or("").to_string()));
                crate::part_menu::run::prompt_for(json!({"ui": "style", "what": what, "title": title, "value": now}));
            }
            "face" => {
                let Some(name) = with(|a| strings(&a.s.info["faces"]).get(n() as usize).cloned()) else { return };
                job("Fetching the font", async move { need(|f, _, _| f == name).await?; let r = call("text.set", json!({"face": name})).await?; finish(r).await });
            }
            // bold letters are a file of their own
            "bold" if value == "true" => {
                let face = with(|a| a.s.info["face"].as_str().unwrap_or("").to_string());
                job("Fetching the font", async move {
                    let family = LIST.with_borrow(|l| l.iter().find(|x| x.0 == face).map(|x| x.1.clone())).unwrap_or_default();
                    need(|_, f, bold| bold && f == family).await?;
                    let r = call("text.set", json!({"bold": true})).await?;
                    finish(r).await
                });
            }
            "bold" | "italic" | "use_surface" | "per_glyph" | "keep_up" => { let mut q = json!({}); q[verb] = json!(value == "true"); set(q, true) }
            "height" | "depth" => {
                let unit = with(|a| a.s.unit());
                match units::read(value, unit).filter(|v| *v > 0. && *v < 1e4) {
                    Some(v) => { let mut q = json!({}); q[verb] = json!(v); set(q, true) }
                    None => not_taken(value, if verb == "height" { "Height" } else { "Depth" }, "a length larger than 0"),
                }
            }
            "align_h" | "align_v" => { let mut q = json!({}); q[verb] = json!(rest.parse::<i64>().unwrap_or(1)); set(q, true) }
            "collection" => set(json!({"collection": n() as i64}), true),
            "type" => set(json!({"type": rest}), true),
            "face_camera" => set(json!({"face_camera": true}), true),
            "char_gap" | "line_gap" => { let mut q = json!({}); q[verb] = json!(n() as i64); set(q, done) }
            "boldness" | "skew" | "distance" | "rotation" => { let mut q = json!({}); q[verb] = json!(n()); set(q, done) }
            // pressed before the browser opens or closes it
            "more" => MORE.set(!MORE.get()),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::sample;
    use crate::view::tests::sound;
    use serde_json::json;
    #[test]
    fn the_box_shows_what_the_engine_says() {
        let mut s = sample();
        s.info = json!({"active": true, "labels": {"style": "Style", "font": "Font", "height": "Height", "join": "Join", "cut": "Cut", "modifier": "Modifier", "operation": "Operation", "advanced": "Advanced", "save": "Save"},
            "text": "<b>", "styles": ["NORMAL"], "style_index": 0, "faces": ["A", "B"], "face": "B", "height": 10.0, "depth": 1.0, "show_type": true, "type": "negative"});
        let h = view(&s);
        sound(&h);
        assert!(h.contains("&lt;b&gt;") && h.contains(r#"<option value="1" selected>B</option>"#) && h.contains(r#"value="10""#) && h.contains("Join"), "{h}");
        s.info = json!({"active": false});
        assert!(view(&s).contains("press Text"));
    }
}
