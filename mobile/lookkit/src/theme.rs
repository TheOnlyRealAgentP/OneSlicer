//! A look of the whole program: colors, shapes, letters, the 3D view and the colors of the lines. Presets that are made like tools of their own,
//! and the ones people make: both are the same few values, and everything else follows from them by rule (scheme.rs). Text stays readable
//! whatever is chosen; where a wish had to give way, `notes` says so.
use crate::color::{Lch, Rgb, lch};
use crate::drawings::{Mark, Tint, told};
use crate::scheme::{Lines, Roles, SEEDS, Seed, Tune, tuned};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Letters { #[default] Sans, Narrow, Mono }

/// What a look is made from. Numbers out of their range are brought back into it (`sound`), so that a file from anybody can be opened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub note: String,
    /// the preset a look of one's own began as: the builder measures from there
    pub from: String,
    /// made for the light; every look has both versions
    pub light: bool,
    /// the color of the main action, and the one that marks what is chosen (none: the same)
    pub main: String,
    pub second: Option<String>,
    /// the tint of all grays: its hue and how strong it is count, not how light it is
    pub tint: String,
    /// -1 cool, 1 warm
    pub warmth: f64,
    /// -1 real black (in the light: toned down), 0 usual, 1 lifted (in the light: white)
    pub level: f64,
    /// how far surfaces and text stand out: -1 soft, 0 usual, 1 strong, 2 as in High contrast
    pub contrast: f64,
    /// corners in dp
    pub corner: f64,
    /// 0 compact, 1 normal, 2 large
    pub rows: u8,
    /// size of the text, 1 is usual
    pub text: f64,
    /// outlines in dp
    pub line: f64,
    /// strokes of the icons, 1 is usual
    pub icons: f64,
    pub letters: Letters,
    /// the 3D view: the color the background turns into at the top, how much the grid shows, the color of parts
    pub sky: Option<String>,
    pub grid: f64,
    pub part: Option<String>,
    pub lines: Lines,
}
impl Default for Theme {
    fn default() -> Self {
        Theme { id: String::new(), name: "My look".into(), note: String::new(), from: String::new(), light: false, main: "#FFD606".into(), second: None, tint: "#17191C".into(), warmth: 0., level: 0., contrast: 0., corner: 3., rows: 1, text: 1., line: 1.,
            icons: 1., letters: Letters::Sans, sky: None, grid: 1., part: None, lines: Lines::Standard }
    }
}

/// The presets, in the order in which they are shown. The first six are the schemes of before, with the same colors.
pub fn presets() -> Vec<Theme> {
    let old = |s: &Seed| Theme { id: s.id.into(), name: s.name.into(), note: s.note.into(), main: s.dark.rgb().hex(), tint: lch(0.25, s.gray.1, s.gray.0).rgb().hex(), contrast: if s.strong { 2. } else { 0. }, ..Theme::default() };
    let new = |id: &str, name: &str, note: &str, main: &str, second: Option<&str>, tint: &str| Theme { id: id.into(), name: name.into(), note: note.into(), main: main.into(), second: second.map(Into::into), tint: tint.into(), ..Theme::default() };
    let some = |s: &str| Some(s.to_string());
    let mut l: Vec<Theme> = SEEDS.iter().map(old).collect();
    let contrast = l.pop().expect("High contrast is the last");
    l.extend([
        Theme { level: -1., corner: 10., grid: 0.7, icons: 0.9, part: some("#A9B4C8"), ..new("midnight", "Midnight", "Real black, for OLED screens", "#C4D2FF", None, "#0E1320") },
        Theme { level: -0.5, contrast: 0.4, corner: 2., line: 1., letters: Letters::Narrow, part: some("#8C939B"), ..new("carbon", "Carbon", "Silver with a red needle", "#DADFE5", Some("#FF5A4A"), "#15171A") },
        Theme { level: -0.4, corner: 2., line: 1.5, grid: 1.7, sky: some("#43136B"), part: some("#CFC6F0"), lines: Lines::Vivid, ..new("neon", "Neon", "Magenta and cyan at night", "#FF4FC3", Some("#2BE3F2"), "#1C0B3A") },
        Theme { level: -0.8, corner: 0., rows: 0, grid: 1.3, letters: Letters::Mono, part: some("#79CFA0"), ..new("phosphor", "Phosphor", "Green letters on a glass tube", "#4BF59A", None, "#04170C") },
        Theme { level: 0.6, corner: 0., rows: 0, line: 2., icons: 1.25, grid: 1.3, letters: Letters::Narrow, part: some("#BAC3C9"), ..new("foundry", "Foundry", "Painted steel and safety amber", "#FFAA2B", None, "#2C3C48") },
        Theme { level: 0.1, corner: 12., sky: some("#8A3550"), part: some("#EBC2B0"), lines: Lines::Vivid, ..new("sunset", "Sunset", "Plum below, apricot above", "#FFB27A", Some("#FF7FA0"), "#331732") },
        Theme { level: 0.25, corner: 5., part: some("#D8C4A3"), sky: some("#4A3222"), ..new("walnut", "Walnut", "Dark wood and brass", "#E3B15C", None, "#3A2517") },
        Theme { light: true, level: -0.3, corner: 1., grid: 0.9, part: some("#C4B394"), ..new("paper", "Paper", "Ink on warm paper", "#A93226", Some("#1F4E79"), "#EADDC2") },
        Theme { light: true, level: 0.9, corner: 8., icons: 0.9, sky: some("#CBE4F6"), part: some("#A9C0D0"), ..new("arctic", "Arctic", "Ice and clear air", "#0A74A6", None, "#DCEBF7") },
        Theme { light: true, level: 0.5, corner: 16., rows: 2, sky: some("#FBDDE8"), part: some("#F0C4B4"), lines: Lines::Soft, ..new("sorbet", "Sorbet", "Soft, round and light", "#F2A0BC", Some("#6B54B5"), "#EEDFF6") },
    ]);
    l.push(contrast);
    l
}
pub fn preset(id: &str) -> Option<Theme> { presets().into_iter().find(|t| t.id == id) }

impl Theme {
    /// every value brought into what the screens can show
    pub fn sound(mut self) -> Theme {
        let n = |v: f64, lo: f64, hi: f64, or: f64| if v.is_finite() { v.clamp(lo, hi) } else { or };
        let color = |t: &str| Rgb::parse(t.trim()).map(Rgb::hex);
        let words = |t: &str, most: usize| t.chars().filter(|c| !c.is_control() && !"<>".contains(*c)).take(most).collect::<String>().trim().to_string();
        let usual = Theme::default();
        self.id = self.id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
        self.from = preset(&self.from).map_or(String::new(), |t| t.id);
        self.name = words(&self.name, 32);
        if self.name.is_empty() { self.name = usual.name; }
        self.note = words(&self.note, 80);
        self.main = color(&self.main).unwrap_or(usual.main);
        self.tint = color(&self.tint).unwrap_or(usual.tint);
        for c in [&mut self.second, &mut self.sky, &mut self.part] { *c = c.as_deref().and_then(color); }
        self.warmth = n(self.warmth, -1., 1., 0.);
        self.level = n(self.level, -1., 1., 0.);
        self.contrast = n(self.contrast, -1., 2., 0.);
        self.corner = n(self.corner, 0., 16., 3.);
        self.rows = self.rows.min(2);
        self.text = n(self.text, 0.9, 1.3, 1.);
        self.line = n(self.line, 1., 3., 1.);
        self.icons = n(self.icons, 0.7, 1.5, 1.);
        self.grid = n(self.grid, 0., 2., 1.);
        self
    }

    /// All colors of it. The six schemes of before come out as they were.
    pub fn colors(&self, dark: bool) -> Roles {
        let color = |t: &str| Rgb::parse(t).unwrap_or(Rgb(128, 128, 128)).lch();
        let plain = Theme { id: self.id.clone(), name: self.name.clone(), note: self.note.clone(), ..preset(&self.id).unwrap_or_default() };
        if let Some(seed) = SEEDS.iter().find(|s| s.id == self.id) { if *self == plain { return tuned(seed, dark, &Tune::default()) } }
        let (m, t) = (color(&self.main), color(&self.tint));
        // warm and cool are added to the tint, as light from a lamp would be
        let (a, b) = (t.c * t.h.to_radians().cos(), t.c * t.h.to_radians().sin());
        let (wa, wb) = { let (h, k) = if self.warmth >= 0. { (65_f64, 0.03) } else { (250_f64, 0.03) }; let c = self.warmth.abs() * k; (c * h.to_radians().cos(), c * h.to_radians().sin()) };
        let (a, b) = (a + wa, b + wb);
        let (gc, gh) = (a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.));
        let main = Lch { c: m.c.min(0.26), ..m };
        let seed = Seed { id: "own", name: "", note: "", gray: (gh, gc.min(0.085), (gc * 0.9).min(0.05)),
            dark: Lch { l: main.l.clamp(0.62, 0.95), ..main }, light: if main.l >= 0.78 { Lch { l: main.l.min(0.92), ..main } } else { Lch { l: main.l.clamp(0.36, 0.60), ..main } }, strong: self.contrast > 1.5 };
        let second = self.second.as_deref().map(color);
        tuned(&seed, dark, &Tune { level: self.level, contrast: self.contrast.min(1.), second, grid: self.grid, sky: self.sky.as_deref().map(color), part: self.part.as_deref().map(color), lines: self.lines })
    }

    /// Where a wish had to give way so that everything can be read. Empty: nothing was changed.
    pub fn notes(&self, dark: bool) -> Vec<&'static str> {
        let r = self.colors(dark);
        let l = |t: &str| Rgb::parse(t).map_or(0.5, |c| c.lch().l);
        let mut out = vec![];
        if (r.main.lch().l - l(&self.main)).abs() > 0.04 { out.push(if r.main.lch().l > l(&self.main) { "The main color is a little lighter than you chose, so that the words on it can be read." } else { "The main color is a little darker than you chose, so that the words on it can be read." }); }
        let marks = self.second.as_deref().unwrap_or(&self.main);
        if (r.signalInk.lch().l - l(marks)).abs() > 0.08 { out.push(if r.signalInk.lch().l > l(marks) { "Words in the color of the marks are lighter than it, so that they stand out from this ground." } else { "Words in the color of the marks are darker than it, so that they stand out from this ground." }); }
        if let Some(p) = &self.part { if (r.sceneModel.lch().l - l(p)).abs() > 0.04 { out.push("Parts are a little lighter or darker than you chose, so that they can be told from the plate."); } }
        out
    }

    /// for a file to keep or to give away
    pub fn write(&self) -> String {
        let mut v = serde_json::to_value(self).unwrap_or_default();
        v["oneslicer_look"] = json!(1);
        v["id"].take();
        v.as_object_mut().map(|o| o.retain(|_, v| !v.is_null()));
        serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
    }
}

/// A look out of a file somebody gave away. Only values that are known are taken from it, and all of them are checked.
pub fn read(text: &str) -> Result<Theme, &'static str> {
    if text.len() > 20_000 { return Err("This file is too large for a look.") }
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "This is not a look of OneSlicer.")?;
    match v["oneslicer_look"].as_u64() {
        Some(1) => {}
        Some(n) if n > 1 => return Err("This look was made with a newer OneSlicer."),
        _ => return Err("This is not a look of OneSlicer."),
    }
    let t: Theme = serde_json::from_value(v).map_err(|_| "Something in this look is not as it should be.")?;
    Ok(Theme { id: String::new(), ..t }.sound())
}

impl Theme {
    /// one value in a line, its name before it: what the screens of the app keep and change
    pub fn lines(&self) -> String {
        serde_json::to_value(self).ok().and_then(|v| v.as_object().cloned()).into_iter().flatten().map(|(k, v)| format!("{k}={}\n", match v { Value::String(t) => t, Value::Null => String::new(), v => v.to_string() })).collect()
    }
}
/// A slider of the builder: -1 and 1 are the ends, 0 is what the preset has that the look began as. To there, and back.
pub fn to_slide(v: f64, preset: f64) -> f64 { let v = v.clamp(-1., 1.); let s = if v < preset { (v - preset) / (preset + 1.).max(1e-6) } else if v > preset { (v - preset) / (1. - preset).max(1e-6) } else { 0. }; (s * 100.).round() / 100. }
pub fn from_slide(s: f64, preset: f64) -> f64 { let s = s.clamp(-1., 1.); let v = if s < 0. { preset + s * (preset + 1.) } else { preset + s * (1. - preset) }; (v * 1000.).round() / 1000. }

/// A look by its id, or by its lines.
pub fn from_lines(text: &str) -> Theme {
    if !text.contains('=') { return preset(text.trim()).unwrap_or_default() }
    let usual = serde_json::to_value(Theme::default()).unwrap_or_default();
    let mut v = usual.clone();
    for (k, t) in text.lines().filter_map(|l| l.split_once('=')) {
        let new = match &usual[k] { Value::Bool(_) => json!(t == "true"), Value::Number(_) => t.parse::<f64>().map_or(Value::Null, |n| if k == "rows" { json!(n.clamp(0., 9.) as u8) } else { json!(n) }), Value::String(_) => json!(t), Value::Null if ["second", "sky", "part"].contains(&k) => if t.is_empty() { Value::Null } else { json!(t) }, _ => continue };
        if !new.is_null() || usual[k].is_null() { v[k] = new; }
    }
    // one value that is none must not lose the others
    let odd = |v: &Value, k: &str, known: &[&str]| v[k].as_str().is_none_or(|t| !known.contains(&t));
    if odd(&v, "letters", &["sans", "narrow", "mono"]) { v["letters"] = json!("sans"); }
    if odd(&v, "lines", &["standard", "safe", "vivid", "soft"]) { v["lines"] = json!("standard"); }
    serde_json::from_value::<Theme>(v).unwrap_or_default().sound()
}
/// For the app: the colors in one line, the look in lines of its own, and what had to give way, with a line of "--" between them.
pub fn made(text: &str, dark: bool) -> String {
    let t = from_lines(text);
    let colors: Vec<String> = t.colors(dark).values().iter().map(|c| (c.argb() as i32).to_string()).collect();
    format!("{}\n--\n{}--\n{}", colors.join(" "), t.lines(), t.notes(dark).join("\n"))
}

/// The program in small, in the colors, corners and letters of a look: what it is like to work in, not a row of color dots.
pub fn picture(t: &Theme, w: f64, h: f64) -> Vec<Mark> {
    use crate::drawings::pieces::{circle, outline, rect, round};
    let mut o = vec![];
    let tint = |name: &'static str| Tint(name, 1.);
    let k = (w / 240.).min(h / 150.);
    let (line, r) = ((t.line * 0.8 * k).max(0.6), (t.corner * 0.62 * k).min(9. * k));
    let (bar, foot) = (17. * k, 0.);
    let side = (78. * k).max(w * 0.33);
    let x0 = w - side;
    let fill = |o: &mut Vec<Mark>, path: String, tint: Tint| o.push(Mark::Fill { path, tint });
    let edge = |o: &mut Vec<Mark>, path: String, tint: Tint, width: f64| o.push(Mark::Line { path, tint, width, dash: None });
    // letters that are all as wide as the widest take more room
    let size_of = k * if t.letters == Letters::Mono { 0.82 } else { 1. };
    let text = |o: &mut Vec<Mark>, x: f64, y: f64, at: f64, size: f64, s: &str, tint: Tint| o.push(Mark::Text { x, y, at, size: size * size_of, text: s.into(), tint });

    // the view: sky, plate with its grid, a part that is chosen
    fill(&mut o, rect(0., 0., w, h), tint("sceneGround"));
    if t.sky.is_some() { o.push(Mark::Shade { path: rect(0., bar, x0, h), from: tint("sceneSky"), to: tint("sceneGround"), at: [0., bar, 0., bar + (h - bar) * 0.75] }); }
    let (cx, cy) = (x0 * 0.5, h * 0.66);
    // from the plate to the picture: seen from the front left, from above
    let s = (x0 / 2.35).min(h * 0.62);
    let at = |x: f64, y: f64, z: f64| (cx + (x - y) * 0.86 * s * 0.5, cy + (x + y) * 0.42 * s * 0.5 - z * s * 0.5);
    let shape = |p: &[(f64, f64, f64)]| outline(&p.iter().flat_map(|q| { let a = at(q.0, q.1, q.2); [a.0, a.1] }).collect::<Vec<_>>());
    let mut view = vec![];
    fill(&mut view, shape(&[(-1.2, -1.2, 0.), (1.2, -1.2, 0.), (1.2, 1.2, 0.), (-1.2, 1.2, 0.)]), tint("scenePlate"));
    for (lines, name, wide) in [(vec![-0.9, -0.6, -0.3, 0.3, 0.6, 0.9], "sceneGrid", 0.6), (vec![0.], "sceneGridBold", 0.8)] {
        let mut p = String::new();
        for v in lines { for (a, b) in [((v, -1.2), (v, 1.2)), ((-1.2, v), (1.2, v))] { let (q, e) = (at(a.0, a.1, 0.), at(b.0, b.1, 0.)); p += &format!("M{:.2} {:.2}L{:.2} {:.2}", q.0, q.1, e.0, e.1); } }
        edge(&mut view, p, tint(name), wide * k.max(0.8));
    }
    edge(&mut view, shape(&[(-1.2, -1.2, 0.), (1.2, -1.2, 0.), (1.2, 1.2, 0.), (-1.2, 1.2, 0.)]), tint("sceneRim"), 0.9 * k);
    // an angle bracket: a foot and a back with a hole
    let (a, b, d, top, foot_h) = (-0.55, 0.55, -0.55, 1.05, 0.24);
    let (f1, back) = (0.55, d + 0.26);
    let whole = [(a, f1, 0.), (b, f1, 0.), (b, d, 0.), (b, d, top), (a, d, top), (a, back, top), (a, back, foot_h), (a, f1, foot_h)];
    for (p, shade) in [
        (vec![(a, f1, foot_h), (b, f1, foot_h), (b, back, foot_h), (a, back, foot_h)], 0.), (vec![(a, back, top), (b, back, top), (b, d, top), (a, d, top)], 0.),
        (vec![(a, back, foot_h), (b, back, foot_h), (b, back, top), (a, back, top)], 0.16), (vec![(a, f1, 0.), (b, f1, 0.), (b, f1, foot_h), (a, f1, foot_h)], 0.16),
        (vec![(b, f1, 0.), (b, d, 0.), (b, d, top), (b, back, top), (b, back, foot_h), (b, f1, foot_h)], 0.38),
    ] {
        fill(&mut view, shape(&p), tint("sceneModel"));
        if shade > 0. { fill(&mut view, shape(&p), Tint("black", shade)); }
    }
    let hole: Vec<(f64, f64, f64)> = (0..28).map(|i| { let g = i as f64 / 28. * 2. * std::f64::consts::PI; (0.2 * g.cos(), back, 0.68 + 0.2 * g.sin()) }).collect();
    fill(&mut view, shape(&hole), Tint("black", 0.55));
    edge(&mut view, shape(&whole), tint("sceneSelect"), 1.2 * k);
    o.push(Mark::Inside { path: rect(0., bar, x0, h), marks: view });

    // the strip at the top: the mark, two tabs, the main action
    fill(&mut o, rect(0., 0., w, bar), tint("frame"));
    fill(&mut o, circle(9. * k, bar / 2., 3.6 * k), tint("main"));
    fill(&mut o, circle(9. * k, bar / 2., 1.5 * k), tint("frame"));
    text(&mut o, 19. * k, bar / 2., 0., 7.4, "Prepare", tint("ink"));
    text(&mut o, 55. * k, bar / 2., 0., 7.4, "Preview", tint("ink2"));
    fill(&mut o, rect(18. * k, bar - 1.6 * k, 47. * k, bar), tint("signal"));
    fill(&mut o, rect(0., bar - 0.5, w, bar), tint("line"));

    // the panel with a card that is chosen, one that is not, a number and a switch
    fill(&mut o, rect(x0, bar, w, h - foot), tint("panel"));
    fill(&mut o, rect(x0, bar, x0 + 0.7, h), tint("line"));
    let (l, e) = (x0 + 7. * k, w - 7. * k);
    text(&mut o, l, bar + 9.5 * k, 0., 7.6, "Strength", tint("ink"));
    let rows = [0.9, 1., 1.12][t.rows.min(2) as usize];
    let (c0, ch) = (bar + 17. * k, 25. * k * rows);
    let cw = (e - l - 4. * k) / 2.;
    for (i, name) in ["Light", "Strong"].into_iter().enumerate() {
        let (x, on) = (l + i as f64 * (cw + 4. * k), i == 1);
        fill(&mut o, round(x, c0, cw, ch, r), tint(if on { "mainSoft" } else { "field" }));
        edge(&mut o, round(x + line / 2., c0 + line / 2., cw - line, ch - line, (r - line / 2.).max(0.)), tint(if on { "signal" } else { "line" }), if on { line * 1.4 } else { line });
        text(&mut o, x + 5. * k, c0 + ch - 6.5 * k * rows, 0., 6.8, name, tint("ink"));
        for j in 0..if on { 4 } else { 2 } { let y = c0 + (4. + j as f64 * 2.) * k * rows; fill(&mut o, rect(x + 5. * k, y, x + cw - 5. * k, y + 1. * k * rows), tint(if on { "ink" } else { "ink3" })); }
    }
    let y = c0 + ch + 5. * k;
    for (i, (name, value)) in [("Walls", "4"), ("Infill", "30 %")].into_iter().enumerate() {
        let (ry, rh) = (y + i as f64 * 15. * k * rows, 12. * k * rows);
        text(&mut o, l, ry + rh / 2., 0., 6.8, name, tint("ink2"));
        let fw = (e - l) * 0.46;
        fill(&mut o, round(e - fw, ry, fw, rh, r.min(rh / 2.)), tint("field"));
        edge(&mut o, round(e - fw + line / 2., ry + line / 2., fw - line, rh - line, (r - line / 2.).max(0.).min(rh / 2.)), tint("edge"), line);
        text(&mut o, e - 4. * k, ry + rh / 2., 1., 6.8, value, tint(if i == 1 { "signalInk" } else { "ink" }));
    }
    let bh = 15. * k * rows;
    fill(&mut o, round(l, h - bh - 6. * k, e - l, bh, r.min(bh / 2.)), tint("main"));
    text(&mut o, (l + e) / 2., h - 6. * k - bh / 2., 0.5, 7.4, "Slice plate", tint("onMain"));
    o
}

/// The small picture as SVG in the colors of its own look. `name`: for what is cut off in it, used once on a page. The letters are the style sheet's:
/// class "narrow" or "mono" where the look wants them.
pub fn svg(t: &Theme, dark: bool, w: f64, h: f64, name: &str) -> String {
    use std::fmt::Write;
    fn marks(l: &[Mark], r: &Roles, name: &str, n: &mut usize, o: &mut String) {
        let hue = |t: &Tint| if t.0 == "black" { Rgb(0, 0, 0) } else { r.get(t.0).unwrap_or(Rgb(128, 128, 128)) }.hex();
        for m in l {
            let _ = match m {
                Mark::Fill { path, tint } => write!(o, r#"<path fill="{}" fill-opacity="{}" d="{path}"/>"#, hue(tint), tint.1),
                Mark::Line { path, tint, width, .. } => write!(o, r#"<path fill="none" stroke="{}" stroke-width="{width:.2}" d="{path}"/>"#, hue(tint)),
                Mark::Text { x, y, at, size, text, tint } => write!(o, r#"<text x="{x:.1}" y="{:.1}" font-size="{size:.1}" text-anchor="{}" fill="{}">{text}</text>"#, y + size * 0.35, ["start", "middle", "end"][((at * 2.) as usize).min(2)], hue(tint)),
                Mark::Shade { path, from, to, at } => { *n += 1; write!(o, r##"<linearGradient id="{name}-{n}" gradientUnits="userSpaceOnUse" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient><path fill="url(#{name}-{n})" d="{path}"/>"##, at[0], at[1], at[2], at[3], hue(from), hue(to)) }
                Mark::Inside { path, marks: inner } => { *n += 1; let _ = write!(o, r##"<clipPath id="{name}-{n}"><path d="{path}"/></clipPath><g clip-path="url(#{name}-{n})">"##); marks(inner, r, name, n, o); o.write_str("</g>") }
            };
        }
    }
    let mut o = format!(r#"<svg class="small {}" viewBox="0 0 {w} {h}" aria-hidden="true" focusable="false">"#, match t.letters { Letters::Sans => "", Letters::Narrow => "narrow", Letters::Mono => "mono" });
    marks(&picture(t, w, h), &t.colors(dark), name, &mut 0, &mut o);
    o + "</svg>"
}

/// What the screens ask for. {"op": "list"}: the presets; "make": {theme, dark}: colors and all the rest of it, and what had to give way;
/// "picture": {theme, w, h}; "read": {text}; "write": {theme}; "sound": {theme}.
pub fn ask(q: &Value) -> Value {
    let theme = || match &q["theme"] { Value::String(id) => preset(id).unwrap_or_default(), v => serde_json::from_value::<Theme>(v.clone()).unwrap_or_default().sound() };
    match q["op"].as_str().unwrap_or("") {
        "list" => json!(presets()),
        "make" => { let (t, dark) = (theme(), q["dark"] != false); json!({"theme": t, "colors": t.colors(dark).values().iter().map(|c| c.argb() as i32).collect::<Vec<_>>(), "notes": t.notes(dark)}) }
        "picture" => json!(told(&picture(&theme(), q["w"].as_f64().unwrap_or(240.), q["h"].as_f64().unwrap_or(150.)))),
        "read" => read(q["text"].as_str().unwrap_or("")).map_or_else(|e| json!({"error": e}), |t| json!(t)),
        "write" => json!(theme().write()),
        "sound" => json!(theme()),
        _ => json!({"error": "unknown"}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::worst_contrast;
    use crate::scheme::{build, problems};

    #[test]
    fn the_schemes_of_before_are_as_they_were() {
        for s in SEEDS { let t = preset(s.id).unwrap(); for dark in [true, false] { assert_eq!(t.colors(dark), build(s, dark), "{} {dark}", s.id); } }
    }

    #[test]
    fn every_preset_can_be_read_and_none_looks_like_another() {
        let all = presets();
        assert_eq!(all.len(), 16);
        for t in &all {
            assert_eq!(t.clone().sound(), *t, "{}", t.id);
            for dark in [true, false] { let p = problems(&t.colors(dark), t.contrast > 1.5); assert!(p.is_empty(), "{} dark {dark}:\n{}", t.name, p.join("\n")); }
            let words: Vec<&str> = t.note.split_whitespace().collect();
            assert!((2..=7).contains(&words.len()), "{}", t.note);
        }
        // side by side as they are meant: the ground, the panel, the main color and the marks together
        let apart = |a: Rgb, b: Rgb| { let v = |x: Lch| (x.l, x.c * x.h.to_radians().cos(), x.c * x.h.to_radians().sin()); let ((l, p, q), (m, r, s)) = (v(a.lch()), v(b.lch())); ((l - m).powi(2) + (p - r).powi(2) + (q - s).powi(2)).sqrt() * 100. };
        for (i, a) in all.iter().enumerate() { for b in &all[..i] {
            let (x, y) = (a.colors(!a.light), b.colors(!b.light));
            let d = apart(x.ground, y.ground) + apart(x.panel, y.panel) + apart(x.main, y.main) + apart(x.signal, y.signal) * 0.5;
            assert!(d > 12., "{} and {}: {d:.1}", a.name, b.name);
        } }
    }

    /// Nothing anybody can choose makes the program unreadable.
    #[test]
    fn any_look_can_be_read() {
        let colors = ["#000000", "#FFFFFF", "#808080", "#FF0000", "#00FF00", "#0000FF", "#FFFF00", "#00FFFF", "#FF00FF", "#7A4A00", "#123456", "#F4D9E8"];
        let mut n = 0;
        for (i, main) in colors.iter().enumerate() { for (j, tint) in colors.iter().enumerate() { for level in [-1., -0.5, 0., 0.6, 1.] { for contrast in [-1., 0., 1., 2.] {
            let at = |k: usize| colors[(i * 5 + j * 7 + k + n) % colors.len()].to_string();
            let t = Theme { main: main.to_string(), tint: tint.to_string(), second: (n % 3 > 0).then(|| at(1)), sky: (n % 2 > 0).then(|| at(2)), part: (n % 5 > 1).then(|| at(3)), level, contrast, warmth: [-1., 0., 0.4, 1.][n % 4], grid: [0., 1., 2.][n % 3], lines: [Lines::Standard, Lines::Safe, Lines::Vivid, Lines::Soft][n % 4], ..Theme::default() }.sound();
            for dark in [true, false] { let p = problems(&t.colors(dark), contrast > 1.5); assert!(p.is_empty(), "{t:?} dark {dark}:\n{}", p.join("\n")); }
            n += 1;
        } } } }
        assert_eq!(n, 12 * 12 * 5 * 4);
    }

    #[test]
    fn the_middle_of_a_slider_is_the_preset() {
        for p in [-1., -0.8, -0.3, 0., 0.25, 0.9, 1.] {
            assert_eq!((to_slide(p, p), from_slide(0., p)), (0., p));
            assert_eq!((from_slide(-1., p), from_slide(1., p)), (-1., 1.));
            for s in [-1., -0.5, 0.3, 1.] { let v = from_slide(s, p); if v != p { assert!((to_slide(v, p) - s).abs() < 0.03, "{p} {s} {v}"); } }
        }
    }

    #[test]
    fn what_had_to_give_way_is_said() {
        assert!(Theme::default().notes(true).is_empty());
        let t = Theme { main: "#000080".into(), ..Theme::default() };
        assert!(t.notes(true).iter().any(|n| n.contains("lighter")), "{:?}", t.notes(true));
        for p in presets() { assert!(p.notes(!p.light).len() <= 1, "{}: {:?}", p.name, p.notes(!p.light)); }
    }

    #[test]
    fn a_look_goes_into_a_file_and_comes_back() {
        for t in presets() { let back = read(&t.write()).unwrap(); assert_eq!(Theme { id: t.id.clone(), ..back }, t); }
        for (bad, says) in [("", "not a look"), ("[]", "not a look"), ("{\"a\":1}", "not a look"), ("{\"oneslicer_look\":7}", "newer"), ("{\"oneslicer_look\":1,\"main\":5}", "Something")] { assert!(read(bad).unwrap_err().contains(says), "{bad}"); }
        assert!(read(&format!("{{\"oneslicer_look\":1,\"name\":\"{}\"}}", "x".repeat(30_000))).is_err());
        // numbers nobody can show, names that are none
        let t = read(r##"{"oneslicer_look":1,"name":" <b>A\u0007 very long name that goes on and on and on</b>","corner":1e9,"text":-4,"rows":200,"main":"red","sky":"#12","line":null,"more":{"x":1}}"##);
        let t = t.or_else(|_| read(r##"{"oneslicer_look":1,"name":" <b>A\u0007 very long name that goes on and on and on</b>","corner":1e9,"text":-4,"rows":200,"main":"red","sky":"#12","more":{"x":1}}"##)).unwrap();
        assert_eq!((t.corner, t.text, t.rows, t.main.as_str(), t.sky.clone()), (16., 0.9, 2, "#FFD606", None));
        assert!(t.name.chars().count() <= 32 && !t.name.contains('<'), "{}", t.name);
    }

    #[test]
    fn the_app_keeps_a_look_in_lines() {
        for t in presets() { assert_eq!(from_lines(&t.lines()), t); assert_eq!(from_lines(&t.id), t); }
        let t = from_lines("name=Mine\nmain=#00FF88\ncorner=abc\nletters=comic\nrows=7\nnonsense=1\nsky=\nlight=true\n");
        assert_eq!((t.name.as_str(), t.main.as_str(), t.corner, t.letters, t.rows, t.sky.clone(), t.light), ("Mine", "#00FF88", 3., Letters::Sans, 2, None, true));
        let m = made("neon", true);
        let parts: Vec<&str> = m.split("--\n").collect();
        assert_eq!((parts.len(), parts[0].split_whitespace().count()), (3, Roles::NAMES.len()));
    }

    #[test]
    fn the_small_picture_is_sound() {
        for t in presets() { for (w, h) in [(240., 150.), (160., 100.), (420., 260.)] { let p = told(&picture(&t, w, h)); assert!(p.len() > 2000 && !p.contains("NaN"), "{}", t.id); } }
    }

    /// Line colors for eyes that see no red, no green or no blue (Machado, Oliveira and Fernandes 2009, full strength): every pair, not only neighbors.
    #[test]
    fn the_safe_lines_stay_apart_for_every_eye() {
        let m = [[[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]], [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]], [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]]];
        let see = |c: Rgb, m: [[f64; 3]; 3]| { let l = c.linear(); let f = |r: [f64; 3]| crate::color::to_srgb((r[0] * l[0] + r[1] * l[1] + r[2] * l[2]).clamp(0., 1.)); Rgb(f(m[0]), f(m[1]), f(m[2])) };
        let apart = |a: Rgb, b: Rgb| { let v = |x: Lch| (x.l, x.c * x.h.to_radians().cos(), x.c * x.h.to_radians().sin()); let ((l, p, q), (m, r, s)) = (v(a.lch()), v(b.lch())); ((l - m).powi(2) + (p - r).powi(2) + (q - s).powi(2)).sqrt() * 100. };
        for dark in [true, false] {
            let r = Theme { lines: Lines::Safe, ..Theme::default() }.colors(dark);
            let c = [r.pathOuter, r.pathInner, r.pathSolid, r.pathInfill, r.pathBridge, r.pathSupport];
            for i in 0..6 { assert!(worst_contrast(c[i], &[r.panel]) >= 3.); for j in 0..i { for m in m { let d = apart(see(c[i], m), see(c[j], m)); assert!(d >= 15., "dark {dark}: {} and {}: {d:.1}", c[i].hex(), c[j].hex()); } } }
        }
    }
}
