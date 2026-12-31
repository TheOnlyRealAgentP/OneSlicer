//! Everything a plugin can call in the slicer. The table comes from the running slicer (PluginMaker.cpp asks Python for
//! what is inside the `orca` module), so it is always the real thing; here it becomes help, suggestions and checks.

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemKind {
    Module,
    Class,
    Function,
    Method,
    Property,
    Value,
}

/// What an expression is, as far as it can be told without running the program.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Type {
    #[default]
    Unknown,
    /// `orca.host`
    Module(String),
    /// the class itself: `orca.host.Polygon`
    Class(String),
    /// a thing of that class: `orca.host.Polygon()`
    Object(String),
    /// a function or method of the table
    Function(String),
    List(Box<Type>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: String,
    pub default: Option<String>,
    /// 1 for *args, 2 for **kwargs
    pub stars: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    /// without `self`
    pub params: Vec<Param>,
    pub returns: String,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub path: String,
    pub kind: ItemKind,
    pub doc: String,
    pub signatures: Vec<Signature>,
    pub bases: Vec<String>,
    pub value: String,
    pub can_set: bool,
}

impl Item {
    pub fn name(&self) -> &str {
        self.path.rsplit('.').next().unwrap_or(&self.path)
    }
}

#[derive(Default)]
pub struct Api {
    items: BTreeMap<String, Item>,
    /// owner -> its members, in rising order
    members: HashMap<String, Vec<String>>,
}

/// Splits at top level commas: "a: str = ',', b: list[int, int]" -> 2 parts
fn split_top(s: &str) -> Vec<&str> {
    let (mut depth, mut quote, mut start) = (0i32, None, 0);
    let mut out = Vec::new();
    let mut escaped = false;
    for (i, c) in s.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '>' if !s[..i].ends_with(['-', '=']) => depth -= 1,
            ',' if depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out.retain(|p| !p.is_empty());
    out
}

/// The end of the bracket that opens at the start of `s`.
fn closing(s: &str) -> Option<usize> {
    let (mut depth, mut quote, mut escaped) = (0i32, None, false);
    for (i, c) in s.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// `name(self: orca.host.Model, index: int = 0) -> orca.host.ModelObject`
fn signature(line: &str) -> Option<Signature> {
    let open = line.find('(')?;
    let close = open + closing(&line[open..])?;
    let returns = line[close + 1..].trim().strip_prefix("->").map(|r| r.trim().to_string()).unwrap_or_default();
    let mut params = Vec::new();
    for (i, p) in split_top(&line[open + 1..close]).into_iter().enumerate() {
        let stars = if p.starts_with("**") { 2 } else { u8::from(p.starts_with('*')) };
        let p = p.trim_start_matches('*');
        if p.is_empty() || p == "/" {
            continue;
        }
        // "name: type = default": the '=' behind the type
        let (head, default) = match p.find(" = ") {
            Some(e) => (&p[..e], Some(p[e + 3..].trim().to_string())),
            None => (p, None),
        };
        let (name, ty) = head.split_once(':').map_or((head, ""), |(n, t)| (n, t.trim()));
        if i == 0 && name == "self" {
            continue;
        }
        params.push(Param { name: name.trim().to_string(), ty: ty.to_string(), default, stars });
    }
    Some(Signature { params, returns })
}

/// pybind11 puts the signatures first and what the author wrote after an empty line.
fn split_doc(name: &str, doc: &str) -> (Vec<Signature>, String) {
    let doc = doc.trim();
    let call = format!("{name}(");
    if doc.contains("Overloaded function.") && doc.starts_with(&call) {
        let (mut sigs, mut texts) = (Vec::new(), Vec::new());
        for part in doc.split("\n\n").skip(1) {
            let p = part.trim();
            let body = p.split_once(". ").filter(|(n, _)| n.bytes().all(|b| b.is_ascii_digit())).map_or(p, |(_, b)| b);
            if body.starts_with(&call) {
                let (first, rest) = body.split_once('\n').unwrap_or((body, ""));
                sigs.extend(signature(first));
                if !rest.trim().is_empty() {
                    texts.push(rest.trim().to_string());
                }
            } else if !p.is_empty() && !p.starts_with("Overloaded function.") {
                texts.push(p.to_string());
            }
        }
        return (sigs, texts.join("\n"));
    }
    if doc.starts_with(&call) || doc.starts_with('(') {
        let (first, rest) = doc.split_once('\n').unwrap_or((doc, ""));
        if let Some(s) = signature(first) {
            return (vec![s], rest.trim().to_string());
        }
    }
    (Vec::new(), doc.to_string())
}

impl Api {
    /// `{"items": [{"p": path, "k": kind, "d": doc, "g": doc of a getter, "b": [bases], "v": value, "w": can be set}]}`
    pub fn from_json(table: &Value) -> Api {
        let mut api = Api::default();
        for i in table["items"].as_array().into_iter().flatten() {
            let s = |k: &str| i[k].as_str().unwrap_or("");
            let path = s("p");
            let kind = match s("k") {
                "module" => ItemKind::Module,
                "class" => ItemKind::Class,
                "function" => ItemKind::Function,
                "method" => ItemKind::Method,
                "property" => ItemKind::Property,
                "value" => ItemKind::Value,
                _ => continue,
            };
            if path != "orca" && !path.starts_with("orca.") {
                continue;
            }
            let name = path.rsplit('.').next().unwrap_or(path);
            let (mut signatures, doc) = if matches!(kind, ItemKind::Function | ItemKind::Method) { split_doc(name, s("d")) } else { (Vec::new(), s("d").trim().to_string()) };
            if kind == ItemKind::Property {
                signatures.extend(signature(s("g").lines().next().unwrap_or("")));
            }
            // a class: how to make one stands at its __init__
            if kind == ItemKind::Class {
                signatures = split_doc("__init__", s("g")).0;
            }
            let bases = i["b"].as_array().into_iter().flatten().filter_map(|b| b.as_str()).filter(|b| b.starts_with("orca.")).map(str::to_string).collect();
            api.items.insert(path.to_string(), Item {
                path: path.to_string(), kind, doc: doc.replace(" \n", "\n"), signatures, bases, value: s("v").to_string(), can_set: i["w"] == true,
            });
        }
        for p in api.items.keys() {
            if let Some((owner, _)) = p.rsplit_once('.') {
                api.members.entry(owner.to_string()).or_default().push(p.clone());
            }
        }
        api
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, path: &str) -> Option<&Item> {
        self.items.get(path)
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.items.values()
    }

    /// The class and what it is built on, nearest first.
    pub fn line_of_bases(&self, class: &str) -> Vec<&Item> {
        let mut out: Vec<&Item> = Vec::new();
        let mut todo = vec![class.to_string()];
        while let Some(c) = todo.pop() {
            if let Some(i) = self.get(&c) && !out.iter().any(|o| o.path == i.path) {
                out.push(i);
                todo.extend(i.bases.iter().cloned());
            }
        }
        out
    }

    /// All members of a module or class (with those of its bases).
    pub fn members(&self, owner: &str) -> Vec<&Item> {
        let mut out: Vec<&Item> = Vec::new();
        for c in self.line_of_bases(owner) {
            for m in self.members.get(&c.path).into_iter().flatten() {
                if let Some(i) = self.get(m) && !out.iter().any(|o| o.name() == i.name()) {
                    out.push(i);
                }
            }
        }
        out
    }

    pub fn member(&self, owner: &str, name: &str) -> Option<&Item> {
        self.line_of_bases(owner).into_iter().find_map(|c| self.get(&format!("{}.{name}", c.path)))
    }

    /// The type behind a type name of a signature ("orca.host.Layer", "list[orca.host.Point]").
    fn named(&self, name: &str) -> Type {
        let n = name.trim();
        for l in ["list[", "List[", "typing.List[", "collections.abc.Sequence["] {
            if let Some(inner) = n.strip_prefix(l).and_then(|i| i.strip_suffix(']')) {
                return match self.named(inner) {
                    Type::Unknown => Type::Unknown,
                    t => Type::List(Box::new(t)),
                };
            }
        }
        let n = n.split(" | ").find(|p| *p != "None").unwrap_or(n);
        match self.get(n) {
            Some(i) if i.kind == ItemKind::Class => Type::Object(n.to_string()),
            _ => Type::Unknown,
        }
    }

    /// Many functions only say "object" or "list" and tell the rest in words: "Object layers as [Layer]", "The layer
    /// above, or None". The first class of the same module that the words name is meant.
    fn from_words(&self, item: &Item, list: bool) -> Type {
        // these have no words at all
        let known = match item.path.as_str() {
            "orca.host.Model.objects" => "orca.host.ModelObject",
            "orca.host.ModelObject.instances" => "orca.host.ModelInstance",
            "orca.host.ModelObject.volumes" => "orca.host.ModelVolume",
            "orca.host.PresetBundle.current_filament_presets" => "orca.host.Preset",
            _ => "",
        };
        let mut found = self.get(known).map(|i| i.path.clone());
        if found.is_none() && list {
            // "[Layer]" says it exactly
            found = item.doc.split('[').skip(1).filter_map(|p| p.split_once(']')).find_map(|(w, _)| {
                let c = format!("orca.host.{}", w.trim());
                self.get(&c).filter(|i| i.kind == ItemKind::Class).map(|i| i.path.clone())
            });
        }
        if found.is_none() {
            found = item.doc.split(|c: char| !c.is_alphanumeric() && c != '.' && c != '_').take(12).find_map(|w| {
                let w = w.trim_matches('.').rsplit('.').next().unwrap_or("");
                if w.len() < 4 {
                    return None;
                }
                // "layer" in the middle of a sentence means the class Layer
                let mut up = w.to_string();
                up[..1].make_ascii_uppercase();
                let c = format!("orca.host.{up}");
                self.get(&c).filter(|i| i.kind == ItemKind::Class).map(|i| i.path.clone())
            });
        }
        match found {
            Some(c) if list => Type::List(Box::new(Type::Object(c))),
            Some(c) => Type::Object(c),
            None => Type::Unknown,
        }
    }

    /// What a call of this function gives, or what reading this property gives.
    pub fn result_of(&self, item: &Item) -> Type {
        match item.kind {
            ItemKind::Class => return Type::Object(item.path.clone()),
            ItemKind::Value => {
                // a value of an enum belongs to the enum: orca.slicing.Step.posSlice, and orca.slicing.posSlice
                let owner = item.path.rsplit_once('.').map_or("", |o| o.0);
                return match self.get(owner).map(|o| o.kind) {
                    Some(ItemKind::Class) => Type::Object(owner.to_string()),
                    _ => Type::Unknown,
                };
            }
            ItemKind::Module => return Type::Module(item.path.clone()),
            _ => {}
        }
        let mut result = None;
        for s in &item.signatures {
            let t = match s.returns.as_str() {
                "list" => self.from_words(item, true),
                "object" => self.from_words(item, false),
                r => self.named(r),
            };
            match &result {
                None => result = Some(t),
                Some(r) if *r == t => {}
                Some(_) => return Type::Unknown,
            }
        }
        result.unwrap_or_default()
    }

    /// The type of `base.name`, or an error when there certainly is no such thing.
    pub fn attribute(&self, base: &Type, name: &str) -> Result<Type, Missing> {
        let owner = match base {
            Type::Module(p) | Type::Class(p) | Type::Object(p) => p,
            Type::List(_) => {
                const LIST: [&str; 11] = ["append", "clear", "copy", "count", "extend", "index", "insert", "pop", "remove", "reverse", "sort"];
                if LIST.contains(&name) || name.starts_with("__") {
                    return Ok(Type::Unknown);
                }
                return Err(Missing { owner: "list".into(), guess: crate::text::did_you_mean(name, LIST).map(str::to_string) });
            }
            _ => return Ok(Type::Unknown),
        };
        if name.starts_with("__") || self.get(owner).is_none() {
            return Ok(Type::Unknown);
        }
        let Some(m) = self.member(owner, name) else {
            // the parts every enum value has
            if matches!(base, Type::Object(_) | Type::Class(_)) && matches!(name, "name" | "value") && self.is_enum(owner) {
                return Ok(Type::Unknown);
            }
            let guess = self.members(owner).iter().map(|i| i.name()).collect::<Vec<_>>();
            return Err(Missing { owner: owner.clone(), guess: crate::text::did_you_mean(name, guess.iter().copied()).map(str::to_string) });
        };
        Ok(match m.kind {
            ItemKind::Module => Type::Module(m.path.clone()),
            ItemKind::Class => Type::Class(m.path.clone()),
            ItemKind::Function | ItemKind::Method => Type::Function(m.path.clone()),
            ItemKind::Property if matches!(base, Type::Object(_)) => self.result_of(m),
            ItemKind::Property => Type::Unknown,
            ItemKind::Value => self.result_of(m),
        })
    }

    pub fn is_enum(&self, class: &str) -> bool {
        self.members.get(class).is_some_and(|m| m.iter().any(|p| self.get(p).is_some_and(|i| i.kind == ItemKind::Value)))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Missing {
    pub owner: String,
    pub guess: Option<String>,
}

/// "orca.host.Layer" -> "Layer"
pub fn short(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or(path)
}

/// Types in words people know.
pub fn plain_type(t: &str) -> String {
    let t = t.trim();
    let one = |x: &str| -> String {
        match x {
            "" | "object" | "typing.Any" => "anything",
            "str" => "text",
            "int" | "typing.SupportsInt" | "typing.SupportsIndex" => "whole number",
            "float" | "typing.SupportsFloat" => "number",
            "bool" => "True or False",
            "None" => "nothing",
            "list" => "list",
            "dict" => "table",
            "tuple" => "group of values",
            "handle" => "anything",
            _ if x.starts_with("orca.") => short(x),
            _ if x.starts_with("typing.Annotated[") || x.starts_with("numpy.") => "list of numbers (numpy)",
            _ if x.starts_with("collections.abc.Callable") || x.starts_with("typing.Callable") => "function",
            _ => x,
        }
        .to_string()
    };
    for l in ["list[", "List[", "collections.abc.Sequence["] {
        if let Some(inner) = t.strip_prefix(l).and_then(|i| i.strip_suffix(']')) {
            return format!("list of {}", one(inner));
        }
    }
    let mut parts: Vec<String> = Vec::new();
    for p in split_or(t) {
        let w = one(p);
        if !parts.contains(&w) {
            parts.push(w);
        }
    }
    // "typing.SupportsFloat | typing.SupportsIndex" is just a number
    if parts.iter().any(|p| p == "number") {
        parts.retain(|p| p != "whole number");
    }
    parts.join(" or ")
}

fn split_or(t: &str) -> Vec<&str> {
    let (mut depth, mut start, mut out) = (0i32, 0, Vec::new());
    for (i, c) in t.char_indices() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            '|' if depth == 0 => {
                out.push(t[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(t[start..].trim());
    out
}

impl Signature {
    /// `message(text, title="OrcaSlicer")`
    pub fn short(&self, name: &str) -> String {
        let p: Vec<String> = self.params.iter().map(|p| match &p.default {
            Some(d) => format!("{}={}", p.name, d),
            None => format!("{}{}", "*".repeat(p.stars as usize), p.name),
        }).collect();
        format!("{name}({})", p.join(", "))
    }
}

/// The groups of the help page: a title, what it is about, and which parts of the table belong there.
const TOPICS: [(&str, &str, &[&str]); 10] = [
    ("First steps", "What every plugin needs to sign in and to say how it went.", &["orca.base", "orca.plugin", "orca.register_capability", "orca.request_permissions", "orca.ExecutionResult", "orca.PluginResult", "orca.PythonPluginBase", "orca.script.ScriptPluginCapabilityBase"]),
    ("Messages and windows", "Ask something, show something, tell how far it is.", &["orca.host.ui"]),
    ("The model on the plate", "The parts, their size, place and settings. Only for reading.", &["orca.host.model", "orca.host.plater", "orca.host.Plater", "orca.host.Model", "orca.host.ModelObject", "orca.host.ModelInstance", "orca.host.ModelVolume", "orca.host.ModelVolumeType", "orca.host.TriangleMesh", "orca.host.BoundingBox"]),
    ("While slicing", "At which step the plugin is asked, and what it gets to work with.", &["orca.slicing"]),
    ("Layers and paths", "The sliced layers: outlines, walls, infill. A slicing plugin can change them.", &["orca.host.Print", "orca.host.PrintObject", "orca.host.PrintRegion", "orca.host.Layer", "orca.host.LayerRegion", "orca.host.SurfaceCollection", "orca.host.Surface", "orca.host.SurfaceType", "orca.host.ExtrusionEntity", "orca.host.ExtrusionPath", "orca.host.ExtrusionLoop", "orca.host.ExtrusionMultiPath", "orca.host.ExtrusionEntityCollection"]),
    ("Shapes", "Points and outlines, and what can be done with them.", &["orca.host.Point", "orca.host.Polygon", "orca.host.ExPolygon"]),
    ("Settings", "Printer, material and quality settings.", &["orca.host.preset", "orca.host.preset_bundle", "orca.host.PresetBundle", "orca.host.PresetCollection", "orca.host.Preset", "orca.host.PresetType"]),
    ("Own pages and own textures", "A page of your own next to the other tabs, and pictures for the texture tool.", &["orca.pages", "orca.resource_texture"]),
    ("Events", "Be told when something happens: a project was opened, slicing is done.", &["orca.LifecycleEvent", "orca.LifecycleEvtCode", "orca.LifecycleEventContext"]),
    ("Printers", "Talk to a printer in its own language.", &["orca.printer_agent"]),
];

fn topic_of(path: &str) -> usize {
    TOPICS.iter().position(|t| t.2.iter().any(|p| path == *p || path.strip_prefix(p).is_some_and(|r| r.starts_with('.')))).unwrap_or(TOPICS.len())
}

fn item_json(api: &Api, i: &Item) -> Value {
    let owner = i.path.rsplit_once('.').map_or("", |o| o.0);
    let in_class = api.get(owner).is_some_and(|o| o.kind == ItemKind::Class);
    let name = i.name();
    let calls: Vec<String> = match i.kind {
        ItemKind::Function | ItemKind::Method | ItemKind::Class if !i.signatures.is_empty() => i.signatures.iter().map(|s| s.short(name)).collect(),
        ItemKind::Function | ItemKind::Method => vec![format!("{name}()")],
        _ => vec![name.to_string()],
    };
    let params: Vec<Value> = i.signatures.first().into_iter().flat_map(|s| &s.params)
        .map(|p| json!({"name": p.name, "type": plain_type(&p.ty), "default": p.default})).collect();
    let gives = if i.kind == ItemKind::Class { String::new() } else { i.signatures.first().map(|s| match api.result_of(i) {
        Type::List(t) => match *t { Type::Object(c) => format!("list of {}", short(&c)), _ => "list".into() },
        Type::Object(c) if s.returns == "object" => short(&c).to_string(),
        _ => plain_type(&s.returns),
    }).unwrap_or_default() };
    json!({
        "path": i.path, "name": name, "kind": match i.kind { ItemKind::Module => "module", ItemKind::Class => "class", ItemKind::Function => "function", ItemKind::Method => "method", ItemKind::Property => "property", ItemKind::Value => "value" },
        "owner": if in_class { short(owner) } else { "" }, "calls": calls, "params": params, "gives": gives, "text": i.doc, "value": i.value, "can_set": i.can_set,
        // what the Insert button writes: from the module on for functions, the bare name for parts of a thing
        "insert": match i.kind {
            ItemKind::Function | ItemKind::Class => format!("{}({})", i.path, i.signatures.first().map(|s| s.params.iter().filter(|p| p.default.is_none() && p.stars == 0).map(|p| p.name.clone()).collect::<Vec<_>>().join(", ")).unwrap_or_default()),
            ItemKind::Method => format!(".{}", i.signatures.first().map_or(format!("{name}()"), |s| format!("{name}({})", s.params.iter().filter(|p| p.default.is_none() && p.stars == 0).map(|p| p.name.clone()).collect::<Vec<_>>().join(", ")))),
            ItemKind::Property => format!(".{name}"),
            _ => i.path.clone(),
        },
    })
}

/// The help page: topics with their entries. With words to look for, only what fits, the best first.
pub fn help(api: &Api, words: &str) -> Value {
    let words: Vec<String> = words.to_lowercase().split_whitespace().map(str::to_string).collect();
    let mut found: Vec<(i32, usize, &Item)> = Vec::new();
    for i in api.items() {
        if i.kind == ItemKind::Module || i.name().starts_with('_') {
            continue;
        }
        let topic = topic_of(&i.path);
        // the values of an enum are also there under their module: once is enough
        if i.kind == ItemKind::Value && api.items().any(|o| o.kind == ItemKind::Class && api.get(&format!("{}.{}", o.path, i.name())).is_some_and(|x| x.path != i.path && x.value == i.value) && i.path.rsplit_once('.').map(|p| p.0) == o.path.rsplit_once('.').map(|p| p.0)) {
            continue;
        }
        let (path, doc) = (i.path.to_lowercase(), i.doc.to_lowercase());
        let mut score = 0;
        for w in &words {
            let name = i.name().to_lowercase();
            score += if name == *w { 100 } else if name.starts_with(w.as_str()) { 60 } else if name.contains(w.as_str()) { 40 } else if path.contains(w.as_str()) { 20 } else if doc.contains(w.as_str()) { 10 } else { -1000 };
        }
        if score >= 0 {
            found.push((score, topic, i));
        }
    }
    if !words.is_empty() {
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.path.len().cmp(&b.2.path.len())));
        let items: Vec<Value> = found.iter().take(80).map(|f| item_json(api, f.2)).collect();
        return json!({"topics": [{"title": "", "text": "", "items": items}], "count": found.len()});
    }
    let mut topics: Vec<Value> = Vec::new();
    for n in 0..=TOPICS.len() {
        let mut items: Vec<&Item> = found.iter().filter(|f| f.1 == n).map(|f| f.2).collect();
        if n < TOPICS.len() {
            // in the order of the topic's list, then as in the table
            items.sort_by_key(|i| TOPICS[n].2.iter().position(|p| i.path == *p || i.path.strip_prefix(p).is_some_and(|r| r.starts_with('.'))).unwrap_or(99));
        }
        if !items.is_empty() {
            let (title, text) = TOPICS.get(n).map_or(("More", ""), |t| (t.0, t.1));
            topics.push(json!({"title": title, "text": text, "items": items.iter().map(|i| item_json(api, i)).collect::<Vec<_>>()}));
        }
    }
    json!({"topics": topics, "count": found.len()})
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample() -> Api {
        Api::from_json(&json!({"items": [
            {"p": "orca", "k": "module", "d": "OrcaSlicer plugin API"},
            {"p": "orca.base", "k": "class", "g": "__init__(self: orca.base) -> None"},
            {"p": "orca.base.register_capabilities", "k": "method", "d": "register_capabilities(self: orca.base) -> None\n"},
            {"p": "orca.plugin", "k": "function", "d": "plugin(arg0: object) -> object\n\nMark the single plugin package class"},
            {"p": "orca.register_capability", "k": "function", "d": "register_capability(arg0: object) -> None\n"},
            {"p": "orca.PythonPluginBase", "k": "class", "g": "__init__(self: orca.PythonPluginBase) -> None"},
            {"p": "orca.PythonPluginBase.get_name", "k": "method", "d": "get_name(self: orca.PythonPluginBase) -> str\n"},
            {"p": "orca.PythonPluginBase.get_config", "k": "method", "d": "get_config(self: orca.PythonPluginBase) -> str\n\nReturn this"},
            {"p": "orca.ExecutionResult", "k": "class", "g": "__init__(*args, **kwargs)\nOverloaded function.\n\n1. __init__(self: orca.ExecutionResult) -> None\n\n2. __init__(self: orca.ExecutionResult, arg0: orca.PluginResult, arg1: str, arg2: str) -> None\n"},
            {"p": "orca.ExecutionResult.success", "k": "method", "d": "success(message: str = '', data: str = '') -> orca.ExecutionResult\n"},
            {"p": "orca.ExecutionResult.status", "k": "property", "g": "(self: orca.ExecutionResult) -> orca.PluginResult", "w": true},
            {"p": "orca.PluginResult", "k": "class"},
            {"p": "orca.PluginResult.Success", "k": "value", "v": "0"},
            {"p": "orca.Success", "k": "value", "v": "0"},
            {"p": "orca.script", "k": "module"},
            {"p": "orca.script.ScriptPluginCapabilityBase", "k": "class", "b": ["orca.PythonPluginBase"]},
            {"p": "orca.script.ScriptPluginCapabilityBase.execute", "k": "method", "d": "execute(self: orca.script.ScriptPluginCapabilityBase) -> orca.ExecutionResult\n"},
            {"p": "orca.slicing", "k": "module"},
            {"p": "orca.slicing.Step", "k": "class"},
            {"p": "orca.slicing.Step.posSlice", "k": "value", "v": "0"},
            {"p": "orca.slicing.Step.psGCodePostProcess", "k": "value", "v": "12"},
            {"p": "orca.slicing.SlicingPipelineCapabilityBase", "k": "class", "b": ["orca.PythonPluginBase"]},
            {"p": "orca.slicing.SlicingPipelineCapabilityBase.execute", "k": "method", "d": "execute(self: orca.slicing.SlicingPipelineCapabilityBase, arg0: orca.slicing.SlicingPipelineContext) -> orca.ExecutionResult\n"},
            {"p": "orca.slicing.SlicingPipelineContext", "k": "class"},
            {"p": "orca.slicing.SlicingPipelineContext.step", "k": "property", "g": "(self: orca.slicing.SlicingPipelineContext) -> orca.slicing.Step"},
            {"p": "orca.slicing.SlicingPipelineContext.gcode_path", "k": "property", "g": "(self: orca.slicing.SlicingPipelineContext) -> str"},
            {"p": "orca.slicing.SlicingPipelineContext.object", "k": "property", "d": "orca.host.PrintObject for object-scoped steps, or None", "g": "(arg0: orca.slicing.SlicingPipelineContext) -> object"},
            {"p": "orca.slicing.SlicingPipelineContext.config_value", "k": "method", "d": "config_value(self: orca.slicing.SlicingPipelineContext, key: str) -> object\n\nserialized value of a resolved print config option"},
            {"p": "orca.pages", "k": "module"},
            {"p": "orca.pages.PagesPluginCapabilityBase", "k": "class", "b": ["orca.PythonPluginBase"]},
            {"p": "orca.host", "k": "module"},
            {"p": "orca.host.model", "k": "function", "d": "model() -> orca.host.Model\n"},
            {"p": "orca.host.Model", "k": "class"},
            {"p": "orca.host.Model.objects", "k": "method", "d": "objects(self: orca.host.Model) -> list\n"},
            {"p": "orca.host.ModelObject", "k": "class"},
            {"p": "orca.host.ModelObject.name", "k": "property", "g": "(self: orca.host.ModelObject) -> str"},
            {"p": "orca.host.PrintObject", "k": "class"},
            {"p": "orca.host.PrintObject.layers", "k": "method", "d": "layers(self: object) -> list\n\nObject layers, bottom-up, as [Layer]."},
            {"p": "orca.host.Layer", "k": "class"},
            {"p": "orca.host.Layer.print_z", "k": "property", "g": "(self: orca.host.Layer) -> float"},
            {"p": "orca.host.Layer.upper_layer", "k": "property", "d": "The layer above, or None (graph navigation, like C++).", "g": "(arg0: orca.host.Layer) -> object"},
            {"p": "orca.host.Layer.lslices", "k": "method", "d": "lslices(self: object) -> list\n\nMerged per-layer islands as [ExPolygon] refs"},
            {"p": "orca.host.ExPolygon", "k": "class"},
            {"p": "orca.host.ExPolygon.rotate", "k": "method", "d": "rotate(*args, **kwargs)\nOverloaded function.\n\n1. rotate(self: orca.host.ExPolygon, angle: float) -> None\n\n2. rotate(self: orca.host.ExPolygon, angle: float, center: orca.host.Point) -> None\n"},
            {"p": "orca.host.ExPolygon.offset", "k": "method", "d": "offset(self: orca.host.ExPolygon, delta: int) -> list[orca.host.ExPolygon]\n\nClipper offset"},
            {"p": "orca.host.Point", "k": "class", "g": "__init__(self: orca.host.Point, x: int, y: int) -> None"},
            {"p": "orca.host.ui", "k": "module", "d": "Host UI"},
            {"p": "orca.host.ui.message", "k": "function", "d": "message(text: str, title: str = 'OrcaSlicer, x', buttons: str = 'ok', icon: str = 'info') -> str\n\nShow a native modal message box"},
        ]}))
    }

    #[test]
    fn reads_signatures() {
        let a = sample();
        let m = a.get("orca.host.ui.message").unwrap();
        assert_eq!(m.signatures[0].params.len(), 4);
        assert_eq!(m.signatures[0].params[1].default.as_deref(), Some("'OrcaSlicer, x'"));
        assert_eq!((m.signatures[0].returns.as_str(), m.doc.as_str()), ("str", "Show a native modal message box"));
        let r = a.get("orca.host.ExPolygon.rotate").unwrap();
        assert_eq!(r.signatures.iter().map(|s| s.short("rotate")).collect::<Vec<_>>(), ["rotate(angle)", "rotate(angle, center)"]);
        assert_eq!(a.get("orca.host.Point").unwrap().signatures[0].short("Point"), "Point(x, y)");
        assert_eq!(a.get("orca.ExecutionResult").unwrap().signatures.len(), 2);
        assert!(signature("no bracket").is_none() && signature("f(").is_none());
    }

    #[test]
    fn follows_types() {
        let a = sample();
        let host = Type::Module("orca.host".into());
        let model = a.attribute(&host, "model").unwrap();
        assert_eq!(model, Type::Function("orca.host.model".into()));
        assert_eq!(a.result_of(a.get("orca.host.model").unwrap()), Type::Object("orca.host.Model".into()));
        let obj = |c: &str| Type::Object(format!("orca.host.{c}"));
        assert_eq!(a.result_of(a.get("orca.host.Model.objects").unwrap()), Type::List(Box::new(obj("ModelObject"))));
        assert_eq!(a.result_of(a.get("orca.host.PrintObject.layers").unwrap()), Type::List(Box::new(obj("Layer"))));
        assert_eq!(a.result_of(a.get("orca.host.Layer.upper_layer").unwrap()), obj("Layer"));
        assert_eq!(a.result_of(a.get("orca.host.Layer.lslices").unwrap()), Type::List(Box::new(obj("ExPolygon"))));
        assert_eq!(a.result_of(a.get("orca.host.ExPolygon.offset").unwrap()), Type::List(Box::new(obj("ExPolygon"))));
        assert_eq!(a.attribute(&Type::Object("orca.slicing.SlicingPipelineContext".into()), "object").unwrap(), obj("PrintObject"));
        // text for a setting stays unknown
        assert_eq!(a.result_of(a.get("orca.slicing.SlicingPipelineContext.config_value").unwrap()), Type::Unknown);
        let e = a.attribute(&obj("Layer"), "printz").unwrap_err();
        assert_eq!(e, Missing { owner: "orca.host.Layer".into(), guess: Some("print_z".into()) });
        assert_eq!(a.attribute(&host, "modle").unwrap_err().guess.as_deref(), Some("model"));
        // from the base class, special names, names of enum values
        assert!(a.attribute(&Type::Object("orca.script.ScriptPluginCapabilityBase".into()), "get_config").is_ok());
        assert!(a.attribute(&obj("Layer"), "__class__").is_ok());
        assert!(a.attribute(&Type::Object("orca.slicing.Step".into()), "name").is_ok());
        assert!(a.attribute(&Type::Unknown, "whatever").is_ok());
    }

    #[test]
    fn helps() {
        let a = sample();
        let h = help(&a, "");
        assert_eq!(h["topics"][0]["title"], "First steps");
        assert!(h["count"].as_u64().unwrap() > 20);
        let h = help(&a, "message box");
        assert_eq!(h["topics"][0]["items"][0]["path"], "orca.host.ui.message");
        assert_eq!(h["topics"][0]["items"][0]["insert"], "orca.host.ui.message(text)");
        assert_eq!(help(&a, "zzzz")["count"], 0);
        // enum values are listed once
        assert_eq!(help(&a, "Success")["topics"][0]["items"].as_array().unwrap().iter().filter(|i| i["name"] == "Success").count(), 1);
        assert!(help(&Api::default(), "")["topics"].as_array().unwrap().is_empty());
    }

    #[test]
    fn plain_words() {
        assert_eq!(plain_type("typing.SupportsFloat | typing.SupportsIndex"), "number");
        assert_eq!(plain_type("list[orca.host.Point]"), "list of Point");
        assert_eq!(plain_type("str"), "text");
        assert_eq!(plain_type("orca.host.Layer | None"), "Layer or nothing");
    }

    #[test]
    fn odd_tables() {
        for t in [json!(null), json!([]), json!({"items": 5}), json!({"items": [1, {"p": 3}, {"p": "os.system", "k": "function"}, {"p": "orca.x", "k": "nonsense"}]})] {
            assert!(Api::from_json(&t).is_empty());
        }
        // a class that is its own base
        let a = Api::from_json(&json!({"items": [{"p": "orca.A", "k": "class", "b": ["orca.A", "orca.B"]}, {"p": "orca.B", "k": "class", "b": ["orca.A"]}]}));
        assert_eq!(a.line_of_bases("orca.A").len(), 2);
    }
}
