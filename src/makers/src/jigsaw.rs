//! A jigsaw puzzle from a picture: flat pieces with knobs, printed already put together, and what is dark in the picture raised on them in a second
//! color.
use crate::{Ask, Made, Part, Result, Say, field::{Field, Rings, turned_over}, form::{Field as Choose, Kind}, go_on, press::{LEVEL, SOFT, body, laid, missing, net, places}, stack::Piece, tone::{INVERT, Tone}};
use solidkit::{Vec2, rng::Rng, vec2};

const COLORS: Kind = Kind::Choice(&[("change", "Changing at heights"), ("parts", "Several materials")]);
pub static JIGSAW: [Choose; 11] = [
    LEVEL, INVERT, SOFT,
    Choose::new("Size", "width", "Width", Kind::Size(50.0, 250.0), "150").note("The height follows from the picture"),
    Choose::new("Pieces", "across", "Pieces across", Kind::Count(2, 10), "5").note("As many down as the picture needs"),
    Choose::new("Pieces", "cut", "Another cut", Kind::Count(1, 99), "1").note("Other knobs at the same size"),
    Choose::new("Pieces", "gap", "Play between the pieces", Kind::Size(0.2, 0.8), "0.3").more(),
    Choose::new("Size", "thick", "Thickness", Kind::Size(1.2, 8.0), "3").more(),
    Choose::new("Size", "up", "Height of the picture", Kind::Size(0.4, 2.0), "0.8").more(),
    Choose::new("Colors", "colors", "Colors by", COLORS, "change").note("One nozzle: the print pauses for the other filament"),
    Choose::new("Tray", "tray", "A tray to put it in", Kind::Switch, "off"),
];
const LIGHT: [u8; 3] = [235, 232, 224];
const DARK: [u8; 3] = [32, 33, 36];

/// One side with a knob, from (0, 0) to (1, 0), the knob to the top: five curves, each with its two handles and its end.
const KNOB: [[(f64, f64); 3]; 5] = [
    [(0.2, 0.0), (0.45, -0.02), (0.42, 0.07)],
    [(0.39, 0.13), (0.3, 0.12), (0.31, 0.18)],
    [(0.32, 0.27), (0.68, 0.27), (0.69, 0.18)],
    [(0.7, 0.12), (0.61, 0.13), (0.58, 0.07)],
    [(0.55, -0.02), (0.8, 0.0), (1.0, 0.0)],
];

/// A cut side from `a` to `b` whose knob goes to `out` by so much of `size`: the points without the last.
fn side(a: Vec2, b: Vec2, out: Vec2, size: f64, shift: f64) -> Vec<Vec2> {
    let (mut from, mut points) = ((0.0, 0.0), Vec::new());
    for [c1, c2, to] in KNOB {
        for k in 0..8 {
            let t = f64::from(k) / 8.0;
            let u = 1.0 - t;
            let at = |p: f64, q: f64, r: f64, s: f64| u * u * u * p + 3.0 * u * u * t * q + 3.0 * u * t * t * r + t * t * t * s;
            let (x, y) = (at(from.0, c1.0, c2.0, to.0), at(from.1, c1.1, c2.1, to.1));
            // the knob sits a little to one side of the middle
            let x = x + shift * (x * (1.0 - x) * 4.0);
            points.push(a + (b - a) * x + out * (y * size));
        }
        from = to;
    }
    points
}

/// The outlines of all pieces, counter-clockwise, of a puzzle of this size around the middle.
fn cut(size: Vec2, across: usize, down: usize, seed: u64) -> Vec<Vec<Vec2>> {
    let cell = vec2(size.x / across as f64, size.y / down as f64);
    let small = cell.x.min(cell.y);
    let corner = |i: usize, j: usize| vec2(i as f64 * cell.x - size.x / 2.0, j as f64 * cell.y - size.y / 2.0);
    let mut dice = Rng::new(seed);
    // each inner side once, from its left or lower end, so that both pieces have the very same points
    let mut made = |a: Vec2, b: Vec2, normal: Vec2| {
        let way = if dice.below(2) == 0 { 1.0 } else { -1.0 };
        let shift = (dice.below(13) as f64 - 6.0) / 100.0;
        let mut s = side(a, b, normal * way, small, shift);
        s.push(b);
        s
    };
    let level: Vec<Vec<Vec<Vec2>>> = (0..=down).map(|j| (0..across).map(|i| {
        let (a, b) = (corner(i, j), corner(i + 1, j));
        if j == 0 || j == down { vec![a, b] } else { made(a, b, vec2(0.0, 1.0)) }
    }).collect()).collect();
    let upright: Vec<Vec<Vec<Vec2>>> = (0..=across).map(|i| (0..down).map(|j| {
        let (a, b) = (corner(i, j), corner(i, j + 1));
        if i == 0 || i == across { vec![a, b] } else { made(a, b, vec2(1.0, 0.0)) }
    }).collect()).collect();
    (0..down).flat_map(|j| (0..across).map(move |i| (i, j))).map(|(i, j)| {
        let mut p: Vec<Vec2> = Vec::new();
        let mut add = |s: &[Vec2], back: bool| {
            if back { p.extend(s.iter().rev().take(s.len() - 1)) } else { p.extend(&s[..s.len() - 1]) }
        };
        add(&level[j][i], false);
        add(&upright[i + 1][j], false);
        add(&level[j + 1][i], true);
        add(&upright[i][j], true);
        p
    }).collect()
}

/// Every place of the net that lies in a piece, with how far it is from its outline less half the play; the others are outside.
fn pieces_on(net: &Field, outlines: &[Vec<Vec2>], gap: f64, job: &solidkit::Job) -> Result<Field> {
    let mut v = vec![-1.0f32; net.w * net.h];
    for p in outlines {
        go_on(job)?;
        let (low, high) = p.iter().fold((p[0], p[0]), |(l, h), q| (vec2(l.x.min(q.x), l.y.min(q.y)), vec2(h.x.max(q.x), h.y.max(q.y))));
        let index = |x: f64, from: f64, all: usize| (((x - from) / net.step).max(0.0) as usize).min(all - 1);
        for j in index(low.y - 1.0, net.at.y, net.h)..=index(high.y + 1.0, net.at.y, net.h) {
            for i in index(low.x - 1.0, net.at.x, net.w)..=index(high.x + 1.0, net.at.x, net.w) {
                let q = net.place(i, j);
                let (mut near, mut inside) = (f64::MAX, false);
                let mut a = p[p.len() - 1];
                for &b in p {
                    let d = b - a;
                    let t = ((q - a).dot(d) / d.dot(d).max(1e-12)).clamp(0.0, 1.0);
                    near = near.min((q - a - d * t).length());
                    if (a.y > q.y) != (b.y > q.y) && q.x < a.x + d.x * (q.y - a.y) / d.y { inside = !inside }
                    a = b;
                }
                let far = (if inside { near } else { -near } - gap / 2.0).clamp(-1.0, 1.0) as f32;
                let at = j * net.w + i;
                v[at] = v[at].max(far);
            }
        }
    }
    Ok(net.with(v))
}

pub fn jigsaw(a: &Ask) -> Result<Made> {
    let v = a.values;
    let p = a.picture.ok_or_else(missing)?;
    let level = (v.number("level") / 100.0) as f32;
    let tone = Tone::of(a);
    let (net, size) = net(&tone, p, v.number("width"), 12.0, a.printer.nozzle)?;
    let across = v.number("across") as usize;
    let down = ((size.y / (size.x / across as f64)).round() as usize).clamp(1, 16);
    if size.x / (across as f64) < 14.0 || size.y / (down as f64) < 14.0 { return Err(Say::new("The pieces get too small. Take fewer of them, or make it wider.")) }
    let (w, h) = places(&net, size);
    let light = tone.light(p, w, h);
    go_on(a.job)?;
    let dark = laid(&net, w, h, -0.5, |i, j| (level - light.at(i, j)).clamp(-0.5, 0.5)).softened(v.number("soft")).without_specks((2.0 * a.printer.nozzle).powi(2)).depth();
    go_on(a.job)?;
    // the net has to tell two pieces apart
    let gap = v.number("gap").max(net.step * 1.6);
    let pieces = pieces_on(&net, &cut(size, across, down, v.number("cut") as u64), gap, a.job)?;
    let face = dark.and(&pieces.grown(-0.3));
    let (thick, up) = (v.number("thick"), v.number("up"));
    let parts = v.text("colors") == "parts";
    let none = face.shapes() == 0;
    let raised = |by: f64| Piece { rings: face.rings(by), top: thick + up, ..Default::default() };
    let flat = |by: f64| Piece { rings: pieces.rings(by), top: thick, ..Default::default() };
    let mut made = Made::default();
    if none { return Err(Say::new("Nothing in the picture is dark enough. Move the slider, or swap light and dark.")) }
    if parts {
        made.parts.push(Part { name: "Pieces".into(), mesh: body(0.0, |by| vec![flat(by)])?, color: Some(LIGHT), ..Default::default() });
        go_on(a.job)?;
        made.parts.push(Part { name: "Picture".into(), mesh: body(thick, |by| vec![raised(by)])?, color: Some(DARK), ..Default::default() });
    } else {
        made.parts.push(Part { name: "Puzzle".into(), mesh: body(0.0, |by| vec![flat(by), raised(by)])?, ..Default::default() });
        made.changes = vec![(thick, DARK)];
    }
    if v.on("tray") {
        go_on(a.job)?;
        let (play, rim) = (0.4, 5.0);
        let rectangle = |x: f64, y: f64| -> Vec<Vec2> { vec![vec2(-x, -y), vec2(x, -y), vec2(x, y), vec2(-x, y)] };
        let inside = vec![rectangle(size.x / 2.0 + play, size.y / 2.0 + play)];
        let around: Rings = vec![rectangle(size.x / 2.0 + play + rim, size.y / 2.0 + play + rim)];
        let frame = [around.clone(), turned_over(&inside)].concat();
        let mesh = body(0.0, |_| vec![Piece { rings: around.clone(), top: 1.2, ..Default::default() }, Piece { rings: frame.clone(), top: 1.2 + thick, ..Default::default() }])?;
        made.parts.push(Part { name: "Tray".into(), mesh: mesh.moved([size.x + rim + 10.0, 0.0, 0.0]), color: parts.then_some(LIGHT), ..Default::default() });
    }
    made.notes.push(Say::new("%1% pieces. They print already put together: break them apart gently.").with(across * down));
    Ok(made)
}
