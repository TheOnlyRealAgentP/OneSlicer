//! The bed mesh of a Klipper printer: how high the plate is where it was measured, and that as a picture. The page draws the
//! same picture as the app, so this file is also a part of `station` and needs nothing but `serde_json`.
//!
//! Klipper tells it in the object `bed_mesh` (Status_Reference.md): `probed_matrix` has one row for each y, from the front to
//! the back, and in it one number for each x, from the left to the right; `mesh_matrix` is the same, filled in between.

use serde_json::{Value, json};

/// Nobody measures more points than that; a larger table is not one.
const MOST: usize = 250;
/// So many faces along each side.
const FACES: usize = 24;

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub name: String,
    /// The printer uses it right now; otherwise it is only saved.
    pub loaded: bool,
    /// The names of all that are saved.
    pub saved: Vec<String>,
    /// Left and front, right and back, in millimeters.
    pub min: [f64; 2],
    pub max: [f64; 2],
    /// What was measured, in rows from the front to the back.
    pub rows: Vec<Vec<f64>>,
    /// With points in between.
    fine: Vec<Vec<f64>>,
}

/// One point of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Rows of the same length, at least two by two, with nothing but numbers.
fn table(v: &Value) -> Option<Vec<Vec<f64>>> {
    let rows = v.as_array().filter(|r| (2..=MOST).contains(&r.len()))?;
    let out: Option<Vec<Vec<f64>>> =
        rows.iter().map(|r| r.as_array()?.iter().map(|n| n.as_f64().filter(|n| n.abs() < 100.0)).collect()).collect();
    let out = out?;
    let width = out[0].len();
    ((2..=MOST).contains(&width) && out.iter().all(|r| r.len() == width)).then_some(out)
}

fn pair(v: &Value) -> Option<[f64; 2]> {
    Some([v[0].as_f64()?, v[1].as_f64()?])
}

impl Mesh {
    /// Out of Klipper's `bed_mesh`: the one that is used, or the saved one with this name; without either the saved `default`
    /// or the first. `None`: nothing was measured yet.
    pub fn klipper(own: &Value, wanted: Option<&str>) -> Option<Self> {
        let profiles = own["profiles"].as_object();
        let saved: Vec<String> = profiles.into_iter().flat_map(|p| p.keys().take(100).cloned()).collect();
        let active = own["profile_name"].as_str().unwrap_or_default();
        let used = || {
            let rows = table(&own["probed_matrix"])?;
            let fine = table(&own["mesh_matrix"]).unwrap_or_else(|| rows.clone());
            Some(Self {
                name: active.to_owned(),
                loaded: true,
                saved: saved.clone(),
                min: pair(&own["mesh_min"])?,
                max: pair(&own["mesh_max"])?,
                rows,
                fine,
            })
        };
        let kept = |name: &str| {
            let one = profiles?.get(name)?;
            let (rows, about) = (table(&one["points"])?, &one["mesh_params"]);
            let number = |key: &str| about[key].as_f64();
            let (min, max) = ([number("min_x")?, number("min_y")?], [number("max_x")?, number("max_y")?]);
            Some(Self { name: name.to_owned(), loaded: false, saved: saved.clone(), min, max, fine: rows.clone(), rows })
        };
        let out = match wanted.filter(|w| *w != active) {
            Some(name) => kept(name),
            None => used().or_else(|| kept("default")).or_else(|| saved.iter().find_map(|name| kept(name))),
        };
        out.filter(|m| m.max[0] > m.min[0] && m.max[1] > m.min[1])
    }

    fn spot(&self, best: impl Fn(f64, f64) -> bool) -> Spot {
        let (high, wide) = (self.rows.len(), self.rows[0].len());
        let mut out = Spot { x: self.min[0], y: self.min[1], z: self.rows[0][0] };
        for (j, row) in self.rows.iter().enumerate() {
            for (i, z) in row.iter().enumerate() {
                if best(*z, out.z) {
                    let at =
                        |k: usize, n: usize, axis: usize| self.min[axis] + (self.max[axis] - self.min[axis]) * k as f64 / (n - 1) as f64;
                    out = Spot { x: at(i, wide, 0), y: at(j, high, 1), z: *z };
                }
            }
        }
        out
    }

    pub fn lowest(&self) -> Spot {
        self.spot(|a, b| a < b)
    }

    pub fn highest(&self) -> Spot {
        self.spot(|a, b| a > b)
    }

    /// "front left", "back", "center"
    pub fn place(&self, s: &Spot) -> &'static str {
        let third = |v: f64, axis: usize| (((v - self.min[axis]) / (self.max[axis] - self.min[axis]) * 3.0) as usize).min(2);
        [["front left", "front", "front right"], ["left", "center", "right"], ["back left", "back", "back right"]][third(s.y, 1)]
            [third(s.x, 0)]
    }

    pub fn json(&self) -> Value {
        let spot = |s: Spot| json!({"x": s.x, "y": s.y, "z": s.z, "place": self.place(&s)});
        json!({
            "name": self.name, "loaded": self.loaded, "saved": self.saved, "min": self.min, "max": self.max, "rows": self.rows, "fine": self.fine,
            "low": spot(self.lowest()), "high": spot(self.highest()), "words": self.words(),
        })
    }

    pub fn read(v: &Value) -> Option<Self> {
        let rows = table(&v["rows"])?;
        Some(Self {
            name: v["name"].as_str().unwrap_or_default().to_owned(),
            loaded: v["loaded"] == true,
            saved: v["saved"].as_array().into_iter().flatten().filter_map(|n| n.as_str()).map(str::to_owned).collect(),
            min: pair(&v["min"])?,
            max: pair(&v["max"])?,
            fine: table(&v["fine"]).unwrap_or_else(|| rows.clone()),
            rows,
        })
        .filter(|m| m.max[0] > m.min[0] && m.max[1] > m.min[1])
    }

    /// What it means, in one sentence.
    pub fn words(&self) -> String {
        let range = self.highest().z - self.lowest().z;
        let more = if range > 1.0 {
            "That is a lot: look at the screws of the plate and at what lies under it."
        } else {
            "The printer makes up for this while it prints."
        };
        format!("The highest and lowest points differ by {range:.2} mm. {more}")
    }

    /// The height anywhere on it, `u` and `v` from 0 to 1.
    fn at(&self, u: f64, v: f64) -> f64 {
        let (rows, wide) = (&self.fine, self.fine[0].len());
        let cut = |t: f64, n: usize| {
            let t = t.clamp(0.0, 1.0) * (n - 1) as f64;
            let i = (t as usize).min(n - 2);
            (i, t - i as f64)
        };
        let ((i, a), (j, b)) = (cut(u, wide), cut(v, rows.len()));
        let line = |j: usize| rows[j][i] * (1.0 - a) + rows[j][i + 1] * a;
        line(j) * (1.0 - b) + line(j + 1) * b
    }
}

/// The picture: seen from the front and above, turned by `turn` degrees. `area`: the plate, left, front, right, back; else the
/// measured part. Heights are drawn much larger than they are, the same for every direction.
///
/// `size`, `plate` (its corners), `faces`: `[[x, y] four times, level]` from the back to the front, `level` from -1 (as low as
/// `scale` below nothing) to 1; `low` and `high`: the point, and the one below it on the plate.
pub fn view(m: &Mesh, area: Option<[f64; 4]>, turn: f64) -> Value {
    let [left, front, right, back] = area.filter(|a| a[2] > a[0] && a[3] > a[1]).unwrap_or([m.min[0], m.min[1], m.max[0], m.max[1]]);
    let (low, high) = (m.lowest(), m.highest());
    let scale = low.z.abs().max(high.z.abs()).max(0.05);
    let wide = (right - left).max(back - front);
    // a plate that is almost flat shall look so
    let rise = 0.22 * wide / (high.z - low.z).max(0.2);
    let (sin, cos) = turn.to_radians().sin_cos();
    let (tilt, up) = (0.55, 0.83);
    let (cx, cy) = ((left + right) / 2.0, (front + back) / 2.0);
    // right on the screen, away from us, up
    let turned = |x: f64, y: f64| ((x - cx) * cos - (y - cy) * sin, (x - cx) * sin + (y - cy) * cos);
    let point = |x: f64, y: f64, z: f64| {
        let (a, b) = turned(x, y);
        [a, -b * tilt - z * rise * up]
    };
    let ground = low.z.min(0.0) - (high.z - low.z).max(0.2) * 0.35;
    let corners = [(left, front), (right, front), (right, back), (left, back)];
    let mut faces = Vec::with_capacity(FACES * FACES);
    let place = |i: usize, axis: usize| m.min[axis] + (m.max[axis] - m.min[axis]) * i as f64 / FACES as f64;
    let step = |i: usize| i as f64 / FACES as f64;
    for j in 0..FACES {
        for i in 0..FACES {
            let four = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let z: Vec<f64> = four.iter().map(|(i, j)| m.at(step(*i), step(*j))).collect();
            let points: Vec<[f64; 2]> = four.iter().zip(&z).map(|((i, j), z)| point(place(*i, 0), place(*j, 1), *z)).collect();
            let far =
                turned(place(i, 0) + (m.max[0] - m.min[0]) / FACES as f64 / 2.0, place(j, 1) + (m.max[1] - m.min[1]) / FACES as f64 / 2.0)
                    .1;
            faces.push((far, points, z.iter().sum::<f64>() / 4.0 / scale));
        }
    }
    faces.sort_by(|a, b| b.0.total_cmp(&a.0));
    let plate = corners.map(|(x, y)| point(x, y, ground));
    let marks = [low, high].map(|s| [point(s.x, s.y, s.z), point(s.x, s.y, ground)]);
    // everything into a frame that begins at 0, 0
    let all = || plate.iter().chain(faces.iter().flat_map(|f| &f.1)).chain(marks.iter().flatten());
    let edge = |axis: usize, pick: fn(f64, f64) -> f64, start: f64| all().fold(start, |e, p| pick(e, p[axis]));
    let (x0, y0) = (edge(0, f64::min, f64::MAX), edge(1, f64::min, f64::MAX));
    let (x1, y1) = (edge(0, f64::max, f64::MIN), edge(1, f64::max, f64::MIN));
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let moved = |p: &[f64; 2]| json!([round(p[0] - x0), round(p[1] - y0)]);
    let front_edge = moved(&point((left + right) / 2.0, front, ground));
    json!({
        "size": [round(x1 - x0), round(y1 - y0)],
        "plate": plate.iter().map(moved).collect::<Vec<_>>(),
        "front": front_edge,
        "faces": faces.iter().map(|(_, p, level)| json!([p.iter().map(moved).collect::<Vec<_>>(), (level.clamp(-1.0, 1.0) * 1000.0).round() / 1000.0])).collect::<Vec<_>>(),
        "low": marks[0].iter().map(moved).collect::<Vec<_>>(),
        "high": marks[1].iter().map(moved).collect::<Vec<_>>(),
        "scale": scale,
    })
}

/// The color for a level: blue is low, red is high, gray is zero. For a light or a dark background.
pub fn color(level: f64, dark: bool) -> String {
    let (zero, low, high) = if dark {
        ([0x38, 0x38, 0x38], [0x33, 0x8c, 0xed], [0xeb, 0x62, 0x63])
    } else {
        ([0xef, 0xef, 0xef], [0x23, 0x70, 0xcd], [0xec, 0x46, 0x47])
    };
    let (level, end) = (level.clamp(-1.0, 1.0), if level < 0.0 { low } else { high });
    let mix = |i: usize| (f64::from(zero[i]) + (f64::from(end[i]) - f64::from(zero[i])) * level.abs()).round() as u8;
    format!("#{:02X}{:02X}{:02X}", mix(0), mix(1), mix(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own() -> Value {
        json!({"profile_name": "default", "mesh_min": [10.0, 20.0], "mesh_max": [210.0, 220.0],
            "probed_matrix": [[-0.1, 0.0, 0.05], [0.0, 0.0, 0.1], [0.05, 0.1, 0.22]], "mesh_matrix": [[]],
            "profiles": {"default": {}, "hot": {"points": [[0.0, 0.1], [0.2, 0.3]], "mesh_params": {"min_x": 0.0, "max_x": 100.0, "min_y": 5.0, "max_y": 105.0}}}})
    }

    #[test]
    fn what_was_measured() {
        let m = Mesh::klipper(&own(), None).unwrap();
        let (low, high) = (m.lowest(), m.highest());
        assert_eq!((low, m.place(&low)), (Spot { x: 10.0, y: 20.0, z: -0.1 }, "front left"));
        assert_eq!((high, m.place(&high)), (Spot { x: 210.0, y: 220.0, z: 0.22 }, "back right"));
        assert_eq!(m.words(), "The highest and lowest points differ by 0.32 mm. The printer makes up for this while it prints.");
        assert_eq!(Mesh::read(&m.json()), Some(m.clone()));
        // a saved one by its name
        let hot = Mesh::klipper(&own(), Some("hot")).unwrap();
        assert_eq!((hot.loaded, hot.rows.len(), hot.max), (false, 2, [100.0, 105.0]));
        assert_eq!(Mesh::klipper(&own(), Some("gone")), None);
        // none is used: a saved one, and it is said
        let mut none = own();
        none["probed_matrix"] = json!([[]]);
        none["profile_name"] = json!("");
        assert_eq!(Mesh::klipper(&none, None).map(|m| (m.name, m.loaded)), Some(("hot".into(), false)));
        assert_eq!(Mesh::klipper(&json!({"profile_name": "", "probed_matrix": [[]], "profiles": {}}), None), None);
        assert_eq!(Mesh::klipper(&Value::Null, None), None);
    }

    #[test]
    fn between_the_points() {
        let m = Mesh::klipper(&own(), Some("hot")).unwrap();
        for (u, v, z) in [(0.0, 0.0, 0.0), (1.0, 0.0, 0.1), (0.0, 1.0, 0.2), (1.0, 1.0, 0.3), (0.5, 0.5, 0.15)] {
            assert!((m.at(u, v) - z).abs() < 1e-9, "{u} {v}");
        }
    }

    #[test]
    fn the_picture() {
        let m = Mesh::klipper(&own(), None).unwrap();
        let v = view(&m, Some([0.0, 0.0, 230.0, 230.0]), 0.0);
        let at = |v: &Value| (v[0].as_f64().unwrap(), v[1].as_f64().unwrap());
        let (w, h) = at(&v["size"]);
        assert_eq!(v["faces"].as_array().unwrap().len(), FACES * FACES);
        for p in v["faces"].as_array().unwrap().iter().flat_map(|f| f[0].as_array().unwrap()).chain(v["plate"].as_array().unwrap()) {
            let (x, y) = at(p);
            assert!((-0.01..=w + 0.01).contains(&x) && (-0.01..=h + 0.01).contains(&y), "{x} {y} in {w} {h}");
        }
        // seen from the front: left is left, the back is further up, and the high corner stands above its foot
        let (low, high) = (&v["low"], &v["high"]);
        assert!(at(&low[0]).0 < at(&high[0]).0 && at(&low[1]).1 > at(&high[1]).1 && at(&high[0]).1 < at(&high[1]).1);
        assert_eq!(v["scale"], 0.22);
        // turned to the other side
        let back = view(&m, None, 180.0);
        assert!(at(&back["low"][0]).0 > at(&back["high"][0]).0);
        // the first face is the one furthest away
        assert!(at(&v["faces"][0][0][0]).1 < at(&v["faces"][FACES * FACES - 1][0][0]).1);
    }

    #[test]
    fn colors() {
        assert_eq!([color(-1.0, false), color(0.0, false), color(1.0, false)], ["#2370CD", "#EFEFEF", "#EC4647"]);
        assert_eq!([color(-9.0, true), color(0.0, true), color(1.0, true)], ["#338CED", "#383838", "#EB6263"]);
    }
}
