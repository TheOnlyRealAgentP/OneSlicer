//! Keeps what a build of the core makes out of the test scripts, and compares it with what another build makes.
//! Started by core/tests/golden.sh.

mod diff;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio, exit};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use diff::Report;
use serde_json::{Value, json};

const HELP: &str = "\
core_golden make DIR [OPTIONS]       runs every test script and keeps the results in DIR
core_golden compare DIR [OPTIONS]    runs them again, reports every difference from DIR (new results: DIR.new)
core_golden diff OLD NEW             only compares two folders of results

A script is a file NAME.steps for core_cli. ${models} is the model collection, ${out} the script's own result folder.
Only the time of day may differ. A script that crashes, hangs or fails is a difference by itself.

  --scripts DIR   the scripts        --models DIR   the models
  --cli FILE      core_cli           --only TEXT    scripts with this in their name
  --jobs N        so many at once (2)               --limit SECONDS   longest time for a script (1800)
  --start DIR     a data folder every script starts with a copy of
  --try DIR       also opens every file below this folder with core_cli's step \"try\": broken and hostile files. Each has
                  --try-limit SECONDS (180) and --try-memory MB (3000); more is a failure. May be given several times.

Ends with 0: the same, 1: differences or failures, 2: wrong use.";

fn wrong(text: impl std::fmt::Display) -> ! {
    eprintln!("core_golden: {text}\ncore_golden --help explains it");
    exit(2)
}

struct Options {
    scripts: PathBuf,
    models: PathBuf,
    cli: PathBuf,
    start: Option<PathBuf>,
    only: String,
    jobs: usize,
    limit: Duration,
    tries: Vec<PathBuf>,
    try_limit: Duration,
    try_memory: u64,
}

/// One run of core_cli and where its results go.
struct Job {
    name: String,
    what: Vec<String>,
    limit: Duration,
    memory_mb: u64,
}

/// How one script went.
struct Run {
    name: String,
    end: String,
    seconds: f64,
    memory_mb: u64,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut free = Vec::new();
    let me = std::env::current_exe().unwrap_or_default();
    let mut o = Options {
        scripts: "scripts".into(),
        models: "models".into(),
        cli: me.with_file_name("core_cli"),
        start: None,
        only: String::new(),
        jobs: 2,
        limit: Duration::from_secs(1800),
        tries: Vec::new(),
        try_limit: Duration::from_secs(180),
        try_memory: 3000,
    };
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| wrong(format!("{a} needs a value")));
        match a.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return;
            }
            "--scripts" => o.scripts = value().into(),
            "--models" => o.models = value().into(),
            "--cli" => o.cli = value().into(),
            "--start" => o.start = Some(value().into()),
            "--only" => o.only = value(),
            "--jobs" => o.jobs = value().parse().ok().filter(|n| *n > 0).unwrap_or_else(|| wrong("--jobs needs a number")),
            "--limit" => o.limit = Duration::from_secs(value().parse().unwrap_or_else(|_| wrong("--limit needs seconds"))),
            "--try" => o.tries.push(value().into()),
            "--try-limit" => o.try_limit = Duration::from_secs(value().parse().unwrap_or_else(|_| wrong("--try-limit needs seconds"))),
            "--try-memory" => o.try_memory = value().parse().unwrap_or_else(|_| wrong("--try-memory needs megabytes")),
            f if f.starts_with('-') => wrong(format!("there is no option {f}")),
            f => free.push(f.to_owned()),
        }
    }
    let bad = match free.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["make", dir] => {
            let runs = run_all(&o, Path::new(dir));
            runs.iter().filter(|r| r.end != "0").count()
        }
        ["compare", dir] => {
            let new = PathBuf::from(format!("{}.new", dir.trim_end_matches('/')));
            run_all(&o, &new);
            compare(Path::new(dir), &new, &o.only)
        }
        ["diff", old, new] => compare(Path::new(old), Path::new(new), &o.only),
        _ => wrong("make DIR, compare DIR or diff OLD NEW?"),
    };
    exit(i32::from(bad > 0))
}

fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// A name for a result folder: no odd characters, not too long, still one of a kind.
fn folder_name(s: &str) -> String {
    let plain: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
    if plain == s && s.len() <= 80 {
        return plain;
    }
    let hash = s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3));
    format!("{}_{:08x}", plain.chars().take(60).collect::<String>(), hash as u32)
}

fn jobs(o: &Options) -> Vec<Job> {
    let list = |dir: &Path| std::fs::read_dir(dir).unwrap_or_else(|e| wrong(format!("{}: {e}", dir.display()))).flatten().map(|e| e.path());
    let mut scripts: Vec<PathBuf> = list(&o.scripts).filter(|p| p.extension().is_some_and(|e| e == "steps")).collect();
    scripts.sort();
    let mut all: Vec<Job> = scripts.iter().map(|p| Job { name: stem(p), what: vec![p.to_string_lossy().into_owned()], limit: o.limit, memory_mb: u64::MAX }).collect();
    for dir in &o.tries {
        let mut files: Vec<PathBuf> = list(dir).collect();
        files.sort();
        for f in files {
            let (Some(path), Some(name)) = (f.to_str(), f.file_name()) else { continue };
            let name = format!("try_{}_{}", stem(dir), folder_name(&name.to_string_lossy()));
            let step = format!("try {}", json!({"file": path}));
            all.push(Job { name, what: vec!["--limit".into(), o.try_limit.as_secs().to_string(), "-e".into(), step], limit: o.try_limit + Duration::from_secs(60), memory_mb: o.try_memory });
        }
    }
    all.retain(|j| j.name.contains(&o.only));
    if all.is_empty() {
        wrong("nothing to run");
    }
    all
}

fn run_all(o: &Options, to: &Path) -> Vec<Run> {
    let all = jobs(o);
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..o.jobs {
            s.spawn(|| {
                while let Some(job) = all.get(next.fetch_add(1, Ordering::SeqCst)) {
                    let r = run(o, job, &to.join(&job.name));
                    println!("{} {:<48} {:>7.1} s {:>6} MB{}", if r.end == "0" { "ok    " } else { "FAILED" }, r.name, r.seconds, r.memory_mb, if r.end == "0" { String::new() } else { format!("   ended with {}", r.end) });
                    done.lock().unwrap_or_else(|e| e.into_inner()).push(r);
                }
            });
        }
    });
    let mut runs = done.into_inner().unwrap_or_else(|e| e.into_inner());
    runs.sort_by(|a, b| a.name.cmp(&b.name));
    let bad: Vec<&Run> = runs.iter().filter(|r| r.end != "0").collect();
    println!("{} runs, {} failed", runs.len(), bad.len());
    for r in &bad {
        println!("  {} ended with {}", r.name, r.end);
    }
    runs
}

fn run(o: &Options, job: &Job, dir: &Path) -> Run {
    let out = dir.join("out");
    let _ = std::fs::remove_dir_all(dir);
    let failed = |e: String| Run { name: job.name.clone(), end: e, seconds: 0., memory_mb: 0 };
    if let Err(e) = std::fs::create_dir_all(&out) {
        return failed(e.to_string());
    }
    let data = std::env::temp_dir().join(format!("core_golden-{}-{}", std::process::id(), job.name));
    let _ = std::fs::remove_dir_all(&data);
    if let Some(start) = &o.start && let Err(e) = copy(start, &data) {
        return failed(format!("{}: {e}", start.display()));
    }
    let console = |n: &str| std::fs::File::create(dir.join(n)).map(Stdio::from).unwrap_or(Stdio::null());
    let begin = Instant::now();
    // the stack of a thread in the app (Java's and Android's): 1 MB, not the 8 MB of a terminal
    let child = Command::new("/bin/sh")
        .args(["-c", "ulimit -s 1024 && exec \"$@\"", "sh"]).arg(&o.cli)
        .arg("--data").arg(&data).arg("--out").arg(&out).arg("--record").arg(dir.join("record.jsonl"))
        .arg("--set").arg(format!("models={}", o.models.display())).args(&job.what)
        .stdin(Stdio::null()).stdout(console("console.txt")).stderr(console("log.txt")).spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return failed(format!("{}: {e}", o.cli.display())),
    };
    let mut memory_mb = 0;
    let end = loop {
        match child.try_wait() {
            Ok(Some(status)) => break end_of(status),
            Err(e) => break e.to_string(),
            Ok(None) => {}
        }
        memory_mb = memory_mb.max(peak_memory(child.id()));
        let stop = if begin.elapsed() > job.limit {
            "a hang: it was stopped"
        } else if memory_mb > job.memory_mb {
            "too much memory: it was stopped"
        } else {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        };
        let _ = child.kill();
        let _ = child.wait();
        break stop.into();
    };
    let _ = std::fs::remove_dir_all(&data);
    let r = Run { name: job.name.clone(), end, seconds: begin.elapsed().as_secs_f64(), memory_mb };
    let _ = std::fs::write(dir.join("end.json"), json!({"end": r.end, "seconds": r.seconds, "memory_peak_mb": r.memory_mb}).to_string());
    r
}

fn end_of(s: std::process::ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (s.code(), s.signal()) {
        (Some(c), _) => c.to_string(),
        (_, Some(n)) => format!("a crash: signal {n}"),
        _ => "nothing".into(),
    }
}

fn peak_memory(pid: u32) -> u64 {
    let s = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    s.lines().find_map(|l| l.strip_prefix("VmHWM:")).and_then(|l| l.trim().split(' ').next()?.parse::<u64>().ok()).unwrap_or(0) / 1024
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() { copy(&e.path(), &target)? } else { _ = std::fs::copy(e.path(), target)? }
    }
    Ok(())
}

/// every file below a folder, with its name from there
fn below(dir: &Path) -> BTreeSet<String> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeSet<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { walk(root, &p, out) } else if let Ok(n) = p.strip_prefix(root) { _ = out.insert(n.to_string_lossy().into_owned()) }
        }
    }
    let mut out = BTreeSet::new();
    walk(dir, dir, &mut out);
    out
}

/// Prints the differences; gives the number of scripts with one.
fn compare(old: &Path, new: &Path, only: &str) -> usize {
    let names = |d: &Path| -> BTreeSet<String> {
        let list = std::fs::read_dir(d).unwrap_or_else(|e| wrong(format!("{}: {e}", d.display())));
        list.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.contains(only)).collect()
    };
    let (a, b) = (names(old), names(new));
    let mut bad = 0;
    println!("\ncompared with {}:", old.display());
    for name in a.union(&b) {
        let mut found: Vec<(String, Report)> = Vec::new();
        let note = |found: &mut Vec<(String, Report)>, file: &str, text: &str| {
            let mut r = Report::default();
            r.add(text);
            found.push((file.to_owned(), r));
        };
        if !a.contains(name) {
            note(&mut found, "", "is new: nothing to compare with");
        } else if !b.contains(name) {
            note(&mut found, "", "is gone");
        } else {
            let end = |d: &Path| std::fs::read(d.join(name).join("end.json")).ok().and_then(|t| serde_json::from_slice::<Value>(&t).ok()).unwrap_or_default();
            let (x, y) = (end(old), end(new));
            if x["end"] != y["end"] {
                note(&mut found, "", &format!("ends with {}, before {}", y["end"], x["end"]));
            } else if y["end"] != "0" {
                note(&mut found, "", &format!("fails in both: ends with {}", y["end"]));
            }
            let (f, g) = (below(&old.join(name)), below(&new.join(name)));
            for file in f.union(&g).filter(|f| !["end.json", "console.txt", "log.txt"].contains(&f.as_str())) {
                match (f.contains(file), g.contains(file)) {
                    (true, true) => {
                        let r = diff::files(&old.join(name).join(file), &new.join(name).join(file));
                        if r.count > 0 {
                            found.push((file.clone(), r));
                        }
                    }
                    (true, false) => note(&mut found, file, "is gone"),
                    _ => note(&mut found, file, "is new"),
                }
            }
            // slower or bigger is no difference, but worth a word
            for (what, unit, least) in [("seconds", "s", 5.), ("memory_peak_mb", "MB", 100.)] {
                if let (Some(p), Some(q)) = (x[what].as_f64(), y[what].as_f64()) && p.max(q) > least && (q > p * 1.3 || p > q * 1.3) {
                    println!("note   {name}: {q:.0} {unit}, before {p:.0} {unit}");
                }
            }
        }
        if found.is_empty() {
            println!("same   {name}");
        } else {
            bad += 1;
            println!("DIFFERS {name}");
            for (file, r) in found {
                for l in &r.lines {
                    println!("         {file}{}{l}", if file.is_empty() { "" } else { ": " });
                }
                if r.count > r.lines.len() {
                    println!("         {file}: {} more differences", r.count - r.lines.len());
                }
            }
        }
    }
    println!("{} scripts, {bad} differ", a.union(&b).count());
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names() {
        assert_eq!(folder_name("cube.stl"), "cube.stl");
        assert_ne!(folder_name("a b.stl"), folder_name("a_b.stl"));
        assert_ne!(folder_name("立方.stl"), folder_name("方立.stl"));
        assert!(folder_name(&"x".repeat(300)).len() < 80);
        assert!(!folder_name("../../etc").contains('/'));
    }
}
