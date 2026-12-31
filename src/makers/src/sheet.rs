//! A surface that has another thickness at each place, with a rim around it, closed all around: the shape of lithophanes and reliefs. It is made at one
//! go from a net of places, without joining parts, so that a picture of 160,000 points takes a moment.
use crate::{Result, go_on, mesh::{Mesh, Weld}, tone::Grid};
use solidkit::Job;
use std::f64::consts::TAU;

/// How it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    /// lying on its back, the picture up
    Lying,
    /// upright, the picture to the front
    Standing,
    /// upright and bent by this angle in degrees, the picture outside; 360 is a tube that is open at both ends
    Bent(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    pub wide: f64,
    pub thick: f64,
}

/// A loop to hang it up: a tab on the upper rim with a hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub wide: f64,
    pub hole: f64,
}

pub struct Sheet<'a> {
    /// the thickness in mm, in rows from the top
    pub thick: &'a Grid,
    /// the picture's own size in mm
    pub size: (f64, f64),
    pub rim: Option<Rim>,
    pub hang: Option<Loop>,
    pub pose: Pose,
}

/// A line of the net: where it is, and which row or column of the picture lies on it. The edge of the picture is there twice: once as the rim's.
type Line = (f64, Option<usize>);

fn lines(n: usize, size: f64, rim: f64, from_top: bool) -> Vec<Line> {
    let at = |i: usize| rim + if i == n - 1 { size } else { size * i as f64 / (n - 1) as f64 };
    let mut l: Vec<Line> = (0..n).map(|i| (at(i), Some(if from_top { n - 1 - i } else { i }))).collect();
    if rim > 0.0 {
        l.insert(0, (rim, None));
        l.insert(0, (0.0, None));
        l.push((rim + size, None));
        l.push((2.0 * rim + size, None));
    }
    l
}

/// Everything that lies on the edge of the hole and the tab, from the right end of its foot to the left one.
fn arc(r: f64, from: f64, to: f64, n: usize) -> impl Iterator<Item = (f64, f64)> {
    (0..=n).map(move |i| { let a = from + (to - from) * i as f64 / n as f64; (r * a.cos(), r * a.sin()) })
}

/// The picture has at least three rows and columns.
pub fn sheet(s: &Sheet, job: &Job) -> Result<Mesh> {
    Ok(lit(s, job)?.0)
}
/// The same, and how thick it is behind each corner; the back and the edges count as thick as anything.
pub fn lit(s: &Sheet, job: &Job) -> Result<(Mesh, Vec<f32>)> {
    let round = matches!(s.pose, Pose::Bent(a) if a >= 359.9);
    let rim = s.rim.filter(|r| r.wide > 0.0);
    let (wide, thick) = rim.map_or((0.0, 0.0), |r| (r.wide, r.thick));
    // around a tube there is no rim at the sides: there the picture meets itself
    let mut across = lines(s.thick.w, s.size.0, if round { 0.0 } else { wide }, false);
    if round && let Some(last) = across.last_mut() { last.1 = Some(0) }
    let up = lines(s.thick.h, s.size.1, wide, true);
    let (w, h) = (across[across.len() - 1].0, up[up.len() - 1].0);
    let (nu, nv) = (across.len(), up.len());
    let place = |x: f64, y: f64, t: f64| -> [f64; 3] {
        match s.pose {
            Pose::Lying => [x - w / 2.0, y - h / 2.0, t],
            Pose::Standing => [x - w / 2.0, -t, y],
            Pose::Bent(a) => {
                let a = a.clamp(1.0, 360.0).to_radians();
                let r = w / a;
                // where the ends meet they are the same number
                let turn = if round && x >= w { -a / 2.0 } else { (x / w - 0.5) * a };
                [(r + t) * turn.sin(), if round { -(r + t) * turn.cos() } else { r * (a / 2.0).cos() - (r + t) * turn.cos() }, y]
            }
        }
    };
    let deep = |i: usize, k: usize| match (across[i].1, up[k].1) { (Some(x), Some(y)) => f64::from(s.thick.at(x, y)), _ => thick };
    let mut m = Weld::with_room(nu * nv + 4 * (nu + nv));
    // the front
    let mut front = vec![0u32; nu * nv];
    for k in 0..nv {
        if k % 64 == 0 { go_on(job)? }
        for i in 0..nu { front[k * nu + i] = m.corner(place(across[i].0, up[k].0, deep(i, k))) }
    }
    let mut behind = vec![f32::MAX; m.mesh.pos.len()];
    for k in 0..nv { for i in 0..nu { behind[front[k * nu + i] as usize] = deep(i, k) as f32 } }
    for k in 0..nv - 1 {
        if k % 64 == 0 { go_on(job)? }
        for i in 0..nu - 1 { m.quad([front[k * nu + i], front[k * nu + i + 1], front[(k + 1) * nu + i + 1], front[(k + 1) * nu + i]]) }
    }
    // the back: strips from the lower to the upper edge, which can bend; at both sides they take in every corner of the side
    let back = |m: &mut Weld, i: usize, k: usize| m.corner(place(across[i].0, up[k].0, 0.0));
    let (low, high): (Vec<u32>, Vec<u32>) = (0..nu).map(|i| (back(&mut m, i, 0), back(&mut m, i, nv - 1))).unzip();
    let ends: Option<(Vec<u32>, Vec<u32>)> = (!round).then(|| ((0..nv).map(|k| back(&mut m, 0, k)).collect(), (0..nv).map(|k| back(&mut m, nu - 1, k)).collect()));
    let (a, b) = if round { (0, nu - 1) } else { (1, nu - 2) };
    if let Some((left, right)) = &ends {
        let middle = nv / 2;
        for k in 0..nv - 1 {
            let c = if k < middle { &low } else { &high };
            m.tri(left[k], left[k + 1], c[a]);
            m.tri(right[k + 1], right[k], c[b]);
        }
        m.tri(low[a], left[middle], high[a]);
        m.tri(low[b], high[b], right[middle]);
    }
    for i in a..b { m.tri(low[i], high[i], high[i + 1]); m.tri(low[i], high[i + 1], low[i + 1]) }
    // the edges below, above and at the sides
    let hang = s.hang.filter(|_| rim.is_some() && matches!(s.pose, Pose::Lying | Pose::Standing));
    let tab = hang.map(|l| {
        let half = (l.wide / 2.0).min(w / 2.0);
        // the tab stands on whole pieces of the edge
        let near = |x: f64| (0..nu).min_by(|p, q| (across[*p].0 - x).abs().total_cmp(&(across[*q].0 - x).abs())).unwrap_or(0);
        (near(w / 2.0 - half), near(w / 2.0 + half), l)
    }).filter(|(p, q, _)| across[*q].0 - across[*p].0 > 1.0);
    for i in 0..nu - 1 {
        m.quad([low[i], low[i + 1], front[i + 1], front[i]]);
        if tab.is_none_or(|(p, q, _)| i < p || i >= q) { m.quad([front[(nv - 1) * nu + i], front[(nv - 1) * nu + i + 1], high[i + 1], high[i]]) }
    }
    if let Some((left, right)) = &ends {
        for k in 0..nv - 1 {
            m.quad([left[k], front[k * nu], front[(k + 1) * nu], left[k + 1]]);
            m.quad([front[k * nu + nu - 1], right[k], right[k + 1], front[(k + 1) * nu + nu - 1]]);
        }
    }
    if let Some((p, q, l)) = tab { loop_on(&mut m, &across[p..=q], h, thick, l, &place) }
    behind.resize(m.mesh.pos.len(), f32::MAX);
    Ok((m.mesh, behind))
}

/// The tab: half a disk on a short foot, with a hole, open where it stands on the rim.
fn loop_on(m: &mut Weld, foot: &[Line], h: f64, thick: f64, l: Loop, place: &dyn Fn(f64, f64, f64) -> [f64; 3]) {
    const N: usize = 24;
    let (x0, x1) = (foot[0].0, foot[foot.len() - 1].0);
    let (c, r) = ((x0 + x1) / 2.0, (x1 - x0) / 2.0);
    let hole = (l.hole / 2.0).min(r - 1.0).max(0.3);
    // the hole ends above the rim, by nearly as much as there is beside it
    let y = h + hole + (r - hole) * 0.7;
    use std::f64::consts::PI;
    // the outline of the tab, counter-clockwise from the right end of its foot, and the hole with as many corners beside it
    let outer: Vec<(f64, f64)> = std::iter::once((x1, h)).chain(arc(r, 0.0, PI, N).map(|(a, b)| (c + a, y + b))).chain([(x0, h)]).collect();
    let ring: Vec<(f64, f64)> = arc(hole, 0.0, TAU, 2 * N).take(2 * N).map(|(a, b)| (c + a, y + b)).collect();
    // the upper half: ring and outline have corner beside corner
    let mut flat: Vec<[(f64, f64); 3]> = Vec::new();
    for i in 0..N { let (a, b, p, q) = (ring[i], ring[i + 1], outer[i + 1], outer[i + 2]); flat.push([a, p, q]); flat.push([a, q, b]) }
    // the lower half: between the hole and what is below it, corner for corner
    let below: Vec<(f64, f64)> = std::iter::once(outer[N + 1]).chain(foot.iter().map(|f| (f.0, h))).chain([outer[1]]).collect();
    let under: Vec<(f64, f64)> = (N..=2 * N).map(|i| ring[i % (2 * N)]).collect();
    let (mut i, mut k) = (0, 0);
    while i + 1 < below.len() || k + 1 < under.len() {
        // go on where the way is shorter for its share
        if k + 1 >= under.len() || i + 1 < below.len() && (i as f64 + 1.0) / below.len() as f64 <= (k as f64 + 1.0) / under.len() as f64 { flat.push([under[k], below[i], below[i + 1]]); i += 1 } else { flat.push([under[k], below[i], under[k + 1]]); k += 1 }
    }
    for t in flat {
        let f = t.map(|(x, y)| m.corner(place(x, y, thick)));
        let b = t.map(|(x, y)| m.corner(place(x, y, 0.0)));
        m.tri(f[0], f[1], f[2]);
        m.tri(b[0], b[2], b[1]);
    }
    let mut wall = |a: (f64, f64), b: (f64, f64)| { let q = [m.corner(place(a.0, a.1, 0.0)), m.corner(place(b.0, b.1, 0.0)), m.corner(place(b.0, b.1, thick)), m.corner(place(a.0, a.1, thick))]; m.quad(q) };
    for o in outer.windows(2) { wall(o[0], o[1]) }
    for i in 0..2 * N { wall(ring[(i + 1) % (2 * N)], ring[i]) }
}
