//! Spur gears with involute teeth of 20 degrees. Two of them with the same tooth size run together at half the sum of their pitch
//! diameters, whatever their numbers of teeth.

use solidkit::make::{Path2, Region};
use solidkit::{Vec2, vec2};
use std::f64::consts::{PI, TAU};

const ALPHA: f64 = 20.0 * PI / 180.0;
/// Straight pieces on one flank.
const PIECES: usize = 8;

/// `module`: the pitch diameter divided by the teeth. `gap`: play between two teeth, half of it taken from each gear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gear {
    pub module: f64,
    pub teeth: usize,
    pub gap: f64,
}
impl Gear {
    /// Two gears touch where these circles do.
    pub fn pitch(&self) -> f64 {
        self.module * self.teeth as f64
    }
    pub fn outside(&self) -> f64 {
        self.pitch() + 2.0 * self.module
    }
    pub fn root(&self) -> f64 {
        self.pitch() - 2.5 * self.module
    }
    /// The outline, with a round hole in the middle if `bore` is more than 0. One tooth points to the right.
    pub fn outline(&self, bore: f64) -> Region {
        let (r, z) = (self.pitch() / 2.0, self.teeth as f64);
        let (base, tip, root) = (r * ALPHA.cos(), self.outside() / 2.0, self.root() / 2.0);
        let inv = |a: f64| a.tan() - a;
        // half of the angle a tooth takes at this radius
        let half = |x: f64| (PI / 2.0 / z - self.gap / 4.0 / r + inv(ALPHA) - inv((base / x).min(1.0).acos())).max(0.02 / x);
        let from = base.max(root);
        let flank: Vec<(f64, f64)> = (0..=PIECES).map(|k| { let t = k as f64 / PIECES as f64; let x = from + (tip - from) * t * t.sqrt(); (x, half(x)) }).collect();
        let at = |x: f64, a: f64| vec2(x * a.cos(), x * a.sin());
        // the foot goes down straight below the base circle, a little wider: that is where a tooth is strong
        let foot = (half(from) + 0.12 * self.module / root).min(PI / z - 0.02);
        let deep = root < from - 1e-6;
        let start: Vec2 = at(root, -foot);
        let mut p = Path2::new(start);
        for k in 0..self.teeth {
            let c = TAU * k as f64 / z;
            if !deep { p = p.line(at(from, c - flank[0].1)) }
            for (x, a) in flank.iter().skip(usize::from(!deep)) { p = p.line(at(*x, c - a)) }
            let top = flank[PIECES].1;
            p = p.arc(at(tip, c + top), (top / 2.0).tan());
            for (x, a) in flank.iter().rev().skip(1) { p = p.line(at(*x, c + a)) }
            p = p.line(at(root, c + foot));
            let next = c + TAU / z - foot;
            let end = if k + 1 == self.teeth { start } else { at(root, next) };
            p = p.arc(end, ((next - c - foot) / 4.0).tan());
        }
        let mut paths = vec![p];
        if bore > 0.0 { paths.push(Path2::circle(vec2(0.0, 0.0), bore / 2.0)) }
        Region::new(paths)
    }
}
