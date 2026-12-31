//! STEP files. The engine of the page has no OpenCASCADE: it would make every first visit twice as long. So the program for STEP files is one of its
//! own (web/step), fetched when somebody opens such a file, and the engine gets the meshes it made.

pub fn is(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".step") || n.ends_with(".stp")
}

/// What the program said, in plain words.
pub fn trouble(name: &str, said: &str) -> String {
    match said.split(':').next().unwrap_or("") {
        "empty" => format!("There is no solid and no surface in {name}."),
        "unreadable" | "broken" => format!("{name} could not be read. Save it once more as STEP AP214 or AP242 in the program it was drawn with, or as STL or 3MF."),
        "no network" => format!("The part of the page that reads STEP files could not be fetched. Is there a network? {name} was not opened."),
        "too many" => format!("{name} has more detail than this device can handle, also when it is shown coarser. Save it as a coarser STL in the program it was drawn with."),
        _ => format!("{name} needs more memory than this browser gives. Save it as STL or 3MF in the program it was drawn with."),
    }
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{Reading, act, meshes};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{
        page::{address_of, call, job, keep_also, open_files, refresh, render, with, with_note},
        words::{Notice, Tone, number, triangles_that_fit},
    };
    use js_sys::{Function, Object, Promise, Reflect};
    use serde_json::json;
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use wasm_bindgen_futures::JsFuture;

    /// The same as in the program for tablets and computers: how far the triangles may be from the surface, in mm, and how far they may turn, in radians.
    const LINEAR: f64 = 0.003;
    const ANGLE: f64 = 0.5;

    #[derive(Default)]
    pub struct Reading {
        worker: Option<web_sys::Worker>,
        /// ends the waiting when the person cancels
        cancel: Option<Function>,
        /// the file that was shown coarser than it is, and whether the next one is wanted as it is
        coarse: Option<web_sys::File>,
        fine: bool,
    }

    /// The file's meshes, as the engine reads them; nothing when it was canceled. While it works the page says how far it is.
    pub async fn meshes(name: &str, file: JsValue, from: &web_sys::File) -> Result<Option<JsValue>, String> {
        let busy = |t: String| { with(|a| a.s.busy = Some(t)); render(); };
        with(|a| a.s.stoppable = true);
        busy(format!("Fetching what reads {name}"));
        let r = read(name, file).await;
        with(|a| { a.s.stoppable = false; (a.step.worker, a.step.cancel) = (None, None); });
        let (mesh, linear) = match r {
            Ok(x) => x,
            Err(e) if e == "canceled" => return Ok(None),
            Err(e) => return Err(trouble(name, &e)),
        };
        keep_also(&["step.js", "step/step.mjs", "step/step.wasm"]);
        if linear > LINEAR * 1.5 {
            with(|a| a.step.coarse = Some(from.clone()));
            with_note(Notice::new(Tone::Info, "Shown a little coarser", format!("{name} is exact to {} mm here, so that this device can handle it.", number(linear, 2)), &[("step:fine", "As fine as it was drawn")]));
        }
        busy(format!("Opening {name}"));
        Ok(Some(mesh))
    }
    async fn read(name: &str, file: JsValue) -> Result<(JsValue, f64), String> {
        let options = web_sys::WorkerOptions::new();
        options.set_type(web_sys::WorkerType::Module);
        let worker = web_sys::Worker::new_with_options(&address_of("step.js"), &options).map_err(|_| "no network")?;
        let get = |o: &JsValue, k: &str| Reflect::get(o, &k.into()).unwrap_or(JsValue::UNDEFINED);
        let mut hold = None;
        let answer = Promise::new(&mut |ok: Function, no: Function| {
            let label = name.to_string();
            let (failed, stop) = (no.clone(), no.clone());
            let heard = Closure::<dyn Fn(JsValue)>::new(move |e: JsValue| {
                let d = get(&e, "data");
                if let Some(p) = get(&d, "percent").as_f64() { with(|a| a.s.busy = Some(format!("Reading {label}, {p:.0} %"))); return render(); }
                let _ = if get(&d, "mesh").is_undefined() { no.call1(&JsValue::NULL, &get(&d, "error")) } else { ok.call1(&JsValue::NULL, &d) };
            });
            // its files did not come
            let never = Closure::<dyn Fn(JsValue)>::new(move |_| { let _ = failed.call1(&JsValue::NULL, &"no network".into()); });
            worker.set_onmessage(Some(heard.as_ref().unchecked_ref()));
            worker.set_onerror(Some(never.as_ref().unchecked_ref()));
            with(|a| a.step.cancel = Some(stop));
            hold = Some((heard, never));
        });
        with(|a| a.step.worker = Some(worker.clone()));
        let (fine, (most, all)) = with(|a| (std::mem::take(&mut a.step.fine), triangles_that_fit(a.s.limit)));
        let q = Object::new();
        for (k, v) in [("file", file.clone()), ("linear", LINEAR.into()), ("angle", ANGLE.into()), ("most", if fine { 0. } else { most }.into()), ("all", all.into())] { let _ = Reflect::set(&q, &k.into(), &v); }
        let sent = worker.post_message_with_transfer(&q, &js_sys::Array::of1(&file));
        let r = match sent { Ok(()) => JsFuture::from(answer).await, Err(e) => Err(e) };
        // with it goes the memory it took
        worker.terminate();
        drop(hold);
        let d = r.map_err(|e| e.as_string().unwrap_or_default())?;
        Ok((get(&d, "mesh"), get(&d, "linear").as_f64().unwrap_or(LINEAR)))
    }

    pub fn act(what: &str) {
        match what {
            "stop" => if let Some(f) = with(|a| a.step.cancel.take()) { let _ = f.call1(&JsValue::NULL, &"canceled".into()); },
            // the coarse one goes, and the file is read once more as it is
            "fine" => {
                let Some(f) = with(|a| { a.s.notices.retain(|n| !n.fixes.iter().any(|x| x.0 == "step:fine")); a.step.fine = true; a.step.coarse.take() }) else { return };
                render();
                job("", async move {
                    let name = f.name();
                    if let Some(i) = with(|a| a.s.parts().iter().rposition(|p| p["name"] == name.as_str())) {
                        call("selection.set", json!({"items": [{"obj": i, "inst": -1, "vol": -1}]})).await?;
                        call("selection.delete", json!({})).await?;
                        refresh().await?;
                    }
                    open_files(vec![f]);
                    Ok(())
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_words() {
        assert!(is("Bracket.STEP") && is("a.stp") && !is("step.stl") && !is("step"));
        assert!(trouble("a.step", "empty").contains("no solid"));
        assert!(trouble("a.step", "broken: Standard_OutOfRange").contains("AP214"));
        assert!(trouble("a.step", "stopped: Aborted(OOM)").contains("memory") && trouble("a.step", "no room").contains("memory"));
        assert!(trouble("a.step", "too many").contains("more detail"));
        assert!(trouble("a.step", "no network").contains("Is there a network?"));
    }
}
