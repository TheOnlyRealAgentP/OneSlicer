//! One running copy: a second start hands its files and links to the first one and ends.
//! They talk through a socket in the user's own runtime folder, which no other user can open.
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

static WAITING: OnceLock<UnixListener> = OnceLock::new();
const MOST: u64 = 1 << 20;

/// where the socket is: the runtime folder, else a folder of the user's own in the temporary one
pub fn place(name: &str) -> PathBuf {
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    let run = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(|| {
        let me = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0);
        std::env::temp_dir().join(format!("{name}-{me}"))
    });
    run.join(format!("{name}.sock"))
}

/// `{"first": true}` when no other copy runs; else the other one got `args`
pub fn first(at: &Path, args: &[String]) -> Value {
    if let Some(dir) = at.parent() {
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir);
        // a folder somebody else made there is not used
        let mine = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
        if std::fs::metadata(dir).map(|m| m.uid()).ok() != mine { return json!({"first": true, "alone": true}) }
    }
    if let Ok(mut s) = UnixStream::connect(at) {
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let mut ok = [0u8; 2];
        // a copy that hangs does not answer: this one starts on its own then
        if s.write_all(json!(args).to_string().as_bytes()).is_ok() && s.shutdown(std::net::Shutdown::Write).is_ok() && s.read_exact(&mut ok).is_ok() && &ok == b"ok" {
            return json!({"first": false});
        }
        return json!({"first": true, "alone": true});
    }
    let _ = std::fs::remove_file(at);   // left behind by a copy that was ended
    match UnixListener::bind(at) {
        Ok(l) => { let _ = WAITING.set(l); json!({"first": true}) }
        Err(_) => json!({"first": true, "alone": true}),
    }
}

/// waits for the next copy's files and links
pub fn next() -> Value {
    let Some(l) = WAITING.get() else { return json!({"none": true}) };
    match l.accept() { Ok((s, _)) => take(s), Err(e) => json!({"none": true, "why": e.to_string()}) }
}

fn take(mut s: UnixStream) -> Value {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut text = String::new();
    if (&mut s).take(MOST).read_to_string(&mut text).is_err() { return json!({"args": []}) }
    match serde_json::from_str::<Vec<String>>(&text) {
        Ok(args) => { let _ = s.write_all(b"ok"); json!({"args": args}) }
        Err(_) => json!({"args": []}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_second_copy_hands_over_its_files() {
        let at = std::env::temp_dir().join(format!("deskkit-test-{}", std::process::id())).join("t.sock");
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, "").unwrap();   // as if left behind
        assert_eq!(first(&at, &[])["first"], true);
        let here = std::thread::spawn(next);
        assert_eq!(first(&at, &["/tmp/a b.stl".into(), "orcaslicer://open?file=x".into()])["first"], false);
        assert_eq!(here.join().unwrap()["args"], json!(["/tmp/a b.stl", "orcaslicer://open?file=x"]));
        // rubbish on the socket is no reason to stop
        let here = std::thread::spawn(next);
        UnixStream::connect(&at).unwrap().write_all(b"{rubbish").unwrap();
        assert_eq!(here.join().unwrap()["args"], json!([]));
        let _ = std::fs::remove_dir_all(at.parent().unwrap());
    }
}
