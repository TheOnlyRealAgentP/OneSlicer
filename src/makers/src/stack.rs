//! Bodies made of straight pieces one on the other, each with an outline of its own: plates with something on them, rings with a thinner edge. They are
//! made at one go as one closed surface.
use crate::{field::Rings, mesh::{Mesh, Weld}};
use solidkit::{Vec2, cdt::Cdt};
use std::collections::HashMap;

/// A piece: what it looks like from above, and how high it reaches. It begins where the one below it ends.
#[derive(Default)]
pub struct Piece {
    pub rings: Rings,
    pub top: f64,
    /// what it looks like at its upper end, for sloping sides: the same rings with as many points each
    pub to: Option<Rings>,
}
impl Piece {
    fn upper(&self) -> &Rings {
        self.to.as_ref().unwrap_or(&self.rings)
    }
}

/// Points nearer to each other than this are not told apart.
const NEAR: f64 = 1e-4;

/// Nothing when outlines cross each other or themselves.
pub fn stack(floor: f64, pieces: &[Piece]) -> Option<Mesh> {
    let n = pieces.iter().map(|p| p.rings.iter().map(Vec::len).sum::<usize>()).sum::<usize>();
    let mut w = Weld::with_room(2 * n);
    let mut z = floor;
    for p in pieces {
        let up = p.upper();
        if up.len() != p.rings.len() { return None }
        for (r, u) in p.rings.iter().zip(up) {
            if r.len() != u.len() { return None }
            for i in 0..r.len() {
                let k = (i + 1) % r.len();
                let (a, b, c, d) = (r[i], r[k], u[k], u[i]);
                let q = [w.corner([a.x, a.y, z]), w.corner([b.x, b.y, z]), w.corner([c.x, c.y, p.top]), w.corner([d.x, d.y, p.top])];
                w.quad(q);
            }
        }
        z = p.top;
    }
    let none = Rings::new();
    z = floor;
    for k in 0..=pieces.len() {
        if k > 0 { z = pieces[k - 1].top }
        // what ends here looks up, what begins here looks down; where both are there is nothing between them
        level(&mut w, if k > 0 { pieces[k - 1].upper() } else { &none }, if k < pieces.len() { &pieces[k].rings } else { &none }, z)?;
    }
    Some(w.mesh)
}

fn level(w: &mut Weld, below: &Rings, above: &Rings, z: f64) -> Option<()> {
    let mut at: HashMap<[u64; 2], u32> = HashMap::new();
    let mut points: Vec<Vec2> = Vec::new();
    let mut of = |p: Vec2| *at.entry([p.x.to_bits(), p.y.to_bits()]).or_insert_with(|| { points.push(p); points.len() as u32 - 1 });
    // a line that both have is none
    let mut lines: HashMap<(u32, u32), i32> = HashMap::new();
    for (rings, way) in [(below, 1), (above, -1)] { for r in rings { for i in 0..r.len() {
        let (a, b) = (of(r[i]), of(r[(i + 1) % r.len()]));
        if a < b { *lines.entry((a, b)).or_default() += way } else { *lines.entry((b, a)).or_default() -= way }
    } } }
    let mut l: Vec<(u32, u32)> = lines.into_iter().flat_map(|((a, b), n)| std::iter::repeat_n(if n > 0 { (a, b) } else { (b, a) }, n.unsigned_abs() as usize)).collect();
    if l.is_empty() { return Some(()) }
    // (the same order every time: then the same triangles come out)
    l.sort_unstable();
    let mut cdt = Cdt::new();
    if !cdt.run(&points, &l, NEAR, &mut Vec::new()) { return None }
    let corner: Vec<u32> = points.iter().map(|p| w.corner([p.x, p.y, z])).collect();
    for t in cdt.triangles() {
        let [a, b, c] = t.corners.map(|c| corner[c as usize]);
        match t.wind { 0 => {} n if n > 0 => w.tri(a, b, c), _ => w.tri(a, c, b) }
    }
    Some(())
}
