//! Printing over a USB cable (Web Serial: Chrome and Edge on a computer or Chromebook). The browser lets the person choose the cable; the
//! conversation with the board is the engine's src/printers/src/marlin.rs, the same as in the app. The print comes out of this page line by line,
//! so the page has to stay open until it is done.
use crate::{network::Net, words::escape as esc};
use station::marlin::{Card, Hand, Heat, LATE, Marlin, PRINTS, State};
use station::wire::{Printer, Running, Takes, tidy};

/// The printer on the cable as the box "Print" shows every other one. `share`: how much of the file has gone out.
pub fn printer(m: &Marlin, file: &str, share: f64, layers: Option<u32>) -> Printer {
    let cold = |h: &Heat| h.target > 0.0 && h.now < h.target - 8.0;
    let warms = m.state == State::Printing && m.layer == 0 && (m.bed.iter().any(cold) || m.nozzles.iter().any(cold));
    // somebody has started something at its screen: nothing here may touch it
    let card = m.card == Card::Prints && !m.state.has_job();
    let state = match m.state {
        _ if card => "busy",
        State::Idle if !m.is_open() => "busy",
        State::Greeting => "busy",
        State::Idle => "idle",
        State::Printing if warms => "preparing",
        State::Printing => "printing",
        State::Pausing => "pausing",
        State::Paused => "paused",
        State::Resuming => "resuming",
        State::Stopping => "stopping",
        State::Finished => "finished",
        State::Stopped => "stopped",
        State::Failed => "failed",
    };
    let stage = if !m.waits.is_empty() { m.waits.clone() } else if card { "Printing from its card".into() } else if warms { "heating".into() } else { String::new() };
    let runs = m.state.has_job();
    let name = tidy(&m.board.machine, 40);
    Printer {
        id: "cable".into(),
        name: if name.is_empty() { "Printer on the cable".into() } else { name },
        // what a board calls itself is often only the name of the board, so it is not compared with what was sliced
        model: String::new(),
        family: "usb".into(),
        takes: Takes::Gcode,
        online: m.trouble.as_ref().is_none_or(|t| t.kind != "lost"),
        state: state.into(),
        stage: tidy(&stage, 160),
        job: runs.then(|| Running {
            name: file.into(),
            percent: Some((share.clamp(0.0, 1.0) * 1000.0).floor() / 10.0),
            layer: (m.layer > 0).then_some(m.layer),
            layers,
            left: m.left.map(|minutes| u64::from(minutes) * 60),
        }),
        trouble: m.trouble.iter().map(|t| format!("{} {}{}", t.text, t.hint, if t.words.is_empty() { String::new() } else { format!(" It says: {}", t.words) })).collect(),
        can: ["start", "pause", "stop"].map(str::to_owned).to_vec(),
        slots: Vec::new(),
        units: Vec::new(),
        refill: None,
        timelapse: None,
        firmware: String::new(),
        camera: None,
        light: None,
        hands: None,
        mine: runs,
        parts: None,
        reports: None,
    }
}

/// Before the first connection. `able`: this browser can do it.
pub fn first(able: bool) -> String {
    if !able { return r#"<p>This browser can't use a USB cable. Chrome and Edge on a computer or Chromebook can. The app for Android and Linux can, too.</p>"#.into() }
    r#"<p>For printers with Marlin, such as an Ender-3 or a Prusa MK3. Plug the printer into this computer and switch it on. Then press <b>Connect</b> and choose it in the list of the browser.</p>
<div class="say warn"><p>New: not yet tried with a real printer. Stay with it while it prints.</p></div>
<p class="q">Connecting restarts most printers. If it is printing from its card, wait until it is done.</p>
<p class="q">The print comes from this page, line by line. It has to stay open, and the computer has to stay awake until the print is done.</p>"#.into()
}
/// While it prints: what must not happen now.
pub const STAY: &str = "Leave this page open and the cable in until it is done. The computer must not fall asleep.";

const PAD: [(&str, &str, &str); 9] = [("home", "Home", "Home"), ("x-", "← X", "10 mm to the left"), ("x+", "X →", "10 mm to the right"), ("y-", "↓ Y", "10 mm to the front"), ("y+", "↑ Y", "10 mm to the back"), ("z+", "Z up", "10 mm up"), ("z-", "Z down", "1 mm down"), ("warm", "Warm up", "Nozzle 200, plate 60 degrees"), ("cool", "Cool down", "Heaters off")];
/// What a person hears about a button that was not simply done. `what`: the button, when the same is done after a yes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told { pub what: Option<String>, pub text: String, pub hint: String }
/// `None`: it was done, or the board is still being asked.
pub fn told(hand: Hand, what: &str) -> Option<Told> {
    let no = |(text, hint): (&str, &str)| Some(Told { what: None, text: text.into(), hint: hint.into() });
    match hand {
        Hand::None | Hand::Waits | Hand::Sent => None,
        Hand::Prints => no(PRINTS),
        Hand::Late => no(LATE),
        Hand::Ask(doubt) => { let (text, hint) = doubt.text().split_once("? ")?; Some(Told { what: Some(what.into()), text: format!("{text}?"), hint: hint.into() }) }
    }
}
/// Until when somebody was there last, for heat from here: after the board has answered to "warm". `before`: how it was when that was pressed.
pub fn after(hand: Hand, now: Option<u64>, before: Option<u64>) -> Option<u64> {
    match hand {
        // it did not go out. But what was hot from before still is, and somebody has just been here
        Hand::Late | Hand::Ask(_) => before.and(now),
        // that print has its own heat now
        Hand::Prints => None,
        _ => now,
    }
}
/// Temperatures, and moves while nothing is printed.
pub fn by_hand(n: &Net) -> String {
    let Some(h) = &n.heats else { return String::new() };
    let one = |(name, now, target): &(String, f64, f64)| format!("{}: {now:.0} °C{}", esc(name), if *target > 0.0 { format!(" of {target:.0}") } else { String::new() });
    let mut o = format!(r#"<div class="hand"><p class="q">{}</p>"#, h.iter().map(one).collect::<Vec<_>>().join(", "));
    if let Some(t) = &n.hand {
        o += &format!(r#"<div class="say warn" role="alert"><b>{}</b><p>{}</p></div>"#, esc(&t.text), esc(&t.hint));
        // as long as the question is open there are no other buttons
        if t.what.is_some() { return o + r#"<div class="two"><button class="main" id="cable-sure" data-do="cable:sure">Nothing prints</button><button class="wide" id="cable-no" data-do="cable:no">Cancel</button></div></div>"# }
    }
    if n.printers.iter().any(Printer::is_free) {
        o += r#"<p class="q">Keep your hands away from the printer. After switching it on, press Home first. Warm up goes off again after 30 minutes when you press nothing here, as long as this page stays open.</p><div class="pad">"#;
        for (id, name, says) in PAD { o += &format!(r#"<button class="wide" id="cable-{id}" data-do="cable:{id}" aria-label="{says}">{name}</button>"#); }
        o += "</div>";
    }
    o + "</div>"
}
/// The orders behind these buttons.
pub fn orders(what: &str) -> &'static [&'static str] {
    match what {
        "home" => &["G28"],
        "x-" => &["G91", "G1 X-10 F3000", "G90"],
        "x+" => &["G91", "G1 X10 F3000", "G90"],
        "y-" => &["G91", "G1 Y-10 F3000", "G90"],
        "y+" => &["G91", "G1 Y10 F3000", "G90"],
        "z+" => &["G91", "G1 Z10 F600", "G90"],
        "z-" => &["G91", "G1 Z-1 F600", "G90"],
        "warm" => &["M140 S60", "M104 S200"],
        "cool" => &["M104 S0", "M140 S0", "M107"],
        _ => &[],
    }
}
/// It was warmed up from here, nobody has pressed anything for half an hour, and nothing is printed.
pub fn forgotten(m: &Marlin, touched: u64, now: u64) -> bool {
    !m.state.has_job() && heats(m).iter().any(|h| h.2 > 0.0) && now.saturating_sub(touched) >= 30 * 60_000
}
/// Name, now, target: of the nozzles, the plate and the chamber.
pub fn heats(m: &Marlin) -> Vec<(String, f64, f64)> {
    let many = m.nozzles.len() > 1;
    let mut out: Vec<_> = m.nozzles.iter().enumerate().map(|(i, h)| (if many { format!("Nozzle {}", i + 1) } else { "Nozzle".into() }, h.now, h.target)).collect();
    out.extend(m.bed.map(|h| ("Plate".into(), h.now, h.target)));
    out.extend(m.chamber.map(|h| ("Chamber".into(), h.now, h.target)));
    out
}
/// "; total layers count = 120", out of the head or the end of the file.
pub fn layers(text: &str) -> Option<u32> {
    ["; total layers count = ", "; total layer number: "].iter().find_map(|k| text.split(k).nth(1)?.split_whitespace().next()?.parse().ok())
}

// ---- what it does; only in a browser ---------------------------------------------------------------------------------------------------------

#[cfg(target_arch = "wasm32")]
pub use on_page::{able, act, busy, close, open, order, send};
#[cfg(target_arch = "wasm32")]
mod on_page {
    use super::*;
    use crate::page::{later, render, sleep, window, with};
    use js_sys::{Array, Object, Reflect, Uint8Array};
    use station::wire::Trouble;
    use std::{cell::RefCell, rc::Rc};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::{JsFuture, spawn_local};

    /// the speeds boards are built with
    const SPEEDS: [u32; 3] = [115_200, 250_000, 500_000];
    const PIECE: f64 = 65_536.0;

    struct Print { blob: web_sys::Blob, at: f64, rest: Vec<u8>, file: String, layers: Option<u32> }
    struct Line { port: JsValue, writer: JsValue, reader: JsValue, talk: Marlin, print: Option<Print>, awake: JsValue, over: bool, /** somebody is writing right now */ speaks: bool, /** warmed up from here: when something was pressed last */ touched: Option<u64>, /** so often it was told to cool since then, and when last */ cooled: (u32, u64), /** the button that was pressed last */ what: String, /** heat from before "warm" was pressed: if that is refused it is still there */ before: Option<u64> }
    thread_local! { static LINE: RefCell<Option<Rc<RefCell<Line>>>> = const { RefCell::new(None) }; }

    fn get(o: &JsValue, k: &str) -> JsValue { Reflect::get(o, &k.into()).unwrap_or(JsValue::UNDEFINED) }
    fn now() -> u64 { js_sys::Date::now() as u64 }
    fn serial() -> Option<JsValue> { Some(get(&window().navigator(), "serial")).filter(JsValue::is_object) }
    fn call(o: &JsValue, k: &str) -> JsValue { get(o, k).dyn_into::<js_sys::Function>().ok().and_then(|f| f.call0(o).ok()).unwrap_or(JsValue::UNDEFINED) }
    fn with_key(k: &str, v: JsValue) -> Object { let o = Object::new(); let _ = Reflect::set(&o, &k.into(), &v); o }
    pub fn able() -> bool { serial().is_some() }
    fn line() -> Option<Rc<RefCell<Line>>> { LINE.with_borrow(Clone::clone) }
    /// A print comes out of this page, or the printer is hot because of it: nothing may be let go.
    pub fn busy() -> bool { line().is_some_and(|l| { let l = l.borrow(); l.touched.is_some() || l.talk.state.has_job() }) }

    /// The person chooses the cable in the browser's own list; then the board is greeted, at one speed after the other.
    pub async fn open() -> Result<(), Trouble> {
        let s = serial().ok_or_else(|| Trouble::new("unsupported", "This browser can't use a USB cable.", "Chrome and Edge on a computer or Chromebook can."))?;
        close().await;
        let port = later(&s, "requestPort", &Array::new()).await.ok_or_else(|| Trouble::new("canceled", "No printer was chosen.", "If the list was empty: is the printer on, and is the cable one for data? Some only charge."))?;
        for speed in SPEEDS {
            let how = with_key("baudRate", speed.into());
            let _ = Reflect::set(&how, &"bufferSize".into(), &4096.into());
            if later(&port, "open", &Array::of1(&how)).await.is_none() { return Err(Trouble::new("busy", "The cable cannot be opened.", "Close other programs that use it, unplug it, plug it in again and try once more.")) }
            // many boards say nothing before somebody is "ready"
            let _ = later(&port, "setSignals", &Array::of1(&with_key("dataTerminalReady", true.into()))).await;
            let l = Rc::new(RefCell::new(Line { writer: call(&get(&port, "writable"), "getWriter"), reader: call(&get(&port, "readable"), "getReader"), port: port.clone(), talk: Marlin::new(now()), print: None, awake: JsValue::UNDEFINED, over: false, speaks: false, touched: None, cooled: (0, 0), what: String::new(), before: None }));
            LINE.replace(Some(l.clone()));
            spawn_local(listen(l.clone()));
            spawn_local(tick(l.clone()));
            for _ in 0..80 {
                sleep(100).await;
                if l.borrow().over { return Err(Trouble::new("lost", "The printer is not connected any more.", "Check the cable and whether the printer is on.")) }
                if l.borrow().talk.is_open() && !l.borrow().talk.board.firmware.is_empty() { show(&l); return Ok(()) }
            }
            close().await;
        }
        Err(Trouble::new("wrong_printer", "The board does not answer.", "It has to run Marlin. A board with Klipper only talks to its own computer: connect to that one over the network instead."))
    }

    /// What comes in is answered at once, also while the page is in the background: only clocks are slowed down there.
    async fn listen(l: Rc<RefCell<Line>>) {
        let reader = l.borrow().reader.clone();
        loop {
            let r = later(&reader, "read", &Array::new()).await;
            if l.borrow().over { return }
            let bytes = r.as_ref().filter(|r| get(r, "done") != JsValue::TRUE).and_then(|r| get(r, "value").dyn_into::<Uint8Array>().ok());
            let Some(bytes) = bytes else { return gone(&l) };
            l.borrow_mut().talk.hear(&bytes.to_vec(), now());
            speak(&l).await;
        }
    }
    async fn tick(l: Rc<RefCell<Line>>) {
        let mut turn = 0u32;
        while !l.borrow().over {
            sleep(100).await;
            speak(&l).await;
            turn += 1;
            hear_hand(&l);
            if turn.is_multiple_of(10) { watch(&l); show(&l); }
        }
    }
    /// Everything that can go out now. One at a time, or lines could overtake each other.
    async fn speak(l: &Rc<RefCell<Line>>) {
        if std::mem::replace(&mut l.borrow_mut().speaks, true) { return }
        let writer = l.borrow().writer.clone();
        loop {
            feed(l).await;
            let Some(bytes) = ({ let mut x = l.borrow_mut(); if x.over { None } else { x.talk.say(now()) } }) else { break };
            if later(&writer, "write", &Array::of1(&Uint8Array::from(&bytes[..]))).await.is_none() { gone(l); break }
        }
        l.borrow_mut().speaks = false;
    }
    /// The next lines of the file, out of the next piece of it.
    async fn feed(l: &Rc<RefCell<Line>>) {
        loop {
            let piece = {
                let mut x = l.borrow_mut();
                let x = &mut *x;
                let Some(p) = &mut x.print else { return };
                let mut used = 0;
                while x.talk.wants() > 0 {
                    let Some(end) = p.rest[used..].iter().position(|b| *b == b'\n') else { break };
                    x.talk.give(Some(&String::from_utf8_lossy(&p.rest[used..used + end])));
                    used += end + 1;
                }
                p.rest.drain(..used);
                if x.talk.wants() == 0 { return }
                if p.at >= p.blob.size() {
                    if !p.rest.is_empty() { let line = std::mem::take(&mut p.rest); x.talk.give(Some(&String::from_utf8_lossy(&line))); }
                    x.talk.give(None);
                    return;
                }
                let from = p.at;
                p.at = (p.at + PIECE).min(p.blob.size());
                p.blob.slice_with_f64_and_f64(from, p.at)
            };
            // a file that cannot be read any more: a clean end is better than a hot nozzle that stands still
            let Ok(piece) = piece else { l.borrow_mut().talk.stop(); return };
            let Ok(data) = JsFuture::from(piece.array_buffer()).await else { l.borrow_mut().talk.stop(); return };
            if let Some(p) = &mut l.borrow_mut().print { p.rest.extend(Uint8Array::new(&data).to_vec()); }
        }
    }

    /// The board has said whether what was pressed may go out.
    fn hear_hand(l: &Rc<RefCell<Line>>) {
        let (hand, what) = { let mut x = l.borrow_mut(); (x.talk.take_hand(), x.what.clone()) };
        if what == "warm" { let mut x = l.borrow_mut(); x.touched = after(hand, x.touched, x.before); }
        if let Some(t) = told(hand, &what) { with(|a| a.s.net.hand = Some(t)); show(l); render() }
    }
    /// Heat from here goes off after a while without a touch. It is told so again and again until the printer says that it is off, and if that doesn't help
    /// a person has to know.
    fn watch(l: &Rc<RefCell<Line>>) {
        let mut x = l.borrow_mut();
        // a print has its own heat and ends with its own orders
        if x.talk.state.has_job() || x.talk.card == Card::Prints || x.cooled.0 > 0 && heats(&x.talk).iter().all(|h| h.2 <= 0.0) { x.touched = None; x.cooled = (0, 0); }
        let over = x.touched.is_some_and(|t| forgotten(&x.talk, t, now()));
        if !over || now().saturating_sub(x.cooled.1) < 10_000 { return }
        x.cooled = (x.cooled.0 + 1, now());
        x.what = "cool".into();
        for o in orders("cool") { x.talk.order(o); }
        let often = x.cooled.0 == 4;
        drop(x);
        if often { with(|a| a.s.net.hand = Some(Told { what: None, text: "The printer doesn't say that its heat is off.".into(), hint: "Go there and switch it off.".into() })); render() }
    }
    fn show(l: &Rc<RefCell<Line>>) {
        let (p, h) = {
            let x = l.borrow();
            let share = x.print.as_ref().map_or(0.0, |p| (p.at - p.rest.len() as f64) / p.blob.size().max(1.0));
            (printer(&x.talk, x.print.as_ref().map_or("", |p| &p.file), share, x.print.as_ref().and_then(|p| p.layers)), heats(&x.talk))
        };
        crate::diary::looked(&p);
        if !p.mine { let lock = std::mem::replace(&mut l.borrow_mut().awake, JsValue::UNDEFINED); if lock.is_object() { call(&lock, "release"); } }
        let changed = with(|a| { let n = &mut a.s.net; if n.way != crate::network::Way::Cable { return false } let new = n.printers.first() != Some(&p) || n.heats.as_ref() != Some(&h); n.printers = vec![p]; n.heats = Some(h); new });
        if changed { render() }
    }
    fn gone(l: &Rc<RefCell<Line>>) {
        { let mut x = l.borrow_mut(); if x.over { return } x.talk.gone(); x.over = true; }
        show(l);
        LINE.replace(None);
        crate::page::cable_gone();
    }
    /// Lets go of the cable.
    pub async fn close() {
        let Some(l) = LINE.replace(None) else { return };
        // what was warmed up from here goes off first: nobody will watch over it any more
        if l.borrow_mut().touched.take().is_some() && !l.borrow().over {
            for o in orders("cool") { l.borrow_mut().talk.order(o); }
            for _ in 0..8 { speak(&l).await; sleep(100).await; }
        }
        let (port, reader, writer, lock) = { let mut x = l.borrow_mut(); x.over = true; (x.port.clone(), x.reader.clone(), x.writer.clone(), x.awake.clone()) };
        let _ = later(&reader, "cancel", &Array::new()).await;
        call(&reader, "releaseLock");
        call(&writer, "releaseLock");
        if lock.is_object() { call(&lock, "release"); }
        let _ = later(&port, "close", &Array::new()).await;
    }

    /// Prints it. Only after the person has said that the plate is empty.
    pub async fn send(name: &str, blob: &web_sys::Blob) -> Result<(), Trouble> {
        let l = line().ok_or_else(|| Trouble::new("lost", "The printer is not connected any more.", "Check the cable and whether the printer is on."))?;
        let text = |from: f64, to: f64| { let b = blob.slice_with_f64_and_f64(from, to).ok(); async move { JsFuture::from(b?.text()).await.ok()?.as_string() } };
        let (head, end) = (text(0.0, PIECE).await.unwrap_or_default(), text((blob.size() - PIECE).max(0.0), blob.size()).await.unwrap_or_default());
        {
            let mut x = l.borrow_mut();
            if x.talk.card == Card::Prints { return Err(Trouble::new("busy", PRINTS.0, PRINTS.1)) }
            if !x.talk.begin() { return Err(Trouble::new("busy", "The printer is not free right now.", "Wait until it is done.")) }
            x.print = Some(Print { blob: blob.clone(), at: 0.0, rest: Vec::new(), file: name.into(), layers: layers(&head).or_else(|| layers(&end)) });
        }
        // the board is asked once more whether its card prints, before the first line
        speak(&l).await;
        while l.borrow().talk.unchecked() && !l.borrow().over { sleep(100).await; }
        let busy = l.borrow().talk.trouble.clone().filter(|t| t.kind == "busy");
        if let Some(t) = busy {
            { let mut x = l.borrow_mut(); x.talk.forgive(); x.print = None; }
            show(&l);
            return Err(Trouble::new("busy", t.text, t.hint))
        }
        // the screen stays on, so that the computer does not fall asleep; the browser may refuse
        let lock = later(&get(&window().navigator(), "wakeLock"), "request", &Array::of1(&"screen".into())).await;
        l.borrow_mut().awake = lock.unwrap_or(JsValue::UNDEFINED);
        show(&l);
        spawn_local(async move { speak(&l).await });
        Ok(())
    }
    pub fn order(what: &str) {
        let Some(l) = line() else { return };
        { let mut x = l.borrow_mut(); match what { "pause" => x.talk.pause(), "resume" => x.talk.resume(), _ => x.talk.stop() } }
        show(&l);
    }
    pub fn act(what: &str) {
        let Some(l) = line() else { return };
        with(|a| a.s.net.hand = None);
        if l.borrow().talk.state.has_job() { return }
        // the person has looked at the printer: the same once more
        let again = what == "sure";
        {
            let mut x = l.borrow_mut();
            if again { x.talk.assure(now()); }
            let what = if again { x.what.clone() } else { what.to_owned() };
            x.before = x.touched;
            x.touched = match what.as_str() { "warm" => Some(now()), "cool" => None, _ => x.touched.map(|_| now()) };
            x.cooled = (0, 0);
            for o in orders(&what) { x.talk.order(o); }
            x.what = what;
        }
        render();
        spawn_local(async move { speak(&l).await });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::sound;
    use station::marlin::Doubt;

    /// A board that answers everything with ok.
    fn board() -> Marlin {
        let mut m = Marlin::new(0);
        let mut t = 2_000;
        assert!(m.say(t).is_some());
        m.hear(b"ok\n", t);
        for _ in 0..20 {
            t += 10;
            let Some(b) = m.say(t) else { continue };
            m.hear(if String::from_utf8_lossy(&b).contains("M115") { b"FIRMWARE_NAME:Marlin 2.1 MACHINE_TYPE:Ender-3 <b> EXTRUDER_COUNT:1\nok T:21.5 /0.0 B:22.0 /60.0\n" } else { b"ok\n" }, t);
        }
        m
    }

    #[test]
    fn a_printer_like_any_other() {
        let mut m = board();
        let p = printer(&m, "", 0.0, None);
        assert_eq!((p.name.as_str(), p.state.as_str(), p.is_free(), p.job.clone()), ("Ender-3 <b>", "idle", true, None));
        assert_eq!(heats(&m), [("Nozzle".to_string(), 21.5, 0.0), ("Plate".to_string(), 22.0, 60.0)]);
        assert!(m.begin());
        let mut t = 3_000;
        while m.unchecked() { t += 10; if m.say(t).is_some() { m.hear(b"Not SD printing\nok\n", t); } assert!(t < 30_000); }
        let p = printer(&m, "box.gcode", 0.256, Some(12));
        assert_eq!((p.state.as_str(), p.mine, p.is_free(), p.job.unwrap().percent), ("preparing", true, false, Some(25.6)), "the plate is cold");
        m.gone();
        let p = printer(&m, "box.gcode", 0.3, None);
        assert_eq!((p.state.as_str(), p.online, p.trouble.len()), ("failed", false, 1));
    }

    #[test]
    fn warm_for_half_an_hour() {
        let mut m = board();
        let (begun, half) = (1_000_000, 30 * 60_000);
        assert!(!forgotten(&m, begun, begun + half - 1) && forgotten(&m, begun, begun + half));
        // a clock that was set back
        assert!(!forgotten(&m, begun, 5));
        assert!(m.begin() && !forgotten(&m, begun, begun + 2 * half), "a print needs its heat");
        m.gone();
        assert!(!forgotten(&Marlin::new(0), begun, begun + 2 * half), "it is cold");
    }

    #[test]
    fn what_is_shown() {
        for h in [first(true), first(false)] { sound(&h); }
        let mut n = Net::default();
        assert_eq!(by_hand(&n), "");
        let m = board();
        (n.heats, n.printers) = (Some(heats(&m)), vec![printer(&m, "", 0.0, None)]);
        let h = by_hand(&n);
        sound(&h);
        assert!(h.contains("Nozzle: 22 °C, Plate: 22 °C of 60") && h.contains("cable:home"), "{h}");
        n.printers[0].state = "printing".into();
        assert!(!by_hand(&n).contains("cable:home"));
        for (b, ..) in PAD { assert!(!orders(b).is_empty() && orders(b).iter().all(|o| station::marlin::clean(o).is_some()), "{b}"); }
        assert!(orders("else").is_empty());
        // heat from before outlives a second "warm" that is refused (kernel)
        for no in [Hand::Late, Hand::Ask(Doubt::Card), Hand::Ask(Doubt::Heat)] { assert_eq!((after(no, Some(9), Some(4)), after(no, Some(9), None)), (Some(9), None)); }
        assert_eq!((after(Hand::Sent, Some(9), None), after(Hand::Waits, Some(9), None), after(Hand::Prints, Some(9), Some(4))), (Some(9), Some(9), None));
        // beside a print from the card, and with a board that can't say
        for hand in [Hand::None, Hand::Waits, Hand::Sent] { assert_eq!(told(hand, "home"), None); }
        n.printers[0].state = "idle".into();
        n.hand = told(Hand::Prints, "home");
        let h = by_hand(&n);
        sound(&h);
        assert!(h.contains("<b>The printer is printing from its own card.</b>") && h.contains("cable:home"), "{h}");
        for doubt in [Doubt::Card, Doubt::Stands, Doubt::Heat] {
            n.hand = told(Hand::Ask(doubt), "home");
            let h = by_hand(&n);
            sound(&h);
            assert!(h.contains("<b>Is nothing printing right now?</b><p>") && h.contains("cable:sure") && !h.contains("cable:home"), "{h}");
        }
        let mut m = board();
        m.card = Card::Prints;
        let p = printer(&m, "", 0.0, None);
        assert_eq!((p.state.as_str(), p.stage.as_str(), p.is_free(), p.mine), ("busy", "Printing from its card", false, false));
        assert_eq!((layers("a\n; total layers count = 120\nb"), layers("; total layer number: 7\n"), layers("G1")), (Some(120), Some(7), None));
    }
}
