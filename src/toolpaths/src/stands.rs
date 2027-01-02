//! Does a part stand, and what of it hangs in the air? Added up over its triangles.

use std::collections::HashMap;

/// Sums over one or more meshes of a part. Areas in mm², heights in mm.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stands {
    /// what touches the plate
    pub foot: f64,
    /// undersides flatter than the given angle that nothing holds: not on the plate, no bridge between two sides, and not
    /// just a narrow ledge
    pub hangs: f64,
    /// where the lowest of them begins; 0 when nothing hangs
    pub from: f64,
}

/// Closer to the plate than this counts as lying on it.
const ON_PLATE: f64 = 0.05;
/// So far below an underside another part has to be when it holds it.
const BELOW: f64 = 0.05;
/// A ledge this wide is printed without help.
const LEDGE: f64 = 2.0;
/// A bridge this long is printed without help.
const BRIDGE: f64 = 50.0;
/// Looking at every spot of a huge part would take too long: at most this many comparisons.
const WORK: usize = 40_000_000;

/// The side of an underside, seen from above. `held`: the part goes on downward there.
struct Side {
    a: [f64; 2],
    b: [f64; 2],
    held: bool,
}

/// `at(vertex)` gives a corner in the coordinates of the plate, z 0 is the plate. Corners that do not exist are left out.
pub fn add(sum: &mut Stands, triangles: impl Iterator<Item = [usize; 3]> + Clone, at: impl Fn(usize) -> Option<[f64; 3]>, angle: f64) {
    add_beside(sum, triangles, at, angle, |_| false);
}

/// The same for one part of an object that has several: `beside(place)` says whether another part is at this place. A color that lies on a plate, or
/// letters that reach into it, are held by it.
pub fn add_beside(sum: &mut Stands, triangles: impl Iterator<Item = [usize; 3]> + Clone, at: impl Fn(usize) -> Option<[f64; 3]>, angle: f64, beside: impl Fn([f64; 3]) -> bool) {
    let flat = angle.clamp(0., 90.).to_radians().cos();
    // the undersides
    let mut under: Vec<([usize; 3], [[f64; 3]; 3], f64)> = Vec::new();
    for t in triangles.clone() {
        let [Some(a), Some(b), Some(c)] = t.map(&at) else { continue };
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if !len.is_finite() || len <= 0. || n[2] >= 0. {
            continue;
        }
        let low = a[2].min(b[2]).min(c[2]);
        let high = a[2].max(b[2]).max(c[2]);
        let down = -n[2] / len;
        if high < ON_PLATE {
            sum.foot += len / 2. * down;
        } else if down > flat && low > ON_PLATE {
            under.push((t, [a, b, c], len / 2.));
        }
    }
    if under.is_empty() {
        return;
    }
    // their sides: an edge with an underside on only one side. What is on the other side says whether it is held.
    let key = |a: usize, b: usize| (a.min(b), a.max(b));
    let mut edges: HashMap<(usize, usize), (u32, bool)> = HashMap::with_capacity(under.len() * 2);
    for (t, _, _) in &under {
        for i in 0..3 {
            edges.entry(key(t[i], t[(i + 1) % 3])).or_default().0 += 1;
        }
    }
    let mut group = Groups::new(&under);
    let is_under: std::collections::HashSet<[usize; 3]> = under.iter().map(|u| u.0).collect();
    for t in triangles {
        if is_under.contains(&t) {
            continue;
        }
        for i in 0..3 {
            let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
            if let Some(edge) = edges.get_mut(&key(a, b))
                && let (Some(p), Some(q), Some(r)) = (at(a), at(b), at(c))
            {
                edge.1 |= r[2] < (p[2] + q[2]) / 2. - 1e-6;
            }
        }
    }
    let mut sides: HashMap<usize, Vec<Side>> = HashMap::new();
    for (k, (t, p, _)) in under.iter().enumerate() {
        for i in 0..3 {
            let j = (i + 1) % 3;
            if let Some(&(1, held)) = edges.get(&key(t[i], t[j])) {
                sides.entry(group.of(k)).or_default().push(Side { a: [p[i][0], p[i][1]], b: [p[j][0], p[j][1]], held });
            }
        }
    }
    // spots all over them, a few square millimeters each, fewer when there is much to compare
    let spots = |area: f64, each: f64| (((area / each).sqrt().ceil()) as usize).clamp(1, 24);
    let mut each = 4.;
    while each < 1e6 && under.iter().enumerate().map(|(k, u)| spots(u.2, each).pow(2) * sides.get(&group.of(k)).map_or(0, Vec::len)).sum::<usize>() > WORK {
        if under.iter().all(|u| spots(u.2, each) == 1) {
            break;
        }
        each *= 4.;
    }
    // more undersides than can be looked at one by one: every so many stands for its neighbors
    let work: usize = under.iter().enumerate().map(|(k, u)| spots(u.2, each).pow(2) * sides.get(&group.of(k)).map_or(0, Vec::len)).sum();
    let every = work.div_ceil(WORK).max(1);
    for (k, (_, p, area)) in under.iter().enumerate().step_by(every) {
        let around = sides.get(&group.of(k)).map_or(&[][..], Vec::as_slice);
        let n = spots(*area, each);
        for spot in 0..n * n {
            // n * n equal smaller triangles: row by row, those that point up and those that point down
            let row = (spot as f64).sqrt() as usize;
            let i = spot - row * row;
            let third = if i % 2 == 0 { 1. / 3. } else { 2. / 3. };
            let (v, w) = (((row - i / 2) as f64 - if i % 2 == 0 { 0. } else { 1. } + third) / n as f64, ((i / 2) as f64 + third) / n as f64);
            let u = 1. - v - w;
            let x = |c: usize| u * p[0][c] + v * p[1][c] + w * p[2][c];
            if !holds([x(0), x(1)], around) && !beside([x(0), x(1), x(2) - BELOW]) {
                sum.hangs += area * every as f64 / (n * n) as f64;
                let z = x(2).max(p[0][2].min(p[1][2]).min(p[2][2])); // rounding must not put it below its corners
                sum.from = if sum.from == 0. { z } else { sum.from.min(z) };
            }
        }
    }
}

/// Is this spot of an underside near a side that is held, or between two of them?
fn holds(at: [f64; 2], sides: &[Side]) -> bool {
    const D: f64 = std::f64::consts::FRAC_1_SQRT_2;
    let ways = [[1., 0.], [D, D], [0., 1.], [-D, D]];
    // for each way there and back: how far to the first side, and is it held
    let mut first = [[(f64::INFINITY, false); 2]; 4];
    for s in sides {
        let (a, b) = ([s.a[0] - at[0], s.a[1] - at[1]], [s.b[0] - at[0], s.b[1] - at[1]]);
        let ab = [b[0] - a[0], b[1] - a[1]];
        if s.held {
            let long = ab[0] * ab[0] + ab[1] * ab[1];
            let t = if long > 0. { (-(a[0] * ab[0] + a[1] * ab[1]) / long).clamp(0., 1.) } else { 0. };
            if (a[0] + t * ab[0]).hypot(a[1] + t * ab[1]) <= LEDGE {
                return true;
            }
        }
        for (way, best) in ways.iter().zip(&mut first) {
            // on which side of the line through the spot do the ends lie; one end belongs to it, the other not
            let (p, q) = (way[0] * a[1] - way[1] * a[0], way[0] * b[1] - way[1] * b[0]);
            if (p >= 0.) == (q >= 0.) {
                continue;
            }
            let t = p / (p - q);
            let far = way[0] * (a[0] + t * ab[0]) + way[1] * (a[1] + t * ab[1]);
            let there = &mut best[usize::from(far < 0.)];
            if far.abs() < there.0 {
                *there = (far.abs(), s.held);
            }
        }
    }
    first.iter().any(|[there, back]| there.1 && back.1 && there.0 + back.0 <= BRIDGE)
}

/// The parts of an object, to ask which places are inside of them.
#[derive(Default)]
struct Bodies {
    /// triangles with the number of their part, by the squares they lie over
    squares: HashMap<(i64, i64), Vec<(usize, [[f64; 3]; 3])>>,
    side: f64,
}

impl Bodies {
    fn new(all: impl Iterator<Item = (usize, [[f64; 3]; 3])> + Clone) -> Self {
        let sound = || all.clone().filter(|t| t.1.iter().flatten().all(|v| v.is_finite()));
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for (_, t) in sound() {
            for p in t {
                for i in 0..2 {
                    low[i] = low[i].min(p[i]);
                    high[i] = high[i].max(p[i]);
                }
            }
        }
        let mut b = Bodies { squares: HashMap::new(), side: ((high[0] - low[0]).max(high[1] - low[1]) / 96.).max(0.5) };
        for (part, t) in sound() {
            let range = |i: usize| {
                let v = t.map(|p| p[i]);
                (b.square(v[0].min(v[1]).min(v[2])), b.square(v[0].max(v[1]).max(v[2])))
            };
            let ((x0, x1), (y0, y1)) = (range(0), range(1));
            for x in x0..=x1 {
                for y in y0..=y1 {
                    b.squares.entry((x, y)).or_default().push((part, t));
                }
            }
        }
        b
    }
    fn square(&self, v: f64) -> i64 {
        (v / self.side).floor() as i64
    }
    /// Is this place inside of a part other than `own`? Straight up from there the parts end more often than they begin.
    fn inside(&self, own: usize, at: [f64; 3]) -> bool {
        let Some(l) = self.squares.get(&(self.square(at[0]), self.square(at[1]))) else { return false };
        let mut around = 0;
        for (part, t) in l {
            if *part == own {
                continue;
            }
            // odd: over the triangle. The same side of two triangles is always looked at in the same way
            let over = (0..3).filter(|&i| {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                let (a, b) = if (a[1], a[0]) <= (b[1], b[0]) { (a, b) } else { (b, a) };
                (a[1] > at[1]) != (b[1] > at[1]) && at[0] < a[0] + (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1])
            });
            if over.count() % 2 == 0 {
                continue;
            }
            let (u, v) = ([0, 1, 2].map(|i| t[1][i] - t[0][i]), [0, 1, 2].map(|i| t[2][i] - t[0][i]));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            if n[2] == 0. {
                continue;
            }
            let z = t[0][2] - (n[0] * (at[0] - t[0][0]) + n[1] * (at[1] - t[0][1])) / n[2];
            if z > at[2] {
                around += if n[2] > 0. { 1 } else { -1 };
            }
        }
        around > 0
    }
}

/// All parts of an object together: corners and triangles of each.
pub fn add_object(sum: &mut Stands, parts: &[Mesh], angle: f64) {
    let bodies = std::cell::OnceCell::new();
    for (k, m) in parts.iter().enumerate() {
        let beside = |at: [f64; 3]| {
            parts.len() > 1 && bodies.get_or_init(|| Bodies::new(parts.iter().enumerate().flat_map(|(k, m)| m.triangles().filter_map(move |t| Some((k, [m.at(t[0])?, m.at(t[1])?, m.at(t[2])?])))))).inside(k, at)
        };
        add_beside(sum, m.triangles(), |i| m.at(i), angle, beside);
    }
}

/// One part as the slicer has it, and where it is.
#[derive(Clone, Copy)]
pub struct Mesh<'a> {
    pub corners: &'a [f32],
    pub triangles: &'a [i32],
    /// three rows of four
    pub matrix: &'a [f64],
}

impl<'a> Mesh<'a> {
    pub(crate) fn at(&self, i: usize) -> Option<[f64; 3]> {
        let v = self.corners.get(i.checked_mul(3)?..)?.get(..3)?;
        let (x, y, z) = (v[0] as f64, v[1] as f64, v[2] as f64);
        Some([0, 4, 8].map(|r| self.matrix[r] * x + self.matrix[r + 1] * y + self.matrix[r + 2] * z + self.matrix[r + 3]))
    }
    pub(crate) fn triangles(&self) -> impl Iterator<Item = [usize; 3]> + Clone + 'a {
        self.triangles.chunks_exact(3).map(|c| [c[0] as usize, c[1] as usize, c[2] as usize])
    }
}

/// Undersides that share an edge belong together.
struct Groups(Vec<usize>);

impl Groups {
    fn new(under: &[([usize; 3], [[f64; 3]; 3], f64)]) -> Self {
        let mut g = Groups((0..under.len()).collect());
        let mut seen: HashMap<(usize, usize), usize> = HashMap::with_capacity(under.len() * 2);
        for (k, (t, _, _)) in under.iter().enumerate() {
            for i in 0..3 {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                let other = *seen.entry((a.min(b), a.max(b))).or_insert(k);
                let (x, y) = (g.of(k), g.of(other));
                g.0[x.max(y)] = x.min(y);
            }
        }
        g
    }
    fn of(&mut self, mut k: usize) -> usize {
        while self.0[k] != k {
            self.0[k] = self.0[self.0[k]];
            k = self.0[k];
        }
        k
    }
}

/// One part of an object for `stands_add`: 3 floats for each corner, 3 indexes for each triangle, 12 numbers (three rows of four).
#[repr(C)]
pub struct Part {
    corners: *const f32,
    n_corners: usize,
    triangles: *const i32,
    n_triangles: usize,
    matrix: [f64; 12],
}

/// # Safety
/// `parts` holds `n` parts whose pointers hold what their numbers say; `sum` is written to. Any of them may be null, then it is left out.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stands_add(sum: *mut Stands, parts: *const Part, n: usize, angle: f64) {
    if sum.is_null() || parts.is_null() {
        return;
    }
    add_object(unsafe { &mut *sum }, &unsafe { meshes(parts, n) }, angle);
}

/// # Safety
/// As for `stands_add`.
pub(crate) unsafe fn meshes<'a>(parts: *const Part, n: usize) -> Vec<Mesh<'a>> {
    // SAFETY: the caller promises it
    unsafe { std::slice::from_raw_parts(parts, n) }
        .iter()
        .filter(|p| !p.corners.is_null() && !p.triangles.is_null())
        .map(|p| unsafe { Mesh { corners: std::slice::from_raw_parts(p.corners, p.n_corners * 3), triangles: std::slice::from_raw_parts(p.triangles, p.n_triangles * 3), matrix: &p.matrix } })
        .collect()
}

/// What supports would have to hold (undersides.rs).
///
/// # Safety
/// As for `stands_add`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn undersides_of(parts: *const Part, n: usize, angle: f64) -> crate::undersides::Undersides {
    if parts.is_null() { return crate::undersides::Undersides { flat: 0., plate_below: -1 } }
    // SAFETY: the caller promises it
    crate::undersides::undersides(&unsafe { meshes(parts, n) }, angle)
}
