//! What the desktop program asks a Linux desktop for. One question and one answer, both JSON; each call may take as long
//! as a file dialog is open, so it belongs on a thread of its own. "none" in an answer: this desktop has no such service,
//! the program then helps itself.
use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};
use ashpd::desktop::{notification, open_uri, settings};
use ashpd::{Error, WindowIdentifier};
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub mod cards;
pub mod gl;
pub mod pages;
pub mod single;

/// Answers a question: `{"op": "open" | "save" | "folder" | "url" | "show" | "notify" | "unnotify" | "look" | "look_wait" | "first" | "next", ...}`
pub fn ask(question: &str) -> Value {
    let Ok(q) = serde_json::from_str::<Value>(question) else { return json!({"error": "not JSON"}) };
    match q["op"].as_str().unwrap_or("") {
        "first" => single::first(&single::place(q["name"].as_str().unwrap_or("program")), &strings(&q["args"])),
        "next" => single::next(),
        "gl" => json!({"gl": gl::renderer()}),
        "cards" => cards::list(),
        "card_save" => cards::save(Path::new(q["from"].as_str().unwrap_or("")), Path::new(q["dir"].as_str().unwrap_or("")), q["name"].as_str().unwrap_or("")),
        op if op.starts_with("page_") => pages::ask(op, &q),
        op => {
            let run = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(r) => r,
                Err(e) => return json!({"error": e.to_string()}),
            };
            run.block_on(desktop(op, &q))
        }
    }
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

async fn desktop(op: &str, q: &Value) -> Value {
    let done = match op {
        "open" | "folder" | "save" => files(op, q).await,
        "url" => web(q["url"].as_str().unwrap_or("")).await,
        "show" => show(Path::new(q["path"].as_str().unwrap_or(""))).await,
        "notify" => notify(q).await,
        "unnotify" => async { notification::NotificationProxy::new().await?.remove_notification(q["id"].as_str().unwrap_or("")).await }.await.map(|_| json!({})),
        "look" => look().await,
        "look_wait" => look_wait().await,
        _ => return json!({"error": format!("unknown question {op}")}),
    };
    // no portal or no session bus at all
    done.unwrap_or_else(|e| json!({"none": true, "why": e.to_string()}))
}

async fn files(op: &str, q: &Value) -> Result<Value, Error> {
    let window = q["window"].as_u64().filter(|w| *w != 0).map(|w| WindowIdentifier::from_xid(w as _));
    let title = q["title"].as_str();
    let dir = q["dir"].as_str().map(PathBuf::from).filter(|d| d.is_dir());
    let kinds: Vec<FileFilter> = q["kinds"].as_array().into_iter().flatten().map(|k| {
        strings(&k["globs"]).iter().fold(FileFilter::new(k["name"].as_str().unwrap_or("")), |f, g| f.glob(&any_case(g)))
    }).collect();
    let picked = if op == "save" {
        let r = SelectedFiles::save_file().identifier(window).title(title).modal(true).current_name(q["name"].as_str()).filters(kinds);
        r.current_folder::<PathBuf>(dir)?.send().await?.response()
    } else {
        let r = SelectedFiles::open_file().identifier(window).title(title).modal(true).directory(op == "folder")
            .multiple(q["several"].as_bool().unwrap_or(false)).filters(kinds);
        r.current_folder::<PathBuf>(dir)?.send().await?.response()
    };
    // closed without a choice: some desktops say "cancelled", others only that it "didn't succeed"
    let Ok(picked) = picked else { return Ok(json!({"files": []})) };
    let paths: Vec<String> = picked.uris().iter().filter_map(|u| path_of(u.as_str())).collect();
    Ok(json!({"files": paths}))
}

/// `*.stl` as `*.[sS][tT][lL]`: names from other systems are often in capitals
fn any_case(glob: &str) -> String {
    glob.chars().flat_map(|c| if c.is_ascii_alphabetic() { vec!['[', c.to_ascii_lowercase(), c.to_ascii_uppercase(), ']'] } else { vec![c] }).collect()
}

/// the path in a `file://` address
pub fn path_of(uri: &str) -> Option<String> {
    let p = uri.strip_prefix("file://")?;
    Some(decode(&p[p.find('/')?..]))
}

/// `%20` and the like as what they stand for; a lone `%` stays one
pub fn decode(p: &str) -> String {
    let b = p.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().filter(|h| h.iter().all(u8::is_ascii_hexdigit));
        match hex.and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()) { Some(h) => { out.push(h); i += 3 } None => { out.push(b[i]); i += 1 } }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A page in the user's browser. Only pages: never a file, never another program's link.
async fn web(url: &str) -> Result<Value, Error> {
    let low = url.to_ascii_lowercase();
    if !(low.starts_with("https://") || low.starts_with("http://")) || url.chars().any(char::is_control) { return Ok(json!({"error": "not a web address"})) }
    if let Ok(u) = ashpd::Uri::parse(url) {
        let sent = tokio::time::timeout(Duration::from_secs(20), async { open_uri::OpenFileRequest::default().send_uri(&u).await?.response() }).await;
        if matches!(sent, Ok(Ok(()))) { return Ok(json!({})) }
    }
    Ok(if start("xdg-open", url) { json!({}) } else { json!({"error": "No browser could be opened"}) })
}

/// A folder, or the folder a file is in, in the file manager.
async fn show(path: &Path) -> Result<Value, Error> {
    let dir = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
    if !dir.is_dir() { return Ok(json!({"error": "This folder does not exist"})) }
    if let Ok(f) = std::fs::File::open(path) {
        let sent = tokio::time::timeout(Duration::from_secs(20), async { open_uri::OpenDirectoryRequest::default().send(&f).await?.response() }).await;
        if matches!(sent, Ok(Ok(()))) { return Ok(json!({})) }
    }
    Ok(if start("xdg-open", &dir.to_string_lossy()) { json!({}) } else { json!({"error": "No file manager could be opened"}) })
}

/// Starts another program with the system's own libraries, not the ones packed with this program.
fn start(program: &str, arg: &str) -> bool {
    let mut c = std::process::Command::new(program);
    c.arg(arg).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    for v in ["LD_LIBRARY_PATH", "LD_PRELOAD", "PYTHONHOME", "PYTHONPATH", "JAVA_HOME", "GIO_MODULE_DIR"] {
        match std::env::var_os(format!("ONESLICER_OLD_{v}")) { Some(old) if !old.is_empty() => { c.env(v, old); } _ => { c.env_remove(v); } }
    }
    match c.spawn() { Ok(mut child) => { std::thread::spawn(move || { let _ = child.wait(); }); true } Err(_) => false }
}

async fn notify(q: &Value) -> Result<Value, Error> {
    let n = notification::Notification::new(q["title"].as_str().unwrap_or("")).body(q["body"].as_str());
    notification::NotificationProxy::new().await?.add_notification(q["id"].as_str().unwrap_or("one"), n).await?;
    Ok(json!({}))
}

fn says(s: settings::ColorScheme) -> Value {
    match s { settings::ColorScheme::PreferDark => json!({"dark": true}), settings::ColorScheme::PreferLight => json!({"dark": false}), settings::ColorScheme::NoPreference => json!({"dark": null}) }
}
/// light or dark, as set for the whole desktop
async fn look() -> Result<Value, Error> { Ok(says(settings::Settings::new().await?.color_scheme().await?)) }
/// waits until it is changed
async fn look_wait() -> Result<Value, Error> {
    let s = settings::Settings::new().await?;
    let mut changes = std::pin::pin!(s.receive_color_scheme_changed().await?);
    Ok(match changes.next().await { Some(c) => says(c), None => json!({"none": true}) })
}

/// `desk.Kit.ask`
#[unsafe(no_mangle)]
pub extern "system" fn Java_desk_Kit_ask<'l>(mut env: jni::JNIEnv<'l>, _c: jni::objects::JClass<'l>, question: jni::objects::JString<'l>) -> jni::sys::jstring {
    let q: String = env.get_string(&question).map(Into::into).unwrap_or_default();
    let a = std::panic::catch_unwind(|| ask(&q)).unwrap_or_else(|_| json!({"error": "the question failed"}));
    env.new_string(a.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_become_paths() {
        assert_eq!(path_of("file:///home/a/My%20model%20%C3%A4.stl").as_deref(), Some("/home/a/My model ä.stl"));
        assert_eq!(path_of("file://host/tmp/x%2").as_deref(), Some("/tmp/x%2"));
        assert_eq!(path_of("file:///tmp/100%").as_deref(), Some("/tmp/100%"));
        assert_eq!(path_of("https://a/b"), None);
    }
    #[test]
    fn capitals_are_found_too() { assert_eq!(any_case("*.3mf"), "*.3[mM][fF]"); }
    #[test]
    fn only_pages_go_to_the_browser() {
        for bad in ["file:///etc/passwd", "javascript:alert(1)", "--help", "", "https://a/\nb"] {
            assert_eq!(ask(&json!({"op": "url", "url": bad}).to_string())["error"], "not a web address", "{bad}");
        }
    }
    #[test]
    fn odd_questions_get_an_answer() {
        assert!(ask("{")["error"].is_string());
        assert!(ask(r#"{"op":"dance"}"#)["error"].is_string());
        assert!(ask(r#"{"op":"show","path":"/no/such/folder/x"}"#)["error"].is_string());
    }
}
