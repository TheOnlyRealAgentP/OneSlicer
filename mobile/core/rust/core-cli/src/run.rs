//! Runs the steps.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use core_api::Engine;
use serde_json::{Map, Value, json};

use crate::host::{Event, Rule, Shared, Talk, TalkKind, short};
use crate::script::{self, Step};
use crate::view::{Frame, ViewThread, write_png};
use crate::watch::Watch;

/// Why a step failed. `hangs`: something never came; the core may be stuck, so nothing more is tried.
#[derive(Debug)]
pub struct Failure {
    pub text: String,
    pub hangs: bool,
}

impl<T: ToString> From<T> for Failure {
    fn from(e: T) -> Failure {
        Failure { text: e.to_string(), hangs: false }
    }
}

type Outcome = Result<Value, Failure>;

pub struct Settings {
    /// longest time for one step
    pub limit: Duration,
    pub picture: (u32, u32),
    /// where files with a relative name go
    pub out: PathBuf,
    pub verbose: bool,
    pub quiet: bool,
    pub keep_going: bool,
}

pub struct Runner<'a> {
    engine: &'a Engine,
    shared: Arc<Shared>,
    settings: &'a Settings,
    watch: &'a Watch,
    view: Option<ViewThread>,
    vars: BTreeMap<String, Value>,
    /// the result of the last step
    last: Value,
    /// the events since the last step that is no `wait`
    seen: Vec<Event>,
    record: Option<Box<dyn Write>>,
    pub failed: u32,
    pub done: u32,
}

fn text(args: &Value, key: &str) -> Option<String> {
    match args {
        Value::String(s) => Some(s.clone()), // `gcode "a.gcode"`: the text is the one that matters most
        _ => args[key].as_str().map(str::to_owned),
    }
}

fn need(args: &Value, key: &str) -> Result<String, Failure> {
    text(args, key).ok_or_else(|| format!("this step needs \"{key}\"").into())
}

impl<'a> Runner<'a> {
    pub fn new(engine: &'a Engine, shared: Arc<Shared>, settings: &'a Settings, watch: &'a Watch, vars: BTreeMap<String, Value>, record: Option<Box<dyn Write>>) -> Self {
        Runner { engine, shared, settings, watch, view: None, vars, last: Value::Null, seen: Vec::new(), record, failed: 0, done: 0 }
    }

    pub fn set(&mut self, name: &str, value: Value) {
        self.vars.insert(name.to_owned(), value);
    }

    /// Runs the steps of one script. `false`: one failed (the rest is left out unless --keep-going).
    pub fn run(&mut self, name: &str, steps: &[Step]) -> bool {
        for step in steps {
            let place = format!("{name}:{}", step.line);
            let start = Instant::now();
            self.watch.begin(&format!("{place} {}", step.name), self.settings.limit);
            let outcome = script::fill(&step.args, &self.vars).map_err(Failure::from).and_then(|args| self.step(step, &args));
            self.watch.end();
            let ms = start.elapsed().as_secs_f64() * 1000.;
            let talks = self.shared.take_talks();
            let outcome = judge(step, outcome, &talks);
            self.done += 1;
            self.write_record(&place, step, ms, &outcome, &talks);
            match outcome {
                Ok(v) => {
                    if !self.settings.quiet {
                        println!("ok    {place} {}  {ms:.0} ms{}", step.name, if self.settings.verbose { format!("  {}", short(&v, 400)) } else { String::new() });
                    }
                    self.last = v;
                }
                Err(e) => {
                    self.failed += 1;
                    println!("FAILED {place} {} {}\n      {}", step.name, short(&step.args, 300), e.text.replace('\n', "\n      "));
                    if e.hangs {
                        crate::end(crate::HANGS);
                    }
                    if !self.settings.keep_going {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn write_record(&mut self, place: &str, step: &Step, ms: f64, outcome: &Outcome, talks: &[Talk]) {
        let Some(out) = &mut self.record else { return };
        let mut line = json!({"at": place, "step": step.name, "args": step.args, "ms": (ms * 10.).round() / 10.});
        match outcome {
            Ok(v) => line["result"] = v.clone(),
            Err(e) => line["error"] = json!(e.text),
        }
        if !talks.is_empty() {
            line["dialogs"] = talks.iter().map(|t| json!({"request": t.request, "reply": t.reply})).collect();
        }
        line["memory_peak_mb"] = json!(crate::watch::peak_memory_mb());
        let _ = writeln!(out, "{line}").and_then(|_| out.flush());
    }

    fn step(&mut self, step: &Step, args: &Value) -> Outcome {
        // events that came between two steps still count for a `wait` or `never` that follows
        if step.name != "wait" && step.name != "never" && step.name != "expect" && step.name != "keep" && step.name != "show" && step.name != "write" {
            self.pump(Duration::ZERO);
            self.seen.clear();
        }
        if step.is_command() {
            let args = if args.is_null() { json!({}) } else { args.clone() };
            let result = self.engine.call(&step.name, &args).map_err(Failure::from);
            self.pump(Duration::ZERO);
            return result;
        }
        match step.name.as_str() {
            "printer" => self.printer(args),
            "slice" => self.slice(args),
            "gcode" => self.gcode(args),
            "preview" => self.preview(args),
            "layers" => {
                let one = |k: &str| args[k].as_u64().or_else(|| args.as_u64());
                let to = one("to").ok_or("this step needs \"to\", the top layer")?;
                self.preview_set(json!({"layer_range": [args["from"].as_u64().unwrap_or(0), to]}))
            }
            "picture" => self.picture(args),
            "touch" => {
                let action = need(args, "do")?;
                Ok(self.engine.core().view(&action, &if args.is_object() { args.clone() } else { json!({}) })?)
            }
            "wait" => self.wait(args),
            "never" => self.never(args),
            "cancel" => self.cancel(args),
            "answer" => self.answer(args),
            "try" => self.try_file(args),
            "presets" => self.presets(args),
            "strength" => self.strength(args),
            "setups" => {
                let mut file = std::fs::File::create(self.file(&need(args, "file")?))?;
                // some printers come with a question: always the first answer, and what it changed is not kept for the next one
                self.shared.add_rule(Rule { needle: "unsaved_changes".into(), button: None, reply: json!({"action": "discard"}).as_object().cloned().unwrap_or_default(), times: None });
                self.shared.add_rule(Rule { needle: "Firmware Retraction".into(), button: Some(json!("Yes")), reply: Map::new(), times: None });
                Ok(crate::setups::run(self.engine, args["part"].as_str().unwrap_or("0/1"), args["maker"].as_str(), &mut file)?)
            }
            "print_file" => print_file(&std::fs::read_to_string(self.file(&need(args, "file")?))?),
            "expect" => self.expect(args),
            "keep" => {
                let (name, at) = (need(args, "name")?, args["at"].as_str().unwrap_or(""));
                let v = script::at(&self.last, at).ok_or_else(|| format!("the last result has nothing at \"{at}\""))?.clone();
                self.vars.insert(name, v);
                Ok(std::mem::take(&mut self.last))
            }
            "show" | "write" => {
                let at = if step.name == "show" { text(args, "at") } else { args["at"].as_str().map(str::to_owned) }.unwrap_or_default();
                let v = script::at(&self.last, &at).ok_or_else(|| format!("the last result has nothing at \"{at}\""))?;
                let out = serde_json::to_string_pretty(v)?;
                match step.name.as_str() {
                    "show" => println!("{out}"),
                    _ => std::fs::write(self.file(&need(args, "file")?), out + "\n")?,
                }
                Ok(std::mem::take(&mut self.last))
            }
            "idle" => {
                let quiet = Duration::from_millis(args["ms"].as_u64().unwrap_or(200));
                let end = Instant::now() + self.settings.limit;
                while self.pump(quiet) {
                    if Instant::now() > end {
                        return Err(Failure { text: "the core never became quiet".into(), hangs: true });
                    }
                }
                Ok(Value::Null)
            }
            "copy" => {
                std::fs::copy(need(args, "file")?, need(args, "to")?)?;
                Ok(Value::Null)
            }
            "same" => {
                let (a, b) = (need(args, "file")?, need(args, "as")?);
                if std::fs::read(&a)? != std::fs::read(&b)? { return Err(format!("{a} is no longer the same as {b}").into()) }
                Ok(Value::Null)
            }
            "sleep" => {
                std::thread::sleep(Duration::from_millis(args["ms"].as_u64().or(args.as_u64()).unwrap_or(100)));
                Ok(Value::Null)
            }
            other => Err(format!("there is no step \"{other}\" (core_cli --help lists them)").into()),
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.settings.out.join(name)
    }

    /// Takes the events that came, runs what the core wants to be run on this thread. `false`: nothing came in time.
    fn pump(&mut self, limit: Duration) -> bool {
        let events = self.shared.take_events(limit);
        let any = !events.is_empty();
        for e in events {
            if e.kind == "call_after" {
                if let Err(e) = self.engine.call("core.call_after", &json!({})) {
                    eprintln!("  core.call_after: {e}");
                }
            } else {
                self.seen.push(e);
            }
        }
        any
    }

    /// Waits until an event fits; it is taken out of the list.
    fn wait_for(&mut self, what: &str, limit: Duration, fits: impl Fn(&Event) -> bool) -> Result<Event, Failure> {
        let end = Instant::now() + limit;
        loop {
            self.pump(Duration::ZERO);
            if let Some(i) = self.seen.iter().position(&fits) {
                return Ok(self.seen.remove(i));
            }
            let now = Instant::now();
            if now >= end {
                return Err(Failure { text: format!("{what} did not come within {:.0} s", limit.as_secs_f64()), hangs: true });
            }
            self.pump((end - now).min(Duration::from_millis(200)));
        }
    }

    fn wait(&mut self, args: &Value) -> Outcome {
        let kind = need(args, "event")?;
        let limit = args["limit"].as_f64().map_or(self.settings.limit, Duration::from_secs_f64);
        let with = args["with"].clone();
        let e = self.wait_for(&format!("the event \"{kind}\""), limit, |e| e.kind == kind && includes(&e.data, &with))?;
        Ok(e.data)
    }

    /// What must not come: looks at the events since the last command, and waits a moment for stragglers.
    fn never(&mut self, args: &Value) -> Outcome {
        let kind = need(args, "event")?;
        let end = Instant::now() + Duration::from_millis(args["ms"].as_u64().unwrap_or(300));
        loop {
            self.pump(Duration::ZERO);
            if let Some(e) = came(&self.seen, &kind, &args["with"]) {
                return Err(format!("the event \"{kind}\" came: {}", short(&e.data, 500)).into());
            }
            let now = Instant::now();
            if now >= end {
                return Ok(Value::Null);
            }
            self.pump((end - now).min(Duration::from_millis(100)));
        }
    }

    /// Adds the printer through the setup wizard's own commands when it is not there yet, and chooses it.
    fn printer(&mut self, args: &Value) -> Outcome {
        let name = need(args, "name")?;
        let call = |c: &str, a: Value| self.engine.call(c, &a);
        let is_there = |list: &Value| list.as_array().is_some_and(|l| l.iter().any(|p| p["name"] == name.as_str()));
        if !is_there(&call("presets.list", json!({"type": "printer", "all": true}))?) {
            call("guide.open", json!({"page": "models_only"}))?;
            let say = |m: Value| call("guide.message", json!({"message": m.to_string()}));
            let answer = say(json!({"command": "request_userguide_profile"}))?;
            let script = answer["scripts"][0].as_str().unwrap_or_default();
            let profile: Value = serde_json::from_str(script.trim_start_matches("HandleStudio(").trim_end_matches(')'))?;
            let profile = &profile["response"];
            let model = profile["machine"][&name]["model"].as_str().ok_or_else(|| format!("no printer is called \"{name}\""))?;
            // the page sends every chosen model, the ones from before too
            let mut models: Vec<Value> = profile["model"].as_array().into_iter().flatten()
                .filter(|m| m["nozzle_selected"].as_str().is_some_and(|s| !s.is_empty())).map(|m| json!({"model": m["model"]})).collect();
            models.push(json!({"model": model}));
            say(json!({"command": "save_userguide_models", "data": models}))?;
            if say(json!({"command": "user_guide_finish"}))?["close"] != "ok" {
                return Err(format!("the printer \"{name}\" could not be added").into());
            }
        }
        let mut state = call("presets.select", json!({"type": "printer", "name": name}))?;
        if state["printer"]["name"] != name.as_str() {
            return Err(format!("\"{}\" is chosen instead of \"{name}\"", state["printer"]["name"].as_str().unwrap_or_default()).into());
        }
        if let Some(process) = args["process"].as_str() {
            state = call("presets.select", json!({"type": "print", "name": process}))?;
            if state["print"]["name"] != process {
                return Err(format!("\"{}\" is chosen instead of \"{process}\"", state["print"]["name"].as_str().unwrap_or_default()).into());
            }
        }
        for (slot, filament) in args["filaments"].as_array().into_iter().flatten().enumerate() {
            while state["filaments"].as_array().is_some_and(|f| f.len() <= slot) {
                state = call("presets.filament_count", json!({"delta": 1}))?;
            }
            state = call("presets.select", json!({"type": "filament", "slot": slot, "name": filament}))?;
            if state["filaments"][slot]["name"] != *filament {
                return Err(format!("filament {} is \"{}\" instead of {filament}", slot + 1, state["filaments"][slot]["name"].as_str().unwrap_or_default()).into());
            }
        }
        self.pump(Duration::ZERO);
        Ok(state)
    }

    fn slice(&mut self, args: &Value) -> Outcome {
        let expected = args["expect"].as_str().unwrap_or("done");
        let start = Instant::now();
        let events = self.slice_events(args)?;
        let end = events.last().map(|e| e.data["canceled"].clone()).unwrap_or_default();
        let states = |s: &str| events.iter().filter(|e| e.kind == "slice" && e.data["state"] == s).map(|e| e.data.clone()).collect::<Vec<_>>();
        let mut plates: Vec<Value> = ["done", "error", "empty", "canceled"].iter().flat_map(|s| states(s)).collect();
        plates.sort_by_key(|p| p["plate"].as_i64());
        let mut warnings: Vec<Value> = Vec::new();
        for w in states("warning").into_iter().map(|w| w["text"].clone()).chain(plates.iter().flat_map(|p| p["warnings"].as_array().cloned().unwrap_or_default())) {
            if w.as_str().is_some_and(|t| !t.is_empty()) && !warnings.contains(&w) {
                warnings.push(w);
            }
        }
        for p in &plates {
            let state = p["state"].as_str().unwrap_or_default();
            if state != expected {
                return Err(format!("plate {}: {state} instead of {expected}: {}", p["plate"], p["text"].as_str().unwrap_or("no reason was given")).into());
            }
        }
        if plates.is_empty() && expected != "canceled" {
            return Err("slicing ended without a result".into());
        }
        Ok(json!({"plates": plates, "warnings": warnings, "canceled": end, "progress_events": states("progress").len(),
                  "seconds": (start.elapsed().as_secs_f64() * 1000.).round() / 1000.}))
    }

    /// Slices and gives every event up to the end.
    fn slice_events(&mut self, args: &Value) -> Result<Vec<Event>, Failure> {
        let mut request = json!({});
        if let Some(p) = args.get("plate") {
            request["plate"] = p.clone();
        }
        let started = self.engine.call("slice.start", &request)?;
        if started != true {
            return Err(format!("slicing did not start: {started}").into());
        }
        if let Some(ms) = args["cancel_after_ms"].as_u64() {
            let end = Instant::now() + Duration::from_millis(ms);
            while Instant::now() < end && !self.seen.iter().any(|e| e.kind == "slice_finished") {
                self.pump(end.saturating_duration_since(Instant::now()));
            }
            self.engine.call("slice.cancel", &json!({}))?;
        }
        let end = self.wait_for("the end of slicing", self.settings.limit, |e| e.kind == "slice_finished")?;
        let mut events = std::mem::take(&mut self.seen);
        events.push(end);
        Ok(events)
    }

    /// The strengths and extras as the app does them (lookkit/src/easy.rs): what the person does, or nothing to only look. Values set by hand that
    /// would go are told in "lost", and nothing happens until the step says "sure".
    fn strength(&mut self, args: &Value) -> Outcome {
        let mut asks = json!({});
        if args.is_object() {
            let v = self.engine.call("strength.values", &lookkit::easy::asked())?;
            let r = lookkit::easy::profile(&json!({"choice": v["choice"], "state": v, "act": args}));
            if let Some(e) = r["error"].as_str() { return Err(e.into()) }
            asks = json!({"lost": r["lost"], "asks": r["asks"]});
            if args["sure"] == true || r["lost"].as_array().is_none_or(Vec::is_empty) {
                let mut q = r["set"].clone();
                q["choice"] = r["text"].clone();
                self.engine.call("strength.set", &q)?;
            }
        }
        let v = self.engine.call("strength.values", &lookkit::easy::asked())?;
        let mut told = lookkit::easy::profile(&json!({"choice": v["choice"], "state": v}));
        (told["lost"], told["asks"], told["kept"]) = (asks["lost"].clone(), asks["asks"].clone(), v["choice"].clone());
        Ok(told)
    }

    fn gcode(&mut self, args: &Value) -> Outcome {
        let path = self.file(&need(args, "file")?);
        let mut request = json!({"path": path});
        if let Some(p) = args.get("plate") {
            request["plate"] = p.clone();
        }
        self.engine.call("slice.export_gcode", &request)?;
        let bytes = std::fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?.len();
        if bytes == 0 {
            return Err(format!("{} is empty", path.display()).into());
        }
        Ok(json!({"path": path, "bytes": bytes}))
    }

    /// Runs a command and presses the Cancel button it shows meanwhile, from another thread as the app does.
    fn cancel(&mut self, args: &Value) -> Outcome {
        let command = need(args, "do")?;
        let (after, within) = (Duration::from_millis(args["after_ms"].as_u64().unwrap_or(0)), args["within_ms"].as_f64().unwrap_or(1000.));
        let done = std::sync::atomic::AtomicBool::new(false);
        let (core, shared) = (self.engine.core().clone(), &self.shared);
        let (result, end, pressed) = std::thread::scope(|s| {
            let hand = s.spawn(|| {
                let wait = Duration::from_millis(2);
                loop {
                    if done.load(std::sync::atomic::Ordering::Relaxed) {
                        return Ok(None);
                    }
                    if let Some(button) = shared.offered() {
                        std::thread::sleep(after);
                        let at = Instant::now();
                        return core.call_pure(&button, &json!({})).map(|_| Some(at));
                    }
                    std::thread::sleep(wait);
                }
            });
            let result = self.engine.call(&command, &if args["with"].is_object() { args["with"].clone() } else { json!({}) });
            let end = Instant::now();
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            (result, end, hand.join().unwrap_or(Ok(None)))
        });
        self.pump(Duration::ZERO);
        let Some(at) = pressed.map_err(|e| format!("Cancel does not work: {e}"))? else { return Err("it showed no Cancel button before it was done".into()) };
        let late = end.saturating_duration_since(at).as_secs_f64() * 1000.;
        if end < at {
            return Err("it was done before Cancel was pressed".into());
        }
        if late > within {
            return Err(format!("it went on for {late:.0} ms after Cancel").into());
        }
        Ok(json!({"late_ms": late, "result": result.as_ref().ok(), "error": result.as_ref().err().map(|e| e.to_string())}))
    }

    /// Lets the view thread draw until the picture stays the same; the engine's calls go on meanwhile.
    fn draw(&mut self, size: (u32, u32), first: bool) -> Result<Frame, Failure> {
        let core = self.engine.core().clone();
        let answer = self.view.get_or_insert_with(|| ViewThread::start(core)).draw(size, self.settings.limit, first);
        loop {
            match answer.recv_timeout(Duration::from_millis(20)) {
                Ok(r) => return Ok(r?),
                Err(RecvTimeoutError::Timeout) => _ = self.pump(Duration::ZERO),
                Err(RecvTimeoutError::Disconnected) => return Err("the view thread ended".into()),
            }
        }
    }

    /// Shows the sliced plate and gives what the legend and the sliders show (Preview.cpp: info).
    fn preview(&mut self, args: &Value) -> Outcome {
        let plate = args["plate"].as_u64().or(args.as_u64()).unwrap_or(0);
        self.engine.core().view("preview", &json!({"on": true, "plate": plate}))?;
        let mut set = args.as_object().cloned().unwrap_or_default();
        set.remove("plate");
        let info = self.preview_set(Value::Object(set))?;
        if info["plate"] != plate {
            return Err(format!("the preview shows plate {} instead of {plate}", info["plate"]).into());
        }
        Ok(info)
    }

    fn preview_set(&mut self, set: Value) -> Outcome {
        self.pump(Duration::ZERO);
        self.seen.retain(|e| e.kind != "preview");
        self.engine.core().view("preview_set", &set)?;
        self.draw(self.settings.picture, false)?;
        self.pump(Duration::ZERO);
        let info = self.seen.iter().rev().find(|e| e.kind == "preview").map(|e| e.data.clone());
        match info {
            Some(i) if i["loaded"] == true => Ok(i),
            Some(_) => Err("the preview is empty: the plate is not sliced".into()),
            None => Err("the preview said nothing".into()),
        }
    }

    fn picture(&mut self, args: &Value) -> Outcome {
        let path = self.file(&need(args, "file")?);
        let core = self.engine.core().clone();
        if let Some(on) = args.get("preview") {
            let plate = on.as_u64().or(args["plate"].as_u64()).unwrap_or(0);
            core.view("preview", &json!({"on": on.as_bool().unwrap_or(true), "plate": plate}))?;
        }
        let side = |k: &str, d: u32| args[k].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(d);
        let size = (side("width", self.settings.picture.0), side("height", self.settings.picture.1));
        let first = args["first"] == true;
        if !first { self.draw(size, false)?; } // the camera's commands need to know the window's size and the bed
        for (key, action, arg) in [("view", "view", "name"), ("zoom_to", "zoom_to", "what")] {
            if let Some(v) = args.get(key) {
                core.view(action, &json!({arg: v}))?;
            }
        }
        if let Some(camera) = args.get("camera") {
            core.view("camera", camera)?;
        }
        let frame = self.draw(size, first)?;
        write_png(&path, &frame)?;
        let first = &frame.rgba[..3];
        if frame.rgba.chunks_exact(4).all(|p| &p[..3] == first) {
            return Err(format!("the picture {} is empty: every pixel has the color {first:?}", path.display()).into());
        }
        Ok(json!({"path": path, "width": frame.width, "height": frame.height, "renderer": frame.renderer, "frames": frame.frames,
                  "frame_ms": (frame.last_ms * 10.).round() / 10.}))
    }

    /// Opens a file nobody vouches for, the way the app does it, slices and draws what came of it. Refusing the file with
    /// words is a good result; the step only fails when the core hangs. Every dialog is closed as if nobody was there.
    fn try_file(&mut self, args: &Value) -> Outcome {
        let file = need(args, "file")?;
        let ending = file.rsplit('.').next().unwrap_or_default().to_lowercase();
        self.engine.call("project.new", &json!({"skip_confirm": true}))?;
        let opened = match ending.as_str() {
            "zip" => self.engine.call("zip.list", &json!({"path": file})).and_then(|l| self.engine.call("zip.extract", &json!({"path": file, "entries": l["entries"]}))),
            "svg" => self.engine.call("svg.open", &json!({"path": file, "type": "part"})),
            _ => self.engine.call("project.load", &json!({"paths": [file], "new_project": ending == "3mf"})),
        };
        self.pump(Duration::ZERO);
        let mut out = json!({"said": self.shared.peek_messages()});
        let state = match opened {
            Ok(state) => state,
            Err(e) => {
                out["refused"] = json!(e.to_string());
                return Ok(out);
            }
        };
        if let Some(e) = state["error"].as_str() {
            out["refused"] = json!(e);
        }
        let objects = state["objects"].as_array().map_or(0, Vec::len);
        out["objects"] = json!(objects);
        if objects == 0 && state["only_gcode"] != true {
            return Ok(out);
        }
        for k in ["facets", "size", "open_edges", "repaired_errors"] {
            out[k] = json!(state["objects"][0][k]);
        }
        if objects > 0 {
            out["slicing"] = match self.slice_events(&json!({"plate": 0})) {
                Ok(events) => {
                    let done = events.iter().rev().find(|e| e.kind == "slice" && ["done", "error", "empty", "canceled"].iter().any(|s| e.data["state"] == *s));
                    done.map_or(Value::Null, |e| json!({"state": e.data["state"], "text": e.data["text"], "time": e.data["time"]}))
                }
                Err(e) if e.hangs => return Err(e),
                Err(e) => json!({"state": "not started", "text": e.text}),
            };
        }
        self.engine.core().view("preview", &json!({"on": objects == 0, "plate": 0}))?;
        let size = self.settings.picture;
        self.draw(size, false)?;
        out["said"] = json!(self.shared.peek_messages());
        Ok(out)
    }

    fn answer(&mut self, args: &Value) -> Outcome {
        if args == "forget" {
            self.shared.clear_rules();
            return Ok(Value::Null);
        }
        let reply = args["reply"].as_object().cloned().unwrap_or_else(Map::new);
        let button = args.get("button").cloned();
        if reply.is_empty() && button.is_none() {
            return Err("this step needs \"button\" or \"reply\"".into());
        }
        let times = args["times"].as_u64().filter(|n| *n > 0);
        self.shared.add_rule(Rule { needle: need(args, "if")?, button, reply, times });
        Ok(Value::Null)
    }

    fn expect(&mut self, args: &Value) -> Outcome {
        let at = args["at"].as_str().unwrap_or("");
        let found = script::at(&self.last, at);
        let all = args.as_object().ok_or("this step needs {\"at\": ..., \"is\": ...}")?;
        if let Some(e) = args.get("exists") {
            if found.is_some() != (*e != false) {
                return Err(format!("\"{at}\" is {}there", if found.is_some() { "" } else { "not " }).into());
            }
            return Ok(std::mem::take(&mut self.last));
        }
        let found = found.ok_or_else(|| format!("the last result has nothing at \"{at}\": {}", short(&self.last, 500)))?;
        for (test, want) in all.iter().filter(|(k, _)| *k != "at") {
            if !holds(found, test, want)? {
                return Err(format!("\"{at}\" is {}, expected: {test} {want}", short(found, 500)).into());
            }
        }
        Ok(std::mem::take(&mut self.last))
    }
}

impl Runner<'_> {
    /// Files with presets, opened the way every version of the program does it (lookkit/src/preset_files.rs; in the app: PresetFiles.kt).
    fn presets(&mut self, args: &Value) -> Outcome {
        let ask = lookkit::preset_files::ask;
        let first = args["first"] != false;
        let root = self.engine.call("presets.folder", &json!({}))?;
        let data = root.as_str().and_then(|r| r.split("/user/").next()).unwrap_or_default().to_string();
        let files: Vec<Value> = args["files"].as_array().map_or(&[][..], |l| l).iter().map(|f| { let f = f.as_str().unwrap_or(""); json!({"path": f, "name": f.rsplit('/').next()}) }).collect();
        let here = || ask(&json!({"do": "here", "root": root}));
        let names = |l: &Value| -> Vec<String> { l.as_array().into_iter().flatten().filter_map(|p| p[1].as_str().map(str::to_string)).collect() };
        let open = ask(&json!({"do": "open", "files": files, "out": self.file("presets"), "plates": format!("{data}/bed_textures"), "own": data}));
        if let Some(e) = open["error"].as_str() { return Err(e.into()) }
        let before = here();
        // the second time: `came` is what the first time gave
        let paths = if first { open["paths"].clone() } else {
            let l = ask(&json!({"do": "again", "presets": open["presets"], "here": before, "came": args["came"]}));
            l.as_array().into_iter().flatten().filter_map(|i| Some(open["paths"][i.as_u64()? as usize].clone())).collect()
        };
        let used = self.engine.call("presets.state", &json!({}))?;
        self.engine.call("configs.import", &json!({"paths": paths, "overwrite": !first}))?;
        let after = here();
        for kind in ["printer", "filament", "print"] {
            let new = |l: &Value| l.as_array().into_iter().flatten().find(|p| p[0] == kind && p[1] == used[kind]["name"]).cloned();
            if used[kind]["dirty"] != true && new(&after).is_some() && new(&before) != new(&after) { self.engine.call("presets.discard", &json!({"type": kind}))?; }
        }
        let have = names(&after);
        let left = first && open["presets"].as_array().into_iter().flatten().any(|p| !have.iter().any(|n| p["name"] == n.as_str()));
        let models = if left { self.engine.call("printer.models", &json!({}))? } else { json!([]) };
        let now = [&used["printer"]["model"], &used["printer"]["variant"]];
        let mut said = ask(&json!({"do": "said", "presets": open["presets"], "before": before, "after": after, "models": models, "now": now, "first": first}));
        said["own"] = json!(have);
        Ok(said)
    }
}

/// Dialogs decide too: an error box or a question without an answer makes the step fail. `!` turns it around.
fn judge(step: &Step, outcome: Outcome, talks: &[Talk]) -> Outcome {
    if step.name == "try" {
        return outcome;
    }
    let words = |t: &Talk| {
        let m = t.request["message"].as_str().map(str::to_owned);
        m.unwrap_or_else(|| short(&t.request, 500))
    };
    let outcome = match outcome {
        Err(e) if e.hangs => return Err(e),
        Err(mut e) => {
            for t in talks.iter().filter(|t| t.kind == TalkKind::Error) {
                e.text.push_str(&format!("\nit said: {}", words(t)));
            }
            Err(e)
        }
        Ok(v) => match talks.iter().find(|t| matches!(t.kind, TalkKind::Error | TalkKind::Open)) {
            Some(t) if t.kind == TalkKind::Error => Err(words(t).into()),
            Some(t) => return Err(format!("the core asks, and no `answer` step fits: {}", short(&t.request, 1500)).into()),
            None => Ok(v),
        },
    };
    if !step.must_fail {
        return outcome;
    }
    match outcome {
        Ok(v) => Err(format!("this should have failed, but it gave {}", short(&v, 300)).into()),
        Err(e) => Ok(json!({"error": e.text})),
    }
}

fn came<'a>(seen: &'a [Event], kind: &str, with: &Value) -> Option<&'a Event> {
    seen.iter().find(|e| e.kind == kind && includes(&e.data, with))
}

/// `want` is in `have`: the same value, or an object with at least these fields.
fn includes(have: &Value, want: &Value) -> bool {
    match (have, want) {
        (_, Value::Null) => true,
        (Value::Object(h), Value::Object(w)) => w.iter().all(|(k, v)| h.get(k).is_some_and(|x| includes(x, v))),
        _ => have == want,
    }
}

fn holds(found: &Value, test: &str, want: &Value) -> Result<bool, Failure> {
    let number = |v: &Value| v.as_f64().ok_or_else(|| Failure::from(format!("{} is not a number", short(v, 100))));
    let count = |v: &Value| match v {
        Value::Array(a) => a.len(),
        Value::Object(o) => o.len(),
        Value::String(s) => s.chars().count(),
        _ => 0,
    };
    Ok(match test {
        "is" => found == want || found.as_f64().zip(want.as_f64()).is_some_and(|(a, b)| a == b),
        "not" => found != want,
        "min" => number(found)? >= number(want)?,
        "max" => number(found)? <= number(want)?,
        // a number and how far away from it is still fine
        "near" => match want.as_array().map(Vec::as_slice) {
            Some([want, limit]) => (number(found)? - number(want)?).abs() <= number(limit)?,
            _ => return Err("\"near\" wants [NUMBER, LIMIT]".into()),
        },
        "count" => count(found) as u64 == want.as_u64().unwrap_or(u64::MAX),
        "count_min" => count(found) as u64 >= want.as_u64().unwrap_or(u64::MAX),
        "has" => match found {
            Value::String(s) => want.as_str().is_some_and(|w| s.contains(w)),
            Value::Array(a) => a.iter().any(|x| includes(x, want)),
            other => includes(other, want),
        },
        other => return Err(format!("\"{other}\" is no test: is, not, min, max, near, count, count_min, has, exists").into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_of_values() {
        let v = json!({"a": [1, 2.5, "x"], "s": "hello world"});
        let ok = |at: &str, t: &str, w: Value| holds(v.pointer(at).unwrap(), t, &w).unwrap();
        assert!(ok("/a/0", "is", json!(1.0)) && !ok("/a/0", "is", json!(2)));
        assert!(ok("/a/1", "min", json!(2.5)) && ok("/a/1", "max", json!(2.5)) && !ok("/a/1", "min", json!(3)));
        assert!(ok("/a/1", "near", json!([2.4, 0.2])) && !ok("/a/1", "near", json!([2.4, 0.01])));
        assert!(holds(&v["s"], "near", &json!([1, 1])).is_err() && holds(&v["a"][0], "near", &json!(1)).is_err());
        assert!(ok("/a", "count", json!(3)) && ok("/a", "has", json!("x")) && !ok("/a", "has", json!("y")));
        assert!(ok("/s", "has", json!("o w")) && ok("", "has", json!({"s": "hello world"})) && ok("/s", "not", json!("")));
        assert!(holds(&v["s"], "min", &json!(1)).is_err() && holds(&v, "bigger", &json!(1)).is_err());
    }

    #[test]
    fn what_must_not_come() {
        let seen = [Event { kind: "toast".into(), data: json!({"text": "Invalid values", "n": 1}) }, Event { kind: "project".into(), data: Value::Null }];
        assert!(came(&seen, "toast", &Value::Null).is_some() && came(&seen, "toast", &json!({"n": 1})).is_some() && came(&seen, "project", &Value::Null).is_some());
        assert!(came(&seen, "toast", &json!({"n": 2})).is_none() && came(&seen, "error", &Value::Null).is_none() && came(&[], "toast", &Value::Null).is_none());
    }

    #[test]
    fn dialogs_decide() {
        let step = |must_fail| Step { line: 1, name: "a.b".into(), args: Value::Null, must_fail };
        let talk = |kind| Talk { request: json!({"message": "broken file"}), reply: json!({}), kind };
        assert!(judge(&step(false), Ok(json!(1)), &[talk(TalkKind::Note)]).is_ok());
        assert_eq!(judge(&step(false), Ok(json!(1)), &[talk(TalkKind::Error)]).unwrap_err().text, "broken file");
        assert_eq!(judge(&step(true), Ok(json!(1)), &[talk(TalkKind::Error)]).unwrap(), json!({"error": "broken file"}));
        assert!(judge(&step(true), Ok(json!(1)), &[]).is_err());
        // an unexpected question is never what a step "should fail" with
        assert!(judge(&step(true), Ok(json!(1)), &[talk(TalkKind::Open)]).is_err());
        assert!(judge(&step(true), Err(Failure { text: "x".into(), hangs: true }), &[]).unwrap_err().hangs);
    }
}

/// What stands in a print file: the settings at its end, the temperatures and fans of each tool, and a number that is the same for the same moves
/// (the head of the file has the date).
fn print_file(text: &str) -> Outcome {
    let (mut settings, mut heats, mut fans) = (serde_json::Map::new(), BTreeMap::<String, Vec<i64>>::new(), BTreeMap::<String, Vec<i64>>::new());
    let (mut tool, mut hash, mut moves) = ("0".to_string(), 0xcbf2_9ce4_8422_2325_u64, 0_u64);
    let note = |m: &mut BTreeMap<String, Vec<i64>>, tool: &str, v: i64| { let l = m.entry(tool.into()).or_default(); if !l.contains(&v) { l.push(v); l.sort_unstable(); } };
    for line in text.lines() {
        if let Some(c) = line.strip_prefix("; ") { if let Some((k, v)) = c.split_once(" = ") { settings.insert(k.into(), json!(v)); } continue }
        let code = line.split(';').next().unwrap_or("").trim();
        if code.is_empty() { continue }
        (moves, hash) = (moves + 1, code.bytes().fold(hash, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)));
        let of = |c: char| code.split_whitespace().skip(1).find_map(|w| w.strip_prefix(c)?.parse::<f64>().ok());
        match code.split_whitespace().next().unwrap_or("") {
            "M104" | "M109" => if let Some(v) = of('S') { note(&mut heats, &of('T').map_or(tool.clone(), |t| t.to_string()), v as i64) },
            // the fan at the part: without a number, or 0
            "M106" => if let (Some(v), true) = (of('S'), of('P').is_none_or(|p| p == 0.)) { note(&mut fans, &tool, (v / 2.55).round() as i64) },
            t if t.len() > 1 && t.starts_with('T') && t[1..].bytes().all(|b| b.is_ascii_digit()) => tool = t[1..].into(),
            _ => {}
        }
    }
    if moves == 0 { return Err("there is nothing in this file that prints".into()) }
    Ok(json!({"settings": settings, "heats": heats, "fans": fans, "lines": moves, "moves": format!("{hash:x}")}))
}
