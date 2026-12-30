//! The pretend 3D view: what the engine will draw, drawn here for design pictures and for trying the screens without an
//! engine. Rays walk through distance functions, so edges, fillets and the cut through a sliced part are exact at any size.
pub mod math;
pub mod parts;
mod text;

use crate::color::{Rgb, to_srgb};
use math::*;
use parts::{Part, part};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use text::Stamp;

/// What to draw. Lengths in millimeters, screen sizes in pixels.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Spec {
    pub width: u32,
    pub height: u32,
    /// pixels a dp
    pub density: f32,
    /// the part of the picture no panel covers: left, top, right, bottom
    pub free: [f32; 4],
    pub target: [f32; 3],
    pub dist: f32,
    pub azimuth: f32,
    pub elevation: f32,
    pub fov: f32,
    /// the printable area; 0 x 0: no plate, an endless work plane for designing
    pub plate: [f32; 2],
    pub numbers: bool,
    /// where nothing may be printed: x0, y0, x1, y1
    pub blocked: Vec<[f32; 4]>,
    pub parts: Vec<Placed>,
    /// colors by role, "#RRGGBB"
    pub colors: BTreeMap<String, String>,
    pub look: Look,
    /// preview: printed up to this height, and the height of a layer
    pub cut: f32,
    pub layer: f32,
    pub shade: Shade,
    /// a dark theme gets deeper shadows, a light one softer ones
    pub dark: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Look {
    /// models on the plate
    Solid,
    /// the sliced part, cut open at `cut`
    Lines,
    /// a design: with its edges
    Design,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shade {
    /// by what a line is
    Kind,
    /// by how fast it is printed
    Speed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Placed {
    pub shape: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub turn: f32,
    pub color: Option<String>,
    pub selected: bool,
    /// drawn in the color of what is not allowed
    pub blocked: bool,
    pub supports: bool,
    /// a faint copy, for example where a part comes from
    pub ghost: bool,
}

impl Default for Placed {
    fn default() -> Self {
        Placed { shape: "bracket".into(), x: 0., y: 0., z: 0., turn: 0., color: None, selected: false, blocked: false, supports: false, ghost: false }
    }
}

impl Default for Spec {
    fn default() -> Self {
        Spec {
            width: 800, height: 600, density: 1., free: [0., 0., 800., 600.], target: [110., 110., 20.], dist: 560., azimuth: -32., elevation: 30., fov: 26.,
            plate: [220., 220.], numbers: true, blocked: vec![], parts: vec![], colors: BTreeMap::new(), look: Look::Solid, cut: 1e9, layer: 0.2, shade: Shade::Kind, dark: true,
        }
    }
}

const LINE: f32 = 0.45;
const WALLS: f32 = 3. * LINE;
const SKIN: f32 = 1.0;
const PLATE_THICK: f32 = 3.;
const PLATE_MARGIN: f32 = 4.;

struct Thing {
    part: Part,
    at: V,
    sin: f32,
    cos: f32,
    color: V,
    selected: bool,
    supports: bool,
    mid: V,
    reach: f32,
}

impl Thing {
    fn local(&self, p: V) -> V {
        let q = p - self.at;
        v(q.x * self.cos + q.y * self.sin, -q.x * self.sin + q.y * self.cos, q.z)
    }
    fn local_dir(&self, d: V) -> V {
        v(d.x * self.cos + d.y * self.sin, -d.x * self.sin + d.y * self.cos, d.z)
    }
    fn world_dir(&self, d: V) -> V {
        v(d.x * self.cos - d.y * self.sin, d.x * self.sin + d.y * self.cos, d.z)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Outer, Inner, Solid, Top, Infill, Overhang, Support, SupportFace }

struct Colors {
    ground: V, plate: V, grid: V, grid_bold: V, rim: V, number: V, model: V, select: V, blocked: V, axes: [V; 3], ink: V,
    kinds: [V; 8],
    ramp: [V; 6],
}

fn lin(c: Rgb) -> V {
    let [r, g, b] = c.linear();
    v(r as f32, g as f32, b as f32)
}

impl Colors {
    fn from(m: &BTreeMap<String, String>) -> Colors {
        let default = crate::scheme::build(&crate::scheme::SEEDS[0], true);
        let g = |n: &str| lin(m.get(n).and_then(|s| Rgb::parse(s)).or(default.get(n)).unwrap_or(Rgb(255, 0, 255)));
        Colors {
            ground: g("sceneGround"), plate: g("scenePlate"), grid: g("sceneGrid"), grid_bold: g("sceneGridBold"), rim: g("sceneRim"), number: g("sceneNumber"),
            model: g("sceneModel"), select: g("sceneSelect"), blocked: g("sceneBlocked"), axes: [g("axisX"), g("axisY"), g("axisZ")], ink: g("ink"),
            kinds: ["pathOuter", "pathInner", "pathSolid", "pathTop", "pathInfill", "pathOverhang", "pathSupport", "pathSupportFace"].map(g),
            ramp: ["ramp0", "ramp1", "ramp2", "ramp3", "ramp4", "ramp5"].map(g),
        }
    }
    /// 0..1 on the scale of values
    fn value(&self, t: f32) -> V {
        let x = t.clamp(0., 1.) * 5.;
        let i = (x as usize).min(4);
        self.ramp[i].mix(self.ramp[i + 1], x - i as f32)
    }
}

struct World<'a> {
    spec: &'a Spec,
    cam: Camera,
    things: Vec<Thing>,
    c: Colors,
    stamps: Vec<Stamp>,
    light: V,
    lines: bool,
}

#[derive(Clone, Copy)]
struct Hit {
    /// -2 nothing, -1 the plate, 0.. a thing
    id: i32,
    t: f32,
    n: V,
    support: bool,
}

const MISS: Hit = Hit { id: -2, t: 1e9, n: V { x: 0., y: 0., z: 1. }, support: false };

/// the lines inside: a gyroid, 0.45 mm thick
fn infill(p: V) -> f32 {
    let k = std::f32::consts::TAU / 9.5;
    let (sx, cx) = (p.x * k).sin_cos();
    let (sy, cy) = (p.y * k).sin_cos();
    let (sz, cz) = (p.z * k).sin_cos();
    let g = sx * cy + sy * cz + sz * cx;
    g.abs() / (k * 1.35) - LINE / 2.
}

impl World<'_> {
    /// distance to the material of one thing, in its own coordinates
    fn solid(&self, t: &Thing, p: V) -> f32 {
        (t.part.dist)(p)
    }

    fn supports(&self, t: &Thing, p: V) -> f32 {
        if !t.supports || t.part.supports.is_empty() {
            return 1e9;
        }
        let mut d = 1e9f32;
        for (a, b, ra, rb) in t.part.supports {
            d = d.min(stick(p, *a, *b, *ra, *rb));
        }
        for (m, h) in t.part.carried {
            let q = p - *m;
            d = d.min(slab(rect(q.x, q.y, h.x, h.y, 2.), q.z, h.z, 0.));
        }
        // supports end at the model
        d.max(0.18 - (t.part.dist)(p)).max(-p.z)
    }

    /// what has been printed so far: walls, skin, and infill with air between its lines
    fn printed(&self, t: &Thing, p: V) -> f32 {
        let d = (t.part.dist)(p);
        let c = p.z - self.spec.cut;
        let whole = d.max(c);
        let inside = d + WALLS;
        if inside > 0. {
            return whole;
        }
        let up = (t.part.dist)(v(p.x, p.y, p.z + SKIN)) + 0.02;
        let down = (t.part.dist)(v(p.x, p.y, p.z - SKIN)) + 0.02;
        let air = inside.max(up).max(down).max(-infill(p));
        whole.max(-air)
    }

    fn dist(&self, t: &Thing, p: V) -> f32 {
        if self.lines {
            let s = self.supports(t, p).max(p.z - self.spec.cut);
            self.printed(t, p).min(s)
        } else {
            self.solid(t, p).max(p.z - self.spec.cut)
        }
    }

    fn grad(&self, f: impl Fn(V) -> f32, p: V, e: f32) -> V {
        let k = [v(1., -1., -1.), v(-1., -1., 1.), v(-1., 1., -1.), v(1., 1., 1.)];
        let mut n = v(0., 0., 0.);
        for q in k {
            n = n + q * f(p + q * e);
        }
        n.unit()
    }

    fn trace(&self, o: V, d: V, far: f32) -> Hit {
        let mut best = MISS;
        best.t = far;
        for (i, t) in self.things.iter().enumerate() {
            // the ball around it first, then its box
            let oc = t.mid - o;
            let along = oc.dot(d);
            let miss2 = oc.dot(oc) - along * along;
            if miss2 > t.reach * t.reach {
                continue;
            }
            let (lo, ld) = (t.local(o), t.local_dir(d));
            let (mut t0, mut t1) = (0.001f32, best.t);
            for (a, b, x, y) in [(lo.x, ld.x, t.part.lo.x, t.part.hi.x), (lo.y, ld.y, t.part.lo.y, t.part.hi.y), (lo.z, ld.z, t.part.lo.z, t.part.hi.z.min(if self.lines { self.spec.cut + 0.05 } else { 1e9 }))] {
                let inv = 1. / if b.abs() < 1e-9 { 1e-9f32.copysign(b) } else { b };
                let (p, q) = ((x - 0.5 - a) * inv, (y + 0.5 - a) * inv);
                t0 = t0.max(p.min(q));
                t1 = t1.min(p.max(q));
            }
            if t0 >= t1 {
                continue;
            }
            let trust = if self.lines { t.part.trust * 0.8 } else { t.part.trust };
            let mut s = t0;
            for _ in 0..260 {
                let p = lo + ld * s;
                let x = self.dist(t, p);
                let eps = (s / self.cam.focal * 0.25).max(0.002);
                if x < eps {
                    let support = self.lines && t.supports && self.supports(t, p) < self.printed(t, p);
                    let n = if support { self.grad(|q| self.supports(t, q).max(q.z - self.spec.cut), p, 0.02) } else { self.grad(|q| self.dist(t, q), p, if self.lines { 0.02 } else { 0.01 }) };
                    best = Hit { id: i as i32, t: s, n: t.world_dir(n), support };
                    break;
                }
                s += (x * trust).max(eps);
                if s > t1 {
                    break;
                }
            }
        }
        best
    }

    /// 1: in the light, 0: in the dark
    fn shadow(&self, p: V, soft: f32) -> f32 {
        let mut res = 1f32;
        for t in &self.things {
            let oc = t.mid - p;
            let along = oc.dot(self.light);
            let miss = (oc.dot(oc) - along * along).max(0.).sqrt();
            if along < -t.reach || miss > t.reach * 1.35 {
                continue;
            }
            let (lo, ld) = (t.local(p), t.local_dir(self.light));
            let mut s = (along - t.reach).max(0.25);
            let end = along + t.reach;
            for _ in 0..56 {
                let q = lo + ld * s;
                let x = (t.part.dist)(q).max(q.z - self.spec.cut).max(-q.z);
                res = res.min(soft * x / s.max(1.));
                if res < 0.004 || s > end {
                    break;
                }
                s += (x * 0.85).clamp(0.35, 12.);
            }
        }
        let r = res.clamp(0., 1.);
        r * r * (3. - 2. * r)
    }

    /// how open the place is: 1 free, 0 in a corner
    fn open(&self, p: V, n: V, reach: f32) -> f32 {
        let mut o = 0f32;
        let mut w = 0.5;
        for i in 1..=5 {
            let h = reach * (i as f32 / 5.).powf(1.6);
            let q = p + n * h;
            let mut d = q.z.max(0.);   // the plate closes in from below
            if n.z > 0.5 && p.z < 0.05 {
                d = h;
            }
            for t in &self.things {
                if (t.mid - q).len() < t.reach + h {
                    let l = t.local(q);
                    d = d.min((t.part.dist)(l).max(l.z - self.spec.cut));
                }
            }
            o += w * ((h - d) / h).clamp(0., 1.);
            w *= 0.72;
        }
        (1. - o * 0.62).clamp(0., 1.)
    }

    fn lit(&self, base: V, p: V, n: V, view: V, gloss: f32) -> V {
        let dark = self.spec.dark;
        let shadow = if n.dot(self.light) > 0. { self.shadow(p + n * 0.08, 9.) } else { 0. };
        let open = self.open(p, n, 14.);
        let key = n.dot(self.light).max(0.) * shadow;
        let side = v(-self.light.x, -self.light.y, 0.35).unit();
        let fill = n.dot(side).max(0.);
        let (a, k, f) = if dark { (0.30, 0.74, 0.10) } else { (0.52, 0.60, 0.08) };
        let sky = 0.62 + 0.38 * n.z;
        let mut c = base * ((a * sky + f * fill) * open + k * key);
        let half = (self.light - view).unit();
        let s = n.dot(half).max(0.).powf(38.) * gloss * shadow;
        c = c + v(s, s, s);
        c
    }

    fn kind_at(&self, t: &Thing, p: V, n: V) -> (Kind, f32, bool) {
        let depth = -(t.part.dist)(p);
        let cap = p.z > self.spec.cut - 0.03;
        if depth < 0.06 && !cap {
            // the outside
            let k = if n.z > 0.80 { Kind::Top } else if n.z < -0.55 && p.z > 0.3 { Kind::Overhang } else { Kind::Outer };
            return (k, depth, false);
        }
        // near a floor or a ceiling the nearest surface lies above or below: that is skin, not wall
        let level = depth < WALLS + 0.02 && self.grad(|q| (t.part.dist)(q), p, 0.02).z.abs() > 0.72;
        if !level {
            if depth < LINE { return (Kind::Outer, depth, cap); }
            if depth < WALLS + 0.02 { return (Kind::Inner, depth, cap); }
        }
        let skin = level || (t.part.dist)(v(p.x, p.y, p.z + SKIN)) > -0.02 || (t.part.dist)(v(p.x, p.y, p.z - SKIN)) > -0.02;
        (if skin { Kind::Solid } else { Kind::Infill }, depth, cap)
    }

    fn shade_thing(&self, h: &Hit, o: V, d: V) -> V {
        let t = &self.things[h.id as usize];
        let p = o + d * h.t;
        let foot = h.t / self.cam.focal;
        let mut n = h.n;
        let lp = t.local(p);
        if !self.lines {
            let mut base = t.color;
            // crisp edges: where the surface bends away within a pixel or so
            let e = foot * if self.spec.look == Look::Design { 1.0 } else { 0.8 } * self.spec.density.max(1.);
            let ln = t.local_dir(n);
            let a = if ln.z.abs() < 0.9 { v(0., 0., 1.) } else { v(1., 0., 0.) };
            let t1 = ln.cross(a).unit();
            let t2 = ln.cross(t1);
            let s = [t1, -t1, t2, -t2].iter().map(|q| (t.part.dist)(lp + *q * e).abs()).fold(0f32, f32::max) / e;
            let edge = ((s - 0.22) / 0.22).clamp(0., 1.);
            let c = self.lit(base, p, n, d, 0.05);
            if self.spec.look == Look::Design {
                let line = if self.spec.dark { self.c.ground * 0.6 } else { self.c.ink };
                return c.mix(line, edge * 0.92);
            }
            base = c;
            return base * (1. - edge * 0.30);
        }
        // printed lines: every bead has its round back and the groove beside it, as long as a pixel can show it
        let ln = t.local_dir(n);
        let (kind, across, wide, dir) = if h.support {
            let face = t.part.carried.iter().any(|(m, k)| (lp.z - m.z).abs() < k.z + 0.35);
            (if face { Kind::SupportFace } else { Kind::Support }, lp.z, self.spec.layer, v(0., 0., 1.))
        } else {
            let (kind, depth, cap) = self.kind_at(t, lp, ln);
            let turn = if ((lp.z / self.spec.layer) as i32).rem_euclid(2) == 0 { 1. } else { -1. };
            let diag = v(0.7071, 0.7071 * turn, 0.);
            match kind {
                _ if ln.z.abs() < 0.80 => (kind, lp.z, self.spec.layer, v(0., 0., 1.)),
                Kind::Top | Kind::Solid | Kind::Overhang => (kind, lp.dot(diag), LINE, diag),
                Kind::Infill => (kind, infill(lp) + LINE / 2., LINE, v(0., 0., 0.)),
                _ => {
                    let g = self.grad(|q| (t.part.dist)(q), lp, 0.02);
                    let _ = cap;
                    (kind, depth, LINE, v(-g.x, -g.y, 0.).unit())
                }
            }
        };
        let phase = (across / wide).rem_euclid(1.);
        let see = ((wide / foot - 1.4) / 2.2).clamp(0., 1.);
        let tilt = (phase * 2. - 1.) * 0.55 * see;
        n = (n + t.world_dir(dir) * tilt).unit();
        let groove = 1. - 0.42 * see * ((phase - 0.5).abs() * 2.).powi(5);
        let base = match self.spec.shade {
            Shade::Kind => self.c.kinds[kind as usize],
            Shade::Speed => self.c.value(match kind {
                Kind::Outer => if lp.z < 0.3 { 0.10 } else { 0.55 },
                Kind::Inner => 0.86, Kind::Solid => 0.74, Kind::Top => 0.42, Kind::Infill => 0.97,
                Kind::Overhang => 0.16, Kind::Support => 0.36, Kind::SupportFace => 0.24,
            }),
        };
        self.lit(base, p, n, d, 0.035) * (groove * 1.06)
    }

    /// plate, grid, numbers, forbidden areas and shadows. dx, dy: how far one pixel goes on the plate
    fn shade_plate(&self, p: V, dx: V, dy: V) -> V {
        let [w, h] = self.spec.plate;
        let px = |across_x: f32, across_y: f32| len2(across_x, across_y).max(1e-6);
        let (gx, gy) = (px(dx.x, dy.x), px(dx.y, dy.y));   // millimeters of X and of Y one pixel covers
        let endless = w <= 0.;
        let inside = endless || (p.x >= 0. && p.y >= 0. && p.x <= w && p.y <= h);
        let mut c = if endless { self.c.ground } else { self.c.plate };
        let hair = self.spec.density.floor().max(1.);
        let line = |dist_px: f32, width: f32| (width / 2. + 0.5 - dist_px).clamp(0., 1.);
        if inside {
            // thin every 10 mm, bold every 50 mm; where lines get closer than a few pixels the thin ones step back
            for (step, col, width) in [(10f32, self.c.grid, hair), (50., self.c.grid_bold, hair)] {
                for (a, g) in [(p.x, gx), (p.y, gy)] {
                    let d = (a - (a / step).round() * step).abs() / g;
                    let calm = ((step / g - 3.) / 5.).clamp(0., 1.);
                    c = c.mix(col, line(d, width) * calm);
                }
            }
            for b in &self.spec.blocked {
                let (x0, y0, x1, y1) = (b[0], b[1], b[2], b[3]);
                if p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1 {
                    let s = (p.x + p.y) / 4.;
                    let g = px(dx.x + dx.y, dy.x + dy.y) / 4.;
                    c = c.mix(self.c.blocked, 0.10);
                    c = c.mix(self.c.blocked, line((s - s.round()).abs() / g, hair) * 0.75);
                    let e = ((p.x - x0).min(x1 - p.x) / gx).min((p.y - y0).min(y1 - p.y) / gy);
                    c = c.mix(self.c.blocked, line(e, hair * 1.5));
                }
            }
        }
        if !endless {
            // the border of the printable area
            let ex = if (-1. ..=h + 1.).contains(&p.y) { (p.x.abs().min((p.x - w).abs())) / gx } else { 1e9 };
            let ey = if (-1. ..=w + 1.).contains(&p.x) { (p.y.abs().min((p.y - h).abs())) / gy } else { 1e9 };
            let on_x = p.y >= -gy && p.y <= h + gy;
            let on_y = p.x >= -gx && p.x <= w + gx;
            let e = (if on_x { ex } else { 1e9 }).min(if on_y { ey } else { 1e9 });
            c = c.mix(self.c.rim, line(e, (self.spec.density * 1.25).max(1.)));
        }
        // shadows of the parts, and the dark where they touch down
        let mut near = 1e9f32;
        for t in &self.things {
            near = near.min(len2(t.mid.x - p.x, t.mid.y - p.y) - t.reach * 2.4);
        }
        if near < 0. {
            let s = self.shadow(p + v(0., 0., 0.05), 7.);
            let o = self.open(p + v(0., 0., 0.02), v(0., 0., 1.), 12.);
            let deep = if self.spec.dark { 0.62 } else { 0.30 };
            c = c * ((1. - deep * (1. - s)) * (0.45 + 0.55 * o));
        }
        c
    }

    fn plate_side(&self, o: V, d: V) -> Option<(f32, V)> {
        // the slab under the printable area
        let [w, h] = self.spec.plate;
        if w <= 0. {
            return None;
        }
        let m = PLATE_MARGIN;
        let (mut t0, mut t1, mut n) = (0f32, 1e9f32, v(0., 0., 1.));
        for (a, b, lo, hi, axis) in [(o.x, d.x, -m, w + m, v(1., 0., 0.)), (o.y, d.y, -m, h + m, v(0., 1., 0.)), (o.z, d.z, -PLATE_THICK, 0., v(0., 0., 1.))] {
            let inv = 1. / if b.abs() < 1e-9 { 1e-9f32.copysign(b) } else { b };
            let (p, q) = ((lo - a) * inv, (hi - a) * inv);
            if p.min(q) > t0 {
                t0 = p.min(q);
                n = axis * -b.signum();
            }
            t1 = t1.min(p.max(q));
        }
        (t0 < t1).then_some((t0, n))
    }

    fn numbers(&self, p: V) -> f32 {
        self.stamps.iter().map(|s| s.at(p.x, p.y)).fold(0f32, f32::max)
    }

    fn sample(&self, sx: f32, sy: f32) -> (V, Hit) {
        let o = self.cam.eye;
        let d = self.cam.ray(sx, sy);
        let ground_t = if d.z < -1e-5 { -o.z / d.z } else { 1e9 };
        let plate = self.plate_side(o, d);
        let endless = self.spec.plate[0] <= 0.;
        let far = match plate { Some((t, _)) => t + 0.02, None => if endless { ground_t.min(1e8) } else { 1e8 } };
        let hit = self.trace(o, d, far);
        if hit.id >= 0 {
            return (self.shade_thing(&hit, o, d), hit);
        }
        let on_plane = |d2: V| { let t = if d2.z < -1e-5 { -o.z / d2.z } else { 1e6 }; o + d2 * t };
        if let Some((t, n)) = plate {
            let p = o + d * t;
            if n.z > 0.5 {
                let (px, py) = (on_plane(self.cam.ray(sx + 1., sy)), on_plane(self.cam.ray(sx, sy + 1.)));
                return (self.shade_plate(p, px - p, py - p), Hit { id: -1, t, n, support: false });
            }
            let k = 0.55 + 0.25 * n.dot(v(self.light.x, self.light.y, 0.)).max(0.);
            return (self.c.plate * k, Hit { id: -1, t, n, support: false });
        }
        if ground_t < 1e8 {
            let p = o + d * ground_t;
            let mut c = self.c.ground;
            if endless {
                let (px, py) = (on_plane(self.cam.ray(sx + 1., sy)), on_plane(self.cam.ray(sx, sy + 1.)));
                // the work plane fades out before its lines get muddy
                let r = len2(p.x - self.spec.target[0], p.y - self.spec.target[1]);
                let fade = 1. - ((r - 110.) / 130.).clamp(0., 1.);
                c = c.mix(self.shade_plate(p, px - p, py - p), fade);
            }
            let k = self.numbers(p);
            if k > 0. {
                c = c.mix(self.c.number, k);
            }
            return (c, MISS);
        }
        (self.c.ground, MISS)
    }

    fn near_number(&self, sx: f32, sy: f32) -> bool {
        if self.stamps.is_empty() {
            return false;
        }
        let d = self.cam.ray(sx, sy);
        if d.z > -1e-5 {
            return false;
        }
        let p = self.cam.eye + d * (-self.cam.eye.z / d.z);
        self.stamps.iter().any(|s| s.near(p.x, p.y, 1.))
    }
}

/// Draws into `out`, 4 bytes a pixel, red first.
pub fn render(spec: &Spec, out: &mut [u8]) -> Result<(), String> {
    let (w, h) = (spec.width as usize, spec.height as usize);
    if w == 0 || h == 0 || w * h > 64_000_000 {
        return Err(format!("a picture of {w} x {h} pixels"));
    }
    if out.len() != w * h * 4 {
        return Err(format!("{} bytes for {w} x {h} pixels", out.len()));
    }
    let [tx, ty, tz] = spec.target;
    let cam = Camera::new(v(tx, ty, tz), spec.dist, spec.azimuth, spec.elevation, spec.fov, spec.free);
    let c = Colors::from(&spec.colors);
    let mut things = vec![];
    for p in &spec.parts {
        let part = part(&p.shape).ok_or_else(|| format!("no part named {}", p.shape))?;
        let color = p.color.as_deref().map(|s| Rgb::parse(s).ok_or_else(|| format!("not a color: {s}"))).transpose()?.map(lin).unwrap_or(c.model);
        let color = if p.blocked { color.mix(c.blocked, 0.72) } else if p.ghost { color.mix(c.plate, 0.78) } else { color };
        let (s, k) = p.turn.to_radians().sin_cos();
        let (lo, hi) = (part.lo, part.hi);
        let m = (lo + hi) * 0.5;
        let at = v(p.x, p.y, p.z);
        things.push(Thing { at, sin: s, cos: k, color, selected: p.selected, supports: p.supports, mid: at + v(m.x * k - m.y * s, m.x * s + m.y * k, m.z), reach: (hi - lo).len() / 2. + 0.5, part });
    }
    let a = spec.azimuth.to_radians();
    // the light comes over the left shoulder, whatever side one looks from
    let toward = v(a.sin(), -a.cos(), 0.);
    let left = v(-a.cos(), -a.sin(), 0.);
    let light = (left * 0.62 + toward * 0.42 + v(0., 0., 0.95)).unit();
    let stamps = if spec.numbers && spec.plate[0] > 0. { text::edge_numbers(spec.plate, PLATE_MARGIN) } else { vec![] };
    let world = World { spec, cam, things, c, stamps, light, lines: spec.look == Look::Lines };

    // one ray a pixel, then more where something ends, bends or shows beads
    let first: Vec<(V, Hit)> = (0..h).into_par_iter().flat_map_iter(|y| { let world = &world; (0..w).map(move |x| world.sample(x as f32 + 0.5, y as f32 + 0.5)) }).collect();
    let at = |x: usize, y: usize| &first[y * w + x];
    let full: Vec<(V, f32)> = (0..h)
        .into_par_iter()
        .flat_map_iter(|y| {
            let (world, first, at) = (&world, &first, &at);
            (0..w).map(move |x| {
                let (c, me) = first[y * w + x];
                let mut busy = 0;
                for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                    if nx >= w || ny >= h { continue; }
                    let o = at(nx, ny).1;
                    if o.id != me.id || o.support != me.support || me.n.dot(o.n) < 0.96 { busy = 4; }
                }
                if busy == 0 && me.id >= 0 { busy = if world.lines { 3 } else if world.spec.look == Look::Design { 3 } else { 2 }; }
                if busy == 0 && me.id == -2 && world.near_number(x as f32 + 0.5, y as f32 + 0.5) { busy = 4; }
                let sel = |i: i32| if i >= 0 && world.things[i as usize].selected { 1f32 } else { 0. };
                if busy == 0 {
                    return (c, sel(me.id));
                }
                let (mut s, mut k) = (v(0., 0., 0.), 0.);
                for j in 0..busy {
                    for i in 0..busy {
                        let (c, h) = world.sample(x as f32 + (i as f32 + 0.5) / busy as f32, y as f32 + (j as f32 + 0.5) / busy as f32);
                        // bright spots must not win over the rest of the pixel
                        s = s + v(c.x.min(1.), c.y.min(1.), c.z.min(1.));
                        k += sel(h.id);
                    }
                }
                let q = 1. / (busy * busy) as f32;
                (s * q, k * q)
            })
        })
        .collect();

    // the line around what is selected: a hair of air, then the line
    let gap = 1.25 * spec.density;
    let wide = (1.75 * spec.density).max(1.5);
    let ring = if world.things.iter().any(|t| t.selected) { outside(&full.iter().map(|p| p.1).collect::<Vec<_>>(), w, h, gap + wide + 2.) } else { vec![] };
    out.par_chunks_exact_mut(4).enumerate().for_each(|(i, px)| {
        let (mut c, sel) = full[i];
        if let Some(&d) = ring.get(i) {
            if sel < 1. && d < gap + wide + 1. {
                let air = (gap + 0.5 - d).clamp(0., 1.) * (1. - sel);
                c = c.mix(world.c.ground * if spec.dark { 0.55 } else { 1. }, air * 0.9);
                let l = ((d - gap + 0.5).clamp(0., 1.) * (gap + wide + 0.5 - d).clamp(0., 1.)) * (1. - sel);
                c = c.mix(world.c.select, l);
            }
        }
        px.copy_from_slice(&[to_srgb(c.x as f64), to_srgb(c.y as f64), to_srgb(c.z as f64), 255]);
    });
    if spec.numbers || spec.plate[0] <= 0. {
        text::axes(spec, &world.cam, &world.c.axes, out);
    }
    Ok(())
}

/// distance of every pixel to the covered ones, in pixels, up to `far`
fn outside(cover: &[f32], w: usize, h: usize, far: f32) -> Vec<f32> {
    let r = far.ceil() as isize;
    // first along the rows, then the best of the rows around (exact, and quick for the few pixels a line is wide)
    let rows: Vec<f32> = (0..h)
        .into_par_iter()
        .flat_map_iter(|y| {
            let row = &cover[y * w..(y + 1) * w];
            let mut d = vec![1e6f32; w];
            let mut last = -1e6f32;
            for x in 0..w {
                if row[x] >= 0.5 { last = x as f32 } else if row[x] > 0. { last = last.max(x as f32 - (0.5 - row[x])) }
                d[x] = x as f32 - last;
            }
            last = 1e6;
            for x in (0..w).rev() {
                if row[x] >= 0.5 { last = x as f32 } else if row[x] > 0. { last = last.min(x as f32 + (0.5 - row[x])) }
                d[x] = d[x].min(last - x as f32).max(0.);
            }
            d
        })
        .collect();
    (0..w * h)
        .into_par_iter()
        .map(|i| {
            let (x, y) = (i % w, (i / w) as isize);
            let mut best = 1e6f32;
            for dy in -r..=r {
                let yy = y + dy;
                if yy < 0 || yy >= h as isize { continue; }
                let dx = rows[yy as usize * w + x];
                if dx > far { continue; }
                best = best.min(dx * dx + (dy * dy) as f32);
            }
            best.sqrt()
        })
        .collect()
}

/// the finished picture as a file
pub fn png(spec: &Spec) -> Result<Vec<u8>, String> {
    let mut b = vec![0; spec.width as usize * spec.height as usize * 4];
    render(spec, &mut b)?;
    let size = tiny_skia::IntSize::from_wh(spec.width, spec.height).ok_or("no size")?;
    tiny_skia::Pixmap::from_vec(b, size).ok_or("no picture")?.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_never_jump() {
        // a ray may only trust a distance function that grows no faster than the way it walked (times 1/trust)
        let mut too_much = vec![];
        for name in ["bracket", "bracket-flat", "impeller", "clip", "spacer", "plate", "plate-solid", "housing"] {
            let p = part(name).unwrap();
            let (lo, hi) = (p.lo, p.hi);
            let (mut worst, mut inside) = (0f32, 0);
            let mut seed = 7u32;
            let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed % 100_000) as f32 / 100_000. };
            for _ in 0..60_000 {
                let a = v(lo.x + (hi.x - lo.x) * rnd(), lo.y + (hi.y - lo.y) * rnd(), lo.z + (hi.z - lo.z) * rnd());
                let s = v(rnd() - 0.5, rnd() - 0.5, rnd() - 0.5).unit() * 0.05;
                let (x, y) = ((p.dist)(a), (p.dist)(a + s));
                if x < 0. { inside += 1 }
                if x > 0. && y > 0. { worst = worst.max((x - y).abs() / 0.05); }
            }
            assert!(inside > 500, "{name}: nothing there");
            println!("{name}: grows at most {worst:.2} a millimeter, trusted {}", p.trust);
            too_much.extend((worst * p.trust > 1.12).then(|| format!("{name}: grows {worst:.2} a millimeter, trusted {}", p.trust)));
        }
        assert!(too_much.is_empty(), "{}", too_much.join("\n"));
    }

    #[test]
    fn parts_fill_their_boxes() {
        for name in ["bracket", "bracket-flat", "impeller", "clip", "spacer", "plate", "plate-solid", "housing"] {
            let p = part(name).unwrap();
            // nothing sticks out: the box, a little larger, is outside everywhere
            let (lo, hi) = (p.lo - v(0.6, 0.6, 0.6), p.hi + v(0.6, 0.6, 0.6));
            for i in 0..=60 {
                for j in 0..=60 {
                    let (a, b) = (i as f32 / 60., j as f32 / 60.);
                    let m = |l: V, h: V, x: f32, y: f32, z: f32| v(l.x + (h.x - l.x) * x, l.y + (h.y - l.y) * y, l.z + (h.z - l.z) * z);
                    for q in [m(lo, hi, 0., a, b), m(lo, hi, 1., a, b), m(lo, hi, a, 0., b), m(lo, hi, a, 1., b), m(lo, hi, a, b, 0.), m(lo, hi, a, b, 1.)] {
                        assert!((p.dist)(q) > 0., "{name} sticks out of its box at {q:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn what_the_camera_looks_at_is_in_the_middle_of_the_free_part() {
        let c = Camera::new(v(110., 100., 20.), 500., -30., 25., 26., [100., 50., 900., 650.]);
        let (x, y, _) = c.project(v(110., 100., 20.));
        assert!((x - 500.).abs() < 0.01 && (y - 350.).abs() < 0.01);
        // a ray through a projected point hits it again
        let p = v(30., 40., 12.);
        let (x, y, _) = c.project(p);
        let d = c.ray(x, y);
        let t = (p - c.eye).len();
        assert!((c.eye + d * t - p).len() < 0.01);
    }

    #[test]
    fn bad_orders_are_refused() {
        let mut b = vec![0; 16];
        assert!(render(&Spec { width: 0, ..Spec::default() }, &mut b).is_err());
        assert!(render(&Spec { width: 2, height: 2, parts: vec![Placed { shape: "whale".into(), ..Placed::default() }], ..Spec::default() }, &mut b).is_err());
        assert!(render(&Spec { width: 3, height: 2, ..Spec::default() }, &mut b).is_err());
        assert!(render(&Spec { width: 2, height: 2, parts: vec![Placed { color: Some("yellow".into()), ..Placed::default() }], ..Spec::default() }, &mut b).is_err());
        assert!(render(&Spec { width: 2, height: 2, ..Spec::default() }, &mut b).is_ok());
    }

    #[test]
    fn drawing_twice_gives_the_same_picture() {
        let s = Spec { width: 160, height: 120, free: [0., 0., 160., 120.], look: Look::Lines, cut: 20., parts: vec![Placed { x: 110., y: 110., supports: true, selected: true, ..Placed::default() }], ..Spec::default() };
        let (mut a, mut b) = (vec![0; 160 * 120 * 4], vec![0; 160 * 120 * 4]);
        render(&s, &mut a).unwrap();
        render(&s, &mut b).unwrap();
        assert_eq!(a, b);
        assert!(a.chunks(4).collect::<std::collections::HashSet<_>>().len() > 500, "a flat picture");
    }
}
