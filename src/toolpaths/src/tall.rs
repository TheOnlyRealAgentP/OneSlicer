//! Tall, thin parts swing while they are printed. Here is how thin a part is at each height, and how much slower that makes it.
//!
//! A part on the plate is a beam that is held at its foot. The nozzle, or the plate that moves under it, pushes at the top, at height z.
//! How far the top gives way is the sum over all cross-sections below, each with the square of its distance from the top and divided by how
//! stiff it is (its smallest second moment of area). Divided by the same sum for a column of the same height, that gives the thickness of a
//! column that bends as easily, and height divided by thickness is the measure used here:
//!
//!   ratio² = 3/H · ∫ (z - ζ)² / t(ζ)² dζ,   t² = 12 · smallest moment / area
//!
//! For a straight column it is exactly its height divided by its thickness. A thin neck far down counts more than one near the top.
//! Each island of a layer has its own ratio and carries on what the islands below it have; legs that meet share the work by their area.

/// One layer: its top, how thick it is, and its islands. Each island is an outline and its holes in mm; which way round does not matter.
pub struct Section {
    pub top: f64,
    pub height: f64,
    pub islands: Vec<Vec<Vec<[f64; 2]>>>,
}

/// Sums of w, wζ and wζ² over the height, where w = dζ / t².
#[derive(Clone, Copy, Default)]
struct Bend {
    s: [f64; 3],
    /// where the lowest part of it stands
    foot: f64,
}

/// Lines across the part in which overlaps are looked for: a wall of one line is still hit at this distance.
const ROW: f64 = 0.25;
/// Never thinner than this: one line of the finest nozzle. Keeps a sliver from counting as endlessly weak.
const THINNEST: f64 = 0.1;

/// For each layer how thin the thinnest island is, seen from there down to the plate: height divided by thickness.
pub fn ratios(layers: &[Section]) -> Vec<f64> {
    let mut below: Vec<(Rows, Bend)> = Vec::new();
    let mut out = Vec::with_capacity(layers.len());
    for l in layers {
        let (top, bottom) = (l.top, l.top - l.height);
        let (mut here, mut worst) = (Vec::with_capacity(l.islands.len()), 0f64);
        for island in &l.islands {
            let Some((area, moment)) = section(island) else { continue };
            let rows = Rows::new(island);
            let mut b = joined(&rows, &below).unwrap_or(Bend { s: [0.; 3], foot: bottom });
            let w = l.height / (12. * moment / area).max(THINNEST * THINNEST);
            let mid = 0.5 * (top + bottom);
            for (s, x) in b.s.iter_mut().zip([w, w * mid, w * (mid * mid + l.height * l.height / 12.)]) {
                *s += x;
            }
            let h = top - b.foot;
            if h > 0. {
                worst = worst.max((3. * (top * top * b.s[0] - 2. * top * b.s[1] + b.s[2]).max(0.) / h).sqrt());
            }
            here.push((rows, b));
        }
        out.push(if worst.is_finite() { worst } else { 0. });
        // a layer without anything (a gap that supports fill) keeps what was there: the next one stands on it
        if !here.is_empty() {
            below = here;
        }
    }
    out
}

/// What the islands under this one hand on. Legs next to each other: each takes a share by its area.
fn joined(rows: &Rows, below: &[(Rows, Bend)]) -> Option<Bend> {
    let on: Vec<(f64, &Bend)> = below.iter().map(|(r, b)| (rows.shared(r), b)).filter(|x| x.0 > 0.).collect();
    let all: f64 = on.iter().map(|x| x.0).sum();
    let foot = on.iter().map(|x| x.1.foot).fold(f64::INFINITY, f64::min);
    match on.len() {
        0 => None,
        1 => Some(*on[0].1),
        _ => Some(Bend { s: [0, 1, 2].map(|k| all / on.iter().map(|(a, b)| a / b.s[k].max(1e-12)).sum::<f64>()), foot }),
    }
}

/// Area and smallest second moment of area.
fn section(island: &[Vec<[f64; 2]>]) -> Option<(f64, f64)> {
    // around a point of the outline, so that large coordinates take nothing from the small differences
    let o = *island.first()?.first()?;
    let (mut a, mut x, mut y, mut xx, mut yy, mut xy) = (0., 0., 0., 0., 0., 0.);
    for (k, ring) in island.iter().enumerate() {
        let (mut ra, mut m) = (0., [0f64; 5]);
        for (i, p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            let ([x0, y0], [x1, y1]) = ([p[0] - o[0], p[1] - o[1]], [q[0] - o[0], q[1] - o[1]]);
            let c = x0 * y1 - x1 * y0;
            ra += c / 2.;
            m[0] += (x0 + x1) * c / 6.;
            m[1] += (y0 + y1) * c / 6.;
            m[2] += (x0 * x0 + x0 * x1 + x1 * x1) * c / 12.;
            m[3] += (y0 * y0 + y0 * y1 + y1 * y1) * c / 12.;
            m[4] += (x0 * y1 + 2. * x0 * y0 + 2. * x1 * y1 + x1 * y0) * c / 24.;
        }
        // the outline adds, holes take away
        let sign = if (ra > 0.) == (k == 0) { 1. } else { -1. };
        a += sign * ra;
        x += sign * m[0];
        y += sign * m[1];
        xx += sign * m[2];
        yy += sign * m[3];
        xy += sign * m[4];
    }
    if !(a > 1e-6) {
        return None;
    }
    let (xx, yy, xy) = (xx - x * x / a, yy - y * y / a, xy - x * y / a);
    let least = 0.5 * (xx + yy) - (0.25 * (xx - yy).powi(2) + xy * xy).sqrt();
    Some((a, least.max(0.)))
}

/// An island as pieces of lines across the part, `ROW` apart.
struct Rows {
    first: i64,
    rows: Vec<Vec<[f64; 2]>>,
}

impl Rows {
    fn new(island: &[Vec<[f64; 2]>]) -> Rows {
        let ys = || island.iter().flatten().map(|p| p[1]).filter(|y| y.is_finite());
        let (low, high) = (ys().fold(f64::INFINITY, f64::min), ys().fold(f64::NEG_INFINITY, f64::max));
        if !(high > low) {
            return Rows { first: 0, rows: vec![] };
        }
        // rows lie at (n + 1/2) ROW; a sane limit for a broken size
        let first = (low / ROW - 0.5).ceil() as i64;
        let count = ((high / ROW - 0.5).floor() as i64 - first + 1).clamp(0, 100_000) as usize;
        let mut cuts: Vec<Vec<f64>> = vec![Vec::new(); count];
        for ring in island {
            for (i, p) in ring.iter().enumerate() {
                let q = ring[(i + 1) % ring.len()];
                let (a, b) = if p[1] < q[1] { (*p, q) } else { (q, *p) };
                let from = ((a[1] / ROW - 0.5).ceil() as i64 - first).max(0);
                // the upper end does not count, so that a corner on a row is met once
                let mut k = from;
                while k < count as i64 {
                    let y = ((first + k) as f64 + 0.5) * ROW;
                    if y >= b[1] {
                        break;
                    }
                    if y >= a[1] {
                        cuts[k as usize].push(a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]));
                    }
                    k += 1;
                }
            }
        }
        let rows = cuts.into_iter().map(|mut c| {
            c.sort_unstable_by(f64::total_cmp);
            c.chunks_exact(2).map(|x| [x[0], x[1]]).collect()
        });
        Rows { first, rows: rows.collect() }
    }
    /// the area both cover
    fn shared(&self, o: &Rows) -> f64 {
        let (from, to) = (self.first.max(o.first), (self.first + self.rows.len() as i64).min(o.first + o.rows.len() as i64));
        let mut sum = 0.;
        for y in from..to {
            let (a, b) = (&self.rows[(y - self.first) as usize], &o.rows[(y - o.first) as usize]);
            let (mut i, mut k) = (0, 0);
            while i < a.len() && k < b.len() {
                sum += (a[i][1].min(b[k][1]) - a[i][0].max(b[k][0])).max(0.);
                if a[i][1] < b[k][1] { i += 1 } else { k += 1 }
            }
        }
        sum * ROW
    }
}

/// When it begins, when all of it is reached, and what is left of speed and acceleration then (0 to 1).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub start: f64,
    pub end: f64,
    pub speed: f64,
    pub acceleration: f64,
}

/// What is left of speed and acceleration; 1 changes nothing.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share {
    pub speed: f64,
    pub acceleration: f64,
}

impl Share {
    pub const ALL: Share = Share { speed: 1., acceleration: 1. };
    pub fn least(self, o: Share) -> Share {
        Share { speed: self.speed.min(o.speed), acceleration: self.acceleration.min(o.acceleration) }
    }
}

impl Rule {
    /// `at`: the height or the ratio, whichever the rule is about. Between start and end it falls evenly.
    pub fn at(&self, at: f64) -> Share {
        let part = if !at.is_finite() || at <= self.start { 0. } else if at >= self.end { 1. } else { (at - self.start) / (self.end - self.start) };
        let left = |x: f64| 1. - part * (1. - if x.is_finite() { x.clamp(0.05, 1.) } else { 1. });
        Share { speed: left(self.speed), acceleration: left(self.acceleration) }
    }
}

/// The speed of a line (mm/s). `least`: the filament's lowest speed; `outer`: the speed of the outer wall. The walls keep their relation:
/// when the outer one reaches the lowest speed, the others go no lower either. What was slower before stays as it was.
pub fn speed(now: f64, share: f64, least: f64, outer: f64) -> f64 {
    if !(share < 1.) || !(now > 0.) {
        return now;
    }
    let share = if outer > 0. { share.max((least / outer).min(1.)) } else { share };
    (now * share).max(least.min(now))
}

/// Printers whose plate moves back and forth under the parts, by the names their makers gave them. For profiles that do not say it
/// (`printer_structure`), and only names that are certain; one that is missing slows just the part that needs it.
const BED_MOVES: &[&str] = &[
    "anycubic chiron", "anycubic i3", "anycubic kobra", "anycubic vyper", "artillery genius", "artillery hornet", "artillery sidewinder", "biqu b1", "biqu bx", "comgrow t300",
    "comgrow t500", "creality cr-10", "creality cr-20", "creality cr-6", "creality cr-m4", "creality ender-3", "creality hi", "creality sparkx i7", "d12 ", "elegoo neptune",
    "eryone er20", "folgertech i3", "geeetech a", "geeetech mizar", "kingroon kp3s", "longer lk", "lulzbot", "prusa mini", "prusa mk", "ratrig v-minion", "snapmaker a250",
    "snapmaker a350", "sovol sv01", "sovol sv02", "sovol sv06", "sovol sv07", "voron switchwire", "voxelab aquila", "wanhao d12", "wanhao d9",
];

pub fn bed_moves(model: &str) -> bool {
    let m = model.trim().to_lowercase();
    // the S1 of the Kobra family is built differently
    !m.starts_with("anycubic kobra s") && BED_MOVES.iter().any(|b| m.starts_with(b))
}

/// What the maker of a printer does about it, as values for `Rule` by height.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Advice {
    pub start: f64,
    pub end: f64,
    /// percent of the speed and of the acceleration that are left, and that acceleration in mm/s²
    pub speed: f64,
    pub acceleration: f64,
    pub least: f64,
}

/// Bambu Studio has such a rule of its own, with a limit instead of a share. Of the printers here only the presets of the A2L switch it on:
/// from 8000 mm/s² on the plate to 1000 at 225 mm; "Steady" from 8000 at 150 mm to 2000 at 325 mm; the speeds stay. The limit begins to
/// matter where it falls below the preset's own acceleration. `resources/profiles/BBL/process`, enable_height_slowdown and slowdown_*.
pub fn advice(model: &str, preset: &str, acceleration: f64) -> Option<Advice> {
    if model.trim() != "Bambu Lab A2L" || !(acceleration > 0.) {
        return None;
    }
    let (low, high, from, to) = if preset.contains("Steady") { (150., 325., 8000., 2000.) } else { (0., 225., 8000., 1000.) };
    if acceleration <= to {
        return None;
    }
    let start = low + ((from - acceleration) / (from - to)).max(0.) * (high - low);
    Some(Advice { start: f64::round(start), end: high, speed: 100., acceleration: f64::round(100. * to / acceleration), least: to })
}

/// Moves that are written down already (the prime tower), slower: accelerations and the speeds of moves in the plane. Moves of the filament
/// alone and everything else stay as they are, to the letter.
pub fn slower_text(text: &str, share: Share) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let code = line.split(';').next().unwrap_or("").trim_end();
        let (cmd, args) = code.split_once(' ').unwrap_or((code, ""));
        let plane = || args.split_whitespace().any(|a| a.starts_with(['X', 'Y']));
        let (letters, by, least): (&[&str], f64, f64) = match cmd {
            "M204" => (&["S", "P", "T", "R"], share.acceleration, 1.),
            "M201" | "M202" => (&["X", "Y"], share.acceleration, 1.),
            "SET_VELOCITY_LIMIT" => (&["ACCEL=", "ACCEL_TO_DECEL="], share.acceleration, 1.),
            "G0" | "G1" | "G2" | "G3" if plane() || !args.contains(['E', 'Z']) => (&["F"], share.speed, 60.),
            _ => (&[], 1., 0.),
        };
        if by >= 1. || letters.is_empty() {
            out.push_str(line);
            continue;
        }
        // word by word, with the spaces between them
        for word in code.split_inclusive(' ') {
            let (w, space) = word.split_at(word.trim_end_matches(' ').len());
            let new = letters.iter().find_map(|l| Some((l, w.strip_prefix(l)?.parse::<f64>().ok()?))).filter(|(_, v)| *v > 0.);
            match new {
                Some((l, v)) => {
                    out.push_str(l);
                    out.push_str(&((v * by).round().max(least.min(v))).to_string());
                }
                None => out.push_str(w),
            }
            out.push_str(space);
        }
        out.push_str(&line[code.len()..]);
    }
    out
}
