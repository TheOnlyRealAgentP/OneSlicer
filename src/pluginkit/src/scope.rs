//! Walks through a program the way Python would run it: which names exist where, what they stand for, and what cannot
//! work. Only certain things are reported: when a name could come from somewhere, it counts as known.

use crate::api::{Api, ItemKind, Type, short};
use crate::check::{Found, Level};
use crate::names;
use crate::text::did_you_mean;
use ruff_python_ast::visitor::{Visitor, walk_except_handler, walk_expr, walk_pattern, walk_stmt};
use ruff_python_ast::{self as ast, ExceptHandler, Expr, ExprContext, Parameters, Pattern, PythonVersion, Stmt};
use ruff_python_parser::semantic_errors::{LazyImportContext, SemanticSyntaxChecker, SemanticSyntaxContext, SemanticSyntaxError};
use ruff_text_size::{Ranged, TextRange};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// Where a name got its value.
#[derive(Clone, Copy)]
enum Source<'a> {
    Value(&'a Expr),
    /// one after the other out of this
    EachOf(&'a Expr),
    With(&'a Expr),
    Annotated(&'a Expr),
    Module(&'a str),
    /// from MODULE import NAME
    PartOf(&'a str, &'a str),
    /// the n-th parameter of a method, `self` is 0
    Parameter(&'a ast::StmtFunctionDef, usize),
    /// `x += 1`: needs the name before
    Changed,
    Other,
}

struct Bind<'a> {
    at: TextRange,
    source: Source<'a>,
}

#[derive(Clone, Copy, PartialEq)]
enum ScopeKind {
    Module,
    Class,
    Function { is_async: bool },
    Lambda,
    /// list, set and table builders; `generator` for (x for x in y)
    Builder { generator: bool, is_async: bool },
    TypeNames,
}

struct Scope<'a> {
    kind: ScopeKind,
    class: Option<&'a ast::StmtClassDef>,
    binds: HashMap<&'a str, Vec<Bind<'a>>>,
    globals: HashMap<&'a str, TextRange>,
    outer: HashSet<&'a str>,
    params: HashSet<&'a str>,
    loops: u32,
}

/// Collects what a body gives names to, without looking into the functions and classes in it.
#[derive(Default)]
struct Collect<'a> {
    binds: HashMap<&'a str, Vec<Bind<'a>>>,
    globals: HashMap<&'a str, TextRange>,
    outer: HashSet<&'a str>,
    star: bool,
}

impl<'a> Collect<'a> {
    fn bind(&mut self, name: &'a str, at: TextRange, source: Source<'a>) {
        self.binds.entry(name).or_default().push(Bind { at, source });
    }

    fn target(&mut self, e: &'a Expr, source: Source<'a>) {
        match e {
            Expr::Name(n) => self.bind(n.id.as_str(), n.range, source),
            Expr::Tuple(t) => self.parts(&t.elts, source),
            Expr::List(l) => self.parts(&l.elts, source),
            Expr::Starred(s) => self.target(&s.value, Source::Other),
            _ => {}
        }
    }

    fn parts(&mut self, parts: &'a [Expr], source: Source<'a>) {
        for (i, p) in parts.iter().enumerate() {
            let s = match source {
                // a, b = 1, 2
                Source::Value(Expr::Tuple(v)) if v.elts.len() == parts.len() => Source::Value(&v.elts[i]),
                // for i, x in enumerate(things)
                Source::EachOf(Expr::Call(c)) if i == 1 && parts.len() == 2 && is_name(&c.func, "enumerate") => c.arguments.args.first().map_or(Source::Other, Source::EachOf),
                // for a, b in zip(x, y)
                Source::EachOf(Expr::Call(c)) if is_name(&c.func, "zip") && c.arguments.args.len() == parts.len() => Source::EachOf(&c.arguments.args[i]),
                _ => Source::Other,
            };
            self.target(p, s);
        }
    }
}

fn is_name(e: &Expr, name: &str) -> bool {
    matches!(e, Expr::Name(n) if n.id.as_str() == name)
}

impl<'a> Visitor<'a> for Collect<'a> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::FunctionDef(f) => {
                self.bind(f.name.id.as_str(), f.name.range, Source::Other);
                f.decorator_list.iter().for_each(|d| self.visit_expr(&d.expression));
                f.parameters.iter_non_variadic_params().filter_map(|p| p.default()).for_each(|d| self.visit_expr(d));
            }
            Stmt::ClassDef(c) => {
                self.bind(c.name.id.as_str(), c.name.range, Source::Other);
                c.decorator_list.iter().for_each(|d| self.visit_expr(&d.expression));
                if let Some(a) = &c.arguments {
                    self.visit_arguments(a);
                }
            }
            Stmt::Import(i) => {
                for a in &i.names {
                    match &a.asname {
                        Some(n) => self.bind(n.id.as_str(), n.range, Source::Module(a.name.id.as_str())),
                        // `import a.b` makes `a` known
                        None => {
                            let first = a.name.id.as_str().split('.').next().unwrap_or("");
                            self.bind(first, a.name.range, Source::Module(first));
                        }
                    }
                }
            }
            Stmt::ImportFrom(i) => {
                for a in &i.names {
                    if a.name.id.as_str() == "*" {
                        self.star = true;
                        continue;
                    }
                    let from = if i.level == 0 { i.module.as_ref().map_or("", |m| m.id.as_str()) } else { "" };
                    let n = a.asname.as_ref().unwrap_or(&a.name);
                    self.bind(n.id.as_str(), n.range, Source::PartOf(from, a.name.id.as_str()));
                }
            }
            Stmt::Global(g) => g.names.iter().for_each(|n| { self.globals.insert(n.id.as_str(), n.range); }),
            Stmt::Nonlocal(g) => g.names.iter().for_each(|n| { self.outer.insert(n.id.as_str()); }),
            Stmt::Assign(a) => {
                a.targets.iter().for_each(|t| self.target(t, Source::Value(&a.value)));
                walk_stmt(self, s);
            }
            Stmt::AnnAssign(a) => {
                if a.value.is_some() || !matches!(a.target.as_ref(), Expr::Name(_)) {
                    self.target(&a.target, Source::Annotated(&a.annotation));
                }
                walk_stmt(self, s);
            }
            Stmt::AugAssign(a) => {
                self.target(&a.target, Source::Changed);
                walk_stmt(self, s);
            }
            Stmt::For(f) => {
                self.target(&f.target, Source::EachOf(&f.iter));
                walk_stmt(self, s);
            }
            Stmt::With(w) => {
                for i in &w.items {
                    if let Some(v) = &i.optional_vars {
                        self.target(v, Source::With(&i.context_expr));
                    }
                }
                walk_stmt(self, s);
            }
            Stmt::TypeAlias(t) => self.target(&t.name, Source::Other),
            _ => walk_stmt(self, s),
        }
    }

    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Named(n) => {
                self.target(&n.target, Source::Value(&n.value));
                self.visit_expr(&n.value);
            }
            Expr::Lambda(l) => {
                if let Some(p) = &l.parameters {
                    p.iter_non_variadic_params().filter_map(|p| p.default()).for_each(|d| self.visit_expr(d));
                }
            }
            _ => walk_expr(self, e),
        }
    }

    fn visit_annotation(&mut self, _: &'a Expr) {}

    fn visit_except_handler(&mut self, h: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(x) = h;
        if let Some(n) = &x.name {
            self.bind(n.id.as_str(), n.range, Source::Other);
        }
        walk_except_handler(self, h);
    }

    fn visit_pattern(&mut self, p: &'a Pattern) {
        let name = match p {
            Pattern::MatchStar(s) => s.name.as_ref(),
            Pattern::MatchAs(s) => s.name.as_ref(),
            Pattern::MatchMapping(m) => m.items.iter().find_map(|i| match i { ast::MappingPatternItem::Rest(r) => Some(r), _ => None }),
            _ => None,
        };
        if let Some(n) = name {
            self.bind(n.id.as_str(), n.range, Source::Other);
        }
        walk_pattern(self, p);
    }
}

/// A class of the file that is built (maybe over other classes of the file) on one of the slicer's.
#[derive(Clone)]
pub struct Own<'a> {
    pub def: &'a ast::StmtClassDef,
    /// path of the slicer's class: "orca.script.ScriptPluginCapabilityBase"
    pub base: String,
    /// every class of the file it is built on, itself first
    pub line: Vec<&'a ast::StmtClassDef>,
    /// also built on something this check does not know
    pub mixed: bool,
}

pub struct Walk<'a> {
    text: &'a str,
    pub api: &'a Api,
    scopes: Vec<Scope<'a>>,
    checker: SemanticSyntaxChecker,
    pub found: RefCell<Vec<Found>>,
    /// `from x import *`, exec() and the like: names can come from anywhere
    open: bool,
    /// inside `try:` that catches NameError or AttributeError
    guarded: u32,
    resolving: RefCell<Vec<(usize, &'a str)>>,
    pub own: Vec<Own<'a>>,
}

const FILE_NAMES: [&str; 10] = ["__file__", "__path__", "__cached__", "__builtins__", "__annotations__", "__dict__", "__class__", "__conditional_annotations__", "__annotate__", "__all__"];
const CLASS_NAMES: [&str; 6] = ["__module__", "__qualname__", "__firstlineno__", "__classdict__", "__static_attributes__", "__type_params__"];

impl<'a> Walk<'a> {
    pub fn new(text: &'a str, suite: &'a [Stmt], api: &'a Api) -> Self {
        let mut c = Collect::default();
        c.visit_body(suite);
        // names a function makes with `global`
        let mut g = Globals::default();
        g.visit_body(suite);
        for (name, at) in g.made {
            c.bind(name, at, Source::Other);
        }
        let open = c.star || g.dynamic;
        let mut w = Walk {
            text, api, scopes: Vec::new(), checker: SemanticSyntaxChecker::new(), found: RefCell::new(Vec::new()), open, guarded: 0,
            resolving: RefCell::new(Vec::new()), own: Vec::new(),
        };
        w.push(ScopeKind::Module, c, None);
        w.own = w.find_own(suite);
        w
    }

    fn push(&mut self, kind: ScopeKind, c: Collect<'a>, class: Option<&'a ast::StmtClassDef>) {
        self.scopes.push(Scope { kind, class, binds: c.binds, globals: c.globals, outer: c.outer, params: HashSet::new(), loops: 0 });
    }

    pub fn report(&self, at: TextRange, level: Level, code: &'static str, text: String) {
        self.found.borrow_mut().push(Found::new(at.start().to_usize(), at.end().to_usize(), level, code, text));
    }

    // ---- names

    fn look_up(&self, name: &str) -> Option<(usize, &Vec<Bind<'a>>)> {
        let last = self.scopes.len() - 1;
        // a class body sees its own names, the functions in it do not; builders in a class body still do (nearly always)
        let mut through_function = false;
        for i in (0..=last).rev() {
            let s = &self.scopes[i];
            if s.globals.contains_key(name) {
                return self.scopes[0].binds.get(name).map(|b| (0, b));
            }
            if !(s.kind == ScopeKind::Class && through_function) && let Some(b) = s.binds.get(name) {
                return Some((i, b));
            }
            through_function |= matches!(s.kind, ScopeKind::Function { .. } | ScopeKind::Lambda);
        }
        None
    }

    fn special(&self, name: &str) -> bool {
        FILE_NAMES.contains(&name) || (CLASS_NAMES.contains(&name) && self.scopes.iter().any(|s| s.kind == ScopeKind::Class))
    }

    fn in_function(&self) -> bool {
        self.scopes.iter().any(|s| matches!(s.kind, ScopeKind::Function { .. } | ScopeKind::Lambda))
    }

    fn check_name(&self, n: &'a ast::ExprName) {
        let name = n.id.as_str();
        if name.is_empty() {
            return; // the parser's stand-in for something missing
        }
        let known = self.look_up(name);
        if let Some((i, binds)) = known {
            // the file is run from top to bottom: a name that only comes later is not there yet
            if i == 0 && !self.in_function() && self.scopes[0].loops == 0 && self.guarded == 0 && !names::is_builtin(name) && !self.open
                && binds.iter().all(|b| b.at.start() > n.range.start())
            {
                let line = crate::text::Lines::new(self.text).line_of(binds[0].at.start().to_usize());
                self.report(n.range, Level::Error, "too-early", format!("“{name}” is used here, but it is only made further down, in line {line}. Python reads from top to bottom."));
            }
            return;
        }
        if names::is_builtin(name) || self.special(name) || self.open || self.guarded > 0 {
            return;
        }
        // a forgotten import is said once, where the name is used first
        if (name == "orca" || names::is_library_module(name)) && self.found.borrow().iter().any(|f| matches!(f.code, "no-orca" | "no-import") && f.fix.as_ref().is_some_and(|x| x.new == format!("import {name}\n"))) {
            return;
        }
        if name == "orca" {
            let mut f = Found::new(n.range.start().to_usize(), n.range.end().to_usize(), Level::Error, "no-orca", "The slicer's functions are not known yet: the line “import orca” is missing at the top.".into());
            f.fix = Some(crate::check::insert_import(self.text, "orca"));
            self.found.borrow_mut().push(f);
            return;
        }
        if names::is_library_module(name) && !name.starts_with('_') {
            let mut f = Found::new(n.range.start().to_usize(), n.range.end().to_usize(), Level::Error, "no-import", format!("“{name}” is not known yet: the line “import {name}” is missing at the top."));
            f.fix = Some(crate::check::insert_import(self.text, name));
            self.found.borrow_mut().push(f);
            return;
        }
        let mut all: Vec<&str> = Vec::new();
        for s in self.scopes.iter().rev().filter(|s| s.kind != ScopeKind::Class) {
            all.extend(s.binds.keys().copied());
        }
        all.sort_unstable();
        // the names of errors only for words that look like one
        for b in names::builtins().filter(|b| b.starts_with(|c: char| c.is_ascii_lowercase()) || name.starts_with(char::is_uppercase)) {
            all.push(b);
        }
        let guess = did_you_mean(name, all);
        // a method of the class called without self
        let method = self.scopes.iter().rev().find_map(|s| s.class).filter(|c| c.body.iter().any(|b| matches!(b, Stmt::FunctionDef(f) if f.name.id.as_str() == name)));
        let mut text = format!("“{name}” is not known here.");
        let mut fix = None;
        if method.is_some() {
            text = format!("“{name}” belongs to this class: write “self.{name}”.");
            fix = Some(crate::check::Fix { label: format!("Write self.{name}"), start: n.range.start().to_usize(), end: n.range.end().to_usize(), new: format!("self.{name}") });
        } else if let Some(right) = match name { "unicode" | "basestring" => Some("str"), "raw_input" => Some("input"), "xrange" => Some("range"), "unichr" => Some("chr"), "long" => Some("int"), _ => None } {
            text = format!("“{name}” is from an old Python. Today it is “{right}”.");
            fix = Some(crate::check::Fix { label: format!("Write {right}"), start: n.range.start().to_usize(), end: n.range.end().to_usize(), new: right.into() });
        } else if matches!(name, "true" | "false" | "none" | "null") {
            let right = match name { "true" => "True", "false" => "False", _ => "None" };
            text = format!("In Python this is written “{right}”.");
            fix = Some(crate::check::Fix { label: format!("Write {right}"), start: n.range.start().to_usize(), end: n.range.end().to_usize(), new: right.into() });
        } else if let Some(g) = guess {
            text += &format!(" Did you mean “{g}”?");
            fix = Some(crate::check::Fix { label: format!("Write {g}"), start: n.range.start().to_usize(), end: n.range.end().to_usize(), new: g.to_string() });
        }
        let mut f = Found::new(n.range.start().to_usize(), n.range.end().to_usize(), Level::Error, "unknown-name", text);
        f.fix = fix;
        self.found.borrow_mut().push(f);
    }

    // ---- types

    pub fn type_of(&self, e: &'a Expr) -> Type {
        self.type_at(e, self.scopes.len() - 1, 0).unwrap_or_default()
    }

    /// None: it depends on itself (`layer = layer.upper_layer`), so the other sources decide.
    fn type_at(&self, e: &'a Expr, scope: usize, depth: u8) -> Option<Type> {
        if depth > 20 {
            return Some(Type::Unknown);
        }
        Some(match e {
            Expr::Name(n) => return self.type_of_name(n.id.as_str(), scope, depth + 1),
            Expr::Attribute(a) => {
                let base = self.type_at(&a.value, scope, depth + 1)?;
                self.api.attribute(&base, a.attr.id.as_str()).unwrap_or_default()
            }
            Expr::Call(c) => {
                if let (Expr::Name(f), Some(a)) = (c.func.as_ref(), c.arguments.args.first())
                    && matches!(f.id.as_str(), "list" | "sorted" | "reversed" | "tuple" | "iter") && self.look_up(f.id.as_str()).is_none()
                {
                    return self.type_at(a, scope, depth + 1);
                }
                match self.type_at(&c.func, scope, depth + 1)? {
                    Type::Class(p) => Type::Object(p),
                    Type::Function(p) => self.api.get(&p).map(|i| self.api.result_of(i)).unwrap_or_default(),
                    _ => Type::Unknown,
                }
            }
            Expr::Subscript(s) => match self.type_at(&s.value, scope, depth + 1)? {
                Type::List(t) if matches!(s.slice.as_ref(), Expr::Slice(_)) => Type::List(t),
                Type::List(t) => *t,
                _ => Type::Unknown,
            },
            Expr::Named(n) => return self.type_at(&n.value, scope, depth + 1),
            Expr::If(i) => {
                let (a, b) = (self.type_at(&i.body, scope, depth + 1), self.type_at(&i.orelse, scope, depth + 1));
                if a == b { return a } else { Type::Unknown }
            }
            _ => Type::Unknown,
        })
    }

    fn type_of_name(&self, name: &str, scope: usize, depth: u8) -> Option<Type> {
        let Some((at, binds)) = self.look_up(name) else { return Some(Type::Unknown) };
        if at > scope {
            return Some(Type::Unknown);
        }
        let key = self.scopes[at].binds.get_key_value(name).map(|k| *k.0)?;
        if self.resolving.borrow().contains(&(at, key)) {
            return None;
        }
        self.resolving.borrow_mut().push((at, key));
        let mut result: Option<Type> = None;
        for b in binds {
            let Some(t) = self.type_of_source(b.source, at, depth) else { continue };
            if t == Type::Unknown || result.as_ref().is_some_and(|r| *r != t) {
                result = Some(Type::Unknown);
                break;
            }
            result = Some(t);
        }
        self.resolving.borrow_mut().pop();
        Some(result.unwrap_or_default())
    }

    fn type_of_source(&self, s: Source<'a>, scope: usize, depth: u8) -> Option<Type> {
        let each = |t: Type| match t { Type::List(t) => *t, _ => Type::Unknown };
        Some(match s {
            // `x = None` first and a real value later: the value counts
            Source::Value(Expr::NoneLiteral(_)) => return None,
            Source::Value(e) => return self.type_at(e, scope, depth + 1),
            Source::EachOf(e) => each(self.type_at(e, scope, depth + 1)?),
            Source::With(e) => self.type_at(e, scope, depth + 1)?,
            Source::Annotated(e) => match self.type_at(e, scope, depth + 1)? { Type::Class(p) => Type::Object(p), _ => Type::Unknown },
            Source::Module(m) if m == "orca" || m.starts_with("orca.") => if self.api.get(m).is_some() { Type::Module(m.to_string()) } else { Type::Unknown },
            Source::PartOf(m, n) if m == "orca" || m.starts_with("orca.") => self.api.attribute(&Type::Module(m.to_string()), n).unwrap_or_default(),
            Source::Parameter(f, i) => self.type_of_parameter(f, i, scope, depth),
            _ => Type::Unknown,
        })
    }

    fn type_of_parameter(&self, f: &'a ast::StmtFunctionDef, i: usize, scope: usize, depth: u8) -> Type {
        if let Some(a) = f.parameters.iter_non_variadic_params().nth(i).and_then(|p| p.annotation()) {
            return match self.type_at(a, scope, depth + 1) { Some(Type::Class(p)) => Type::Object(p), _ => Type::Unknown };
        }
        // what the slicer hands over: execute(self, ctx)
        let Some(own) = self.own_of_method(f).filter(|_| i > 0) else { return Type::Unknown };
        let Some(m) = self.api.member(&own.base, f.name.id.as_str()) else { return Type::Unknown };
        let Some(p) = m.signatures.first().and_then(|s| s.params.get(i - 1)) else { return Type::Unknown };
        if self.api.get(&p.ty).is_some_and(|c| c.kind == ItemKind::Class) { Type::Object(p.ty.clone()) } else { Type::Unknown }
    }

    fn own_of_method(&self, f: &ast::StmtFunctionDef) -> Option<&Own<'a>> {
        self.own.iter().find(|o| o.def.body.iter().any(|s| matches!(s, Stmt::FunctionDef(m) if std::ptr::eq(m, f))))
    }

    /// The classes at the top of the file that are built on classes of the slicer.
    fn find_own(&self, suite: &'a [Stmt]) -> Vec<Own<'a>> {
        let mut out: Vec<Own<'a>> = Vec::new();
        for s in suite {
            let Stmt::ClassDef(c) = s else { continue };
            let mut own: Option<Own<'a>> = None;
            let mut mixed = false;
            for b in c.arguments.iter().flat_map(|a| a.args.iter()) {
                match self.type_of(b) {
                    Type::Class(p) => {
                        if own.is_none() {
                            own = Some(Own { def: c, base: p, line: vec![c], mixed: false });
                        }
                    }
                    _ => match b {
                        Expr::Name(n) if out.iter().any(|o| o.def.name.id == n.id) => {
                            let o = out.iter().rev().find(|o| o.def.name.id == n.id).unwrap().clone();
                            mixed |= o.mixed;
                            if own.is_none() {
                                let mut line = vec![c];
                                line.extend(o.line);
                                own = Some(Own { def: c, base: o.base, line, mixed: false });
                            }
                        }
                        _ => mixed = true,
                    },
                }
            }
            if let Some(mut o) = own {
                o.mixed = mixed;
                out.push(o);
            }
        }
        out
    }

    // ---- what the slicer offers

    fn check_attribute(&self, a: &'a ast::ExprAttribute) {
        let name = a.attr.id.as_str();
        if name.is_empty() || self.guarded > 0 {
            return;
        }
        let at = a.attr.range;
        // self.something in a class built on one of the slicer's
        if a.ctx == ExprContext::Load && is_name(&a.value, "self") && !name.starts_with("__") {
            self.check_self(name, at);
            return;
        }
        let base = self.type_of(&a.value);
        let Err(m) = self.api.attribute(&base, name) else {
            if a.ctx == ExprContext::Store && let Type::Object(c) = &base && let Some(i) = self.api.member(c, name) && i.kind == ItemKind::Property && !i.can_set {
                self.report(at, Level::Warning, "read-only", format!("“{name}” of a {} can only be read, not changed.", short(c)));
            }
            return;
        };
        let owner = short(&m.owner);
        let mut text = match &base {
            Type::Module(p) => format!("The slicer has no “{p}.{name}”."),
            Type::List(_) => format!("This is a list of things, it has no “{name}”. Take one of them first, for example with “for one in …:”."),
            _ => format!("{} “{owner}” has no “{name}”.", if owner.starts_with(['A', 'E', 'I', 'O', 'U']) { "An" } else { "A" }),
        };
        if let Some(g) = &m.guess {
            text += &format!(" Did you mean “{g}”?");
        }
        let level = if matches!(base, Type::Module(_)) { Level::Error } else { Level::Warning };
        let mut f = Found::new(at.start().to_usize(), at.end().to_usize(), level, "unknown-part", text);
        f.fix = m.guess.map(|g| crate::check::Fix { label: format!("Write {g}"), start: at.start().to_usize(), end: at.end().to_usize(), new: g });
        self.found.borrow_mut().push(f);
    }

    fn check_self(&self, name: &str, at: TextRange) {
        let Some(class) = self.scopes.iter().rev().find_map(|s| s.class) else { return };
        let Some(own) = self.own.iter().find(|o| std::ptr::eq(o.def, class)) else { return };
        if own.mixed || self.api.member(&own.base, name).is_some() {
            return;
        }
        let mut mine = Mine::default();
        own.line.iter().for_each(|c| mine.visit_body(&c.body));
        if mine.dynamic || mine.names.contains(name) {
            return;
        }
        let mut all: Vec<&str> = mine.names.iter().copied().collect();
        all.sort_unstable();
        all.extend(self.api.members(&own.base).iter().map(|m| m.name()));
        let guess = did_you_mean(name, all);
        let mut f = Found::new(at.start().to_usize(), at.end().to_usize(), Level::Warning, "unknown-self", format!("Nothing in this class makes “self.{name}”.{}", guess.map(|g| format!(" Did you mean “{g}”?")).unwrap_or_default()));
        f.fix = guess.map(|g| crate::check::Fix { label: format!("Write {g}"), start: at.start().to_usize(), end: at.end().to_usize(), new: g.to_string() });
        self.found.borrow_mut().push(f);
    }

    /// Too few, too many or unknown values between the brackets of a call into the slicer.
    fn check_call(&self, c: &'a ast::ExprCall) {
        let (path, unbound) = match self.type_of(&c.func) {
            Type::Class(p) => (p, false),
            Type::Function(p) => {
                let on_class = matches!(c.func.as_ref(), Expr::Attribute(a) if matches!(self.type_of(&a.value), Type::Class(_)));
                (p, on_class)
            }
            _ => return,
        };
        let Some(item) = self.api.get(&path) else { return };
        let a = &c.arguments;
        if item.signatures.is_empty() || a.args.iter().any(|x| matches!(x, Expr::Starred(_))) || a.keywords.iter().any(|k| k.arg.is_none()) {
            return;
        }
        // calling a method on its class needs the thing itself first: ExecutionResult.success(...) does not
        if unbound && item.kind == ItemKind::Method && !item.signatures[0].returns.ends_with(path.rsplit('.').nth(1).unwrap_or("")) {
            return;
        }
        let mut why = String::new();
        for s in &item.signatures {
            let free = s.params.iter().any(|p| p.stars == 1);
            let extra = s.params.iter().any(|p| p.stars == 2);
            let plain: Vec<_> = s.params.iter().filter(|p| p.stars == 0).collect();
            if a.args.len() > plain.len() && !free {
                why = if plain.is_empty() { format!("“{}” takes nothing between the brackets.", item.name()) } else { format!("Too many values: “{}” takes {}.", item.name(), s.short(item.name())) };
                continue;
            }
            let unknown = a.keywords.iter().filter_map(|k| k.arg.as_ref()).find(|k| !extra && !plain.iter().any(|p| p.name == k.id.as_str()));
            if let Some(k) = unknown {
                let g = did_you_mean(k.id.as_str(), plain.iter().map(|p| p.name.as_str()));
                why = format!("“{}” does not know “{}”.{}", item.name(), k.id, g.map(|g| format!(" Did you mean “{g}”?")).unwrap_or_default());
                continue;
            }
            let missing: Vec<&str> = plain.iter().skip(a.args.len()).filter(|p| p.default.is_none() && !a.keywords.iter().any(|k| k.arg.as_ref().is_some_and(|n| n.id.as_str() == p.name))).map(|p| p.name.as_str()).collect();
            if missing.is_empty() {
                return;
            }
            why = format!("“{}” needs more between the brackets: {}.", item.name(), missing.iter().map(|m| if m.starts_with("arg") { "one more value" } else { m }).collect::<Vec<_>>().join(", "));
        }
        self.report(TextRange::new(a.range.start(), a.range.end()), Level::Error, "call", why);
    }

    // ---- walking

    fn function_scope(&mut self, f: &'a ast::StmtFunctionDef) {
        let mut c = Collect::default();
        c.visit_body(&f.body);
        for (i, p) in f.parameters.iter_non_variadic_params().enumerate() {
            c.bind(p.name().id.as_str(), p.name().range, Source::Parameter(f, i));
        }
        self.push(ScopeKind::Function { is_async: f.is_async }, c, None);
        self.parameters(&f.parameters);
    }

    fn parameters(&mut self, p: &'a Parameters) {
        let s = self.scopes.last_mut().unwrap();
        s.params.extend(p.iter_non_variadic_params().map(|p| p.name().id.as_str()));
        for v in p.vararg.iter().chain(&p.kwarg) {
            s.params.insert(v.name.id.as_str());
            s.binds.entry(v.name.id.as_str()).or_default().push(Bind { at: v.name.range, source: Source::Other });
        }
    }

    fn type_names(&mut self, t: Option<&'a ast::TypeParams>) -> bool {
        let Some(t) = t else { return false };
        let mut c = Collect::default();
        for p in &t.type_params {
            c.bind(p.name().id.as_str(), p.name().range, Source::Other);
        }
        self.push(ScopeKind::TypeNames, c, None);
        true
    }

    fn builder(&mut self, generators: &'a [ast::Comprehension], generator: bool, parts: &[&'a Expr]) {
        // the first source belongs to the place around it
        if let Some(g) = generators.first() {
            self.visit_expr(&g.iter);
        }
        let mut c = Collect::default();
        for g in generators {
            c.target(&g.target, Source::EachOf(&g.iter));
        }
        self.push(ScopeKind::Builder { generator, is_async: generators.iter().any(|g| g.is_async) }, c, None);
        for (i, g) in generators.iter().enumerate() {
            if i > 0 {
                self.visit_expr(&g.iter);
            }
            self.visit_expr(&g.target);
            g.ifs.iter().for_each(|x| self.visit_expr(x));
        }
        parts.iter().for_each(|p| self.visit_expr(p));
        self.scopes.pop();
    }

    fn catches_names(t: &ast::StmtTry) -> bool {
        t.handlers.iter().any(|h| {
            let ExceptHandler::ExceptHandler(h) = h;
            let caught = |e: &Expr| matches!(e, Expr::Name(n) if matches!(n.id.as_str(), "NameError" | "AttributeError" | "Exception" | "BaseException" | "ImportError"));
            match h.type_.as_deref() {
                None => true,
                Some(Expr::Tuple(t)) => t.elts.iter().any(caught),
                Some(e) => caught(e),
            }
        })
    }

    /// `count += 1` in a function, where `count` belongs to the file
    fn check_changed(&self, a: &'a ast::StmtAugAssign) {
        let Expr::Name(n) = a.target.as_ref() else { return };
        let name = n.id.as_str();
        let Some(s) = self.scopes.last().filter(|s| matches!(s.kind, ScopeKind::Function { .. })) else {
            if self.look_up(name).is_some_and(|(_, b)| b.iter().all(|b| matches!(b.source, Source::Changed))) && !names::is_builtin(name) && !self.open {
                self.report(n.range, Level::Error, "no-start", format!("“{name}” has no value yet. Give it one first, for example “{name} = 0”."));
            }
            return;
        };
        if s.globals.contains_key(name) || s.outer.contains(name) || !s.binds.get(name).is_some_and(|b| b.iter().all(|b| matches!(b.source, Source::Changed))) {
            return;
        }
        if self.scopes[0].binds.contains_key(name) {
            self.report(n.range, Level::Error, "global", format!("“{name}” belongs to the file, not to this function. Write “global {name}” at the start of the function to change it."));
        } else if !self.open && !self.scopes[1..self.scopes.len() - 1].iter().any(|s| s.binds.contains_key(name)) {
            self.report(n.range, Level::Error, "no-start", format!("“{name}” has no value yet. Give it one first, for example “{name} = 0”."));
        }
    }

    fn semantic(&mut self, f: impl FnOnce(&mut SemanticSyntaxChecker, &Self)) {
        let mut c = std::mem::take(&mut self.checker);
        f(&mut c, self);
        self.checker = c;
    }

    pub fn run(&mut self, suite: &'a [Stmt]) {
        self.visit_body(suite);
    }
}

impl<'a> Visitor<'a> for Walk<'a> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        self.semantic(|c, w| c.visit_stmt(s, w));
        match s {
            Stmt::FunctionDef(f) => {
                f.decorator_list.iter().for_each(|d| self.visit_expr(&d.expression));
                f.parameters.iter_non_variadic_params().filter_map(|p| p.default()).for_each(|d| self.visit_expr(d));
                let t = self.type_names(f.type_params.as_deref());
                let guarded = std::mem::take(&mut self.guarded);
                self.function_scope(f);
                self.visit_body(&f.body);
                self.scopes.pop();
                self.guarded = guarded;
                if t {
                    self.scopes.pop();
                }
            }
            Stmt::ClassDef(c) => {
                c.decorator_list.iter().for_each(|d| self.visit_expr(&d.expression));
                let t = self.type_names(c.type_params.as_deref());
                if let Some(a) = &c.arguments {
                    self.visit_arguments(a);
                }
                let mut n = Collect::default();
                n.visit_body(&c.body);
                self.push(ScopeKind::Class, n, Some(c));
                self.visit_body(&c.body);
                self.scopes.pop();
                if t {
                    self.scopes.pop();
                }
            }
            Stmt::For(f) => {
                self.visit_expr(&f.iter);
                self.visit_expr(&f.target);
                self.scopes.last_mut().unwrap().loops += 1;
                self.visit_body(&f.body);
                self.scopes.last_mut().unwrap().loops -= 1;
                self.visit_body(&f.orelse);
            }
            Stmt::While(w) => {
                self.scopes.last_mut().unwrap().loops += 1;
                self.visit_expr(&w.test);
                self.visit_body(&w.body);
                self.scopes.last_mut().unwrap().loops -= 1;
                self.visit_body(&w.orelse);
            }
            Stmt::Try(t) => {
                let g = u32::from(Self::catches_names(t));
                self.guarded += g;
                self.visit_body(&t.body);
                self.guarded -= g;
                t.handlers.iter().for_each(|h| self.visit_except_handler(h));
                self.visit_body(&t.orelse);
                self.visit_body(&t.finalbody);
            }
            Stmt::TypeAlias(_) => {}
            Stmt::AugAssign(a) => {
                self.check_changed(a);
                walk_stmt(self, s);
            }
            _ => walk_stmt(self, s),
        }
    }

    // what stands behind the colon of a parameter is not run
    fn visit_annotation(&mut self, _: &'a Expr) {}

    fn visit_expr(&mut self, e: &'a Expr) {
        self.semantic(|c, w| c.visit_expr(e, w));
        match e {
            Expr::Name(n) => {
                if n.ctx == ExprContext::Load {
                    self.check_name(n);
                }
            }
            Expr::Attribute(a) => {
                self.check_attribute(a);
                self.visit_expr(&a.value);
            }
            Expr::Call(c) => {
                self.check_call(c);
                walk_expr(self, e);
            }
            Expr::Lambda(l) => {
                if let Some(p) = &l.parameters {
                    p.iter_non_variadic_params().filter_map(|p| p.default()).for_each(|d| self.visit_expr(d));
                }
                let mut c = Collect::default();
                c.visit_expr(&l.body);
                for p in l.parameters.iter().flat_map(|p| p.iter_non_variadic_params()) {
                    c.bind(p.name().id.as_str(), p.name().range, Source::Other);
                }
                self.push(ScopeKind::Lambda, c, None);
                if let Some(p) = &l.parameters {
                    self.parameters(p);
                }
                self.visit_expr(&l.body);
                self.scopes.pop();
            }
            Expr::ListComp(c) => self.builder(&c.generators, false, &[&c.elt]),
            Expr::SetComp(c) => self.builder(&c.generators, false, &[&c.elt]),
            Expr::Generator(c) => self.builder(&c.generators, true, &[&c.elt]),
            Expr::DictComp(c) => {
                let mut parts: Vec<&Expr> = c.key.iter().map(|k| k.as_ref()).collect();
                parts.push(&c.value);
                self.builder(&c.generators, false, &parts);
            }
            _ => walk_expr(self, e),
        }
    }
}

/// `global x` with a value for x somewhere in a function, and the functions that make names out of nothing.
#[derive(Default)]
struct Globals<'a> {
    made: Vec<(&'a str, TextRange)>,
    dynamic: bool,
}

impl<'a> Visitor<'a> for Globals<'a> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        if let Stmt::Global(g) = s {
            self.made.extend(g.names.iter().map(|n| (n.id.as_str(), n.range)));
        }
        walk_stmt(self, s);
    }
    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Name(n) => self.dynamic |= matches!(n.id.as_str(), "exec" | "globals" | "locals" | "vars" | "global_enum"),
            Expr::Attribute(a) => self.dynamic |= matches!(a.attr.id.as_str(), "_convert_" | "global_enum"),
            _ => {}
        }
        walk_expr(self, e);
    }
}

/// All names a class gives itself: its methods and values, and `self.x = ...` anywhere in it.
#[derive(Default)]
struct Mine<'a> {
    names: HashSet<&'a str>,
    dynamic: bool,
}

impl<'a> Visitor<'a> for Mine<'a> {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::FunctionDef(f) => {
                self.names.insert(f.name.id.as_str());
                self.dynamic |= matches!(f.name.id.as_str(), "__getattr__" | "__getattribute__");
            }
            Stmt::ClassDef(c) => { self.names.insert(c.name.id.as_str()); }
            _ => {}
        }
        walk_stmt(self, s);
    }
    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Attribute(a) if a.ctx == ExprContext::Store && matches!(a.value.as_ref(), Expr::Name(_)) => { self.names.insert(a.attr.id.as_str()); }
            Expr::Name(n) if n.ctx == ExprContext::Store => { self.names.insert(n.id.as_str()); }
            Expr::Call(c) => self.dynamic |= is_name(&c.func, "setattr") || matches!(c.func.as_ref(), Expr::Attribute(a) if a.attr.id.as_str() == "update"),
            _ => {}
        }
        walk_expr(self, e);
    }
}

impl SemanticSyntaxContext for Walk<'_> {
    fn future_annotations_or_stub(&self) -> bool {
        false
    }
    fn lazy_import_context(&self) -> Option<LazyImportContext> {
        None
    }
    fn python_version(&self) -> PythonVersion {
        crate::PYTHON
    }
    fn source(&self) -> &str {
        self.text
    }
    fn global(&self, name: &str) -> Option<TextRange> {
        self.scopes.last()?.globals.get(name).copied()
    }
    fn has_nonlocal_binding(&self, name: &str) -> bool {
        self.scopes.iter().rev().skip(1).any(|s| matches!(s.kind, ScopeKind::Function { .. } | ScopeKind::Lambda) && s.binds.contains_key(name))
    }
    fn in_async_context(&self) -> bool {
        self.scopes.iter().rev().find_map(|s| match s.kind {
            ScopeKind::Function { is_async } => Some(is_async),
            ScopeKind::Lambda | ScopeKind::Class | ScopeKind::Module => Some(false),
            _ => None,
        }).unwrap_or(false)
    }
    fn in_await_allowed_context(&self) -> bool {
        self.scopes.iter().rev().find_map(|s| match s.kind {
            ScopeKind::Function { .. } | ScopeKind::Lambda => Some(true),
            ScopeKind::Class => Some(false),
            _ => None,
        }).unwrap_or(false)
    }
    fn in_yield_allowed_context(&self) -> bool {
        matches!(self.scopes.last().map(|s| s.kind), Some(ScopeKind::Function { .. } | ScopeKind::Lambda))
    }
    fn in_sync_comprehension(&self) -> bool {
        self.scopes.iter().rev().take_while(|s| !matches!(s.kind, ScopeKind::Function { .. } | ScopeKind::Lambda)).any(|s| matches!(s.kind, ScopeKind::Builder { is_async: false, .. }))
    }
    fn in_class_body_comprehension(&self) -> bool {
        self.scopes.iter().rev().take_while(|s| !matches!(s.kind, ScopeKind::Function { .. } | ScopeKind::Lambda)).any(|s| s.kind == ScopeKind::Class)
    }
    fn in_module_scope(&self) -> bool {
        self.scopes.len() == 1
    }
    fn in_function_scope(&self) -> bool {
        matches!(self.scopes.last().map(|s| s.kind), Some(ScopeKind::Function { .. }))
    }
    fn in_generator_context(&self) -> bool {
        self.scopes.iter().any(|s| matches!(s.kind, ScopeKind::Builder { generator: true, .. }))
    }
    fn in_notebook(&self) -> bool {
        false
    }
    fn report_semantic_error(&self, e: SemanticSyntaxError) {
        self.report(e.range, Level::Error, "syntax", crate::check::plain_semantic(&e));
    }
    fn in_loop_context(&self) -> bool {
        self.scopes.last().is_some_and(|s| s.loops > 0)
    }
    fn is_bound_parameter(&self, name: &str) -> bool {
        self.scopes.last().is_some_and(|s| s.params.contains(name))
    }
}

// ---- suggestions while typing

/// Does the function or class at `r` go on at `at`? Behind its last line only as long as the text stays further right.
fn goes_on(text: &str, r: TextRange, at: usize) -> bool {
    let (start, end) = (r.start().to_usize(), r.end().to_usize());
    if at < start {
        return false;
    }
    if at <= end {
        return true;
    }
    let column = |b: usize| { let l = text[..b].rfind('\n').map_or(0, |n| n + 1); text[l..b].chars().count() };
    text[end..at].chars().all(char::is_whitespace) && text[end..at].contains('\n') && column(at) > column(start)
}

impl<'a> Walk<'a> {
    /// The names as they are at one place of the text.
    pub fn at_place(text: &'a str, suite: &'a [Stmt], api: &'a Api, at: usize) -> Self {
        let mut w = Walk::new(text, suite, api);
        let mut body = suite;
        loop {
            // decorators belong to the outside
            let next = body.iter().rev().find(|s| match s {
                Stmt::FunctionDef(f) => goes_on(text, f.range, at) && at > f.name.range.end().to_usize(),
                Stmt::ClassDef(c) => goes_on(text, c.range, at) && at > c.name.range.end().to_usize(),
                _ => false,
            });
            // a function inside an if, a loop, a with ...
            let next = next.or_else(|| body.iter().find_map(|s| inner(s, text, at)));
            match next {
                Some(Stmt::FunctionDef(f)) => {
                    w.function_scope(f);
                    body = &f.body;
                }
                Some(Stmt::ClassDef(c)) => {
                    let mut n = Collect::default();
                    n.visit_body(&c.body);
                    w.push(ScopeKind::Class, n, Some(c));
                    body = &c.body;
                }
                _ => return w,
            }
        }
    }

    /// What stands before the dot, for the suggestions behind it.
    pub fn type_before(&self, value: &'a Expr) -> Type {
        if is_name(value, "self") && let Some(c) = self.scopes.iter().rev().find_map(|s| s.class) && let Some(o) = self.own.iter().find(|o| std::ptr::eq(o.def, c)) {
            return Type::Object(o.base.clone());
        }
        self.type_of(value)
    }

    /// Names a class of the file adds to those of the slicer.
    pub fn own_names(&self) -> Vec<&'a str> {
        let Some(c) = self.scopes.iter().rev().find_map(|s| s.class) else { return Vec::new() };
        let mut mine = Mine::default();
        match self.own.iter().find(|o| std::ptr::eq(o.def, c)) {
            Some(o) => o.line.iter().for_each(|c| mine.visit_body(&c.body)),
            None => mine.visit_body(&c.body),
        }
        let mut n: Vec<&str> = mine.names.into_iter().collect();
        n.sort_unstable();
        n
    }

    /// All names that can be used here, the nearest first.
    pub fn names(&self) -> Vec<&'a str> {
        let mut out: Vec<&'a str> = Vec::new();
        let last = self.scopes.len() - 1;
        for (i, s) in self.scopes.iter().enumerate().rev() {
            if s.kind == ScopeKind::Class && i != last {
                continue;
            }
            let mut n: Vec<&'a str> = s.binds.keys().copied().filter(|n| !out.contains(n)).collect();
            n.sort_unstable();
            out.extend(n);
        }
        out
    }
}

fn inner<'a>(s: &'a Stmt, text: &str, at: usize) -> Option<&'a Stmt> {
    if s.range().start().to_usize() > at {
        return None;
    }
    let bodies: Vec<&'a [Stmt]> = match s {
        Stmt::If(i) => std::iter::once(&i.body[..]).chain(i.elif_else_clauses.iter().map(|c| &c.body[..])).collect(),
        Stmt::For(f) => vec![&f.body, &f.orelse],
        Stmt::While(f) => vec![&f.body, &f.orelse],
        Stmt::With(f) => vec![&f.body],
        Stmt::Try(t) => vec![&t.body, &t.orelse, &t.finalbody],
        _ => return None,
    };
    bodies.into_iter().flatten().rev().find_map(|x| match x {
        Stmt::FunctionDef(f) if goes_on(text, f.range, at) && at > f.name.range.end().to_usize() => Some(x),
        Stmt::ClassDef(c) if goes_on(text, c.range, at) && at > c.name.range.end().to_usize() => Some(x),
        _ => inner(x, text, at),
    })
}

/// The expression before the dot at this byte offset.
pub fn before_dot<'a>(suite: &'a [Stmt], dot: usize) -> Option<&'a Expr> {
    struct Seek<'a>(usize, Option<&'a Expr>);
    impl<'a> Visitor<'a> for Seek<'a> {
        fn visit_annotation(&mut self, e: &'a Expr) {
            self.visit_expr(e);
        }
        fn visit_expr(&mut self, e: &'a Expr) {
            if let Expr::Attribute(a) = e {
                let end = a.value.range().end().to_usize();
                if end <= self.0 && self.0 < a.attr.range.end().to_usize().max(end + 1) && a.attr.range.start().to_usize() >= self.0 {
                    self.1 = Some(&a.value);
                }
            }
            walk_expr(self, e);
        }
    }
    let mut s = Seek(dot, None);
    s.visit_body(suite);
    s.1
}
