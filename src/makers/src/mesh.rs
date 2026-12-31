//! Closed surfaces of triangles, as the slicer takes them, and how they look.
use solidkit::{Picture, Solid};
use std::collections::HashMap;

type P3 = [f64; 3];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub pos: Vec<[f32; 3]>,
    /// counter-clockwise from outside
    pub tri: Vec<[u32; 3]>,
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Takes triangles by the places of their corners. Corners at the same place are one, and what has no area falls out: so walls whose height comes to
/// nothing close by themselves.
#[derive(Default)]
pub struct Weld {
    at: HashMap<[u32; 3], u32>,
    pub mesh: Mesh,
}
impl Weld {
    pub fn with_room(n: usize) -> Weld {
        Weld { at: HashMap::with_capacity(n), mesh: Mesh { pos: Vec::with_capacity(n), tri: Vec::with_capacity(2 * n) } }
    }
    pub fn corner(&mut self, p: P3) -> u32 {
        // (0 and -0 are the same place)
        let q = p.map(|v| v as f32 + 0.0);
        *self.at.entry(q.map(f32::to_bits)).or_insert_with(|| { self.mesh.pos.push(q); self.mesh.pos.len() as u32 - 1 })
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        if a != b && b != c && c != a { self.mesh.tri.push([a, b, c]) }
    }
    /// Four corners around, cut along the shorter diagonal.
    pub fn quad(&mut self, q: [u32; 4]) {
        let p = |i: usize| self.mesh.pos[q[i] as usize].map(f64::from);
        let far = |a: P3, b: P3| { let d = sub(a, b); dot(d, d) };
        if far(p(0), p(2)) <= far(p(1), p(3)) { self.tri(q[0], q[1], q[2]); self.tri(q[0], q[2], q[3]) } else { self.tri(q[0], q[1], q[3]); self.tri(q[1], q[2], q[3]) }
    }
}

impl Mesh {
    pub fn of(s: &Solid) -> Mesh {
        Mesh { pos: s.positions().iter().map(|p| [p.x as f32, p.y as f32, p.z as f32]).collect(), tri: s.triangles().to_vec() }
    }
    fn corners(&self, t: [u32; 3]) -> [P3; 3] {
        t.map(|c| self.pos[c as usize].map(f64::from))
    }
    /// cubic millimeters
    pub fn volume(&self) -> f64 {
        self.tri.iter().map(|t| { let [a, b, c] = self.corners(*t); dot(a, cross(b, c)) }).sum::<f64>() / 6.0
    }
    pub fn bounds(&self) -> Option<(P3, P3)> {
        let mut p = self.pos.iter().map(|p| p.map(f64::from));
        let first = p.next()?;
        Some(p.fold((first, first), |(l, h), p| (std::array::from_fn(|i| l[i].min(p[i])), std::array::from_fn(|i| h[i].max(p[i])))))
    }
    pub fn moved(mut self, by: P3) -> Mesh {
        for p in &mut self.pos { for i in 0..3 { p[i] += by[i] as f32 } }
        self
    }
    /// Is every side shared by exactly two triangles that run along it in opposite directions?
    pub fn is_closed(&self) -> bool {
        let mut sides: Vec<(u32, u32)> = self.tri.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).collect();
        sides.sort_unstable();
        !sides.is_empty() && sides.windows(2).all(|w| w[0] != w[1]) && sides.iter().all(|s| sides.binary_search(&(s.1, s.0)).is_ok())
    }

    /// Ready to be drawn: soft where the surface goes on, with an edge drawn where it turns by more than `crease` degrees. A side of a surface with very
    /// many edges is drawn without them: they would be all one sees.
    /// Also says which corner of the mesh each corner of the picture is.
    pub fn picture(&self, crease: f64) -> (Picture, Vec<u32>) {
        let mut out = Picture::default();
        let mut whose = Vec::new();
        let n: Vec<P3> = self.tri.iter().map(|t| { let [a, b, c] = self.corners(*t); cross(sub(b, a), sub(c, a)) }).collect();
        let len: Vec<f64> = n.iter().map(|v| dot(*v, *v).sqrt().max(1e-12)).collect();
        // the triangles around each corner
        let mut start = vec![0u32; self.pos.len() + 1];
        for t in &self.tri { for c in t { start[*c as usize + 1] += 1 } }
        for i in 1..start.len() { start[i] += start[i - 1] }
        let mut next = start.clone();
        let mut around = vec![0u32; self.tri.len() * 3];
        for (i, t) in self.tri.iter().enumerate() { for c in t { around[next[*c as usize] as usize] = i as u32; next[*c as usize] += 1 } }
        let same = crease.to_radians().cos();
        let turn = |a: usize, b: usize| dot(n[a], n[b]) >= same * len[a] * len[b];
        // the corners of the picture at each place: the first of them, and the triangle whose look they have
        let mut made: Vec<Vec<(u32, [f32; 3])>> = vec![Vec::new(); self.pos.len()];
        for (i, t) in self.tri.iter().enumerate() {
            let c = t.map(|c| {
                let c = c as usize;
                let mut sum = [0.0; 3];
                for k in &around[start[c] as usize..start[c + 1] as usize] { let k = *k as usize; if turn(i, k) { for j in 0..3 { sum[j] += n[k][j] } } }
                let l = dot(sum, sum).sqrt().max(1e-12);
                let look = sum.map(|v| (v / l) as f32);
                if let Some(m) = made[c].iter().find(|m| (0..3).map(|j| m.1[j] * look[j]).sum::<f32>() > 0.9995) { return m.0 }
                out.positions.push(self.pos[c]);
                out.normals.push(look);
                whose.push(c as u32);
                let new = out.positions.len() as u32 - 1;
                made[c].push((new, look));
                new
            });
            out.triangles.push(c);
        }
        let mut lines = Vec::new();
        for (i, t) in self.tri.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if a > b { continue }
                let other = around[start[a as usize] as usize..start[a as usize + 1] as usize].iter().map(|o| *o as usize).find(|o| *o != i && self.tri[*o].contains(&b));
                if other.is_some_and(|o| !turn(i, o)) { lines.push([self.pos[a as usize], self.pos[b as usize]]) }
            }
        }
        // (nor does a surface made of a picture have edges anybody would draw)
        if lines.len() < 30_000 && self.tri.len() < 60_000 { out.lines = lines.into_iter().flatten().collect() }
        (out, whose)
    }
}
