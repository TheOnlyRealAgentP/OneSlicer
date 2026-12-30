//! Finds mistakes in a plugin without running it, says them in plain words and offers to fix what is easy to fix.

use crate::api::{Api, ItemKind, Type};
use crate::scope::{Own, Walk};
use crate::text::{Lines, Utf16, utf16_len};
use ruff_python_ast::token::TokenKind;
use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{self as ast, Expr, Stmt};
use ruff_python_parser::semantic_errors::{SemanticSyntaxError, SemanticSyntaxErrorKind as S};
use ruff_python_parser::{InterpolatedStringErrorType as F, LexicalErrorType as L, ParseError, ParseErrorType as P};
use ruff_text_size::{Ranged, TextRange};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    /// it will not work
    Error,
    /// it may not work, or not as meant
    Warning,
    /// good to know
    Tip,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    pub label: String,
    pub start: usize,
    pub end: usize,
    pub new: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// byte offsets
    pub start: usize,
    pub end: usize,
    pub level: Level,
    pub code: &'static str,
    pub text: String,
    pub fix: Option<Fix>,
}

impl Found {
    pub fn new(start: usize, end: usize, level: Level, code: &'static str, text: String) -> Self {
        Self { start, end, level, code, text, fix: None }
    }
    fn at(r: TextRange, level: Level, code: &'static str, text: impl Into<String>) -> Self {
        Self::new(r.start().to_usize(), r.end().to_usize(), level, code, text.into())
    }
    fn with(mut self, label: impl Into<String>, start: usize, end: usize, new: impl Into<String>) -> Self {
        self.fix = Some(Fix { label: label.into(), start, end, new: new.into() });
        self
    }
}

/// `import x` below the title block and the other imports' start.
pub fn insert_import(text: &str, module: &str) -> Fix {
    let p = crate::parse(text);
    let first_import = p.suite().iter().find(|s| matches!(s, Stmt::Import(_)) || matches!(s, Stmt::ImportFrom(i) if i.module.as_ref().is_none_or(|m| m.id.as_str() != "__future__")));
    let at = first_import.map(|s| s.range().start().to_usize()).unwrap_or_else(|| {
        let first = p.suite().first();
        match first {
            // below the explaining text at the top
            Some(s @ Stmt::Expr(e)) if matches!(e.value.as_ref(), Expr::StringLiteral(_)) => text[s.range().end().to_usize()..].find('\n').map_or(text.len(), |n| s.range().end().to_usize() + n + 1),
            Some(s) => s.range().start().to_usize(),
            None => text.len(),
        }
    });
    // never into the middle of a line
    let at = text[..at].rfind('\n').map_or(0, |n| n + 1).max(if text.starts_with('\u{feff}') { 3 } else { 0 });
    Fix { label: format!("Add “import {module}”"), start: at, end: at, new: format!("import {module}\n") }
}

// ---- plain words for mistakes in the language

fn sign(k: TokenKind) -> String {
    match k {
        TokenKind::Newline => "the end of the line".into(),
        TokenKind::EndOfFile => "the end of the file".into(),
        TokenKind::Indent => "a line further to the right".into(),
        TokenKind::Dedent => "a line further to the left".into(),
        TokenKind::Identifier => "a name".into(),
        TokenKind::Int | TokenKind::Float | TokenKind::Complex => "a number".into(),
        TokenKind::String => "a text".into(),
        k => format!("“{}”", k.to_string().trim_matches(['\'', '`'])),
    }
}

fn plain_interpolated(e: &F) -> &'static str {
    match e {
        F::UnclosedLbrace => "A “{” in this text is not closed: a “}” is missing.",
        F::SingleRbrace => "There is a “}” without a “{” in this text. Write “}}” to get a plain “}”.",
        F::UnterminatedString => "This text is not closed: a quote is missing at its end.",
        F::UnterminatedTripleQuotedString => "This long text is not closed: three quotes are missing at its end.",
        F::InvalidConversionFlag | F::ConversionFlagNotImmediatelyAfterExclamation => "After “!” inside the curly brackets only r, s or a can stand.",
        F::LambdaWithoutParentheses => "A lambda inside curly brackets needs round brackets around it.",
        F::NewlineInFormatSpec => "The part behind the “:” in the curly brackets must stay in one line.",
    }
}

fn plain_syntax(e: &ParseError, text: &str, lines: &Lines) -> Found {
    let r = e.location;
    let (start, end) = (r.start().to_usize(), r.end().to_usize());
    let f = |t: &str| Found::new(start, end, Level::Error, "syntax", t.to_string());
    let line = lines.text_of(lines.line_of(start));
    let first = line.split_whitespace().next().unwrap_or("");
    // the end of what is written on the line before this place, where a forgotten sign goes
    let before = text[..start].trim_end().len();
    match &e.error {
        P::Lexical(l) => match l {
            L::UnclosedStringError | L::StringError => f("This text is not closed: a quote is missing at its end."),
            L::IndentationError => f("This line does not start below any line above it. Lines that belong together must start at the same place."),
            L::Eof => f("The file ends too early. Is a bracket not closed?"),
            L::LineContinuationError => f("Nothing may stand behind the “\\” at the end of a line."),
            L::UnicodeError | L::MissingUnicodeLbrace | L::MissingUnicodeRbrace => f("After “\\” in this text something is wrong. Write “\\\\” to get a plain “\\”."),
            L::UnrecognizedToken { tok } => {
                let right = match tok { '“' | '”' | '„' | '«' | '»' => Some("\""), '‘' | '’' | '‚' | '´' => Some("'"), '–' | '—' | '−' => Some("-"), '×' => Some("*"), '÷' => Some("/"), '，' => Some(","), '：' => Some(":"), '（' => Some("("), '）' => Some(")"), '\u{a0}' => Some(" "), _ => None };
                match right {
                    Some(r) => f(&format!("The sign “{tok}” is not known to Python. It needs the plain sign {r}")).with(format!("Write {r}"), start, start + tok.len_utf8(), r),
                    None if tok.is_control() => f("There is an invisible sign here that does not belong in a program."),
                    None => f(&format!("The sign “{tok}” does not belong here.")),
                }
            }
            L::InvalidByteLiteral => f("Behind b\"…\" only plain letters and numbers can stand."),
            L::FStringError(e) | L::TStringError(e) => f(plain_interpolated(e)),
            L::OtherError(m) => f(&format!("{m}.")),
        },
        P::FStringError(e) | P::TStringError(e) => f(plain_interpolated(e)),
        P::ExpectedToken { expected, found } => match expected {
            TokenKind::Colon if matches!(first, "def" | "class" | "if" | "elif" | "else" | "for" | "while" | "try" | "except" | "finally" | "with" | "match" | "case" | "async") => {
                f(&format!("A colon “:” is missing at the end of this “{first}” line.")).with("Add the “:”", before, before, ":")
            }
            TokenKind::Rpar | TokenKind::Rsqb | TokenKind::Rbrace => {
                let s = sign(*expected);
                let bare = s.trim_matches(['“', '”']).to_string();
                f(&format!("A closing bracket {s} is missing.")).with(format!("Add the {s}"), before, before, bare)
            }
            TokenKind::Indent => f("After the line with the “:” the next line must start further to the right (4 spaces)."),
            TokenKind::Newline if *found == TokenKind::Equal => f("One “=” gives a name a value. To compare two things, write “==”."),
            TokenKind::Newline => f(&format!("Something is too much here: {} does not fit behind what comes before.", sign(*found))),
            _ => f(&format!("Here should be {}, but there is {}.", sign(*expected), sign(*found))),
        },
        P::ExpectedExpression => f("Something is missing here: a value, a name or a calculation."),
        P::UnexpectedIndentation => f("This line starts too far to the right."),
        P::SimpleStatementsOnSameLine => {
            if matches!(first, "print" | "exec") && !line.contains('(') {
                return f("“print” needs brackets: print(\"hello\").");
            }
            f("Two commands stand in one line, or a sign between two things is missing (a comma, a quote, an operator).")
        }
        P::SimpleAndCompoundStatementOnSameLine => f("This needs a line of its own."),
        P::InvalidAssignmentTarget | P::InvalidNamedAssignmentTarget | P::InvalidAnnotatedAssignmentTarget | P::InvalidAugmentedAssignmentTarget => {
            if matches!(first, "if" | "elif" | "while") { f("One “=” gives a name a value. To compare two things, write “==”.") } else { f("Only a name can stand on the left side of “=”.") }
        }
        P::PositionalAfterKeywordArgument | P::PositionalAfterKeywordUnpacking => f("Values without a name must come before those with a name (like title=\"…\")."),
        P::NonDefaultParamAfterDefaultParam => f("A parameter without a value cannot come behind one with a value (like width=5)."),
        P::EmptyImportNames => f("What should be imported? A name is missing."),
        P::EmptySlice => f("Between the square brackets something is missing."),
        P::UnexpectedIpythonEscapeCommand => f("This sign does not belong at the start of a line."),
        P::OtherError(m) => {
            if m.contains("indented block") {
                return f("After the line with the “:” the next line must start further to the right (4 spaces). Write “pass” if nothing should happen.");
            }
            if let Some(b) = ["`]`", "`}`", "`)`"].into_iter().find(|b| m.contains("Missing closing") && m.contains(b)) {
                let b = b.trim_matches('`');
                return f(&format!("A closing bracket “{b}” is missing.")).with(format!("Add the “{b}”"), before, before, b);
            }
            if m.starts_with("Expected an expression or a") || m.starts_with("Expected an import name or a") {
                return f("Something is wrong between these brackets. Is a bracket not closed, or a comma missing?");
            }
            if m.contains("Expected an identifier") || m.contains("Expected a parameter name") {
                return f("Here should be a name.");
            }
            if m.starts_with("Expected a statement") {
                return f("This does not make sense at the start of a line. Is something from the line above missing or too much?");
            }
            f(&format!("{}.", m.replace('`', "").trim_end_matches('.')))
        }
        other => f(&format!("{}.", other.to_string().replace('`', "").trim_end_matches('.'))),
    }
}

pub fn plain_semantic(e: &SemanticSyntaxError) -> String {
    match &e.kind {
        S::ReturnOutsideFunction => "“return” only works inside a function (below a “def” line, further to the right).".into(),
        S::YieldOutsideFunction(_) => "“yield” and “await” only work inside a function.".into(),
        S::AwaitOutsideAsyncFunction(_) => "“await” only works in a function that starts with “async def”.".into(),
        S::BreakOutsideLoop => "“break” only works inside a “for” or “while” loop.".into(),
        S::ContinueOutsideLoop => "“continue” only works inside a “for” or “while” loop.".into(),
        S::DuplicateParameter(n) => format!("The name “{n}” is there twice between the brackets."),
        S::DuplicateKeywordArgument(n) => format!("“{n}” gets a value twice in this call."),
        S::NonlocalDeclarationAtModuleLevel => "“nonlocal” only works inside a function.".into(),
        S::LoadBeforeGlobalDeclaration { name, .. } => format!("“global {name}” must stand at the start of the function, before “{name}” is used."),
        S::GlobalParameter(n) => format!("“{n}” cannot be a parameter and “global” at the same time."),
        S::NonlocalWithoutBinding(n) => format!("There is no “{n}” in a function around this one."),
        S::LateFutureImport => "“from __future__ import …” must be the first line of the program.".into(),
        S::InvalidStarExpression => "The “*” cannot be used here.".into(),
        _ => {
            let t = e.to_string().replace('`', "“").trim_end_matches('.').to_string();
            // quotes in pairs
            let mut out = String::new();
            let mut open = false;
            for c in t.chars() {
                if c == '“' {
                    out.push(if open { '”' } else { '“' });
                    open = !open;
                } else {
                    out.push(c);
                }
            }
            format!("{out}.")
        }
    }
}

// ---- how a plugin must be built

/// Can the program run past the last line of these?
fn falls_through(body: &[Stmt]) -> bool {
    let Some(last) = body.last() else { return true };
    match last {
        Stmt::Return(_) | Stmt::Raise(_) | Stmt::Continue(_) | Stmt::Break(_) => false,
        Stmt::If(i) => falls_through(&i.body) || !i.elif_else_clauses.last().is_some_and(|c| c.test.is_none()) || i.elif_else_clauses.iter().any(|c| falls_through(&c.body)),
        Stmt::With(w) => falls_through(&w.body),
        Stmt::Try(t) => {
            if !t.finalbody.is_empty() && !falls_through(&t.finalbody) {
                return false;
            }
            let body = if t.orelse.is_empty() { falls_through(&t.body) } else { falls_through(&t.orelse) };
            body || t.handlers.iter().any(|h| { let ast::ExceptHandler::ExceptHandler(h) = h; falls_through(&h.body) })
        }
        Stmt::While(w) => !is_true(&w.test) || leaves(&w.body, false),
        Stmt::Match(m) => !m.cases.iter().any(|c| c.guard.is_none() && c.pattern.is_irrefutable()) || m.cases.iter().any(|c| falls_through(&c.body)),
        _ => true,
    }
}

fn is_true(e: &Expr) -> bool {
    match e {
        Expr::BooleanLiteral(b) => b.value,
        Expr::NumberLiteral(n) => matches!(&n.value, ast::Number::Int(i) if i.as_i64() != Some(0)),
        _ => false,
    }
}

/// Is there a way out of the loop with this body: a break of its own (or, with `any`, a return, raise or yield too)?
fn leaves(body: &[Stmt], any: bool) -> bool {
    struct Way { any: bool, depth: u32, found: bool }
    impl<'a> Visitor<'a> for Way {
        fn visit_stmt(&mut self, s: &'a Stmt) {
            match s {
                Stmt::Break(_) => self.found |= self.depth == 0,
                Stmt::Return(_) | Stmt::Raise(_) => self.found |= self.any,
                Stmt::For(_) | Stmt::While(_) => {
                    self.depth += 1;
                    walk_stmt(self, s);
                    self.depth -= 1;
                }
                Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
                _ => walk_stmt(self, s),
            }
        }
        fn visit_expr(&mut self, e: &'a Expr) {
            match e {
                Expr::Yield(_) | Expr::YieldFrom(_) | Expr::Await(_) => self.found |= self.any,
                // sys.exit(), exit()
                Expr::Call(c) if matches!(c.func.as_ref(), Expr::Name(n) if matches!(n.id.as_str(), "exit" | "quit")) || matches!(c.func.as_ref(), Expr::Attribute(a) if a.attr.id.as_str() == "exit") => self.found |= self.any,
                Expr::Lambda(_) => {}
                _ => walk_expr(self, e),
            }
        }
    }
    let mut w = Way { any, depth: 0, found: false };
    w.visit_body(body);
    w.found
}

/// The kinds of plugins: the class they are built on, what people call them, what they must have.
pub const KINDS: [(&str, &str, &str, &[&str]); 5] = [
    ("orca.script.ScriptPluginCapabilityBase", "script", "a button that does something", &["get_name", "execute"]),
    ("orca.slicing.SlicingPipelineCapabilityBase", "slicing-pipeline", "works while slicing", &["get_name", "execute"]),
    ("orca.pages.PagesPluginCapabilityBase", "pages", "a page of its own", &["get_name", "get_ui"]),
    ("orca.resource_texture.ResourceTexturePluginCapabilityBase", "resource-texture", "textures", &["get_name", "get_texture_dir"]),
    ("orca.printer_agent.PrinterAgentBase", "printer-connection", "talks to a printer", &["get_name", "get_agent_info"]),
];

pub fn kind_of(base: &str) -> Option<usize> {
    KINDS.iter().position(|k| k.0 == base)
}

fn method<'a>(own: &Own<'a>, name: &str) -> Option<&'a ast::StmtFunctionDef> {
    own.line.iter().find_map(|c| c.body.iter().find_map(|s| match s { Stmt::FunctionDef(f) if f.name.id.as_str() == name => Some(f), _ => None }))
}

fn has(own: &Own, name: &str) -> bool {
    method(own, name).is_some()
        || own.line.iter().any(|c| c.body.iter().any(|s| matches!(s, Stmt::Assign(a) if a.targets.iter().any(|t| matches!(t, Expr::Name(n) if n.id.as_str() == name)))))
}

/// The start of the line below the class line, and how far its lines are moved to the right.
fn inside(c: &ast::StmtClassDef, text: &str) -> Option<(usize, String)> {
    let first = c.body.first()?;
    let at = first.range().start().to_usize();
    let line = text[..at].rfind('\n')? + 1;
    let space = &text[line..at];
    space.chars().all(char::is_whitespace).then(|| (line, space.to_string()))
}

fn check_plugin<'a>(w: &Walk<'a>, suite: &'a [Stmt], text: &str, out: &mut Vec<Found>) {
    let uses = w.own.iter().any(|o| o.base.starts_with("orca."));
    let first = suite.first().map_or((0, 0), |s| (s.range().start().to_usize(), s.range().start().to_usize()));
    // the title block
    let h = crate::header::read(text);
    let lines = Lines::new(text);
    for (line, why) in &h.odd {
        let (a, b) = lines.range(*line);
        out.push(Found::new(a, b, Level::Warning, "title", why.clone()));
    }
    if h.name.is_empty() && h.odd.is_empty() {
        let new = crate::header::set(text, "name", "My plugin");
        let mut f = Found::new(0, lines.range(1).1, Level::Error, "title", "The plugin has no name yet. The title block at the top of the file is where it goes.".into());
        // the whole text is replaced only when the block has to be made: it goes at the top
        if let Some(at) = first_difference(text, &new) {
            f = f.with("Add the title block", at.0, at.1, at.2);
        }
        out.push(f);
    }
    if !uses && !w.api.is_empty() {
        out.push(Found::new(first.0, first.1, Level::Error, "no-kind", "This is not a plugin yet: it needs a class that is built on one of the slicer's, for example “class MyPlugin(orca.script.ScriptPluginCapabilityBase):”. A template is the easiest start.".into()));
        return;
    }
    let packages: Vec<&Own> = w.own.iter().filter(|o| o.base == "orca.base").collect();
    let parts: Vec<&Own> = w.own.iter().filter(|o| kind_of(&o.base).is_some()).collect();
    let marked = |o: &&&Own| o.def.decorator_list.iter().any(|d| matches!(&d.expression, Expr::Attribute(a) if a.attr.id.as_str() == "plugin") || matches!(&d.expression, Expr::Name(n) if n.id.as_str() == "plugin"));
    let signed = packages.iter().filter(marked).count();
    // classes that only others are built on do not have to be complete
    let leaf: Vec<&&Own> = parts.iter().filter(|o| !w.own.iter().any(|x| x.line.len() > 1 && x.line[1..].iter().any(|l| std::ptr::eq(*l, o.def)))).collect();
    if packages.is_empty() && !leaf.is_empty() {
        let names: Vec<&str> = leaf.iter().map(|o| o.def.name.id.as_str()).collect();
        let gap = if text.ends_with('\n') { "" } else { "\n" };
        let code = format!("{gap}\n\n@orca.plugin\nclass Package(orca.base):\n    def register_capabilities(self):\n{}", names.iter().map(|n| format!("        orca.register_capability({n})\n")).collect::<String>());
        out.push(Found::at(leaf[0].def.name.range, Level::Error, "not-signed-in", "The slicer does not get to know this plugin: the part that signs it in is missing at the end of the file.").with("Add it", text.len(), text.len(), code));
    } else if !packages.is_empty() && signed == 0 {
        let c = packages[0].def;
        let at = c.range.start().to_usize();
        let at = text[..at].rfind('\n').map_or(0, |n| n + 1);
        out.push(Found::at(c.name.range, Level::Error, "not-marked", format!("The line “@orca.plugin” is missing above “class {}”.", c.name.id)).with("Add “@orca.plugin”", at, at, "@orca.plugin\n"));
    } else if signed > 1 {
        out.push(Found::at(packages[1].def.name.range, Level::Error, "two-packages", "Only one class of the file can have “@orca.plugin” above it."));
    }
    // is everything signed in?
    if let Some(p) = packages.first() {
        let mut names = Registered::default();
        p.line.iter().for_each(|c| names.visit_body(&c.body));
        for o in &leaf {
            if !names.loops && !names.names.contains(&o.def.name.id.as_str()) {
                let mut f = Found::at(o.def.name.range, Level::Warning, "not-registered", format!("“{}” is not used: “orca.register_capability({})” is missing in “{}”.", o.def.name.id, o.def.name.id, p.def.name.id));
                if let Some(at) = names.last {
                    let line = text[..at].rfind('\n').map_or(0, |n| n + 1);
                    let end = text[at..].find('\n').map_or(text.len(), |n| at + n + 1);
                    let space: String = text[line..at].chars().take_while(|c| c.is_whitespace()).collect();
                    f = f.with("Add it", end, end, format!("{space}orca.register_capability({})\n", o.def.name.id));
                }
                out.push(f);
            }
        }
        if method(p, "register_capabilities").is_none() && !p.mixed {
            out.push(Found::at(p.def.name.range, Level::Error, "no-register", format!("“{}” needs “def register_capabilities(self):” with a line “orca.register_capability(…)” for every part of the plugin.", p.def.name.id)));
        }
    }
    for o in &leaf {
        let k = kind_of(&o.base).unwrap();
        for need in KINDS[k].3 {
            if has(o, need) || o.mixed {
                continue;
            }
            let (why, body) = match *need {
                "get_name" => ("“get_name” is missing: the slicer asks it what this part is called.", format!("def get_name(self):\n    return \"{}\"\n", o.def.name.id)),
                "execute" if k == 0 => ("“execute” is missing: that is what happens when the plugin is run.", "def execute(self):\n    return orca.ExecutionResult.success(\"Done\")\n".to_string()),
                "execute" => ("“execute” is missing: that is what the slicer calls at every step.", "def execute(self, ctx):\n    return orca.ExecutionResult.success()\n".to_string()),
                "get_ui" => ("“get_ui” is missing: it gives the page as a text.", "def get_ui(self):\n    return \"<h1>Hello</h1>\"\n".to_string()),
                "get_texture_dir" => ("“get_texture_dir” is missing: it says in which folder the pictures are.", "def get_texture_dir(self):\n    import os\n    return os.path.join(os.path.dirname(os.path.abspath(__file__)), \"textures\")\n".to_string()),
                _ => ("“get_agent_info” is missing: it says for which printers this is.", "def get_agent_info(self):\n    return orca.printer_agent.AgentInfo(\"my-printer\", \"My printer\", \"1.0\", \"\")\n".to_string()),
            };
            let mut f = Found::at(o.def.name.range, Level::Error, "missing-part", why);
            if let Some((at, space)) = inside(o.def, text) {
                f = f.with(format!("Add “{need}”"), at, at, format!("{}\n", body.lines().map(|l| format!("{space}{l}\n")).collect::<String>()));
            }
            out.push(f);
        }
        if let Some(e) = method(o, "execute").filter(|_| k <= 1) {
            check_execute(w, o, e, k == 1, text, out);
        }
        if k == 1 {
            let mut u = Windows { w, found: Vec::new() };
            for c in &o.line {
                for s in &c.body {
                    if let Stmt::FunctionDef(f) = s && !f.name.id.as_str().contains("config") {
                        u.visit_body(&f.body);
                    }
                }
            }
            out.extend(u.found);
        }
    }
}

/// The names given to orca.register_capability(...)
#[derive(Default)]
struct Registered<'a> {
    names: Vec<&'a str>,
    /// signed in some other way: in a loop, with a value
    loops: bool,
    last: Option<usize>,
}

impl<'a> Visitor<'a> for Registered<'a> {
    fn visit_expr(&mut self, e: &'a Expr) {
        let signs_in = |f: &Expr| match f {
            Expr::Attribute(a) => a.attr.id.as_str() == "register_capability",
            Expr::Name(n) => n.id.as_str() == "register_capability",
            _ => false,
        };
        if let Expr::Call(c) = e && signs_in(&c.func) {
            self.last = Some(e.range().start().to_usize());
            match c.arguments.args.first() {
                Some(Expr::Name(n)) => self.names.push(n.id.as_str()),
                _ => self.loops = true,
            }
        }
        walk_expr(self, e);
    }
    fn visit_stmt(&mut self, s: &'a Stmt) {
        self.loops |= matches!(s, Stmt::For(_) | Stmt::While(_));
        walk_stmt(self, s);
    }
}

fn check_execute<'a>(w: &Walk<'a>, _own: &Own<'a>, f: &'a ast::StmtFunctionDef, slicing: bool, text: &str, out: &mut Vec<Found>) {
    let need = if slicing { 2 } else { 1 };
    let count = f.parameters.iter_non_variadic_params().filter(|p| p.default().is_none()).count();
    let all = f.parameters.iter_non_variadic_params().count();
    if f.parameters.vararg.is_none() && (count > need || all < need) {
        out.push(Found::at(f.name.range, Level::Error, "execute-line", if slicing { "This line must be “def execute(self, ctx):”." } else { "This line must be “def execute(self):”." }));
    }
    struct Returns<'a>(Vec<&'a ast::StmtReturn>, bool);
    impl<'a> Visitor<'a> for Returns<'a> {
        fn visit_stmt(&mut self, s: &'a Stmt) {
            match s {
                Stmt::Return(r) => self.0.push(r),
                Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
                _ => walk_stmt(self, s),
            }
        }
        fn visit_expr(&mut self, e: &'a Expr) {
            self.1 |= matches!(e, Expr::Yield(_) | Expr::YieldFrom(_));
            if !matches!(e, Expr::Lambda(_)) {
                walk_expr(self, e);
            }
        }
    }
    let mut r = Returns(Vec::new(), false);
    r.visit_body(&f.body);
    for x in &r.0 {
        let plain = match x.value.as_deref() {
            None | Some(Expr::NoneLiteral(_)) => Some("orca.ExecutionResult.success()".to_string()),
            Some(Expr::StringLiteral(s)) => Some(format!("orca.ExecutionResult.success({})", &text[s.range.start().to_usize()..s.range.end().to_usize()])),
            Some(v @ Expr::FString(_)) => Some(format!("orca.ExecutionResult.success({})", &text[v.range().start().to_usize()..v.range().end().to_usize()])),
            Some(Expr::BooleanLiteral(_) | Expr::NumberLiteral(_) | Expr::List(_) | Expr::Dict(_) | Expr::Tuple(_) | Expr::Set(_)) => Some("orca.ExecutionResult.success()".to_string()),
            _ => None,
        };
        if let Some(new) = plain {
            out.push(Found::at(x.range, Level::Error, "wrong-return", "“execute” must give back an orca.ExecutionResult, for example “return orca.ExecutionResult.success(\"Done\")”.")
                .with("Fix it", x.range.start().to_usize(), x.range.end().to_usize(), format!("return {new}")));
        }
    }
    if falls_through(&f.body) && !r.1 && !f.is_async {
        let end = f.body.last().map_or(f.range.end().to_usize(), |s| s.range().end().to_usize());
        let end = text[end..].find('\n').map_or(text.len(), |n| end + n);
        let space = f.body.first().map_or("        ".to_string(), |s| {
            let at = s.range().start().to_usize();
            let l = text[..at].rfind('\n').map_or(0, |n| n + 1);
            if text[l..at].chars().all(char::is_whitespace) { text[l..at].to_string() } else { "        ".to_string() }
        });
        out.push(Found::at(f.name.range, Level::Error, "no-return", "“execute” must end with “return orca.ExecutionResult.success(…)”, on every way through it.")
            .with("Add it at the end", end, end, format!("\n{space}return orca.ExecutionResult.success()")));
    }
    if slicing && all >= 2 && !w.api.is_empty() {
        // called at more than ten steps of every part: nearly every plugin wants one of them
        let ctx = f.parameters.iter_non_variadic_params().nth(1).map(|p| p.name().id.as_str()).unwrap_or("ctx");
        struct Step<'c>(&'c str, bool);
        impl<'a> Visitor<'a> for Step<'_> {
            fn visit_expr(&mut self, e: &'a Expr) {
                match e {
                    Expr::Attribute(a) if matches!(a.value.as_ref(), Expr::Name(n) if n.id.as_str() == self.0) => self.1 |= matches!(a.attr.id.as_str(), "step" | "gcode_path"),
                    // handed on to another function: that one may look
                    Expr::Call(c) => {
                        self.1 |= c.arguments.args.iter().any(|a| matches!(a, Expr::Name(n) if n.id.as_str() == self.0));
                        walk_expr(self, e);
                    }
                    _ => walk_expr(self, e),
                }
            }
        }
        let mut s = Step(ctx, false);
        s.visit_body(&f.body);
        if !s.1 {
            let at = f.body.first().map_or(0, |b| b.range().start().to_usize());
            let line = text[..at].rfind('\n').map_or(0, |n| n + 1);
            let space = text[line..at].to_string();
            let mut x = Found::at(f.name.range, Level::Warning, "every-step", "The slicer calls this at every step of the work, more than ten times. Ask for the step you want first.");
            if space.chars().all(char::is_whitespace) {
                x = x.with("Only after the layers are cut", line, line, format!("{space}if {ctx}.step != orca.slicing.Step.posSlice:\n{space}    return orca.ExecutionResult.success()\n"));
            }
            out.push(x);
        }
    }
}

/// Windows and the live model, used from a slicing plugin
struct Windows<'w, 'a> {
    w: &'w Walk<'a>,
    found: Vec<Found>,
}

impl<'a> Visitor<'a> for Windows<'_, 'a> {
    fn visit_expr(&mut self, e: &'a Expr) {
        if let Expr::Call(c) = e {
            let path = match self.w.type_of(&c.func) { Type::Function(p) | Type::Class(p) => p, _ => String::new() };
            if path.starts_with("orca.host.ui.") {
                self.found.push(Found::at(c.func.range(), Level::Warning, "window-while-slicing", "Don't open windows while slicing, the slicer can freeze. Use print() or give a message back: orca.ExecutionResult.success(\"…\")."));
            } else if matches!(path.as_str(), "orca.host.model" | "orca.host.plater" | "orca.host.preset_bundle") {
                self.found.push(Found::at(c.func.range(), Level::Warning, "live-model", "While slicing, take the model and the settings from “ctx” (ctx.print, ctx.config_value(…)): the ones on the screen can change at any moment."));
            }
        }
        walk_expr(self, e);
    }
}

/// Things that hang, close the app or ask where nobody can answer.
struct Risky {
    found: Vec<Found>,
}

impl<'a> Visitor<'a> for Risky {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        if let Stmt::While(x) = s && is_true(&x.test) && !leaves(&x.body, true) {
            self.found.push(Found::at(x.test.range(), Level::Warning, "endless", "This loop never ends: there is no “break” or “return” in it."));
        }
        walk_stmt(self, s);
    }
    fn visit_expr(&mut self, e: &'a Expr) {
        if let Expr::Call(c) = e {
            let r = c.func.range();
            match c.func.as_ref() {
                Expr::Name(n) => match n.id.as_str() {
                    "input" => self.found.push(Found::at(r, Level::Error, "input", "Nobody can answer input() here. Use orca.host.ui.message(…) to ask yes or no, or a value at the top of the file.")),
                    "exit" | "quit" => self.found.push(Found::at(r, Level::Error, "exit", "A plugin does not have to be closed. Use “return” to stop early.")),
                    "breakpoint" => self.found.push(Found::at(r, Level::Error, "exit", "breakpoint() would wait forever here. Use print() to look inside.")),
                    _ => {}
                },
                Expr::Attribute(a) if matches!(a.value.as_ref(), Expr::Name(n) if matches!((n.id.as_str(), a.attr.id.as_str()), ("sys", "exit") | ("os", "_exit") | ("os", "abort"))) => {
                    self.found.push(Found::at(r, Level::Warning, "exit", "A plugin does not have to be closed. Use “return” to stop early."));
                }
                _ => {}
            }
        }
        walk_expr(self, e);
    }
}

/// The one place where two texts differ: start, end in the old text, and what is new there.
fn first_difference(old: &str, new: &str) -> Option<(usize, usize, String)> {
    let mut a = old.bytes().zip(new.bytes()).take_while(|(x, y)| x == y).count();
    while !old.is_char_boundary(a) || !new.is_char_boundary(a) {
        a -= 1;
    }
    let mut b = old[a..].bytes().rev().zip(new[a..].bytes().rev()).take_while(|(x, y)| x == y).count();
    while !old.is_char_boundary(old.len() - b) || !new.is_char_boundary(new.len() - b) {
        b -= 1;
    }
    (old != new).then(|| (a, old.len() - b, new[a..new.len() - b].to_string()))
}

/// A mistake Python itself found when it read the text: line and column from 1, its own words.
#[derive(Clone, Debug)]
pub struct Python {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

pub fn check(text: &str, api: &Api, python: Option<&Python>) -> Vec<Found> {
    let p = crate::parse(text);
    let lines = Lines::new(text);
    let mut out: Vec<Found> = p.errors().iter().map(|e| plain_syntax(e, text, &lines)).collect();
    out.extend(p.unsupported_syntax_errors().iter().map(|e| Found::at(e.range, Level::Error, "syntax", format!("{e}."))));
    let broken = !out.is_empty();
    if broken {
        // one missing bracket makes many complaints: the first of each line is enough, and not more than five
        out.sort_by_key(|f| f.start);
        out.dedup_by_key(|f| lines.line_of(f.start));
        out.truncate(5);
    } else {
        let mut w = Walk::new(text, p.suite(), api);
        w.run(p.suite());
        out.append(&mut w.found.borrow_mut());
        let mut r = Risky { found: Vec::new() };
        r.visit_body(p.suite());
        out.append(&mut r.found);
        // without the import nothing of the slicer is known, so more would only confuse
        if !out.iter().any(|f| f.code == "no-orca") {
            check_plugin(&w, p.suite(), text, &mut out);
        }
    }
    if let Some(e) = python {
        // Python has the last word; when both found something in the same line, ours says it better
        let line = e.line.max(1);
        if !out.iter().any(|f| f.level == Level::Error && lines.line_of(f.start).abs_diff(line) <= 1 && f.code == "syntax") {
            let (a, b) = lines.range(line);
            let at = text[a..b].char_indices().nth(e.col.saturating_sub(1)).map_or(b, |c| a + c.0);
            out.push(Found::new(at, b.max(at), Level::Error, "python", format!("Python cannot read this line: {}.", e.message.trim_end_matches('.'))));
        }
    }
    out.sort_by(|a, b| a.start.cmp(&b.start).then(a.level.cmp(&b.level)));
    out.dedup_by(|a, b| a.start == b.start && a.end == b.end && a.text == b.text);
    out
}

/// For the screen: lines and columns from 1, offsets in UTF-16 units.
pub fn to_json(text: &str, found: &[Found]) -> Value {
    let lines = Lines::new(text);
    let mut u = Utf16::new(text);
    Value::Array(found.iter().map(|f| {
        let (line, col) = lines.line_col(f.start);
        let (start, end) = (u.at(f.start), u.at(f.end));
        let fix = f.fix.as_ref().map(|x| {
            let mut v = Utf16::new(text);
            json!({"label": x.label, "start": v.at(x.start), "end": v.at(x.end), "new": x.new, "cursor": v.at(x.start) + utf16_len(&x.new)})
        });
        json!({"line": line, "col": col, "start": start, "end": end, "code": f.code, "text": f.text, "fix": fix,
               "level": match f.level { Level::Error => "error", Level::Warning => "warning", Level::Tip => "tip" }})
    }).collect())
}

/// Functions and classes with their lines, to jump to.
pub fn outline(text: &str) -> Value {
    let p = crate::parse(text);
    let lines = Lines::new(text);
    let mut out = Vec::new();
    fn add(s: &Stmt, depth: usize, lines: &Lines, out: &mut Vec<Value>) {
        match s {
            Stmt::FunctionDef(f) => out.push(json!({"name": f.name.id.as_str(), "kind": "function", "depth": depth, "line": lines.line_of(f.name.range.start().to_usize())})),
            Stmt::ClassDef(c) => {
                out.push(json!({"name": c.name.id.as_str(), "kind": "class", "depth": depth, "line": lines.line_of(c.name.range.start().to_usize())}));
                c.body.iter().for_each(|s| add(s, depth + 1, lines, out));
            }
            _ => {}
        }
    }
    p.suite().iter().for_each(|s| add(s, 0, &lines, &mut out));
    Value::Array(out)
}

/// The kinds of plugin parts this file has, by the classes they are built on.
pub fn kinds(text: &str, api: &Api) -> Vec<&'static str> {
    let p = crate::parse(text);
    let w = Walk::new(text, p.suite(), api);
    let mut out: Vec<&'static str> = Vec::new();
    for o in &w.own {
        if let Some(k) = kind_of(&o.base) && !out.contains(&KINDS[k].1) {
            out.push(KINDS[k].1);
        }
    }
    out
}

pub fn is_function(i: &crate::api::Item) -> bool {
    matches!(i.kind, ItemKind::Function | ItemKind::Method)
}
