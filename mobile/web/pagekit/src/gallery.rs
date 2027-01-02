//! What is the person's own in the gallery: favorites, what was used last, and makers they made. All of it stays in this browser. A part of
//! `page` (declared there), so that it may use its helpers.
use super::*;

/// Most of one's own makers that are kept here, and the largest file.
const MOST_FILE: usize = 400_000;

fn changed() {
    remember();
    render();
}
pub(super) fn favorite(id: &str) {
    with(|a| { let l = &mut a.s.choice.favorites; match l.iter().position(|x| x == id) { Some(i) => { l.remove(i); } None => l.push(id.into()) } });
    changed();
}
pub(super) fn used(id: &str) {
    if id.is_empty() { return }
    with(|a| { let l = &mut a.s.choice.recent; l.retain(|x| x != id); l.insert(0, id.into()); l.truncate(12); });
    remember();
}
/// One of what is shown, found by its name.
pub(super) fn surprise() {
    with(|a| {
        let shown = learn::shown(&a.s);
        let found = shown["objects"].as_array().cloned().unwrap_or_default();
        if found.is_empty() { return }
        let i = (js_sys::Math::random() * found.len() as f64) as usize;
        a.s.shelf.search = found[i.min(found.len() - 1)]["name"].as_str().unwrap_or("").into();
    });
    render();
}

fn trouble(e: &str) {
    let (first, rest) = e.split_once(". ").unwrap_or((e, ""));
    with(|a| a.s.notices.push(Notice::new(Tone::Bad, first, rest, &[])));
    render();
}
async fn list() {
    if let Ok(mut l) = call("cad.call", json!({"do": "make_list"})).await {
        for m in l.as_array_mut().into_iter().flatten().filter(|m| m["own"] == true) {
            let id = m["id"].as_str().unwrap_or("").to_string();
            let mut card = with(|a| a.s.choice.own_cards.get(&id).cloned());
            // drawn once, from what it makes, and kept
            if card.is_none() && let Ok(c) = call("cad.call", json!({"do": "make_card", "id": id})).await && let Some(png) = c["png"].as_str() {
                let data = format!("data:image/png;base64,{png}");
                with(|a| a.s.choice.own_cards.insert(id.clone(), data.clone()));
                remember();
                card = Some(data);
            }
            if let Some(c) = card { m["picture"] = c.into() }
        }
        with(|a| a.s.shelf.own = l)
    }
    render();
}
/// Takes a file into the engine and keeps it. Its id, or why not.
async fn take(data: String) -> Result<String, String> {
    if data.len() > MOST_FILE { return Err("This maker file is too large.".into()) }
    let id = call("cad.call", json!({"do": "make_own", "data": data})).await?["id"].as_str().unwrap_or("").to_string();
    with(|a| {
        let l = &mut a.s.choice.own_makers;
        l.retain(|f| id_of(f) != id);
        l.push(data);
    });
    remember();
    Ok(id)
}
fn id_of(file: &str) -> String {
    serde_json::from_str::<Value>(file).ok().and_then(|v| v["id"].as_str().map(String::from)).unwrap_or_default()
}
/// When the engine is there: it hears of the makers that are kept.
pub(super) async fn load_own() {
    let files = with(|a| a.s.choice.own_makers.clone());
    if files.is_empty() { return }
    for f in files { let _ = call("cad.call", json!({"do": "make_own", "data": f})).await; }
    list().await;
}
fn show_mine() {
    with(|a| { a.s.shelf.group = "maker".into(); a.s.shelf.search.clear(); });
}
pub(super) fn add_own() {
    let Ok(e) = doc().create_element("input") else { return };
    let input: HtmlInputElement = e.unchecked_into();
    input.set_type("file");
    input.set_accept(".json,application/json");
    let from = input.clone();
    let chosen = wasm_bindgen::closure::Closure::once_into_js(move || {
        let Some(f) = from.files().and_then(|l| l.get(0)) else { return };
        spawn_local(async move {
            if f.size() > MOST_FILE as f64 { return trouble("This maker file is too large.") }
            let data = wasm_bindgen_futures::JsFuture::from(f.text()).await.ok().and_then(|t| t.as_string()).unwrap_or_default();
            match take(data).await { Ok(_) => { show_mine(); list().await } Err(e) => trouble(&e) }
        });
    });
    input.set_onchange(Some(chosen.unchecked_ref()));
    input.click();
}
pub(super) fn share_own(id: &str) {
    let Some(file) = with(|a| a.s.choice.own_makers.iter().find(|f| id_of(f) == id).cloned()) else { return };
    let name = serde_json::from_str::<Value>(&file).ok().and_then(|v| v["name"].as_str().map(|n| n.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect::<String>())).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "maker".into());
    if let Err(e) = download(&js_sys::Uint8Array::from(file.as_bytes()).into(), &format!("{name}.json")) { trouble(&e) }
}
pub(super) fn remove_own(id: &str) {
    let id = id.to_string();
    with(|a| { a.s.choice.own_makers.retain(|f| id_of(f) != id); a.s.choice.favorites.retain(|x| *x != id); a.s.choice.recent.retain(|x| *x != id); a.s.choice.own_cards.remove(&id); });
    remember();
    spawn_local(async move { let _ = call("cad.call", json!({"do": "make_forget", "id": id})).await; list().await });
}
pub(super) fn ask_own() {
    if with(|a| a.s.phase != Phase::Ready) { return trouble("The engine is on its way. Try again in a moment.") }
    spawn_local(async {
        match call("cad.call", json!({"do": "make_candidates"})).await {
            Ok(l) if l.as_array().is_some_and(|l| !l.is_empty()) => {
                // pressed again: what was typed stays
                if with(|a| a.s.shelf.candidates == l) { return }
                let name = typed("own-name");
                with(|a| a.s.shelf.candidates = l);
                render();
                if let Some(i) = el("own-name").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) { i.set_value(&name) }
            }
            Ok(_) => trouble("Open a design in the design tool first. It needs at least one size or text."),
            Err(e) => trouble(&e),
        }
    });
}
fn typed(id: &str) -> String {
    el(id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default()
}
pub(super) fn save_own() {
    let candidates = with(|a| a.s.shelf.candidates.clone());
    let unit = with(|a| a.s.unit());
    let checked = |key: &str| el(&format!("own-open-{key}")).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).is_some_and(|i| i.checked());
    let picks: Vec<Value> = candidates.as_array().into_iter().flatten().filter_map(|q| Some((q, q["key"].as_str()?))).filter(|(_, key)| checked(key)).map(|(q, key)| {
        let number = |part: &str| {
            let t = typed(&format!("own-{part}-{key}"));
            if q["kind"] == "size" { crate::units::read(&t, unit).unwrap_or(0.) } else { t.trim().replace(',', ".").parse::<f64>().unwrap_or(0.) }
        };
        json!({"key": key, "label": typed(&format!("own-label-{key}")), "min": number("min"), "max": number("max")})
    }).collect();
    let name = typed("own-name");
    spawn_local(async move {
        let made = match call("cad.call", json!({"do": "make_from_design", "name": name, "picks": picks})).await {
            Ok(m) => take(m["file"].as_str().unwrap_or("").to_string()).await,
            Err(e) => Err(e),
        };
        match made {
            Ok(_) => { with(|a| a.s.shelf.candidates = Value::Null); show_mine(); list().await }
            Err(e) => trouble(&e),
        }
    });
}
