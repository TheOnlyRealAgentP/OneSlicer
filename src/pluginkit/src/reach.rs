//! What a plugin can reach, found by reading its program text. Shown before somebody else's plugin is turned on. This is
//! a careful guess, not a promise: a program can hide what it does, and the screen says so.

use crate::api::Api;
use crate::check::KINDS;
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{self as ast, Expr, Stmt};
use ruff_text_size::Ranged;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Weight {
    /// can do harm outside the slicer
    Danger,
    /// leaves the slicer: files, internet
    Care,
    /// what plugins are for
    Normal,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum What {
    Hidden,
    Machine,
    Programs,
    Internet,
    Packages,
    Files,
    Device,
    PrintFile,
    Layers,
    Model,
    Settings,
    Events,
    Windows,
    Page,
    Textures,
    Printer,
    Background,
}

impl What {
    pub fn weight(self) -> Weight {
        match self {
            What::Hidden | What::Machine | What::Programs => Weight::Danger,
            What::Internet | What::Packages | What::Files | What::Device => Weight::Care,
            _ => Weight::Normal,
        }
    }
}

#[derive(Default, Debug)]
pub struct Reach {
    /// what, and in which lines (file number, line)
    pub found: BTreeMap<What, Vec<(usize, usize)>>,
    pub hosts: BTreeSet<String>,
    /// what it asks for itself when it is turned on (`orca.request_permissions`): the word there, and what
    pub asks: Vec<(String, String)>,
    pub kinds: Vec<&'static str>,
    pub packages: Vec<String>,
}

struct Look<'a> {
    text: &'a str,
    file: usize,
    /// "r" -> "urllib.request"
    names: HashMap<&'a str, String>,
    /// names that only stand for the print file or the plugin's own folder
    own_files: HashSet<&'a str>,
    out: &'a mut Reach,
    lines: crate::text::Lines<'a>,
}

fn dotted(e: &Expr, names: &HashMap<&str, String>) -> Option<String> {
    match e {
        Expr::Name(n) => Some(names.get(n.id.as_str()).cloned().unwrap_or_else(|| n.id.to_string())),
        Expr::Attribute(a) => Some(format!("{}.{}", dotted(&a.value, names)?, a.attr.id)),
        Expr::Call(c) => Some(format!("{}()", dotted(&c.func, names)?)),
        _ => None,
    }
}

fn judge(path: &str) -> Option<What> {
    let is = |p: &str| path == p || path.strip_prefix(p).is_some_and(|r| r.starts_with('.'));
    let any = |l: &[&str]| l.iter().any(|p| is(p));
    if any(&["exec", "eval", "compile", "__import__", "importlib.import_module", "importlib.util", "importlib.machinery", "marshal", "pickle.loads", "pickle.load", "runpy", "builtins", "__builtins__", "sys.modules", "sys.addaudithook", "sys.settrace", "sys.setprofile", "gc.get_objects", "code.InteractiveInterpreter", "types.CodeType", "types.FunctionType", "zipimport", "codeop"]) {
        return Some(What::Hidden);
    }
    if any(&["ctypes", "cffi", "_ctypes"]) {
        return Some(What::Machine);
    }
    if any(&["subprocess", "os.system", "os.popen", "os.posix_spawn", "os.posix_spawnp", "os.fork", "os.forkpty", "os.kill", "os.startfile", "pty", "multiprocessing", "pexpect", "signal"]) || ["os.exec", "os.spawn"].iter().any(|p| path.starts_with(p)) {
        return Some(What::Programs);
    }
    if any(&["urllib.request", "urllib3", "http", "socket", "requests", "httpx", "aiohttp", "ftplib", "smtplib", "poplib", "imaplib", "telnetlib", "ssl", "websocket", "websockets", "xmlrpc", "socketserver", "webbrowser", "asyncio.open_connection", "paramiko", "paho", "serial"]) {
        return Some(What::Internet);
    }
    if any(&["shutil", "tempfile", "glob", "sqlite3", "zipfile", "tarfile", "fileinput", "mmap", "dbm", "shelve"])
        || ["os.remove", "os.unlink", "os.rename", "os.replace", "os.mkdir", "os.makedirs", "os.rmdir", "os.removedirs", "os.listdir", "os.scandir", "os.walk", "os.open", "os.chmod", "os.link", "os.symlink", "os.truncate", "os.fwalk"].iter().any(|p| is(p))
    {
        return Some(What::Files);
    }
    if any(&["os.environ", "os.getenv", "getpass", "platform", "socket.gethostname", "os.getlogin", "uuid.getnode", "pwd", "grp", "os.uname"]) {
        return Some(What::Device);
    }
    if any(&["threading", "_thread", "concurrent.futures", "asyncio", "sched"]) {
        return Some(What::Background);
    }
    if is("orca.host.ui") {
        return Some(What::Windows);
    }
    if any(&["orca.host.model", "orca.host.plater"]) || path.ends_with(".export_3mf_copy") {
        return Some(What::Model);
    }
    if any(&["orca.host.preset_bundle", "orca.host.preset"]) || path.ends_with(".config_value") {
        return Some(What::Settings);
    }
    None
}

/// "https://api.example.com/x" -> "api.example.com"
fn hosts_in(text: &str, out: &mut BTreeSet<String>) {
    for scheme in ["http://", "https://", "ftp://", "ws://", "wss://"] {
        for (i, _) in text.match_indices(scheme) {
            let rest = &text[i + scheme.len()..];
            let host: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')).take(100).collect();
            let host = host.trim_end_matches(['.', ':']).to_string();
            // names used by formats, not addresses that are opened
            if host.contains('.') && !matches!(host.as_str(), "www.w3.org" | "schemas.microsoft.com" | "schemas.openxmlformats.org") {
                out.insert(host);
            }
        }
    }
}

impl<'a> Look<'a> {
    fn add(&mut self, w: What, at: usize) {
        let l = (self.file, self.lines.line_of(at));
        let v = self.out.found.entry(w).or_default();
        if v.last() != Some(&l) && v.len() < 50 {
            v.push(l);
        }
    }

    /// Does this only mean the print file or a file in the plugin's own folder?
    fn own_file(&self, e: &Expr) -> bool {
        match e {
            Expr::Attribute(a) => a.attr.id.as_str() == "gcode_path" || self.own_file(&a.value),
            Expr::Name(n) => self.own_files.contains(n.id.as_str()),
            Expr::Call(c) => {
                let f = dotted(&c.func, &self.names).unwrap_or_default();
                f == "orca.host.plugin.storage" || self.own_file(&c.func) || f.strip_prefix("self.").is_some_and(|m| self.own_files.contains(m))
                    || (matches!(f.as_str(), "os.path.join" | "pathlib.Path" | "Path" | "str" | "os.fspath" | "pathlib.PurePath" | "os.path.dirname" | "os.path.abspath" | "os.path.realpath") && c.arguments.args.first().is_some_and(|a| self.own_file(a)))
            }
            // Path(...) / "x"
            Expr::BinOp(b) => self.own_file(&b.left),
            Expr::FString(f) => f.value.elements().next().is_some_and(|x| matches!(x, ast::InterpolatedStringElement::Interpolation(i) if self.own_file(&i.expression))),
            _ => false,
        }
    }

    fn remember(&mut self, target: &'a Expr, value: &Expr) {
        if let Expr::Name(n) = target {
            if self.own_file(value) || matches!(value, Expr::Name(v) if v.id.as_str() == "__file__") {
                self.own_files.insert(n.id.as_str());
            } else {
                self.own_files.remove(n.id.as_str());
            }
        }
    }
}

impl<'a> Visitor<'a> for Look<'a> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Import(i) => for a in &i.names {
                let m = a.name.id.as_str();
                match &a.asname {
                    Some(n) => { self.names.insert(n.id.as_str(), m.to_string()); }
                    None => { self.names.insert(m.split('.').next().unwrap_or(m), m.split('.').next().unwrap_or(m).to_string()); }
                }
                if let Some(w) = judge(m).filter(|w| !matches!(w, What::Device)) {
                    self.add(w, a.range.start().to_usize());
                }
            },
            Stmt::ImportFrom(i) => {
                let m = i.module.as_ref().map_or("", |m| m.id.as_str());
                for a in &i.names {
                    let full = format!("{m}.{}", a.name.id);
                    if let Some(w) = judge(&full).or_else(|| judge(m)) {
                        self.add(w, a.range.start().to_usize());
                    }
                    self.names.insert(a.asname.as_ref().unwrap_or(&a.name).id.as_str(), full);
                }
            }
            Stmt::Assign(a) => {
                walk_stmt(self, s);
                a.targets.iter().for_each(|t| self.remember(t, &a.value));
                // editing the layers in place
                return;
            }
            Stmt::With(w) => {
                w.items.iter().for_each(|i| self.visit_with_item(i));
                self.visit_body(&w.body);
                return;
            }
            // "def file(self): return os.path.join(orca.host.plugin.storage(), ...)" and then open(self.file())
            Stmt::ClassDef(c) => for m in &c.body {
                if let Stmt::FunctionDef(f) = m && let Some(Stmt::Return(r)) = f.body.last() && f.body.len() == 1 && r.value.as_ref().is_some_and(|v| self.own_file(v)) {
                    self.own_files.insert(f.name.id.as_str());
                }
            },
            Stmt::FunctionDef(f) if f.name.id.as_str() == "on_lifecycle_event" => self.add(What::Events, f.name.range.start().to_usize()),
            _ => {}
        }
        walk_stmt(self, s);
    }

    fn visit_expr(&mut self, e: &'a Expr) {
        let at = e.range().start().to_usize();
        match e {
            Expr::Call(c) => {
                let f = dotted(&c.func, &self.names).unwrap_or_default();
                let last = f.rsplit('.').next().unwrap_or("");
                if f == "orca.request_permissions" {
                    for k in &c.arguments.keywords {
                        let name = k.arg.as_ref().map_or("", |a| a.id.as_str()).to_string();
                        match &k.value {
                            Expr::List(l) => self.out.asks.extend(l.elts.iter().map(|e| (name.clone(), if let Expr::StringLiteral(s) = e { s.value.to_str().to_string() } else { self.text[e.range()].to_string() }))),
                            Expr::BooleanLiteral(b) if !b.value => {}
                            Expr::BooleanLiteral(_) => self.out.asks.push((name, String::new())),
                            e => self.out.asks.push((name, self.text[e.range()].to_string())),
                        }
                    }
                } else if matches!(f.as_str(), "open" | "io.open" | "os.fdopen" | "codecs.open") {
                    if !c.arguments.args.first().is_some_and(|a| self.own_file(a)) {
                        self.add(What::Files, at);
                    }
                } else if matches!(last, "read_text" | "read_bytes" | "write_text" | "write_bytes" | "unlink" | "iterdir" | "rmdir" | "touch" | "hardlink_to" | "symlink_to") {
                    if !matches!(c.func.as_ref(), Expr::Attribute(a) if self.own_file(&a.value)) {
                        self.add(What::Files, at);
                    }
                } else if matches!(last, "make_slices" | "set_points" | "set_holes") || (last == "set" && c.arguments.args.len() + c.arguments.keywords.len() > 0 && matches!(c.func.as_ref(), Expr::Attribute(a) if matches!(a.value.as_ref(), Expr::Attribute(b) if matches!(b.attr.id.as_str(), "slices" | "fill_surfaces")))) {
                    self.add(What::Layers, at);
                } else if f == "getattr" && c.arguments.args.get(1).is_some_and(|a| !matches!(a, Expr::StringLiteral(_))) && c.arguments.args.first().is_some_and(|a| dotted(a, &self.names).is_some_and(|p| matches!(p.as_str(), "os" | "sys" | "builtins" | "__builtins__" | "subprocess" | "importlib"))) {
                    self.add(What::Hidden, at);
                } else if let Some(w) = judge(&f) {
                    self.add(w, at);
                }
                if f == "orca.request_permissions" {
                    self.add(What::Files, at);
                }
            }
            Expr::Attribute(a) => {
                let p = dotted(e, &self.names).unwrap_or_default();
                match a.attr.id.as_str() {
                    "gcode_path" => self.add(What::PrintFile, at),
                    "print" | "object" if matches!(a.value.as_ref(), Expr::Name(n) if n.id.as_str() == "ctx") => self.add(What::Model, at),
                    // the ways around every check: x.__class__.__subclasses__()
                    "__subclasses__" | "__globals__" | "__code__" | "__builtins__" | "f_globals" | "f_back" => self.add(What::Hidden, at),
                    _ => {
                        if let Some(w) = judge(&p) {
                            self.add(w, at);
                        }
                    }
                }
            }
            Expr::Name(n) if matches!(n.id.as_str(), "exec" | "eval" | "__import__" | "__builtins__") && !self.names.contains_key(n.id.as_str()) => self.add(What::Hidden, at),
            Expr::StringLiteral(s) => hosts_in(s.value.to_str(), &mut self.out.hosts),
            Expr::FString(f) => hosts_in(&self.text[f.range.start().to_usize()..f.range.end().to_usize()], &mut self.out.hosts),
            _ => {}
        }
        walk_expr(self, e);
    }
}

/// Reads all program texts of a plugin. `files`: names of everything in the package, for parts in machine language.
pub fn reach(sources: &[(String, String)], packages: &[String], files: &[String], api: &Api) -> Reach {
    let mut out = Reach { packages: packages.to_vec(), ..Reach::default() };
    for (n, (_, text)) in sources.iter().enumerate() {
        let p = crate::parse(text);
        for k in crate::check::kinds(text, api) {
            if !out.kinds.contains(&k) {
                out.kinds.push(k);
            }
        }
        // without the table of the slicer: by the names of the classes
        if api.is_empty() {
            for k in KINDS {
                if text.contains(k.0) && !out.kinds.contains(&k.1) {
                    out.kinds.push(k.1);
                }
            }
        }
        let mut l = Look { text, file: n, names: HashMap::new(), own_files: HashSet::new(), out: &mut out, lines: crate::text::Lines::new(text) };
        l.visit_body(p.suite());
        // a text that cannot be read as a program: nothing can be said about it
        if p.has_syntax_errors() {
            l.add(What::Hidden, p.errors().first().map_or(0, |e| e.location.start().to_usize()));
        }
    }
    if files.iter().any(|f| [".so", ".pyd", ".dll", ".dylib", ".pyc", ".exe"].iter().any(|e| f.to_lowercase().ends_with(e)) || f.contains(".so.")) {
        out.found.entry(What::Machine).or_default();
    }
    if !packages.is_empty() {
        out.found.entry(What::Packages).or_default();
    }
    for (k, w) in [("slicing-pipeline", What::Layers), ("pages", What::Page), ("resource-texture", What::Textures), ("printer-connection", What::Printer)] {
        if out.kinds.contains(&k) && !(w == What::Layers && out.found.contains_key(&What::PrintFile)) {
            out.found.entry(w).or_default();
        }
    }
    out
}

pub fn kind_title(kind: &str) -> &'static str {
    match kind {
        "script" => "A button that does something when you press it",
        "slicing-pipeline" => "Works while slicing",
        "pages" => "A page of its own",
        "resource-texture" => "Textures for the texture tool",
        "printer-connection" => "Talks to a printer",
        _ => "Unknown kind",
    }
}

impl Reach {
    fn sentence(&self, w: What) -> String {
        let hosts: Vec<&str> = self.hosts.iter().take(4).map(String::as_str).collect();
        match w {
            What::Hidden => "Hides what it does: it builds program text while it runs, so nobody can say what that will be.".into(),
            What::Machine => "Has parts in machine language that this check cannot read.".into(),
            What::Programs => "Can start other programs on this device.".into(),
            What::Internet if hosts.is_empty() => "Uses the internet or the home network.".into(),
            What::Internet => format!("Uses the internet or the home network ({}{}).", hosts.join(", "), if self.hosts.len() > 4 { " …" } else { "" }),
            What::Packages => format!("Downloads more programs from the internet the first time: {}.", self.packages.join(", ")),
            What::Files => "Reads or writes files outside its own folder. The app asks you for each place it does not know.".into(),
            What::Device => "Asks for facts about this device, like its name.".into(),
            What::PrintFile => "Reads and changes the finished print file.".into(),
            What::Layers => "Can change the layers while slicing.".into(),
            What::Model => "Looks at the model on the plate.".into(),
            What::Settings => "Looks at your printer, material and quality settings.".into(),
            What::Events => "Is told what you do in the app, like opening a project.".into(),
            What::Windows => "Shows messages or windows.".into(),
            What::Page => "Adds a page next to the other tabs.".into(),
            What::Textures => "Adds pictures to the texture tool.".into(),
            What::Printer => "Talks to a printer and can start prints on it.".into(),
            What::Background => "Goes on working in the background.".into(),
        }
    }

    pub fn to_json(&self) -> Value {
        let lines: Vec<Value> = self.found.iter().map(|(w, at)| json!({
            "what": format!("{w:?}").to_lowercase(), "text": self.sentence(*w),
            "weight": match w.weight() { Weight::Danger => "danger", Weight::Care => "care", Weight::Normal => "normal" },
            "lines": at.iter().map(|l| json!([l.0, l.1])).collect::<Vec<_>>(),
        })).collect();
        json!({"lines": lines, "kinds": self.kinds.iter().map(|k| json!({"id": k, "title": kind_title(k)})).collect::<Vec<_>>(), "asks": self.asks.iter().map(|a| json!({"kind": a.0, "value": a.1})).collect::<Vec<_>>(), "hosts": self.hosts, "packages": self.packages})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(t: &str) -> Vec<What> {
        reach(&[("a.py".into(), t.into())], &[], &[], &crate::api::tests::sample()).found.into_keys().collect()
    }

    #[test]
    fn what_it_asks_for_itself() {
        let r = reach(&[("a.py".into(), "import orca\norca.request_permissions(network=['https://a.org/x', HOST], threading=True, process=[])\n".into())], &[], &[], &Api::default());
        assert_eq!(r.asks, [("network".to_string(), "https://a.org/x".to_string()), ("network".into(), "HOST".into()), ("threading".into(), String::new())]);
    }

    #[test]
    fn finds_what_leaves_the_slicer() {
        for (t, w) in [
            ("import urllib.request as r\nr.urlopen('https://api.example.com/x')", What::Internet),
            ("from socket import create_connection", What::Internet),
            ("import subprocess", What::Programs),
            ("import os\nos.system('ls')", What::Programs),
            ("from os import system as s\ns('x')", What::Programs),
            ("import os as o\no.execv('x', [])", What::Programs),
            ("exec('x')", What::Hidden),
            ("e = eval\ne('1')", What::Hidden),
            ("import importlib\nimportlib.import_module('o' + 's')", What::Hidden),
            ("().__class__.__base__.__subclasses__()", What::Hidden),
            ("import os\ngetattr(os, 'sys' + 'tem')('x')", What::Hidden),
            ("import ctypes", What::Machine),
            ("open('/sdcard/x')", What::Files),
            ("import shutil\nshutil.rmtree('x')", What::Files),
            ("from pathlib import Path\nPath('x').write_text('y')", What::Files),
            ("import os\nprint(os.environ)", What::Device),
            ("import threading", What::Background),
            ("def f(:", What::Hidden),
            ("import orca\norca.host.ui.message('x')", What::Windows),
        ] {
            assert!(of(t).contains(&w), "{t}: {:?}", of(t));
        }
    }

    #[test]
    fn own_files_are_fine() {
        for t in [
            "def execute(self, ctx):\n    with open(ctx.gcode_path) as f:\n        pass",
            "def execute(self, ctx):\n    p = ctx.gcode_path\n    open(p, 'w')",
            "import orca, os\nd = orca.host.plugin.storage()\nopen(os.path.join(d, 'x'))",
            "import orca\nfrom pathlib import Path\nd = Path(orca.host.plugin.storage()) / 'a'\nd.write_text('x')",
            "import orca\nopen(f'{orca.host.plugin.storage()}/x')",
            "import re, json, math\nprint(re.sub('a', 'b', 'c'), json.dumps({}))",
        ] {
            assert!(!of(t).contains(&What::Files) && !of(t).iter().any(|w| w.weight() == Weight::Danger), "{t}: {:?}", of(t));
        }
        // a name that gets another meaning
        assert!(of("def execute(self, ctx):\n    p = ctx.gcode_path\n    p = '/x'\n    open(p, 'w')").contains(&What::Files));
    }

    #[test]
    fn says_it() {
        let r = reach(&[("a.py".into(), "import orca, requests\nrequests.get('https://a.b.example/x?y')\nclass A(orca.slicing.SlicingPipelineCapabilityBase):\n    pass\n".into())], &["numpy".into()], &["x/y.so".into()], &crate::api::tests::sample());
        let j = r.to_json();
        assert_eq!(j["kinds"][0]["id"], "slicing-pipeline");
        assert_eq!(j["lines"][0]["weight"], "danger");
        assert!(j.to_string().contains("a.b.example") && j.to_string().contains("numpy"));
        assert!(!j.to_string().to_lowercase().contains("utili"));
        assert!(reach(&[], &[], &[], &Api::default()).found.is_empty());
    }
}
