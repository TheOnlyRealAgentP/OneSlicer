//! Is there a newer OneSlicer? The program asks GitHub for the list of OneSlicer's own releases and nothing else: the address is
//! fixed here, and of the answer only what lies in that one place counts. A release of OrcaSlicer, of a copy of this program or of
//! anybody else can't be offered, whatever the answer says. What is offered is the one file that fits this device.
use serde_json::{Value, json};

/// The only place this program takes new versions from.
const PLACE: &str = "TheOnlyRealAgentP/OneSlicer";
/// Not more often than this, in milliseconds: GitHub answers a whole school or office only 60 times an hour.
const PAUSE: i64 = 3_600_000;
const NOTES: usize = 4;
const LINE: usize = 110;

fn list() -> String { format!("https://api.github.com/repos/{PLACE}/releases?per_page=15") }
/// `rest` of an address below the releases of our place; nothing for every other address.
fn ours<'a>(address: &'a str, below: &str) -> Option<&'a str> {
    let start = format!("https://github.com/{PLACE}/releases/{below}/");
    let (head, rest) = address.split_at_checked(start.len())?;
    // GitHub doesn't tell large and small letters in these names apart, and may answer with either
    (head.eq_ignore_ascii_case(&start) && !rest.is_empty() && !rest.contains("..") && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))).then_some(rest)
}

type Version = [u32; 3];
/// "0.16.0" and "v0.16.0"; no other tags ("web-2026-12-30", "nightly", "v0.16.0-beta")
fn version(t: &str) -> Option<Version> {
    let mut p = t.strip_prefix('v').unwrap_or(t).split('.');
    let mut n = || p.next().filter(|x| !x.is_empty() && x.len() < 6 && x.bytes().all(|b| b.is_ascii_digit())).and_then(|x| x.parse().ok());
    let v = [n()?, n()?, n()?];
    p.next().is_none().then_some(v)
}
fn said(v: Version) -> String { format!("{}.{}.{}", v[0], v[1], v[2]) }

/// How the file for this device ends. `kind`: "apk", "appimage" or "deb"; `cpu` as the system calls it.
fn ending(kind: &str, cpu: &str) -> Option<&'static str> {
    Some(match (kind, cpu) {
        ("apk", "arm64-v8a" | "aarch64") => "-arm64.apk",
        ("apk", "x86_64") => "-x86_64.apk",
        ("appimage", "x86_64" | "amd64") => "-x86_64.AppImage",
        ("deb", "x86_64" | "amd64") => "_amd64.deb",
        _ => return None,
    })
}

/// The first points of the notes, as plain text: nothing of it is ever shown as a page.
fn points(notes: &str) -> Vec<String> {
    notes.lines().filter_map(|l| l.trim_start().strip_prefix("- ").or_else(|| l.trim_start().strip_prefix("* "))).map(plain).filter(|l| !l.is_empty()).take(NOTES).collect()
}
fn plain(line: &str) -> String {
    let (mut out, mut rest) = (String::new(), line);
    // [text](address) is its text
    while let Some(i) = rest.find('[') {
        let Some((text, after)) = rest[i + 1..].split_once("](") else { break };
        let Some((_, after)) = after.split_once(')') else { break };
        out += &rest[..i]; out += text; rest = after;
    }
    out += rest;
    let out: String = out.chars().filter(|c| !matches!(c, '*' | '`' | '<' | '>') && !c.is_control()).collect();
    let words: Vec<&str> = out.split_whitespace().collect(); let out = words.join(" ");
    if out.chars().count() <= LINE { return out }
    let cut: String = out.chars().take(LINE).collect();
    format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |c| c.0).trim_end_matches([',', ';', ':', '.']))
}

/// The newest release that is newer than `mine` and has a file for this device.
fn newest(answer: &str, mine: Version, end: &str) -> Result<Option<Value>, ()> {
    let Ok(Value::Array(all)) = serde_json::from_str::<Value>(answer) else { return Err(()) };
    let fits = |r: &Value| -> Option<(Version, Value)> {
        let tag = r["tag_name"].as_str()?; let v = version(tag)?; let page = r["html_url"].as_str()?;
        if v <= mine || r["draft"].as_bool() != Some(false) || ours(page, "tag")? != tag { return None }
        let file = r["assets"].as_array()?.iter().find_map(|a| {
            let (name, from) = (a["name"].as_str()?, a["browser_download_url"].as_str()?);
            // the file of this very release, finished, and called what it is called
            (name.ends_with(end) && name.contains(&said(v)) && a["state"].as_str().is_none_or(|s| s == "uploaded") && ours(from, "download")? == format!("{tag}/{name}")).then(|| json!({"name": name, "from": from, "mb": (a["size"].as_f64().unwrap_or(0.0) / 1e6).round()}))
        })?;
        Some((v, json!({"version": said(v), "page": page, "file": file, "points": points(r["body"].as_str().unwrap_or(""))})))
    };
    Ok(all.iter().filter_map(fits).max_by_key(|x| x.0).map(|x| x.1))
}

/// `{"do": "where", "version", "kind", "cpu", "last", "now", "by_hand"}`: the address to ask, or `{"ask": null}` when it isn't time
/// yet or there is no file for this device. `{"do": "read", ..., "skip", "answer"}`: `{"found": {...}}`, `{"found": null}` or `{"error"}`.
pub fn ask(q: &Value) -> Value {
    let t = |k: &str| q[k].as_str().unwrap_or(""); let by_hand = q["by_hand"].as_bool().unwrap_or(false);
    // "0.16.0-debug" is a 0.16.0
    let mine = version(t("version").split(['-', '+', ' ']).next().unwrap_or("")); let end = ending(t("kind"), t("cpu"));
    match (t("do"), mine, end) {
        ("where", Some(_), Some(_)) => {
            let (now, last) = (q["now"].as_i64().unwrap_or(0), q["last"].as_i64().unwrap_or(0));
            // a clock that was set back doesn't stop it for good
            if !by_hand && (0..PAUSE).contains(&(now - last)) { json!({"ask": null}) } else { json!({"ask": list(), "host": "api.github.com"}) }
        }
        ("where", ..) => json!({"ask": null}),
        ("read", Some(mine), Some(end)) => match newest(t("answer"), mine, end) {
            Err(()) => json!({"error": "GitHub gave no answer that can be read. Try again later."}),
            Ok(Some(f)) if !by_hand && version(t("skip")).is_some_and(|s| version(f["version"].as_str().unwrap_or("")).is_some_and(|v| v <= s)) => json!({"found": null}),
            Ok(f) => json!({"found": f}),
        },
        _ => json!({"error": "There is no update check for this device."}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const US: &str = "https://github.com/TheOnlyRealAgentP/OneSlicer/releases";
    fn files(v: &str) -> Vec<Value> {
        [format!("OneSlicer-{v}-arm64.apk"), format!("OneSlicer-{v}-x86_64.apk"), format!("OneSlicer-{v}-x86_64.AppImage"), format!("oneslicer_{v}_amd64.deb"), "SHA256SUMS.txt".into()].iter()
            .map(|n| json!({"name": n, "state": "uploaded", "size": 211_153_363, "browser_download_url": format!("{US}/download/v{v}/{n}")})).collect()
    }
    fn release(v: &str) -> Value { json!({"tag_name": format!("v{v}"), "html_url": format!("{US}/tag/v{v}"), "draft": false, "prerelease": true, "body": "**New**\n- One\n- Two", "assets": files(v)}) }
    fn read(l: &[Value], more: Value) -> Value {
        let mut q = json!({"do": "read", "version": "0.15.1", "kind": "apk", "cpu": "arm64-v8a", "answer": json!(l).to_string()});
        for (k, v) in more.as_object().unwrap() { q[k] = v.clone() } ask(&q)
    }
    fn found(l: &[Value]) -> Value { read(l, json!({}))["found"].clone() }

    #[test]
    fn the_newest_one_with_the_right_file() {
        let l = [release("0.15.0"), release("0.9.9"), release("0.16.2"), release("0.16.10"), release("0.15.1")];
        let f = found(&l); assert_eq!(f["version"], "0.16.10"); assert_eq!(f["page"], format!("{US}/tag/v0.16.10")); assert_eq!(f["points"], json!(["One", "Two"]));
        for (kind, cpu, name) in [("apk", "arm64-v8a", "OneSlicer-0.16.10-arm64.apk"), ("apk", "aarch64", "OneSlicer-0.16.10-arm64.apk"), ("apk", "x86_64", "OneSlicer-0.16.10-x86_64.apk"), ("appimage", "amd64", "OneSlicer-0.16.10-x86_64.AppImage"), ("deb", "x86_64", "oneslicer_0.16.10_amd64.deb")] {
            let f = read(&l, json!({"kind": kind, "cpu": cpu}))["found"].clone(); assert_eq!(f["file"], json!({"name": name, "from": format!("{US}/download/v0.16.10/{name}"), "mb": 211.0}));
        }
    }
    #[test]
    fn nothing_new() {
        assert_eq!(found(&[release("0.15.1"), release("0.15.0")]), Value::Null); assert_eq!(found(&[]), Value::Null);
        assert_eq!(read(&[release("0.16.0")], json!({"version": "0.16.0-debug"}))["found"], Value::Null);
    }
    #[test]
    fn only_our_own() {
        // OrcaSlicer's, in every way it could get into the answer
        let orca = "https://github.com/OrcaSlicer/OrcaSlicer/releases"; let text = |from: &str, to: &str| -> Value { serde_json::from_str(&release("2.6.0").to_string().replace(from, to)).unwrap() };
        assert_eq!(found(&[text(US, orca)]), Value::Null);
        let mut r = release("2.6.0"); r["html_url"] = json!(format!("{orca}/tag/v2.6.0")); assert_eq!(found(&[r]), Value::Null);
        let mut r = release("2.6.0"); for a in r["assets"].as_array_mut().unwrap() { a["browser_download_url"] = json!(a["browser_download_url"].as_str().unwrap().replace(US, orca)) } assert_eq!(found(&[r]), Value::Null);
        for bad in ["https://github.com/TheOnlyRealAgentP/OneSlicer.evil/releases", "http://github.com/TheOnlyRealAgentP/OneSlicer/releases", "https://github.com.evil.com/TheOnlyRealAgentP/OneSlicer/releases", "https://github.com/someone/OneSlicer/releases",
            "https://github.com/TheOnlyRealAgentP/OneSlicer/releases/../../../OrcaSlicer/OrcaSlicer/releases", "https://evil.com/?https://github.com/TheOnlyRealAgentP/OneSlicer/releases", "https://github.com@evil.com/TheOnlyRealAgentP/OneSlicer/releases"] { assert_eq!(found(&[text(US, bad)]), Value::Null, "{bad}") }
        // one of them beside ours doesn't get in the way
        assert_eq!(found(&[text(US, orca), release("0.16.0")])["version"], "0.16.0");
        // the same place in other letters is ours
        assert_eq!(found(&[text("TheOnlyRealAgentP/OneSlicer", "theonlyrealagentp/oneslicer")])["version"], "2.6.0");
    }
    #[test]
    fn what_is_not_ready_is_not_offered() {
        let with = |k: &str, v: Value| { let mut r = release("0.16.0"); r[k] = v; found(&[r]) };
        assert_eq!(with("draft", json!(true)), Value::Null); assert_eq!(with("draft", Value::Null), Value::Null); assert_eq!(with("assets", json!([])), Value::Null);
        for t in ["web-2026-12-30-5", "v0.16", "v0.16.0-beta", "v0.16.0.1", "nightly", "", "v", "v0.16.0/../v1.0.0", "v99999999.0.0", "v-1.0.0"] { assert_eq!(with("tag_name", json!(t)), Value::Null, "{t}") }
        let mut r = release("0.16.0"); r["assets"][0]["state"] = json!("starter"); assert_eq!(found(&[r]), Value::Null);   // still being uploaded
        // a file of another version under the new number
        let mut r = release("0.16.0"); r["assets"] = json!(files("0.15.0")); assert_eq!(found(&[r]), Value::Null);
        // only for Linux: an Android device hears nothing of it
        let mut r = release("0.16.0"); r["assets"] = json!(files("0.16.0")[2..]); assert_eq!(found(&[r.clone()]), Value::Null); assert_eq!(read(&[r], json!({"kind": "deb", "cpu": "amd64"}))["found"]["version"], "0.16.0");
    }
    #[test]
    fn skipped_until_the_next_one() {
        let l = [release("0.16.0")]; assert_eq!(read(&l, json!({"skip": "0.16.0"}))["found"], Value::Null); assert_eq!(read(&l, json!({"skip": "0.16.0", "by_hand": true}))["found"]["version"], "0.16.0");
        assert_eq!(read(&[release("0.16.1"), release("0.16.0")], json!({"skip": "0.16.0"}))["found"]["version"], "0.16.1"); assert_eq!(read(&l, json!({"skip": "rubbish"}))["found"]["version"], "0.16.0");
    }
    #[test]
    fn when_it_asks() {
        let q = |more: Value| { let mut q = json!({"do": "where", "version": "0.15.1", "kind": "apk", "cpu": "arm64-v8a", "now": 10_000_000, "last": 0}); for (k, v) in more.as_object().unwrap() { q[k] = v.clone() } ask(&q)["ask"].clone() };
        assert_eq!(q(json!({})), "https://api.github.com/repos/TheOnlyRealAgentP/OneSlicer/releases?per_page=15");
        assert_eq!(q(json!({"last": 9_000_000})), Value::Null); assert_ne!(q(json!({"last": 9_000_000, "by_hand": true})), Value::Null); assert_ne!(q(json!({"last": 99_000_000})), Value::Null); assert_ne!(q(json!({"last": 10_000_000 - PAUSE})), Value::Null);
        assert_eq!(q(json!({"cpu": "armeabi-v7a"})), Value::Null); assert_eq!(q(json!({"kind": "play"})), Value::Null); assert_eq!(q(json!({"version": ""})), Value::Null);
    }
    #[test]
    fn odd_answers() {
        for a in ["", "{}", "null", "[", "<html>", "{\"message\":\"API rate limit exceeded\"}"] { assert!(ask(&json!({"do": "read", "version": "0.15.1", "kind": "apk", "cpu": "x86_64", "answer": a}))["error"].is_string(), "{a}") }
        for a in ["[]", "[null]", "[1]", "[{}]", "[{\"tag_name\":5}]", "[{\"tag_name\":\"v0.16.0\",\"assets\":{}}]"] { assert_eq!(ask(&json!({"do": "read", "version": "0.15.1", "kind": "apk", "cpu": "x86_64", "answer": a})), json!({"found": null}), "{a}") }
        assert!(ask(&json!({})).get("error").is_some()); assert!(ask(&json!({"do": "read"})).get("error").is_some());
    }
    #[test]
    fn the_notes_are_plain_text() {
        let n = "**New**\n- **Five strengths** in `Easy`: see the [wiki](https://oneslicer3d.com/wiki/)\n* <script>alert(1)</script>\n  - deeper\n-no\n- \n- four\n- five";
        assert_eq!(points(n), ["Five strengths in Easy: see the wiki", "scriptalert(1)/script", "deeper", "four"]);
        let long = points(&format!("- {}", "word ".repeat(60))); assert!(long[0].chars().count() <= LINE + 1 && long[0].ends_with("word…")); assert_eq!(plain("[open [text"), "[open [text"); assert_eq!(points("- ÄÖÜ 中文 é"), ["ÄÖÜ 中文 é"]);
    }
}
