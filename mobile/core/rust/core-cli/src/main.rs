//! Runs the slicer's core from a script of the app's own commands. See core/tools/core_cli.md.

mod host;
mod run;
mod script;
mod setups;
mod view;
mod watch;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::Arc;
use std::time::{Duration, Instant};

use core_api::Core;
use serde_json::{Value, json};

use host::{CliHost, Shared};
use run::{Runner, Settings};
use script::Step;
use watch::Watch;

/// how the program ends
pub const STEP_FAILED: i32 = 1;
pub const WRONG_USE: i32 = 2;
pub const NO_START: i32 = 3;
pub const HANGS: i32 = 4;

const HELP: &str = "\
core_cli [OPTIONS] SCRIPT...      runs scripts one after the other (- : from the standard input)
core_cli [OPTIONS] -e STEP ...    runs single steps

A step is a line `NAME {JSON}`. A name with a dot is a command of the app (project.load, presets.select, config.set,
slice.export_gcode, project.save ...); core/src has them all. The other steps:
  printer  {\"name\", \"process\", \"filaments\": [...]}      adds the printer if needed and chooses it
  presets  {\"files\": [...], \"first\"}               opens files with presets as the app does; gives what is told
  slice    {\"plate\", \"expect\", \"cancel_after_ms\"}      slices and waits; expect: done, error, empty, canceled
  gcode    {\"file\", \"plate\"}                            saves the print file
  print_file {\"file\"}                                  its settings, the heats and fans of each tool, a number for its moves
  strength {\"strength\"} or {\"extra\", \"on\"} ...        chooses a strength or an extra as the app does; without: how it is
  preview  {\"plate\", \"view_type\", \"layer_range\" ...}  shows the layers; gives the legend and slider values
  layers   {\"from\", \"to\"}                               moves the layer slider
  picture  {\"file\", \"width\", \"height\", \"view\", \"zoom_to\", \"camera\", \"preview\"}   the 3D view as PNG
  touch    {\"do\": \"orbit\", ...}                         hand and mouse in the 3D view (core_api.h: core_view)
  try      {\"file\"}                                     opens a file nobody vouches for, slices and draws what came of it
  answer   {\"if\": TEXT, \"button\": LABEL, \"reply\": {...}, \"times\"}   answers a dialog that contains the text
  wait     {\"event\", \"with\": {...}, \"limit\"}           waits for an event
  cancel   {\"do\": COMMAND, \"with\": {...}, \"after_ms\", \"within_ms\"}   runs a command, presses its Cancel button; it has to end in time (1000)
  expect   {\"at\": \"/json/pointer\", \"is\"|\"not\"|\"min\"|\"max\"|\"near\"|\"count\"|\"count_min\"|\"has\"|\"exists\": ...}   checks the last result
  keep     {\"name\", \"at\"}    puts a part of the last result into ${name}
  copy {\"file\", \"to\"}, same {\"file\", \"as\"}, show, write {\"file\", \"at\"}, idle {\"ms\"}, sleep {\"ms\"}
A `!` in front means: this step has to fail. ${out}, ${here} (the script's folder) and --set names are filled in.

OPTIONS
  --core FILE         the core, liborcacore.so ($CORE_LIB, or beside this program)
  --resources DIR     the resources folder ($CORE_RESOURCES)
  --data DIR          settings, presets, logs; without it a new folder that is deleted at the end
  --out DIR           where files with a relative name go (here)
  --set NAME=TEXT     a variable
  --language CODE     en
  --limit SECONDS     longest time for a step (900)
  --size WxH          the 3D view (1280x800)
  --record FILE       everything as JSON, one line a step
  --keep-going        goes on after a failed step
  -v, --verbose       events, dialogs, results      -q, --quiet  only what fails

Ends with 0: all right, 1: a step failed, 2: wrong use, 3: the core does not start, 4: something hangs.";

fn wrong(text: impl std::fmt::Display) -> ! {
    eprintln!("core_cli: {text}\ncore_cli --help explains it");
    exit(WRONG_USE)
}

/// Ends the program at once: the core's threads may still run, nobody waits for them.
pub fn end(code: i32) -> ! {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    exit(code)
}

struct Options {
    core: PathBuf,
    resources: PathBuf,
    data: Option<PathBuf>,
    language: String,
    record: Option<PathBuf>,
    vars: BTreeMap<String, Value>,
    scripts: Vec<(String, PathBuf, Vec<Step>)>,
    settings: Settings,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut o = Options {
        core: std::env::var_os("CORE_LIB").map(PathBuf::from).unwrap_or_else(beside_me),
        resources: std::env::var_os("CORE_RESOURCES").map(PathBuf::from).unwrap_or_default(),
        data: None,
        language: "en".into(),
        record: None,
        vars: BTreeMap::new(),
        scripts: Vec::new(),
        settings: Settings { limit: Duration::from_secs(900), picture: (1280, 800), out: PathBuf::from("."), verbose: false, quiet: false, keep_going: false },
    };
    let mut single = Vec::new();
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| wrong(format!("{a} needs a value")));
        match a.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                exit(0)
            }
            "--core" => o.core = value().into(),
            "--resources" => o.resources = value().into(),
            "--data" => o.data = Some(value().into()),
            "--out" => o.settings.out = value().into(),
            "--language" => o.language = value(),
            "--record" => o.record = Some(value().into()),
            "--limit" => match value().parse::<f64>() {
                Ok(s) if s > 0. && s < 1e7 => o.settings.limit = Duration::from_secs_f64(s),
                _ => wrong("--limit needs a number of seconds"),
            },
            "--size" => match value().split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
                Some(size) => o.settings.picture = size,
                None => wrong("--size needs WIDTHxHEIGHT"),
            },
            "--set" => match value().split_once('=') {
                Some((k, v)) => _ = o.vars.insert(k.into(), json!(v)),
                None => wrong("--set needs NAME=TEXT"),
            },
            "-e" => single.push(value()),
            "-v" | "--verbose" => o.settings.verbose = true,
            "-q" | "--quiet" => o.settings.quiet = true,
            "--keep-going" => o.settings.keep_going = true,
            "-" => {
                let mut text = String::new();
                if let Err(e) = std::io::stdin().read_to_string(&mut text) {
                    wrong(format!("standard input: {e}"));
                }
                o.scripts.push(("standard input".into(), PathBuf::from("."), read(&text, "standard input")));
            }
            f if f.starts_with('-') => wrong(format!("there is no option {f}")),
            f => {
                let text = std::fs::read_to_string(f).unwrap_or_else(|e| wrong(format!("{f}: {e}")));
                let here = Path::new(f).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_owned();
                let name = Path::new(f).file_name().unwrap_or_default().to_string_lossy().into_owned();
                o.scripts.push((name, here, read(&text, f)));
            }
        }
    }
    if !single.is_empty() {
        let text = single.join("\n");
        o.scripts.push(("-e".into(), PathBuf::from("."), read(&text, "-e")));
    }
    if o.scripts.is_empty() {
        wrong("which script?");
    }
    if o.resources.as_os_str().is_empty() {
        wrong("--resources (or $CORE_RESOURCES) is needed");
    }
    o
}

fn read(text: &str, name: &str) -> Vec<Step> {
    script::parse(text).unwrap_or_else(|(line, e)| wrong(format!("{name}:{line}: {e}")))
}

fn beside_me() -> PathBuf {
    let me = std::env::current_exe().unwrap_or_default();
    me.parent().unwrap_or(Path::new(".")).join("liborcacore.so")
}

fn full(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_owned())
}

fn main() {
    let mut o = options();
    if let Err(e) = std::fs::create_dir_all(&o.settings.out) {
        wrong(format!("{}: {e}", o.settings.out.display()));
    }
    o.settings.out = full(&o.settings.out);
    let temporary = o.data.is_none();
    let data = o.data.clone().unwrap_or_else(|| std::env::temp_dir().join(format!("core_cli-{}", std::process::id())));
    let record: Option<Box<dyn Write>> = o.record.as_ref().map(|p| match std::fs::File::create(p) {
        Ok(f) => Box::new(f) as Box<dyn Write>,
        Err(e) => wrong(format!("{}: {e}", p.display())),
    });
    let shared = Arc::new(Shared::new(o.settings.verbose));
    let watch = Watch::start();
    let start = Instant::now();
    watch.begin("start", o.settings.limit);
    let started = Core::load(&o.core, Box::new(CliHost(shared.clone())))
        .and_then(|core| core.start_with_info(&o.resources, &data, &o.language));
    let (engine, info) = started.unwrap_or_else(|e| {
        println!("FAILED the core does not start: {e}");
        end(NO_START)
    });
    watch.end();
    if !o.settings.quiet {
        println!("core  {} started in {:.0} ms", info["version"].as_str().unwrap_or("?"), start.elapsed().as_secs_f64() * 1000.);
    }
    if let Some(e) = info["error"].as_str().filter(|e| !e.is_empty()) {
        println!("FAILED the presets did not load: {e}");
        end(NO_START);
    }
    let mut runner = Runner::new(&engine, shared, &o.settings, &watch, o.vars.clone(), record);
    runner.set("out", json!(o.settings.out));
    let mut ok = true;
    for (name, here, steps) in &o.scripts {
        runner.set("here", json!(full(here)));
        ok = runner.run(name, steps) && ok;
        if !ok && !o.settings.keep_going {
            break;
        }
    }
    let (done, failed) = (runner.done, runner.failed);
    if !o.settings.quiet || failed > 0 {
        println!("{done} steps, {failed} failed, {:.1} s, at most {} MB of memory", start.elapsed().as_secs_f64(), watch::peak_memory_mb());
    }
    if temporary {
        let _ = std::fs::remove_dir_all(&data);
    }
    end(if failed > 0 { STEP_FAILED } else { 0 })
}
