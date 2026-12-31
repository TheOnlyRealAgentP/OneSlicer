//! The setting "post-processing scripts": commands of the system that work on the finished print file. They come with
//! profiles and projects, also from strangers, so exactly this text has to be agreed to before it runs. The slicer's own
//! way to run them changes the environment of the whole program and cannot be stopped; here the command gets its own.

use crate::files::{now_ms, read_json, sha256, write_json};
use crate::guard::{Guard, Lane, Why};
use serde_json::{Map, Value, json};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// The name under which a running script is shown.
pub const NAME: &str = "Post-processing script";
const MOST_SAID: usize = 8000;

fn list(file: &Path) -> Map<String, Value> {
    match read_json(file) { Value::Object(m) => m, _ => Map::new() }
}

pub fn trusted(file: &Path, text: &str) -> bool {
    list(file).contains_key(&sha256(text.as_bytes()))
}

/// Remembers the yes to this text, or takes it back.
pub fn trust(file: &Path, text: &str, yes: bool) -> Result<(), String> {
    let mut m = list(file);
    let sum = sha256(text.as_bytes());
    if yes {
        m.insert(sum, now_ms().into());
    } else if m.remove(&sum).is_none() {
        return Ok(());
    }
    write_json(file, &Value::Object(m))
}

/// The way `sh` reads a word as it is.
fn quoted(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn shell() -> String {
    // Android has it nowhere else, and before version 10 there is no /bin
    if cfg!(target_os = "android") { "/system/bin/sh".into() } else { std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/sh".into()) }
}

/// Runs one command with the print file behind it, as the slicer does it, and waits. `env`: the settings, for the command
/// only. It can be stopped like a plugin. Gives the exit code and what it wrote to stderr.
pub fn run(guard: Option<&Guard>, command: &str, file: &str, env: &Map<String, Value>, lane: Lane, thread: u64) -> Result<(i32, String), String> {
    let mut c = Command::new(shell());
    c.arg("-c").arg(format!("{command} {}", quoted(file))).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    c.envs(env.iter().map(|(k, v)| (k, v.as_str().unwrap_or(""))));
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0); // stop reaches what the command started too
    let mut child = c.spawn().map_err(|e| format!("The post-processing script could not be started ({e})."))?;
    let mut err = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let (mut said, mut b) = (Vec::new(), [0u8; 4096]);
        // read to the end even when it is too much, else the command waits for ever
        while let Some(n) = err.as_mut().and_then(|e| e.read(&mut b).ok()).filter(|n| *n > 0) {
            let room = MOST_SAID.saturating_sub(said.len());
            said.extend_from_slice(&b[..n.min(room)]);
        }
        String::from_utf8_lossy(&said).trim().to_string()
    });
    let id = guard.map(|g| g.begin(NAME, command, lane, thread));
    let end = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s.code().unwrap_or(-1)),
            Ok(None) if guard.is_some_and(|g| g.must_stop(thread)) => {
                #[cfg(unix)]
                // SAFETY: the group of the child, which is still ours: it was not waited for
                unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
                let _ = child.kill();
                let _ = child.wait();
                break Err("The post-processing script was stopped.".to_string());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            Err(e) => break Err(format!("The post-processing script was lost ({e}).")),
        }
    };
    let why = guard.zip(id).and_then(|(g, id)| g.end(id));
    let code = end.map_err(|e| if why == Some(Why::Canceled) { "Canceled".into() } else { e })?;
    Ok((code, reader.join().unwrap_or_default()))
}

/// What went wrong, for the person.
pub fn failed(command: &str, code: i32, said: &str) -> String {
    let what = match code {
        127 | 126 => "This device does not have the command, or may not start it.".to_string(),
        n => format!("It ended with the number {n}."),
    };
    let said = said.lines().take(4).collect::<Vec<_>>().join("\n");
    format!("The post-processing script “{}” failed. {what}{}{said}", command.chars().take(120).collect::<String>(), if said.is_empty() { "" } else { "\n" })
}

pub fn to_json(r: Result<(i32, String), String>, command: &str) -> Result<Value, String> {
    let (code, said) = r?;
    if code == 0 { Ok(json!(true)) } else { Err(failed(command, code, &said)) }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::guard::{Hands, Limits};
    use std::time::Instant;

    fn go(command: &str, file: &Path) -> Result<(i32, String), String> {
        run(None, command, file.to_str().unwrap(), json!({"SLIC3R_LAYER_HEIGHT": "0.2"}).as_object().unwrap(), Lane::Other, 1)
    }

    #[test]
    fn works_on_the_file() {
        let d = crate::files::temp("scripts");
        let f = d.join("it's a $(touch evil) \"print\".gcode");
        std::fs::write(&f, "G28\n").unwrap();
        assert_eq!(go("sed -i 's/G28/G29/'", &f).unwrap(), (0, String::new()));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "G29\n");
        assert_eq!(go("sh -c 'echo $SLIC3R_LAYER_HEIGHT > \"$0\"'", &f).unwrap().0, 0);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "0.2\n");
        assert!(std::env::var("SLIC3R_LAYER_HEIGHT").is_err() && !d.join("evil").exists());
        let (code, said) = go("no-such-command-here", &f).unwrap();
        assert!(code == 127 && failed("no-such-command-here", code, &said).contains("does not have the command"));
        assert_eq!(go("sh -c 'echo sorry >&2; exit 3'", &f).unwrap(), (3, "sorry".into()));
        // very much on stderr neither hangs nor fills the memory
        assert!(go("sh -c 'yes sorry | head -c 3000000 >&2'", &f).unwrap().1.len() <= MOST_SAID);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn one_without_an_end_is_stopped_with_its_children() {
        struct No;
        impl Hands for No {
            fn interrupt(&self, _: u64) {}
            fn tell(&self, _: Value) {}
        }
        let d = crate::files::temp("scripts-stop");
        let g = Guard::new(Box::new(No), Limits::default());
        let mark = d.join("mark");
        let t = Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| {
                while g.running().as_array().unwrap().is_empty() {
                    std::thread::sleep(Duration::from_millis(5));
                }
                assert_eq!(g.stop_plugin(NAME), 1);
            });
            let r = run(Some(&g), &format!("(sleep 2; touch {}) & sleep 60 #", mark.display()), "x", &Map::new(), Lane::Engine, 7);
            assert!(r.unwrap_err().contains("stopped"));
        });
        assert!(t.elapsed() < Duration::from_secs(2) && g.running() == json!([]));
        std::thread::sleep(Duration::from_millis(2300));
        assert!(!mark.exists(), "what it started is gone too");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_yes_is_for_one_text() {
        let d = crate::files::temp("scripts-trust");
        let f = d.join("scripts.json");
        assert!(!trusted(&f, "a"));
        trust(&f, "a", true).unwrap();
        assert!(trusted(&f, "a") && !trusted(&f, "a ") && !trusted(&f, "a;rm -rf /"));
        trust(&f, "a", false).unwrap();
        assert!(!trusted(&f, "a"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
