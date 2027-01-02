//! The camera of a printer behind a print station. This page is the player: the station only passes its greeting on, and the pictures come
//! straight from the printer. Only for printers whose camera speaks WebRTC (Creality's K2); the app shows the others.
use crate::words::escape as esc;
use station::wire::{Printer, Trouble};
use std::fmt::Write;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Watch {
    pub printer: String,
    /// something is seen
    pub on: bool,
    /// nothing is seen, because there is no light
    pub dark: bool,
    /// it takes longer than it should
    pub slow: bool,
    pub trouble: Option<Trouble>,
}

/// Below the chosen printer: the way to its camera. Nothing when it has none, or when the station does not know cameras yet.
pub fn button(p: &Printer) -> String {
    match p.camera.as_deref() {
        Some("webrtc") if p.online => r#"<button class="wide" id="net-camera" data-do="camera:open">Camera</button>"#.into(),
        Some(_) if p.online => r#"<p class="q">The camera of this printer can be seen in the app.</p>"#.into(),
        _ => String::new(),
    }
}

/// Instead of the printers, while it is open. The player itself is put into `#camera-seen` afterwards, so that it goes on when this is drawn again.
pub fn shown(w: &Watch, p: Option<&Printer>) -> String {
    let light = p.and_then(|p| p.light);
    let mut o = format!(r#"<div class="for camera"><div class="seen" id="camera-seen">{}</div>"#, match &w.trouble {
        Some(_) => String::new(),
        None if w.on && w.dark => format!(r#"<p role="status">It is dark in there.{}</p>"#, if light == Some(false) { " Switch the light on?" } else { "" }),
        None if w.on => String::new(),
        None => format!(r#"<p role="status">{}</p>"#, if w.slow { "The camera does not answer yet." } else { "Waiting for the camera" }),
    });
    if let Some(t) = &w.trouble { let _ = write!(o, r#"<div class="say bad" role="alert"><b>{}</b><p>{}</p></div><button class="main" id="camera-again" data-do="camera:again">Try again</button>"#, esc(&t.text), esc(&t.hint)); }
    o += r#"<div class="two">"#;
    if let Some(on) = light { let _ = write!(o, r#"<button class="wide" id="camera-light" data-do="camera:light:{}">{}</button>"#, !on, if on { "Light off" } else { "Light on" }); }
    if w.on { o += r#"<button class="wide" id="camera-save" data-do="camera:save">Save the picture</button><button class="wide" id="camera-full" data-do="camera:full">Whole screen</button>"#; }
    o + r#"<button class="wide" id="camera-close" data-do="camera:close">Back</button></div><p class="q">The picture comes straight from the printer and stays in your network.</p></div>"#
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{act, close, heard, place};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::{page::{doc, doors, download_blob, el, render, sleep, with, with_note}, words::{Notice, Tone}};
    use std::cell::RefCell;
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use wasm_bindgen_futures::{JsFuture, spawn_local};
    use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, HtmlVideoElement, RtcIceGatheringState, RtcPeerConnection, RtcPeerConnectionState, RtcRtpTransceiverDirection, RtcRtpTransceiverInit, RtcSdpType, RtcSessionDescriptionInit, RtcTrackEvent};

    struct Player { line: RtcPeerConnection, seen: HtmlVideoElement, _track: Closure<dyn FnMut(RtcTrackEvent)>, round: u32 }
    thread_local! { static PLAYER: RefCell<Option<Player>> = const { RefCell::new(None) }; static ROUND: RefCell<u32> = const { RefCell::new(0) }; }
    /// of 255: darker, and nobody can see anything
    const DARK: u32 = 14;

    fn mine(round: u32) -> bool { PLAYER.with_borrow(|p| p.as_ref().is_some_and(|p| p.round == round)) }
    fn watch(f: impl FnOnce(&mut Watch)) { with(|a| if let Some(w) = &mut a.s.net.camera { f(w) }); }
    fn lost(t: Trouble) { stop(); watch(|w| { w.on = false; w.trouble = Some(t) }); render(); }
    fn ended() -> Trouble { Trouble::new("lost", "The picture stopped.", "") }

    fn stop() { PLAYER.with_borrow_mut(|p| if let Some(p) = p.take() { p.line.set_ontrack(None); p.line.close(); p.seen.set_src_object(None); p.seen.remove(); }); }
    /// Nobody looks any more.
    pub fn close() { stop(); with(|a| a.s.net.camera = None); }

    /// The player stays the same while the box around it is drawn again. A browser stops it when it is moved, so it is told to go on.
    pub fn place() {
        let Some(seen) = PLAYER.with_borrow(|p| p.as_ref().map(|p| p.seen.clone())) else { return };
        if with(|a| a.s.net.camera.is_none()) { return stop() }
        let Some(home) = el("camera-seen") else { return };
        if seen.parent_element().as_ref() != Some(&home) { let _ = home.prepend_with_node_1(&seen); play(&seen); }
    }

    /// A browser breaks this off when something changes meanwhile; it is asked again then.
    fn play(seen: &HtmlVideoElement) { if let Ok(p) = seen.play() { spawn_local(async move { let _ = JsFuture::from(p).await; }) } }

    fn start() {
        stop();
        let Some(printer) = with(|a| a.s.net.camera.as_ref().map(|w| w.printer.clone())) else { return };
        watch(|w| *w = Watch { printer: printer.clone(), ..Watch::default() });
        let round = ROUND.with_borrow_mut(|r| { *r += 1; *r });
        spawn_local(async move { if let Err(e) = greet(&printer, round).await { if mine(round) || PLAYER.with_borrow(Option::is_none) { lost(e) } } });
        render();
    }
    async fn greet(printer: &str, round: u32) -> Result<(), Trouble> {
        let no = |_: JsValue| Trouble::new("unsupported", "This browser can't play the camera.", "Try Chrome, Edge or Firefox.");
        let line = RtcPeerConnection::new().map_err(no)?;
        let seen: HtmlVideoElement = doc().create_element("video").map_err(no)?.unchecked_into();
        seen.set_autoplay(true); seen.set_muted(true); let _ = seen.set_attribute("playsinline", ""); let _ = seen.set_attribute("aria-label", "Picture of the printer's camera");
        let init = RtcRtpTransceiverInit::new(); init.set_direction(RtcRtpTransceiverDirection::Recvonly);
        line.add_transceiver_with_str_and_init("video", &init);
        let to = seen.clone();
        let track = Closure::<dyn FnMut(RtcTrackEvent)>::new(move |e: RtcTrackEvent| {
            let of = e.streams().get(0).dyn_into::<web_sys::MediaStream>().ok().or_else(|| { let s = web_sys::MediaStream::new().ok()?; s.add_track(&e.track()); Some(s) });
            to.set_src_object(of.as_ref()); play(&to);
        });
        line.set_ontrack(Some(track.as_ref().unchecked_ref()));
        PLAYER.with_borrow_mut(|p| *p = Some(Player { line: line.clone(), seen, _track: track, round }));
        place();
        let offer: RtcSessionDescriptionInit = JsFuture::from(line.create_offer()).await.map_err(no)?.unchecked_into();
        JsFuture::from(line.set_local_description(&offer)).await.map_err(no)?;
        // all addresses at once: the printer takes one greeting only
        for _ in 0..40 { if line.ice_gathering_state() == RtcIceGatheringState::Complete { break } sleep(50).await; }
        if !mine(round) { return Ok(()) }
        let sdp = line.local_description().map(|d| d.sdp()).unwrap_or_default();
        let (Some(s), _) = doors() else { return Err(Trouble::new("gone", "The connection to the station has ended.", "")) };
        s.camera(printer, sdp).await?;
        spawn_local(look(round));
        Ok(())
    }
    /// Is there a picture, and can anybody see something on it?
    async fn look(round: u32) {
        let mut waited = 0;
        loop {
            sleep(700).await;
            waited += 1;
            let Some((seen, state)) = PLAYER.with_borrow(|p| p.as_ref().filter(|p| p.round == round).map(|p| (p.seen.clone(), p.line.connection_state()))) else { return };
            if matches!(state, RtcPeerConnectionState::Failed | RtcPeerConnectionState::Disconnected) { return lost(ended()) }
            let now = (seen.video_width() > 0).then(|| dark(&seen).unwrap_or(false));
            let was = with(|a| a.s.net.camera.clone());
            watch(|w| { w.on = now.is_some(); w.dark = now == Some(true); w.slow = now.is_none() && waited > 11; });
            if with(|a| a.s.net.camera != was) { render() }
        }
    }
    fn draw(seen: &HtmlVideoElement, w: u32, h: u32) -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
        let c: HtmlCanvasElement = doc().create_element("canvas").ok()?.unchecked_into();
        c.set_width(w); c.set_height(h);
        let g: CanvasRenderingContext2d = c.get_context("2d").ok()??.unchecked_into();
        g.draw_image_with_html_video_element_and_dw_and_dh(seen, 0., 0., f64::from(w), f64::from(h)).ok()?;
        Some((c, g))
    }
    fn dark(seen: &HtmlVideoElement) -> Option<bool> {
        let d = draw(seen, 24, 16)?.1.get_image_data(0., 0., 24., 16.).ok()?.data();
        Some(d.chunks_exact(4).map(|p| p[..3].iter().map(|v| u32::from(*v)).sum::<u32>()).sum::<u32>() / (24 * 16 * 3) < DARK)
    }
    /// The answer of the printer.
    pub fn heard(printer: &str, sdp: &str, trouble: Option<Trouble>) {
        if with(|a| a.s.net.camera.as_ref().is_none_or(|w| w.printer != printer)) { return }
        if let Some(t) = trouble { return lost(t) }
        let Some((line, round)) = PLAYER.with_borrow(|p| p.as_ref().map(|p| (p.line.clone(), p.round))) else { return };
        let answer = RtcSessionDescriptionInit::new(RtcSdpType::Answer); answer.set_sdp(sdp);
        spawn_local(async move { if JsFuture::from(line.set_remote_description(&answer)).await.is_err() && mine(round) { lost(Trouble::new("protocol", "The camera gave an answer this browser does not understand.", "")) } });
    }
    fn save() {
        let Some(seen) = PLAYER.with_borrow(|p| p.as_ref().map(|p| p.seen.clone())) else { return };
        let Some((c, _)) = draw(&seen, seen.video_width(), seen.video_height()) else { return };
        let done = Closure::once_into_js(move |b: Option<web_sys::Blob>| { if b.is_none_or(|b| download_blob(&b, "camera.jpg").is_err()) { with_note(Notice::new(Tone::Warn, "The picture could not be saved", "", &[])) } });
        let _ = c.to_blob_with_type(done.unchecked_ref(), "image/jpeg");
    }
    pub fn act(what: &str) {
        match what {
            "open" => { with(|a| a.s.net.camera = a.s.net.chosen().map(|p| Watch { printer: p.id.clone(), ..Watch::default() })); start() }
            "again" => start(),
            "save" => save(),
            "full" => if let Some(v) = PLAYER.with_borrow(|p| p.as_ref().map(|p| p.seen.clone())) { let _ = v.request_fullscreen(); },
            "light:true" | "light:false" => {
                let Some(printer) = with(|a| a.s.net.camera.as_ref().map(|w| w.printer.clone())) else { return };
                let on = what.ends_with("true");
                spawn_local(async move { if let (Some(s), _) = doors() { if let Err(t) = s.light(&printer, on).await { with_note(Notice::new(Tone::Warn, &t.text, t.hint, &[])) } } });
            }
            _ => { close(); render() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;
    use serde_json::{Value, json};

    fn printer(more: Value) -> Printer {
        let mut all = json!({"id": "a", "name": "K2", "family": "creality", "takes": "gcode", "online": true, "state": "idle"});
        for (k, v) in more.as_object().unwrap() { all[k] = v.clone(); }
        serde_json::from_value(all).unwrap()
    }

    /// An older station says nothing about cameras, and must not be asked: it would hang up.
    #[test]
    fn who_has_a_camera() {
        assert_eq!(button(&printer(json!({}))), "");
        assert!(button(&printer(json!({"camera": "webrtc"}))).contains("camera:open"));
        assert_eq!(button(&printer(json!({"camera": "webrtc", "online": false}))), "");
        let other = button(&printer(json!({"camera": "pictures"})));
        assert!(other.contains("in the app") && !other.contains("data-do"));
    }

    #[test]
    fn what_is_said() {
        let (dark, lit) = (printer(json!({"light": false})), printer(json!({"light": true})));
        let mut w = Watch::default();
        let h = shown(&w, Some(&dark));
        sound(&h);
        assert!(h.contains("Waiting for the camera") && h.contains("camera:light:true") && !h.contains("camera:save"));
        w.slow = true;
        assert!(shown(&w, None).contains("does not answer yet") && !shown(&w, None).contains("camera:light"));
        (w.on, w.dark) = (true, true);
        assert!(shown(&w, Some(&dark)).contains("Switch the light on?"));
        assert!(shown(&w, Some(&lit)).contains("It is dark in there.</p>") && shown(&w, Some(&lit)).contains("camera:light:false"));
        w.dark = false;
        let h = shown(&w, Some(&lit));
        assert!(h.contains(r#"id="camera-seen"></div>"#) && h.contains("camera:save") && h.contains("camera:full"));
        w.trouble = Some(Trouble::new("camera_off", "The print station does <not> show it.", "Switch it on"));
        let h = shown(&w, Some(&lit));
        sound(&h);
        assert!(h.contains("&lt;not&gt;") && h.contains("camera:again") && !h.contains("Waiting"));
    }
}
