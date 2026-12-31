//! Reads the outlines of a DXF file: lines, arcs, circles, polylines with bends, ellipses and splines, also those inside of blocks.
//! Texts, sizes, hatches and everything that is not flat are left out and counted.

use crate::prims::{Affine, Prims};
use solidkit::{Vec2, vec2};
use std::collections::HashMap;
use std::f64::consts::TAU;

pub struct Read {
    pub prims: Prims,
    /// texts, sizes, hatches and the like
    pub left_out: usize,
    /// the file says what its numbers are; otherwise they are taken as millimeters
    pub unit_known: bool,
}

/// One entity or table entry: its kind and all its values in the order of the file.
#[derive(Clone, Debug)]
struct Item<'a> {
    kind: &'a str,
    codes: Vec<(i32, &'a str)>,
}
impl<'a> Item<'a> {
    fn text(&self, code: i32) -> Option<&'a str> {
        self.codes.iter().find(|c| c.0 == code).map(|c| c.1)
    }
    fn number(&self, code: i32) -> Option<f64> {
        self.text(code)?.parse().ok().filter(|v: &f64| v.is_finite())
    }
    fn whole(&self, code: i32) -> i64 {
        self.number(code).map_or(0, |v| v as i64)
    }
    fn point(&self, code: i32) -> Option<Vec2> {
        Some(vec2(self.number(code)?, self.number(code + 10)?))
    }
    fn all(&self, code: i32) -> Vec<f64> {
        self.codes.iter().filter(|c| c.0 == code).filter_map(|c| c.1.parse().ok()).filter(|v: &f64| v.is_finite()).collect()
    }
    fn points(&self, code: i32) -> Vec<Vec2> {
        self.all(code).into_iter().zip(self.all(code + 10)).map(|(x, y)| vec2(x, y)).collect()
    }
    /// Where the plane of a flat thing looks to: up, down (then everything is seen from behind), or neither.
    fn side(&self) -> Option<bool> {
        let z = self.number(230).unwrap_or(1.0);
        let flat = self.number(210).unwrap_or(0.0).abs() < 1e-6 && self.number(220).unwrap_or(0.0).abs() < 1e-6;
        (flat && z.abs() > 0.5).then_some(z > 0.0)
    }
}

struct Layer {
    hidden: bool,
    dashed: bool,
}
struct Block<'a> {
    base: Vec2,
    items: Vec<Item<'a>>,
}
struct File<'a> {
    layers: HashMap<String, Layer>,
    blocks: HashMap<String, Block<'a>>,
    work: usize,
}

/// Lines with dashes in them show an axis or something hidden. They cut nothing out.
fn dashed(name: &str) -> bool {
    let n = name.to_ascii_uppercase();
    ["CENTER", "DASH", "HIDDEN", "PHANTOM", "DOT", "DIVIDE", "BORDER"].iter().any(|k| n.contains(k)) || n.starts_with("ACAD_ISO") && !n.contains("ISO01")
}

/// None: this is no DXF file with text in it.
pub fn read(text: &str) -> Option<Read> {
    let mut lines = text.lines();
    let mut items: Vec<Item<'_>> = Vec::new();
    let mut unit = (0, None);
    let mut variable = "";
    while let (Some(code), Some(value)) = (lines.next(), lines.next()) {
        // a file that ends in the middle still has its first part
        let Ok(code) = code.trim().trim_start_matches('\u{feff}').parse::<i32>() else { if items.is_empty() { return None } else { break } };
        let value = value.trim();
        match code {
            0 => { if items.len() > 1_000_000 { return None } items.push(Item { kind: value, codes: Vec::new() }) }
            999 => {}
            9 => variable = value,
            70 if variable == "$INSUNITS" => { unit.0 = value.parse().unwrap_or(0); variable = "" }
            70 if variable == "$MEASUREMENT" => { unit.1 = value.parse::<i32>().ok(); variable = "" }
            _ => if let Some(i) = items.last_mut() { i.codes.push((code, value)) } else { return None },
        }
    }
    if !items.iter().any(|i| i.kind == "SECTION") { return None }
    let mm = match unit.0 { 1 => 25.4, 2 => 304.8, 4 => 1.0, 5 => 10.0, 6 => 1000.0, 8 => 25.4e-6, 9 => 0.0254, 10 => 914.4, 13 => 0.001, 14 => 100.0, _ => 0.0 };
    let mut file = File { layers: HashMap::new(), blocks: HashMap::new(), work: 0 };
    let mut drawn: Vec<Item<'_>> = Vec::new();
    let mut section = "";
    let mut block: Option<(String, Block<'_>)> = None;
    for i in items {
        match i.kind {
            "SECTION" => section = i.text(2).unwrap_or(""),
            "ENDSEC" => section = "",
            "LAYER" if section == "TABLES" => {
                let l = Layer { hidden: i.whole(70) & 1 != 0 || i.number(62).is_some_and(|c| c < 0.0), dashed: i.text(6).is_some_and(dashed) };
                file.layers.insert(i.text(2).unwrap_or("").to_uppercase(), l);
            }
            "BLOCK" if section == "BLOCKS" => block = Some((i.text(2).unwrap_or("").to_uppercase(), Block { base: i.point(10).unwrap_or_default(), items: Vec::new() })),
            "ENDBLK" => if let Some((name, b)) = block.take() { file.blocks.insert(name, b); },
            _ if section == "BLOCKS" => if let Some(b) = &mut block { b.1.items.push(i) },
            _ if section == "ENTITIES" => drawn.push(i),
            _ => {}
        }
    }
    let mut out = Read { prims: Prims::default(), left_out: 0, unit_known: mm > 0.0 };
    let t = if mm > 0.0 { Affine::scaled(mm, mm) } else { Affine::ONE };
    file.draw(&drawn, &t, &mut out, 0, None);
    Some(out)
}

impl File<'_> {
    fn draw(&mut self, items: &[Item<'_>], t: &Affine, out: &mut Read, depth: u32, outer: Option<(&str, bool)>) {
        let mut k = 0;
        while k < items.len() {
            let i = &items[k];
            k += 1;
            self.work += 1;
            if self.work > 1_000_000 || out.prims.too_many { return }
            // the corners of an old polyline are entities of their own that follow it
            let mut corners: &[Item<'_>] = &[];
            if i.kind == "POLYLINE" {
                let n = items[k..].iter().take_while(|v| v.kind == "VERTEX").count();
                corners = &items[k..k + n];
                k += n;
            }
            if matches!(i.kind, "SEQEND" | "VERTEX" | "ATTRIB" | "ATTDEF" | "VIEWPORT" | "POINT") { continue }
            // another sheet of the same file, or not to be seen
            if i.whole(67) == 1 || i.whole(60) == 1 { continue }
            let name = i.text(8).unwrap_or("0");
            // what is on layer 0 inside of a block belongs to where the block is
            let (layer, outer_dashed) = match outer { Some((l, d)) if name == "0" => (l, d), _ => (name, false) };
            let l = self.layers.get(&layer.to_uppercase());
            if l.is_some_and(|l| l.hidden) { continue }
            let by_layer = outer_dashed || l.is_some_and(|l| l.dashed);
            let help = match i.text(6).map(str::to_ascii_uppercase).as_deref() { None | Some("BYLAYER" | "BYBLOCK") => by_layer, Some(n) => dashed(n) };
            out.prims.as_help = help;
            let p = &mut out.prims;
            // seen from behind, left and right change places
            let side = i.side();
            let flip = if side == Some(false) { t.after(&Affine::scaled(-1.0, 1.0)) } else { *t };
            let known = match (i.kind, side) {
                ("LINE", _) => i.point(10).zip(i.point(11)).map(|(a, b)| p.line(t, a, b)),
                ("CIRCLE", Some(_)) => i.point(10).zip(i.number(40)).filter(|c| c.1 > 0.0).map(|(c, r)| p.ellipse(&flip, c, vec2(r, 0.0), vec2(0.0, r), 0.0, TAU)),
                ("ARC", Some(_)) => i.point(10).zip(i.number(40)).filter(|c| c.1 > 0.0).map(|(c, r)| {
                    let (a, b) = (i.number(50).unwrap_or(0.0).to_radians(), i.number(51).unwrap_or(360.0).to_radians());
                    let way = (b - a).rem_euclid(TAU);
                    p.ellipse(&flip, c, vec2(r, 0.0), vec2(0.0, r), a, a + if way < 1e-9 { TAU } else { way });
                }),
                ("ELLIPSE", Some(up)) => i.point(10).zip(i.point(11)).zip(i.number(40)).map(|((c, x), k)| {
                    let y = if up { vec2(-x.y, x.x) } else { vec2(x.y, -x.x) } * k;
                    let (a, b) = (i.number(41).unwrap_or(0.0), i.number(42).unwrap_or(TAU));
                    let way = (b - a).rem_euclid(TAU);
                    p.ellipse(t, c, x, y, a, a + if way < 1e-9 { TAU } else { way });
                }),
                ("LWPOLYLINE", Some(_)) => {
                    // the bend stands behind the corner it begins at
                    let mut all: Vec<(Vec2, f64)> = Vec::new();
                    let mut x = 0.0;
                    for (code, v) in &i.codes {
                        let v = || v.parse::<f64>().ok().filter(|v| v.is_finite());
                        match code { 10 => x = v().unwrap_or(0.0), 20 => all.push((vec2(x, v().unwrap_or(0.0)), 0.0)), 42 => if let (Some(l), Some(v)) = (all.last_mut(), v()) { l.1 = v }, _ => {} }
                    }
                    polyline(p, &flip, &all, i.whole(70) & 1 != 0);
                    Some(())
                }
                // nets and bodies are polylines too, for DXF
                ("POLYLINE", Some(_)) if i.whole(70) & (16 | 64) == 0 => {
                    let all: Vec<(Vec2, f64)> = corners.iter().filter(|v| v.whole(70) & 16 == 0).filter_map(|v| Some((v.point(10)?, v.number(42).unwrap_or(0.0)))).collect();
                    let t = if i.whole(70) & 8 != 0 { t } else { &flip };
                    polyline(p, t, &all, i.whole(70) & 1 != 0);
                    Some(())
                }
                ("SPLINE", _) => spline(p, t, i),
                ("INSERT", Some(_)) if depth < 8 => i.text(2).map(str::to_uppercase).and_then(|n| self.blocks.remove_entry(&n)).map(|(n, b)| {
                    // taken out while it is drawn, so a block can't hold itself
                    let (sx, sy) = (i.number(41).unwrap_or(1.0), i.number(42).unwrap_or(1.0));
                    let at = flip.after(&{ let p = i.point(10).unwrap_or_default(); Affine::moved(p.x, p.y) }).after(&Affine::turned(i.number(50).unwrap_or(0.0)));
                    let (cols, rows) = (i.whole(70).clamp(1, 1000), i.whole(71).clamp(1, 1000));
                    for c in 0..cols {
                        for r in 0..rows {
                            let there = at.after(&Affine::moved(c as f64 * i.number(44).unwrap_or(0.0), r as f64 * i.number(45).unwrap_or(0.0))).after(&Affine::scaled(sx, sy)).after(&Affine::moved(-b.base.x, -b.base.y));
                            if there.is_usable() { self.draw(&b.items, &there, out, depth + 1, Some((layer, help))) }
                        }
                    }
                    self.blocks.insert(n, b);
                }),
                _ => None,
            };
            if known.is_none() { out.left_out += 1 }
        }
    }
}

/// Corners with bends between them: the bend is a quarter of the angle's tangent, positive to the left.
fn polyline(p: &mut Prims, t: &Affine, all: &[(Vec2, f64)], closed: bool) {
    let n = all.len();
    if n < 2 { return }
    for k in 0..if closed { n } else { n - 1 } {
        let ((a, bend), (b, _)) = (all[k], all[(k + 1) % n]);
        let d = b - a;
        if bend.abs() < 1e-9 || d.length() < 1e-9 { p.line(t, a, b); continue }
        let c = (a + b) * 0.5 + vec2(-d.y, d.x) * ((1.0 - bend * bend) / (4.0 * bend));
        let r = a - c;
        p.ellipse(t, c, r, vec2(-r.y, r.x), 0.0, 4.0 * bend.atan());
    }
}

fn spline(p: &mut Prims, t: &Affine, i: &Item<'_>) -> Option<()> {
    let (degree, knots, points) = (usize::try_from(i.whole(71)).ok().filter(|d| (1..=20).contains(d)).unwrap_or(3), i.all(40), i.points(10));
    let n = points.len();
    if n > degree && knots.len() == n + degree + 1 && knots.windows(2).all(|w| w[0] <= w[1]) {
        let weights = Some(i.all(41)).filter(|w| w.len() == n && w.iter().all(|w| *w > 0.0)).unwrap_or_else(|| vec![1.0; n]);
        // the placement goes first: the curve is only looked at in millimeters
        let c: Vec<[f64; 3]> = points.iter().zip(&weights).map(|(q, w)| { let q = t.point(*q); [q.x * w, q.y * w, *w] }).collect();
        for k in degree..n {
            let (s, e) = (knots[k], knots[k + 1]);
            if e - s < 1e-12 * (knots[n] - knots[degree]).abs().max(1e-300) { continue }
            let at = |u: f64| {
                let mut d: Vec<[f64; 3]> = c[k - degree..=k].to_vec();
                let mut rise = [0.0; 3];
                for r in 1..=degree {
                    for j in (r..=degree).rev() {
                        let (lo, hi) = (knots[j + k - degree], knots[j + 1 + k - r]);
                        let a = (u - lo) / (hi - lo);
                        if r == degree { for x in 0..3 { rise[x] = (d[j][x] - d[j - 1][x]) * degree as f64 / (hi - lo) } }
                        let before = d[j - 1];
                        for x in 0..3 { d[j][x] = before[x] * (1.0 - a) + d[j][x] * a }
                    }
                }
                let v = d[degree];
                let q = vec2(v[0] / v[2], v[1] / v[2]);
                (q, vec2((rise[0] - q.x * rise[2]) / v[2], (rise[1] - q.y * rise[2]) / v[2]))
            };
            // where it stands still for a moment, the direction is the one it leaves in
            let f = |x: f64| {
                let (q, w) = at(x);
                if w.length() * (e - s) > 1e-7 { return (q, w) }
                let h = (e - s) * 1e-4 * if x > (s + e) / 2.0 { -1.0 } else { 1.0 };
                (q, (at(x + h).0 - q) * h.signum())
            };
            let m = (s + e) / 2.0;
            p.curve(&f, s, m, 0);
            p.curve(&f, m, e, 0);
        }
        return Some(());
    }
    // only the places it goes through: a smooth curve through them
    let q = i.points(11);
    if q.len() < 2 { return None }
    let closed = i.whole(70) & 1 != 0 || (q[0] - q[q.len() - 1]).length() < 1e-9;
    let q: Vec<Vec2> = q.windows(2).filter(|w| (w[1] - w[0]).length() > 1e-9).map(|w| w[0]).chain([q[q.len() - 1]]).collect();
    let l = q.len();
    let long = |a: usize| (q[a + 1] - q[a]).length();
    let way = |k: usize| {
        let (a, b) = match k { 0 if closed && l > 2 => (l - 2, 0), 0 => return (q[1] - q[0]) * (1.0 / long(0)), k if k == l - 1 && closed && l > 2 => (l - 2, 0), k if k == l - 1 => return (q[k] - q[k - 1]) * (1.0 / long(k - 1)), k => (k - 1, k) };
        let (u, v) = ((q[a + 1] - q[a]) * (1.0 / long(a)), (q[b + 1] - q[b]) * (1.0 / long(b)));
        (u * long(b) + v * long(a)) * (1.0 / (long(a) + long(b)))
    };
    for k in 0..l - 1 { let h = long(k) / 3.0; p.cubic(t, [q[k], q[k] + way(k) * h, q[k + 1] - way(k + 1) * h, q[k + 1]]) }
    Some(())
}
