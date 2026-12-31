//! Small changes to a closed mesh that keep it closed: drawing two corners together, swapping a diagonal.

use crate::body::{next, prev};

#[derive(Clone)]
pub(crate) struct Mend {
    pub tri: Vec<[u32; 3]>,
    pub twin: Vec<u32>,
    pub dead: Vec<bool>,
    /// Some side that starts at each corner.
    pub start: Vec<u32>,
}

impl Mend {
    pub fn new(tri: Vec<[u32; 3]>, twin: Vec<u32>, corners: usize) -> Mend {
        let mut start = vec![u32::MAX; corners];
        for (t, v) in tri.iter().enumerate() {
            for i in 0..3 {
                start[v[i] as usize] = (3 * t + i) as u32;
            }
        }
        Mend { dead: vec![false; tri.len()], tri, twin, start }
    }
    #[inline]
    pub fn from(&self, h: u32) -> u32 {
        self.tri[h as usize / 3][h as usize % 3]
    }
    #[inline]
    pub fn to(&self, h: u32) -> u32 {
        self.from(next(h))
    }
    pub fn fan(&self, v: u32) -> Vec<u32> {
        let s = self.start[v as usize];
        let mut out = vec![s];
        let mut h = self.twin[prev(s) as usize];
        while h != s && out.len() <= self.twin.len() {
            out.push(h);
            h = self.twin[prev(h) as usize];
        }
        out
    }
    fn link(&mut self, a: u32, b: u32) {
        self.twin[a as usize] = b;
        self.twin[b as usize] = a;
    }
    /// Would drawing the start of `h` into its end keep the mesh a proper surface?
    pub fn can_collapse(&self, h: u32) -> bool {
        let (u, v) = (self.from(h), self.to(h));
        let (a, b) = (self.from(prev(h)), self.from(prev(self.twin[h as usize])));
        let near: Vec<u32> = self.fan(u).iter().map(|&g| self.to(g)).collect();
        let far: Vec<u32> = self.fan(v).iter().map(|&g| self.to(g)).collect();
        // Only the two corners across the side may be neighbors of both, and something must be left.
        a != b
            && near.iter().filter(|x| far.contains(x)).count() == 2
            && near.len() + far.len() > 7
            && near.len() > 2
            && far.len() > 2
    }
    /// Draws the start of `h` into its end; the two triangles at the side vanish.
    pub fn collapse(&mut self, h: u32) {
        let g = self.twin[h as usize];
        let (u, v) = (self.from(h), self.to(h));
        for x in self.fan(u) {
            self.tri[x as usize / 3][x as usize % 3] = v;
        }
        for s in [h, g] {
            let (x, y) = (self.twin[next(s) as usize], self.twin[prev(s) as usize]);
            self.link(x, y);
            self.dead[s as usize / 3] = true;
            for z in [x, y] {
                let c = self.from(z);
                self.start[c as usize] = z;
            }
        }
        self.start[u as usize] = u32::MAX;
    }
    pub fn can_flip(&self, h: u32) -> bool {
        let (a, b) = (self.from(prev(h)), self.from(prev(self.twin[h as usize])));
        a != b && !self.fan(a).iter().any(|&g| self.to(g) == b)
    }
    /// The two triangles that a flip would make: `h` then belongs to the first, its twin to the second.
    pub fn flipped(&self, h: u32) -> [[u32; 3]; 2] {
        let g = self.twin[h as usize];
        let (u, v, a, b) = (self.from(h), self.to(h), self.from(prev(h)), self.from(prev(g)));
        [[u, b, a], [v, a, b]]
    }
    /// Swaps the side between two triangles for the other diagonal.
    pub fn flip(&mut self, h: u32) {
        let g = self.twin[h as usize];
        let [p, q] = self.flipped(h);
        // Around: v a, a u, u b, b v.
        let (va, au) = (self.twin[next(h) as usize], self.twin[prev(h) as usize]);
        let (ub, bv) = (self.twin[next(g) as usize], self.twin[prev(g) as usize]);
        let (t, w) = (h / 3, g / 3);
        self.tri[t as usize] = p;
        self.tri[w as usize] = q;
        self.link(3 * t + 1, 3 * w + 1);
        self.link(3 * t, ub);
        self.link(3 * t + 2, au);
        self.link(3 * w, va);
        self.link(3 * w + 2, bv);
        for x in [t, w] {
            for i in 0..3 {
                self.start[self.tri[x as usize][i] as usize] = 3 * x + i as u32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::find_twins;
    use crate::rng::Rng;

    #[test]
    fn random_changes_keep_it_closed() {
        let s = crate::make::ball(5.0, crate::make::Detail { height: 1.0, angle: 20.0 }, 1).unwrap();
        for seed in 0..40 {
            let mut r = Rng::new(seed);
            let mut m = Mend::new(s.triangles().to_vec(), s.0.twin.clone(), s.positions().len());
            let mut done = 0;
            for _ in 0..3000 {
                let h = r.below(m.twin.len() as u32);
                if m.dead[h as usize / 3] {
                    continue;
                }
                if r.chance(0.7) {
                    if m.can_flip(h) {
                        m.flip(h);
                        done += 1;
                    }
                } else if m.can_collapse(h) {
                    m.collapse(h);
                    done += 1;
                }
            }
            assert!(done > 300);
            let tri: Vec<[u32; 3]> = (0..m.tri.len()).filter(|&t| !m.dead[t]).map(|t| m.tri[t]).collect();
            assert!(tri.len() >= 4 && tri.len() % 2 == 0);
            find_twins(&tri, s.positions().len()).unwrap();
        }
    }
}
