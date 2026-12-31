//! The checks on whole plugins: right ones must pass without a word, wrong ones must be told about at the right line.

use pluginkit::api::Api;
use pluginkit::check::{Found, Level, check, to_json};
use pluginkit::text::Lines;

fn api() -> Api {
    let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/api.json")).unwrap();
    Api::from_json(&serde_json::from_str(&t).unwrap())
}

const HEAD: &str = "# /// script\n# requires-python = \">=3.12\"\n#\n# [tool.orcaslicer.plugin]\n# name = \"T\"\n# author = \"K\"\n# version = \"1.0\"\n# ///\nimport orca\n";
const TAIL: &str = "\n\n@orca.plugin\nclass Package(orca.base):\n    def register_capabilities(self):\n        orca.register_capability(A)\n";

fn script(body: &str) -> String {
    format!("{HEAD}\nclass A(orca.script.ScriptPluginCapabilityBase):\n    def get_name(self):\n        return \"A\"\n\n    def execute(self):\n{}\n{TAIL}", body.lines().map(|l| format!("        {l}\n")).collect::<String>())
}

fn slicing(body: &str) -> String {
    format!("{HEAD}\nclass A(orca.slicing.SlicingPipelineCapabilityBase):\n    def get_name(self):\n        return \"A\"\n\n    def execute(self, ctx):\n{}\n{TAIL}", body.lines().map(|l| format!("        {l}\n")).collect::<String>())
}

fn show(text: &str, f: &[Found]) -> String {
    let l = Lines::new(text);
    f.iter().map(|x| format!("{}:{:?} {} | {} | {}\n", l.line_of(x.start), x.level, x.code, x.text, &text[x.start..x.end.min(text.len())].lines().next().unwrap_or(""))).collect()
}

fn clean(text: &str) {
    let f = check(text, &api(), None);
    assert!(f.is_empty(), "{}\n--\n{text}", show(text, &f));
}

/// The code of the first finding and the line it points to; its fix, if it has one, must lead to a text without it.
fn first(text: &str) -> (String, usize) {
    let a = api();
    let f = check(text, &a, None);
    assert!(!f.is_empty(), "nothing found in\n{text}");
    for x in &f {
        assert!(x.start <= x.end && x.end <= text.len() && text.is_char_boundary(x.start) && text.is_char_boundary(x.end), "{x:?}");
        assert!(!x.text.is_empty() && !x.text.to_lowercase().contains("utili"), "{x:?}");
        if let Some(y) = &x.fix {
            let new = format!("{}{}{}", &text[..y.start], y.new, &text[y.end..]);
            let again = check(&new, &a, None);
            assert!(!again.iter().any(|z| z.code == x.code && z.text == x.text), "the fix “{}” does not help:\n{}\n--\n{new}", y.label, show(&new, &again));
            if x.code != "syntax" {
                assert!(!again.iter().any(|z| z.code == "syntax"), "the fix “{}” breaks the text:\n{new}", y.label);
            }
        }
    }
    to_json(text, &f);
    (f[0].code.to_string(), Lines::new(text).line_of(f[0].start))
}

const OK: &str = "return orca.ExecutionResult.success()";

#[test]
fn right_plugins_pass() {
    clean(&script(OK));
    clean(&script("model = orca.host.model()\nn = 0\nfor obj in model.objects():\n    n += len(obj.name)\nprint(n)\nreturn orca.ExecutionResult.success(f\"{n} letters\")"));
    clean(&slicing("if ctx.step != orca.slicing.Step.posSlice or ctx.object is None:\n    return orca.ExecutionResult.success()\nfor layer in ctx.object.layers():\n    z = layer.print_z\n    up = layer.upper_layer\n    while up is not None:\n        up = up.upper_layer\n    print(z)\nreturn orca.ExecutionResult.success()"));
    clean(&slicing("if ctx.step == orca.slicing.Step.psGCodePostProcess:\n    with open(ctx.gcode_path) as f:\n        print(f.readline())\n    return orca.ExecutionResult.success('x')\nelse:\n    return orca.ExecutionResult.success()"));
    clean(&script("try:\n    return orca.ExecutionResult.success()\nexcept Exception as e:\n    return orca.ExecutionResult.success(str(e))"));
    clean(&script("while True:\n    if orca.host.ui.message('x', buttons='yes_no') == 'yes':\n        return orca.ExecutionResult.success()"));
    clean(&script("raise RuntimeError('no')"));
}

#[test]
fn mistakes_are_found_where_they_are() {
    // the program text of execute starts in line 16
    let cases: Vec<(String, &str, usize)> = vec![
        (script("x = 1"), "no-return", 15),
        (script("return"), "wrong-return", 16),
        (script("return 'done'"), "wrong-return", 16),
        (script("return f'{1}'"), "wrong-return", 16),
        (script("if 1 > 2:\n    return orca.ExecutionResult.success()"), "no-return", 15),
        (script(&format!("pritn('x')\n{OK}")), "unknown-name", 16),
        (script(&format!("x = true\n{OK}")), "unknown-name", 16),
        (script(&format!("get_name()\n{OK}")), "unknown-name", 16),
        (script(&format!("x = json.loads('1')\n{OK}")), "no-import", 16),
        (script(&format!("m = orca.host.modle()\n{OK}")), "unknown-part", 16),
        (script(&format!("for o in orca.host.model().objects():\n    print(o.nmae)\n{OK}")), "unknown-part", 17),
        (script(&format!("orca.host.ui.message()\n{OK}")), "call", 16),
        (script(&format!("orca.host.ui.message('a', titel='x')\n{OK}")), "call", 16),
        (script(&format!("orca.host.model(5)\n{OK}")), "call", 16),
        (script(&format!("self.get_confg()\n{OK}")), "unknown-self", 16),
        (script(&format!("while True:\n    pass\n{OK}")), "endless", 16),
        (script(&format!("a = input('x')\n{OK}")), "input", 16),
        (script(&format!("import sys\nsys.exit()\n{OK}")), "exit", 17),
        (script(&format!("n += 1\n{OK}")), "no-start", 16),
        (script(&format!("break\n{OK}")), "syntax", 16),
        (script(&format!("if x = 1:\n    pass\n{OK}")), "syntax", 16),
        (script(&format!("if 1 > 0\n    pass\n{OK}")), "syntax", 16),
        (script(&format!("print('x'\n{OK}")), "syntax", 16),
        (script(&format!("print('x)\n{OK}")), "syntax", 16),
        (script(&format!("print “x”\n{OK}")), "syntax", 16),
        (script(&format!("for i in range(3):\nprint(i)\n{OK}")), "syntax", 17),
        (slicing(OK), "every-step", 15),
        (slicing(&format!("if ctx.step == 1:\n    orca.host.ui.message('x')\n{OK}")), "window-while-slicing", 17),
        (slicing(&format!("if ctx.step == 1:\n    print(ctx.gcode_pth)\n{OK}")), "unknown-part", 17),
        (script(OK).replace("import orca\n", ""), "no-orca", 10),
        (script(OK).replace("@orca.plugin\n", ""), "not-marked", 20),
        (script(OK).replace(TAIL, "\n"), "not-signed-in", 11),
        (script(OK).replace("orca.register_capability(A)", "pass"), "not-registered", 11),
        (script(OK).replace("    def get_name(self):\n        return \"A\"\n\n", ""), "missing-part", 11),
        (script(OK).replace("def execute(self):", "def execute(self, ctx):"), "execute-line", 15),
        (script(OK).replace("# name = \"T\"\n", ""), "title", 1),
        (script(OK).replace("# name = \"T\"\n", "# name = T\n"), "title", 5),
        (script(OK).split("# ///\n").nth(1).unwrap().to_string(), "title", 1),
        ("import orca\nprint('hello')\n".into(), "title", 1),
        ("print(a)\na = 1\n".into(), "title", 1),
    ];
    for (text, code, line) in cases {
        let got = first(&text);
        assert_eq!((got.0.as_str(), got.1), (code, line), "{}\n--\n{text}", show(&text, &check(&text, &api(), None)));
    }
}

#[test]
fn an_empty_file_gets_help() {
    let f = check("", &api(), None);
    assert!(f.iter().any(|x| x.code == "title") && f.iter().any(|x| x.code == "no-kind"), "{f:?}");
    assert!(f.iter().all(|x| x.level == Level::Error));
}

#[test]
fn names_from_everywhere_count() {
    for body in [
        "import os.path\nprint(os.sep)",
        "from math import sin as s, pi\nprint(s(pi))",
        "a, (b, *c) = 1, (2, 3)\nprint(a, b, c)",
        "for i, (a, b) in enumerate([(1, 2)]):\n    print(i, a, b)",
        "with open('x') as f, open('y') as g:\n    print(f, g)",
        "try:\n    pass\nexcept ValueError as e:\n    print(e)",
        "if (n := 5) > 3:\n    print(n)",
        "print([x * y for x in range(3) for y in range(x) if x])",
        "print({k: v for k, v in {}.items()}, {z for z in 'a'}, (q for q in 'a'))",
        "f = lambda a, *b, c=1, **d: (a, b, c, d)\nprint(f)",
        "match 5:\n    case [a, *b]:\n        print(a, b)\n    case {'x': c, **d}:\n        print(c, d)\n    case int() as e:\n        print(e)\n    case _:\n        pass",
        "def inner(x: Unknown) -> AlsoUnknown:\n    return x\nprint(inner)",
        "def outer():\n    n = 0\n    def step():\n        nonlocal n\n        n += 1\n        return n\n    return step\nprint(outer)",
        "async def go():\n    await go()\nprint(go)",
        "try:\n    import numpy as np\nexcept ImportError:\n    np = None\nprint(np)",
        "try:\n    unicode\nexcept NameError:\n    pass",
        "class B:\n    x = 1\n    y = [x for _ in range(3)]\n    def f(self):\n        return __class__\nprint(B, __file__, __name__, __doc__)",
        "type Pair[T] = tuple[T, T]\ndef first[T](p: T) -> T:\n    return p\nprint(first)",
        "exec('zz = 1')\nprint(zz)",
        "del_me = 1\ndel del_me",
        "import orca.host as h\nfrom orca import slicing\nprint(h.model().objects(), slicing.Step.posSlice)",
        "x = None\nfor o in orca.host.model().objects():\n    x = o\nprint(x.name)",
        "r = orca.ExecutionResult()\nr.status = orca.PluginResult.Success\nr.anything_goes = 1" ,
    ] {
        let text = script(&format!("{body}\n{OK}"));
        let f: Vec<_> = check(&text, &api(), None).into_iter().filter(|f| f.code != "read-only" && !f.text.contains("anything_goes")).collect();
        assert!(f.is_empty(), "{}\n--\n{body}", show(&text, &f));
    }
}

#[test]
fn never_panics() {
    // every beginning and every version with one sign missing of a real plugin
    let t = slicing("if ctx.step != orca.slicing.Step.posSlice:\n    return orca.ExecutionResult.success()\nfor layer in ctx.object.layers():\n    x = {'\u{1f600}': f\"{layer.print_z:.2f}\"}\n    print(x[0], [y for y in x if (y)])\nreturn orca.ExecutionResult.success()");
    let a = api();
    for (i, c) in t.char_indices() {
        for v in [t[..i].to_string(), format!("{}{}", &t[..i], &t[i + c.len_utf8()..]), format!("{}({}", &t[..i], &t[i..])] {
            let f = check(&v, &a, None);
            to_json(&v, &f);
            pluginkit::color::spans(&v, pluginkit::parse(&v).tokens());
            for x in f.iter().filter_map(|x| x.fix.as_ref()) {
                assert!(v.is_char_boundary(x.start) && v.is_char_boundary(x.end) && x.start <= x.end);
            }
        }
    }
}

#[test]
fn python_has_the_last_word() {
    let t = script(OK);
    let p = pluginkit::check::Python { line: 16, col: 9, message: "something new".into() };
    let f = check(&t, &api(), Some(&p));
    assert_eq!((f.len(), f[0].code, Lines::new(&t).line_of(f[0].start)), (1, "python", 16));
    // the same mistake is said once
    let bad = t.replace("def execute(self):", "def execute(self)");
    let f = check(&bad, &api(), Some(&pluginkit::check::Python { line: 15, col: 26, message: "expected ':'".into() }));
    assert_eq!(f.iter().filter(|x| x.level == Level::Error).count(), 1, "{}", show(&bad, &f));
    check("", &api(), Some(&pluginkit::check::Python { line: 0, col: 0, message: String::new() }));
    check("x", &api(), Some(&pluginkit::check::Python { line: 999, col: 999, message: "?".into() }));
}
