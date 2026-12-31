//! The program's own pages (setup, plugins, dialogs) in the user's browser: a small web server that only this computer
//! reaches, and only with an address that holds a secret word. A page may load files of the one folder it belongs to; what
//! it says goes to the program, and scripts of the program run in it.
use serde_json::{Value, json};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

const LONGEST: usize = 32 << 20;   // a message of a page
const POLL: Duration = Duration::from_secs(20);

#[derive(Default)]
struct Page { root: Option<PathBuf>, agent: String, html: Option<String>, run: VecDeque<Value>, closed: Option<Instant>, polls: u64 }
#[derive(Default)]
struct State { pages: HashMap<u64, Page>, last: u64, inbox: VecDeque<Value>, given: HashMap<u64, Option<String>>, asked: u64 }
struct Server { port: u16, secret: String, state: Mutex<State>, news: Condvar }

static SERVER: OnceLock<Option<Arc<Server>>> = OnceLock::new();

fn server() -> Option<Arc<Server>> {
    SERVER.get_or_init(|| {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
        let mut r = [0u8; 24];
        std::fs::File::open("/dev/urandom").ok()?.read_exact(&mut r).ok()?;
        let s = Arc::new(Server { port: l.local_addr().ok()?.port(), secret: r.iter().map(|b| format!("{b:02x}")).collect(), state: Mutex::default(), news: Condvar::new() });
        let me = s.clone();
        std::thread::Builder::new().name("pages".into()).spawn(move || for c in l.incoming().flatten() {
            let s = me.clone();
            let _ = std::thread::Builder::new().name("page".into()).stack_size(256 << 10).spawn(move || s.serve(c));
        }).ok()?;
        Some(s)
    }).clone()
}

/// `page_open` {root, file | html, agent} -> {id, url}; `page_next` -> {id, message | result + value | want + path};
/// `page_run` {id, js, call?}; `page_give` {want, html?}; `page_close` {id}
pub fn ask(op: &str, q: &Value) -> Value {
    let Some(s) = server() else { return json!({"error": "The page could not be made"}) };
    let id = q["id"].as_u64().unwrap_or(0);
    let mut st = s.state();
    match op {
        "page_open" => {
            let root = q["root"].as_str().and_then(|r| std::fs::canonicalize(r).ok());
            let html = q["html"].as_str().map(str::to_owned);
            st.last += 1;
            let id = st.last;
            let file = q["file"].as_str().unwrap_or("");
            let (path, query) = file.split_once('?').map_or((file, String::new()), |(p, x)| (p, format!("?{x}")));
            let inside = root.as_ref().and_then(|r| Path::new(path).strip_prefix(r).ok()).map(|p| encode(&p.to_string_lossy()));
            // a page made of text lives beside the file it names, so that its scripts and pictures are found
            let name = if html.is_some() {
                let dir = inside.as_deref().unwrap_or("");
                format!("{}_page.html", if dir.is_empty() || dir.ends_with('/') { dir.to_owned() } else { match dir.rsplit_once('/') { Some((d, last)) if last.contains('.') => format!("{d}/"), _ if dir.contains('.') => String::new(), _ => format!("{dir}/") } })
            } else { match inside { Some(i) => i, None => return json!({"error": "This page is not one of the program's own"}) } };
            st.pages.insert(id, Page { root, agent: q["agent"].as_str().unwrap_or("").into(), html, ..Page::default() });
            json!({"id": id, "url": format!("{}files/{name}{query}", s.at(id))})
        }
        "page_next" => loop {
            if let Some(m) = st.inbox.pop_front() { return m }
            st = s.news.wait(st).unwrap_or_else(|e| e.into_inner());
        },
        "page_run" => {
            if let Some(p) = st.pages.get_mut(&id) {
                if p.run.len() < 10_000 { p.run.push_back(json!({"js": q["js"], "id": q["call"]})) }
            }
            s.news.notify_all();
            json!({})
        }
        "page_give" => {
            let want = q["want"].as_u64().unwrap_or(0);
            if let Some(g) = st.given.get_mut(&want) { *g = Some(q["html"].as_str().map(str::to_owned).unwrap_or_default()) }
            s.news.notify_all();
            json!({})
        }
        "page_close" => {
            // what the page itself still loads or says is let in for a moment
            if let Some(p) = st.pages.get_mut(&id) { p.closed = Some(Instant::now()) }
            st.pages.retain(|_, p| p.closed.is_none_or(|t| t.elapsed() < Duration::from_secs(60)));
            s.news.notify_all();
            json!({})
        }
        _ => json!({"error": "unknown question"}),
    }
}

struct Request { get: bool, path: String, body: Vec<u8> }

impl Server {
    fn state(&self) -> MutexGuard<'_, State> { self.state.lock().unwrap_or_else(|e| e.into_inner()) }
    fn at(&self, id: u64) -> String { format!("http://127.0.0.1:{}/{}/{id}/", self.port, self.secret) }

    fn serve(&self, c: TcpStream) {
        let _ = c.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = c.set_write_timeout(Some(Duration::from_secs(30)));
        let Ok(mut out) = c.try_clone() else { return };
        let mut inp = BufReader::new(c);
        while let Some(r) = self.read(&mut inp) {
            let (code, kind, body) = match r { Ok(r) => self.answer(&r), Err(code) => (code, "text/plain", Vec::new()) };
            let said = match code { 200 => "OK", 204 => "No Content", 403 => "Forbidden", 404 => "Not Found", 413 => "Content Too Large", _ => "Bad Request" };
            let head = format!("HTTP/1.1 {code} {said}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: SAMEORIGIN\r\n\r\n", body.len());
            if out.write_all(head.as_bytes()).and_then(|_| out.write_all(&body)).is_err() || (code != 200 && code != 204) { return }
        }
    }

    fn read(&self, inp: &mut BufReader<TcpStream>) -> Option<Result<Request, u16>> {
        let mut head = Vec::new();
        loop {
            let before = head.len();
            let n = inp.by_ref().take(64 << 10).read_until(b'\n', &mut head).ok()?;
            if n == 0 { return None }
            if head.len() > 64 << 10 { return Some(Err(413)) }
            if matches!(&head[before..], b"\r\n" | b"\n") { break }
        }
        let head = String::from_utf8_lossy(&head).into_owned();
        let mut lines = head.lines();
        let mut first = lines.next()?.split(' ');
        let (method, path) = (first.next()?, first.next()?.to_owned());
        let field = |name: &str| lines.clone().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim());
        // another site's page that found the port gets nothing, whatever name it gave this computer
        let own = format!("127.0.0.1:{}", self.port);
        if field("host") != Some(own.as_str()) || field("origin").is_some_and(|o| o != format!("http://{own}")) { return Some(Err(403)) }
        if field("transfer-encoding").is_some() { return Some(Err(400)) }
        let n = field("content-length").map_or(Some(0), |v| v.parse::<usize>().ok());
        let body = match n { Some(n) if n <= LONGEST => { let mut b = vec![0; n]; inp.read_exact(&mut b).ok()?; b } Some(_) => return Some(Err(413)), None => return Some(Err(400)) };
        match method { "GET" => Some(Ok(Request { get: true, path, body })), "POST" => Some(Ok(Request { get: false, path, body })), _ => Some(Err(400)) }
    }

    fn answer(&self, r: &Request) -> (u16, &'static str, Vec<u8>) {
        let no = (404, "text/plain", Vec::new());
        let mut parts = r.path.splitn(4, '/').skip(1);
        let (Some(secret), Some(id), Some(rest)) = (parts.next(), parts.next().and_then(|i| i.parse::<u64>().ok()), parts.next()) else { return no };
        let same = secret.len() == self.secret.len() && secret.bytes().zip(self.secret.bytes()).fold(0, |a, (x, y)| a | (x ^ y)) == 0;
        if !same || !self.state().pages.contains_key(&id) { return no }
        if !r.get {
            let text = String::from_utf8_lossy(&r.body).into_owned();
            let m = match rest.split_once('/') {
                None if rest == "message" => json!({"id": id, "message": text}),
                Some(("result", call)) => json!({"id": id, "result": call.parse::<u64>().unwrap_or(0), "value": text}),
                _ => return no,
            };
            let mut st = self.state();
            if st.inbox.len() < 10_000 { st.inbox.push_back(m) }
            self.news.notify_all();
            return (204, "text/plain", Vec::new());
        }
        if rest == "scripts" { return (200, "application/json", self.scripts(id).to_string().into_bytes()) }
        let Some(file) = rest.strip_prefix("files/") else { return no };
        self.file(id, crate::decode(file.split(['?', '#']).next().unwrap_or("")).as_str(), &r.path)
    }

    /// the scripts for a page, as soon as there are some
    fn scripts(&self, id: u64) -> Value {
        let until = Instant::now() + POLL;
        let mut st = self.state();
        let Some(p) = st.pages.get_mut(&id) else { return json!({"run": [], "closed": true}) };
        p.polls += 1;
        let mine = p.polls;   // the page loaded again or went on to the next: only its newest question is answered
        loop {
            let Some(p) = st.pages.get_mut(&id) else { return json!({"run": [], "closed": true}) };
            let now = Instant::now();
            if p.polls != mine { return json!({"run": []}) }
            if !p.run.is_empty() || p.closed.is_some() || now >= until { return json!({"run": p.run.drain(..).collect::<Vec<_>>(), "closed": p.closed.is_some()}) }
            st = self.news.wait_timeout(st, until - now).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    fn file(&self, id: u64, name: &str, _path: &str) -> (u16, &'static str, Vec<u8>) {
        let no = (404, "text/plain", Vec::new());
        let (root, agent, html) = { let st = self.state(); let Some(p) = st.pages.get(&id) else { return no }; (p.root.clone(), p.agent.clone(), p.html.clone()) };
        if let Some(h) = html.filter(|_| name == "_page.html" || name.ends_with("/_page.html")) { return (200, "text/html; charset=utf-8", self.bridged(id, &agent, &h).into_bytes()) }
        // only files in the page's folder, wherever links in it may lead
        let Some(root) = root else { return no };
        let Ok(full) = std::fs::canonicalize(root.join(name.trim_start_matches('/'))) else { return no };
        if !full.starts_with(&root) || !full.is_file() { return (403, "text/plain", Vec::new()) }
        let kind = kind(&full);
        if kind.starts_with("text/html") {
            // the program puts its start script in, as it does for its own web view
            let text = self.wanted(id, &full).or_else(|| std::fs::read(&full).ok().map(|b| String::from_utf8_lossy(&b).into_owned()));
            return text.map_or(no, |h| (200, kind, self.bridged(id, &agent, &h).into_bytes()));
        }
        std::fs::read(&full).map_or(no, |b| (200, kind, b))
    }

    fn wanted(&self, id: u64, file: &Path) -> Option<String> {
        let mut st = self.state();
        st.asked += 1;
        let n = st.asked;
        st.given.insert(n, None);
        st.inbox.push_back(json!({"id": id, "want": n, "path": file.to_string_lossy()}));
        self.news.notify_all();
        let until = Instant::now() + Duration::from_secs(5);
        while matches!(st.given.get(&n), Some(None)) && Instant::now() < until {
            st = self.news.wait_timeout(st, Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner()).0;
        }
        st.given.remove(&n).flatten().filter(|h| !h.is_empty())
    }

    fn bridged(&self, id: u64, agent: &str, html: &str) -> String {
        let js = include_str!("bridge.js").replace("@AT@", &self.at(id)).replace("@AGENT@", &json!(agent).to_string().replace("</", "<\\/"));
        let tag = format!("<script>{js}</script>");
        // looked for without changing the text's length, as making it lower case could
        let head = html.as_bytes().windows(6).position(|w| w.eq_ignore_ascii_case(b"<head>")).map(|i| i + 6);
        match head { Some(i) => format!("{}{tag}{}", &html[..i], &html[i..]), None => format!("{tag}{html}") }
    }
}

fn kind(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" | "htm" => "text/html; charset=utf-8", "js" | "mjs" => "text/javascript; charset=utf-8", "css" => "text/css; charset=utf-8", "json" => "application/json",
        "svg" => "image/svg+xml", "png" => "image/png", "jpg" | "jpeg" => "image/jpeg", "gif" => "image/gif", "webp" => "image/webp", "ico" => "image/x-icon",
        "woff" => "font/woff", "woff2" => "font/woff2", "ttf" => "font/ttf", "wasm" => "application/wasm", "txt" | "md" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn encode(p: &str) -> String {
    p.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talk(url: &str, method: &str, extra: &str, body: &str) -> (u16, String) {
        let rest = url.strip_prefix("http://").unwrap();
        let (host, path) = rest.split_once('/').unwrap();
        let mut c = TcpStream::connect(host).unwrap();
        let h = if extra.contains("Host:") { String::new() } else { format!("Host: {host}\r\n") };
        write!(c, "{method} /{path} HTTP/1.1\r\n{h}{extra}Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        c.shutdown(std::net::Shutdown::Write).unwrap();
        let mut a = String::new();
        c.read_to_string(&mut a).unwrap();
        (a[9..12].parse().unwrap(), a.split_once("\r\n\r\n").map(|x| x.1.to_owned()).unwrap_or_default())
    }

    #[test]
    fn a_page_lives_in_the_browser() {
        let dir = std::env::temp_dir().join(format!("deskkit-pages-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("web/js ä")).unwrap();
        std::fs::write(dir.join("web/js ä/a.js"), "1").unwrap();
        std::fs::write(dir.join("web/i.html"), "<HTML><HEAD><title>x</title>").unwrap();
        std::fs::write(dir.join("secret.txt"), "no").unwrap();
        std::os::unix::fs::symlink(dir.join("secret.txt"), dir.join("web/link.txt")).unwrap();
        let web = std::fs::canonicalize(dir.join("web")).unwrap();
        let o = ask("page_open", &json!({"root": web, "file": format!("{}/i.html?lang=de", web.display()), "agent": "A </script> B"}));
        let url = o["url"].as_str().unwrap().to_owned();
        assert!(url.ends_with("files/i.html?lang=de"), "{url}");
        let at = url.split("files/").next().unwrap().to_owned();
        // the program is asked for the page's text, and gives its own
        let asker = std::thread::spawn(move || {
            let m = ask("page_next", &json!({}));
            ask("page_give", &json!({"want": m["want"], "html": "<head>START</head>"}));
            m["path"].as_str().unwrap().to_owned()
        });
        let (code, body) = talk(&url, "GET", "", "");
        assert!(code == 200 && body.starts_with("<head><script>") && body.ends_with("START</head>") && !body.contains("A </script>"), "{code} {body}");
        assert!(asker.join().unwrap().ends_with("web/i.html"));
        assert_eq!(talk(&format!("{at}files/js%20%C3%A4/a.js"), "GET", "", "").1, "1");
        // nothing outside its folder, by no way
        for bad in ["files/../secret.txt", "files/%2e%2e/secret.txt", "files/link.txt", "files//etc/passwd", "files/web", "other", ""] {
            assert!(talk(&format!("{at}{bad}"), "GET", "", "").0 >= 400, "{bad}");
        }
        // not for other sites, not without the secret
        assert_eq!(talk(&url, "GET", "Host: evil.example\r\n", "").0, 403);
        assert_eq!(talk(&format!("{at}message"), "POST", "Origin: https://evil.example\r\n", "x").0, 403);
        assert_eq!(talk(&url.replacen(&at[at.len() - 12..at.len() - 4], "00000000", 1), "GET", "", "").0, 404);
        // both ways
        assert_eq!(talk(&format!("{at}message"), "POST", "", "{\"a\":\"ü\"}").0, 204);
        assert_eq!(ask("page_next", &json!({})), json!({"id": o["id"], "message": "{\"a\":\"ü\"}"}));
        ask("page_run", &json!({"id": o["id"], "js": "f()", "call": 7}));
        assert_eq!(talk(&format!("{at}scripts"), "GET", "", "").1, r#"{"closed":false,"run":[{"id":7,"js":"f()"}]}"#);
        ask("page_close", &json!({"id": o["id"]}));
        assert!(talk(&format!("{at}scripts"), "GET", "", "").1.contains("\"closed\":true"));
        // text instead of a file
        let o = ask("page_open", &json!({"root": web, "file": format!("{}/", web.display()), "html": "<b>hi</b>", "agent": ""}));
        assert!(talk(o["url"].as_str().unwrap(), "GET", "", "").1.ends_with("<b>hi</b>"));
        assert!(ask("page_open", &json!({"root": web, "file": "/etc/passwd"}))["error"].is_string());
        // rubbish
        let mut c = TcpStream::connect(url[7..].split('/').next().unwrap()).unwrap();
        c.write_all(b"\x16\x03\x01rubbish\r\n\r\n").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
