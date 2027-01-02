//! The infill of one layer as the engine lays it, in mm: worked out from the pattern and the amount, with the engine's own formulas
//! (src/libslic3r/Fill). Every drawing of infill is a piece cut from this, so a pattern looks the same in Easy, in Pro, in Compare and on the page.
//! The center of the pattern is 0, 0. Lines are not cut here; `below` is the layer under it where that one runs differently.
use std::f64::consts::{PI, SQRT_2};

/// how wide a line is laid, and how far apart two lines are that touch each other (`Flow::spacing` of 0.45 mm at 0.2 mm)
pub const WIDTH: f64 = 0.45;
pub const STEP: f64 = WIDTH - 0.2 * (1. - PI / 4.);
/// the usual direction of the infill; down is the second axis here, so turning goes the other way round than on the plate
const TURNED: f64 = -45.;

pub type Line = Vec<[f64; 2]>;
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Layer {
    pub lines: Vec<Line>,
    pub below: Vec<Line>,
}

/// (the engine's name, the name to read)
pub const PATTERNS: [(&str, &str); 29] = [
    ("grid", "Grid"), ("gyroid", "Gyroid"), ("line", "Line"), ("tri-hexagon", "Tri-hexagon"), ("honeycomb", "Honeycomb"), ("cubic", "Cubic"), ("lightning", "Lightning"), ("triangles", "Triangles"),
    ("rectilinear", "Rectilinear"), ("alignedrectilinear", "Aligned Rectilinear"), ("zigzag", "Zig Zag"), ("crosszag", "Cross Zag"), ("lockedzag", "Locked Zag"), ("crosshatch", "Cross Hatch"),
    ("adaptivecubic", "Adaptive Cubic"), ("quartercubic", "Quarter Cubic"), ("supportcubic", "Support Cubic"), ("3dhoneycomb", "3D Honeycomb"), ("lateral-honeycomb", "Lateral Honeycomb"), ("lateral-lattice", "Lateral Lattice"),
    ("tpmsd", "TPMS-D"), ("tpmsfk", "TPMS-FK"), ("concentric", "Concentric"), ("spiralinset", "Spiral Inset"), ("hilbertcurve", "Hilbert Curve"), ("archimedeanchords", "Archimedean Chords"), ("octagramspiral", "Octagram Spiral"),
    ("monotonic", "Monotonic"), ("monotonicline", "Monotonic line"),
];

/// which one it is, for a drawing; the first when the engine has one that is not known here
pub fn index(pattern: &str) -> usize { PATTERNS.iter().position(|p| p.0 == pattern).unwrap_or(0) }

/// A layer of `pattern` with `percent` of the inside filled, for everything within `half` of the center. `room`: where the inner walls are (left,
/// top, right, bottom), for the patterns that follow them. An unknown name is drawn as lines.
pub fn layer(pattern: &str, percent: f64, half: [f64; 2], room: [f64; 4]) -> Layer {
    let d = percent / 100.;
    let half = half.map(|v| if v.is_finite() { v.clamp(0., 200.) } else { 0. });
    if !(d > 0.004) || half[0] <= 0. || half[1] <= 0. { return Layer::default() }
    let d = d.min(1.);
    // all of it filled: the engine lays closed layers then, whatever the pattern
    let pattern = if d > 0.999 { "rectilinear" } else { pattern };
    // how far apart the lines would be if they all ran one way
    let u = STEP / d;
    let turned = |list: &[(f64, f64, f64)]| -> Vec<Line> { list.iter().flat_map(|&(angle, gap, shift)| rows(TURNED - angle, gap, shift, half)).collect() };
    let one = |lines: Vec<Line>| Layer { lines, below: vec![] };
    match pattern {
        "grid" => one(turned(&[(0., 2. * u, 0.), (90., 2. * u, 0.)])),
        "triangles" => one(turned(&[(0., 3. * u, 0.), (60., 3. * u, 0.), (120., 3. * u, 0.)])),
        "tri-hexagon" => one(turned(&[(0., 3. * u, 0.), (60., 3. * u, 0.), (120., 3. * u, 1.5 * u)])),
        "cubic" => one(turned(&cubic(3. * u))),
        // the cells are halved near the walls: everywhere the large ones, the lines between them only there
        "adaptivecubic" | "supportcubic" => {
            let (wide, deep) = (6. * u, 4.5 * u);
            let all = |between: f64| cubic(wide).into_iter().flat_map(move |(a, g, s)| rows(-a, g, s * 0.3 + between * g, half));
            let mut lines: Vec<Line> = all(0.).collect();
            for l in all(0.5) { lines.extend(near(&l, room, deep)); }
            one(lines)
        }
        "quartercubic" => { let (a, b) = (0.5 * u, 1.5 * u); one(turned(&[(0., 4. * u, a), (0., 4. * u, -a), (90., 4. * u, b), (90., 4. * u, -b)])) }
        "honeycomb" => Layer { lines: honeycomb(u, 90. - TURNED, half), below: vec![] },
        "3dhoneycomb" => one(turn(octahedrons(STEP * if d > 0.42 { 1.1 } else { (SQRT_2 + 1.) / 2. } / d, reach(half)), TURNED)),
        "crosshatch" => one(turn(crosshatch(u * if d < 0.999 { 1.08 } else { 1. }, reach(half)), TURNED)),
        "lateral-lattice" => one(turned(&[(90., 2. * u, 0.35 * u), (90., 2. * u, -0.35 * u)])),
        "lateral-honeycomb" => one(turned(&[(90., 4. / 3. * u, 0.)])),
        "gyroid" => { let (k, z) = (d * 2.44 / STEP, 3.6_f64); let (zs, zc) = z.sin_cos(); one(surface(k, half, |x, y| x.0 * y.1 + y.0 * zc + zs * x.1)) }
        "tpmsd" => { let (k, z) = (d * 2.1 / STEP, 3.1_f64); let (zs, zc) = z.sin_cos(); one(surface(k, half, |x, y| x.0 * y.0 * zs - x.1 * y.1 * zc)) }
        "tpmsfk" => {
            let (k, z) = (2. * PI / (4.18 * STEP / d.min(0.9)), 2.2_f64);
            let (zs, zc) = z.sin_cos();
            let double = |v: (f64, f64)| v.1 * v.1 - v.0 * v.0;
            one(surface(k, half, |x, y| double(x) * y.0 * zc + double(y) * zs * x.1 + double((zs, zc)) * x.0 * y.1))
        }
        "concentric" | "spiralinset" => one(rings(u, room, pattern == "spiralinset")),
        "hilbertcurve" => one(turn(hilbert(u, reach(half)), TURNED)),
        "archimedeanchords" => one(vec![spiral(u, half[0].hypot(half[1]))]),
        "octagramspiral" => one(vec![octagram(u, half[0].hypot(half[1]))]),
        "lightning" => one(branches(u, room)),
        "alignedrectilinear" => one(turned(&[(0., u, u / 2.)])),
        // every second layer runs across
        _ => Layer { lines: turned(&[(0., u, u / 2.)]), below: turned(&[(90., u, u / 2.)]) },
    }
}

fn reach(half: [f64; 2]) -> [f64; 2] { let r = half[0].hypot(half[1]); [r, r] }
fn cubic(gap: f64) -> [(f64, f64, f64); 3] { let s = gap / 6.; [(0., gap, s), (60., gap, -s), (120., gap, s)] }
fn turn(lines: Vec<Line>, degrees: f64) -> Vec<Line> {
    let (s, c) = degrees.to_radians().sin_cos();
    lines.into_iter().map(|l| l.into_iter().map(|[x, y]| [x * c - y * s, x * s + y * c]).collect()).collect()
}
/// whole numbers from a to b, never more than a picture can show
fn whole(a: f64, b: f64) -> std::ops::RangeInclusive<i64> { let (a, b) = (a.ceil().max(-4000.), b.floor().min(4000.)); a as i64..=b as i64 }

/// parallel lines, `gap` apart, one of them `shift` beside the center
fn rows(degrees: f64, gap: f64, shift: f64, half: [f64; 2]) -> Vec<Line> {
    let (s, c) = degrees.to_radians().sin_cos();
    // how far the corners are from the line through the center, and from the one across it
    let (wide, long) = (half[0] * s.abs() + half[1] * c.abs(), half[0] * c.abs() + half[1] * s.abs());
    whole((-wide - shift) / gap, (wide - shift) / gap).map(|k| { let o = shift + k as f64 * gap; vec![[-s * o - c * long, c * o - s * long], [-s * o + c * long, c * o + s * long]] }).collect()
}

/// the pieces of a line within `deep` of the walls
fn near(l: &Line, [x0, y0, x1, y1]: [f64; 4], deep: f64) -> Vec<Line> {
    let (a, b) = (l[0], l[1]);
    let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    // where it is inside of the light middle
    let (mut from, mut to) = (0_f64, 1_f64);
    for i in 0..2 {
        let (lo, hi, v) = ([x0, y0][i] + deep, [x1, y1][i] - deep, b[i] - a[i]);
        if lo >= hi { return vec![l.clone()] }
        if v.abs() < 1e-9 { if a[i] < lo || a[i] > hi { return vec![l.clone()] } continue }
        let (p, q) = ((lo - a[i]) / v, (hi - a[i]) / v);
        from = from.max(p.min(q));
        to = to.min(p.max(q));
    }
    if from >= to { return vec![l.clone()] }
    [(0., from), (to, 1.)].into_iter().filter(|(p, q)| q - p > 1e-6).map(|(p, q)| vec![at(p), at(q)]).collect()
}

/// `FillHoneycomb`: each line goes around half of a row of cells, so the sides between two cells are printed twice
fn honeycomb(u: f64, degrees: f64, half: [f64; 2]) -> Vec<Line> {
    let (side, short, off) = (u / (3f64.sqrt() / 2.), u / 3f64.sqrt(), STEP / 2.);
    let [r, _] = reach(half);
    let (high, oy) = (2. * (side + short), off / 3f64.sqrt());
    let mut out = vec![];
    for i in whole(-r / u - 1., r / u + 1.) {
        let (x, even) = (i as f64 * u, i.rem_euclid(2) == 0);
        let (a, b) = if even { (x + off, x + u - off) } else { (x + u - off, x + off) };
        let mut l = vec![];
        for j in whole(-r / high - 1., r / high + 1.) {
            let y = j as f64 * high;
            for p in [[b, y + oy], [a, y + short - oy], [a, y + short + side + oy], [b, y + short + side + short - oy]] { l.push(p); }
        }
        out.push(l);
    }
    turn(out, degrees)
}

/// `Fill3DHoneycomb`: cuts through a stack of octahedrons. Every second line leans the other way.
fn octahedrons(grid: f64, [r, _]: [f64; 2]) -> Vec<Line> {
    let out = grid * 0.19;   // between its two ends, a straight line and squares that touch
    whole(-r / grid - 1., r / grid + 1.).map(|i| {
        let side = if i.rem_euclid(2) == 0 { 1. } else { -1. };
        whole(-r / grid - 1., r / grid + 1.).flat_map(|j| { let (y, s) = (j as f64 * grid, if j.rem_euclid(2) == 0 { side } else { -side }); let x = i as f64 * grid; [[x + s * out, y + out], [x + s * out, y + grid - out]] }).collect()
    }).collect()
}

/// `FillCrossHatch`: straight layers, then some in which the lines step over into the other direction. This is one of those.
fn crosshatch(gap: f64, [r, _]: [f64; 2]) -> Vec<Line> {
    let (long, off) = (gap * 2., 0.55 / 8. * gap * 2.);
    whole(-r / gap - 1., r / gap + 1.).map(|i| {
        let y = i as f64 * gap;
        let from = if i.rem_euclid(2) == 0 { 0. } else { -gap };
        whole(-r / long - 1., r / long + 1.).flat_map(|j| { let x = from + j as f64 * long; [[x + 0.25 * long - off, y + off], [x + 0.25 * long + off, y + off], [x + 0.75 * long - off, y - off], [x + 0.75 * long + off, y - off]] }).collect()
    }).collect()
}

/// rings along the walls, or one line that goes round and inwards
fn rings(u: f64, [x0, y0, x1, y1]: [f64; 4], spiral: bool) -> Vec<Line> {
    let most = ((x1 - x0).min(y1 - y0) / 2. / u - 0.5).clamp(0., 300.);
    let (mut out, mut way) = (vec![], vec![]);
    for k in 0..=most as i64 {
        let o = (k as f64 + 0.5) * u;
        let (l, t, r, b) = (x0 + o, y0 + o, x1 - o, y1 - o);
        if spiral { way.extend([[l, t], [r, t], [r, b], [l, b], [l, t + u]]) } else { out.push(vec![[l, t], [r, t], [r, b], [l, b], [l, t]]) }
    }
    if spiral { out.push(way); }
    out
}

fn hilbert(u: f64, [r, _]: [f64; 2]) -> Vec<Line> {
    let mut size = 2;
    while (size as f64) < 2. * r / u + 1. && size < 256 { size *= 2; }
    let at = |n: usize| {
        let (mut x, mut y, mut t, mut s) = (0, 0, n, 1);
        while s < size {
            let (rx, ry) = (1 & (t / 2), 1 & (t ^ (t / 2)));
            if ry == 0 { if rx == 1 { (x, y) = (s - 1 - x, s - 1 - y); } (x, y) = (y, x); }
            (x, y, t, s) = (x + s * rx, y + s * ry, t / 4, s * 2);
        }
        let c = (size - 1) as f64 / 2.;
        [(x as f64 - c) * u, (y as f64 - c) * u]
    };
    // only what can be seen
    let mut out: Vec<Line> = vec![];
    let mut last = false;
    for p in (0..size * size).map(at) {
        let seen = p[0].abs() < r + u && p[1].abs() < r + u;
        if seen { if last { out.last_mut().unwrap().push(p) } else { out.push(vec![p]) } }
        last = seen;
    }
    out
}
fn spiral(u: f64, r: f64) -> Line {
    let (mut l, mut angle, mut way) = (vec![[0., 0.]], 0_f64, 1_f64);
    while way < r / u + 1. && l.len() < 30_000 { l.push([way * u * angle.cos(), way * u * angle.sin()]); angle += (0.35 / way.sqrt()).min(0.3); way = 1. + angle / (2. * PI); }
    l
}
/// `FillOctagramSpiral`: a star with eight points, each round one step further out
fn octagram(u: f64, r: f64) -> Line {
    let (mut l, mut a) = (vec![[0., 0.]], 0.);
    while a < (r / u + 2.) * SQRT_2 && l.len() < 6000 {
        a += SQRT_2;
        let x = a / SQRT_2;
        let far = a + x;
        l.extend([[a, 0.], [far, x], [x, x], [x, far], [0., a], [-x, far], [-x, x], [-far, x], [-a, 0.], [-far, -x], [-x, -x], [-x, -far], [0., -a], [x, -far], [x, -x], [far + SQRT_2, -x]].map(|p: [f64; 2]| p.map(|v| v * u)));
    }
    l
}

/// Lightning grows from the walls only where a top needs something to lie on: branches, no pattern. These are shapes the engine made, each from
/// its root at the wall (0, 0) inwards.
fn branches(u: f64, [x0, y0, x1, y1]: [f64; 4]) -> Vec<Line> {
    const TREES: [&[&[[f64; 2]]]; 4] = [
        &[&[[0., 0.], [3.1, 2.6], [5.6, 6.4], [5.2, 10.2], [3.4, 12.2]], &[[5.6, 6.4], [2.1, 9.1]], &[[5.2, 10.2], [8.4, 12.]]],
        &[&[[0., 0.], [0.4, 7.2]], &[[0.3, 4.1], [2.6, 6.3]]],
        &[&[[0., 0.], [0.2, 2.9], [3.3, 5.1], [5.2, 8.6]], &[[3.3, 5.1], [-1.2, 7.3]]],
        &[&[[0., 0.], [-2.8, 3.4], [-6.1, 5.2]], &[[-2.8, 3.4], [-2.2, 7.1]]],
    ];
    let (w, h) = (x1 - x0, y1 - y0);
    let mut out = vec![];
    for (side, long, deep) in [(0, w, h), (1, h, w), (2, w, h), (3, h, w)] {
        // as large as the amount wants it, and no further than near the middle
        let k = (u / 2.71).sqrt().min(deep / 2. / 12.5);
        let (gap, edge) = (10. * k, 6. * k);
        for (i, at) in whole(0., (long - 2. * edge) / gap).map(|i| (i, edge + i as f64 * gap)) {
            for l in TREES[(i as usize * 3 + side) % 4] {
                out.push(l.iter().map(|[x, y]| { let (x, y) = (at + x * k, y * k); match side { 0 => [x0 + x, y0 + y], 1 => [x1 - y, y0 + x], 2 => [x1 - x, y1 - y], _ => [x0 + y, y1 - x] } }).collect());
            }
        }
    }
    out
}

/// The line where a wavy surface of the kind f(x, y) = 0 is cut, `k` radians on a mm. `f` gets sine and cosine of both.
fn surface(k: f64, half: [f64; 2], f: impl Fn((f64, f64), (f64, f64)) -> f64) -> Vec<Line> {
    // fine enough for a smooth line, and no finer than can be seen: an eighth of a mm is about half a dot
    let step = (2. * PI / k / 18.).max(0.125).max(half[0].max(half[1]) / 300.);
    let (nx, ny) = ((2. * half[0] / step).ceil() as usize + 1, (2. * half[1] / step).ceil() as usize + 1);
    let along = |n: usize, h: f64| -> Vec<(f64, f64)> { (0..=n).map(|i| ((i as f64 * step - h) * k).sin_cos()).collect() };
    let (xs, ys) = (along(nx, half[0]), along(ny, half[1]));
    let wide = nx + 1;
    let v: Vec<f64> = ys.iter().flat_map(|y| xs.iter().map(|x| f(*x, *y))).collect();
    // each side of a cell that the line crosses has a number: 2 n for the side to the right of a point, 2 n + 1 for the one below it
    const NONE: u32 = u32::MAX;
    let mut next = vec![[NONE; 2]; 2 * v.len()];
    let mut join = |a: usize, b: usize| for (p, q) in [(a, b), (b, a)] { let s = &mut next[p]; if s[0] == NONE { s[0] = q as u32 } else { s[1] = q as u32 } };
    for j in 0..ny { for i in 0..nx {
        let n = j * wide + i;
        let at = [v[n], v[n + 1], v[n + 1 + wide], v[n + wide]].map(|t| t > 0.);
        let sides = [(at[0] != at[1], 2 * n), (at[1] != at[2], 2 * (n + 1) + 1), (at[2] != at[3], 2 * (n + wide)), (at[3] != at[0], 2 * n + 1)];
        let cut: Vec<usize> = sides.iter().filter(|s| s.0).map(|s| s.1).collect();
        match cut[..] {
            [a, b] => join(a, b),
            [a, b, c, d] => { let high = v[n] + v[n + 1] + v[n + wide] + v[n + 1 + wide] > 0.; if high == at[0] { join(a, b); join(c, d) } else { join(a, d); join(b, c) } }
            _ => {}
        }
    } }
    let place = |e: usize| {
        let (n, down) = (e / 2, e % 2 == 1);
        let m = if down { n + wide } else { n + 1 };
        let t = v[n] / (v[n] - v[m]);
        let (x, y) = ((n % wide) as f64, (n / wide) as f64);
        [(x + if down { 0. } else { t }) * step - half[0], (y + if down { t } else { 0. }) * step - half[1]]
    };
    let mut out = vec![];
    let mut done = vec![false; next.len()];
    // first those with an end at the edge, then the closed ones
    for closed in [false, true] {
        for e in 0..next.len() {
            if done[e] || next[e][0] == NONE || (!closed && next[e][1] != NONE) { continue }
            let (mut l, mut at, mut from) = (vec![], e, NONE as usize);
            loop {
                done[at] = true;
                l.push(place(at));
                let on = next[at].iter().map(|n| *n as usize).find(|n| *n != NONE as usize && *n != from && !done[*n]);
                let Some(on) = on else { break };
                (from, at) = (at, on);
            }
            if closed && l.len() > 2 { l.push(l[0]); }
            if l.len() > 1 { out.push(l); }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// how long the lines are within a field of this half size
    fn length(l: &[Line], half: f64) -> f64 {
        // cut into small pieces, those inside are counted
        l.iter().flat_map(|l| l.windows(2)).map(|w| {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let (long, n) = (dx.hypot(dy), (dx.hypot(dy) / 0.02).ceil().max(1.));
            (0..n as usize).filter(|i| { let t = (*i as f64 + 0.5) / n; (w[0][0] + dx * t).abs() < half && (w[0][1] + dy * t).abs() < half }).count() as f64 * long / n
        }).sum()
    }

    /// The amount is what it says: so much of the floor is covered, as with the engine.
    #[test]
    fn as_much_plastic_as_the_amount_says() {
        for (name, _) in PATTERNS {
            if ["lightning", "adaptivecubic", "supportcubic", "octagramspiral", "concentric", "spiralinset"].contains(&name) { continue }
            for percent in [10., 15., 25., 40.] {
                let half = 60.;
                let l = layer(name, percent, [half, half], [-half, -half, half, half]);
                let is = length(&l.lines, half) * STEP / (4. * half * half) * 100.;
                // the engine's own factors for the wavy ones are not exact, and its honeycomb takes a third more than it says.
                // The lateral one has layers with half of its lines and layers with all.
                let wavy = ["gyroid", "tpmsd", "tpmsfk", "3dhoneycomb", "crosshatch", "honeycomb"].contains(&name);
                let says = percent * match name { "honeycomb" => 4. / 3., "lateral-honeycomb" => 0.75, _ => 1. };
                // (the two TPMS have more in one layer than in the next)
                assert!((is / says - 1.).abs() < if name.starts_with("tpms") { 0.25 } else if wavy { 0.12 } else { 0.03 }, "{name} {percent}: {is:.1}");
            }
        }
    }
}
