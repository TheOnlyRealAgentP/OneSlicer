//! Every look as the small picture that stands for it, dark and light. usage: cargo run --example show_looks -- FILE.html FONTS
use lookkit::theme::{presets, svg};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (w, h, mut n, mut s) = (300., 188., 0, String::new());
    for t in presets() { for dark in [!t.light, t.light] { n += 1; s += &format!("<figure>{}<figcaption>{} <i>{}</i></figcaption></figure>", svg(&t, dark, w, h, &format!("p{n}")), t.name, if dark { "dark" } else { "light" }); } }
    std::fs::write(&a[0], format!("<!doctype html><meta charset=utf-8><style>@font-face{{font-family:S;src:url(file://{0}/plex_sans.ttf);font-stretch:85% 100%;font-weight:100 700}}@font-face{{font-family:M;src:url(file://{0}/plex_mono.ttf)}}body{{margin:16px;background:#6a6e72;display:grid;grid-template-columns:repeat(4,{w}px);gap:14px;font:14px S;color:#fff}}figure{{margin:0}}svg{{display:block;width:{w}px;font-weight:500}}.narrow{{font-stretch:85%}}.mono{{font-family:M}}figcaption{{padding:5px 0}}i{{color:#ccc;font-style:normal}}</style>{s}", a[1])).unwrap();
}
