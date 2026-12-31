//! What of a picture is used, and how light and dark become numbers.
use crate::{Ask, form::{Field, Kind}, picture::Picture};

/// The choices about a picture. The part that is used is given in shares of it: left, top, right, bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub crop: [f64; 4],
    /// -1 to 1, 0 leaves it
    pub bright: f64,
    pub contrast: f64,
    pub invert: bool,
}
impl Default for Tone {
    fn default() -> Self {
        Tone { crop: [0.0, 0.0, 1.0, 1.0], bright: 0.0, contrast: 0.0, invert: false }
    }
}

/// The fields of every maker that begins with a picture.
pub const BRIGHT: Field = Field::new("Picture", "bright", "Brightness", Kind::Slider(-100.0, 100.0, "%"), "0");
pub const CONTRAST: Field = Field::new("Picture", "contrast", "Contrast", Kind::Slider(-100.0, 100.0, "%"), "0");
pub const INVERT: Field = Field::new("Picture", "invert", "Swap light and dark", Kind::Switch, "off");
impl Tone {
    pub fn of(a: &Ask) -> Tone {
        let mut t = Tone { bright: a.values.number("bright") / 100.0, contrast: a.values.number("contrast") / 100.0, invert: a.values.on("invert"), ..Default::default() };
        t.cut(a.crop);
        t
    }
}

/// Numbers in rows from the top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub v: Vec<f32>,
}
impl Grid {
    pub fn at(&self, x: usize, y: usize) -> f32 {
        self.v[y * self.w + x]
    }
}

/// Which old points a new one is made of, and how much of each. Its middle lies where the new point is; every old point counts when there are fewer new
/// ones, and between old points it is shared.
fn weights(from: f64, to: f64, old: usize, new: usize) -> Vec<(usize, Vec<f32>)> {
    // the first and the last new point lie on the edges
    let step = (to - from) / (new.max(2) - 1) as f64;
    let reach = (step / 1.0).max(1.0);
    (0..new)
        .map(|i| {
            let c = from + step * i as f64 - 0.5;
            let (a, b) = (((c - reach).ceil().max(0.0) as usize).min(old - 1), ((c + reach).floor().max(0.0) as usize).min(old - 1));
            let mut w: Vec<f32> = (a..=b).map(|k| (1.0 - (k as f64 - c).abs() / reach).max(0.0) as f32).collect();
            let sum: f32 = w.iter().sum();
            if sum <= 1e-6 { w = vec![0.0; b - a + 1]; w[if c <= a as f64 { 0 } else { b - a }] = 1.0 } else { w.iter_mut().for_each(|x| *x /= sum) }
            (a, w)
        })
        .collect()
}

impl Tone {
    /// How bright the picture is, 0 to 1, in `w` x `h` places from its upper left corner to its lower right one. What is not solid counts as white.
    pub fn light(&self, p: &Picture, w: usize, h: usize) -> Grid {
        let gray: Vec<f32> = p.rgba.as_chunks::<4>().0.iter().map(|c| {
            let a = f32::from(c[3]) / 255.0;
            (0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2])) / 255.0 * a + 1.0 - a
        }).collect();
        let mut g = self.sampled(p, &gray, w, h);
        let k = if self.contrast >= 0.0 { 1.0 + 3.0 * self.contrast } else { 1.0 + self.contrast } as f32;
        for v in &mut g.v {
            *v = ((*v - 0.5) * k + 0.5 + self.bright as f32 * 0.5).clamp(0.0, 1.0);
            if self.invert { *v = 1.0 - *v }
        }
        g
    }
    /// One number of each point of the picture, for new places.
    pub fn sampled(&self, p: &Picture, old: &[f32], w: usize, h: usize) -> Grid {
        let [x0, y0, x1, y1] = self.crop;
        let (across, down) = (weights(x0 * p.w as f64, x1 * p.w as f64, p.w, w), weights(y0 * p.h as f64, y1 * p.h as f64, p.h, h));
        // rows first, only those that are needed
        let (first, last) = (down.first().map_or(0, |d| d.0), down.last().map_or(0, |d| d.0 + d.1.len()));
        let rows: Vec<f32> = (first..last).flat_map(|y| { let row = &old[y * p.w..(y + 1) * p.w]; across.iter().map(move |(a, ws)| ws.iter().zip(&row[*a..]).map(|(k, v)| k * v).sum::<f32>()) }).collect();
        let mut v = Vec::with_capacity(w * h);
        for (a, ws) in &down {
            v.extend((0..w).map(|x| ws.iter().enumerate().map(|(k, n)| n * rows[(a - first + k) * w + x]).sum::<f32>()));
        }
        Grid { w, h, v }
    }
    /// A crop that makes sense: inside of the picture, its corners in order, never smaller than a hundredth.
    pub fn cut(&mut self, crop: [f64; 4]) {
        let f = |v: f64, bad: f64| if v.is_finite() { v.clamp(0.0, 1.0) } else { bad };
        let [a, b, c, d] = [f(crop[0], 0.0), f(crop[1], 0.0), f(crop[2], 1.0), f(crop[3], 1.0)];
        let order = |p: f64, q: f64| { let (p, q) = (p.min(q), p.max(q)); if q - p < 0.01 { let m = ((p + q) / 2.0).clamp(0.005, 0.995); (m - 0.005, m + 0.005) } else { (p, q) } };
        let ((x0, x1), (y0, y1)) = (order(a, c), order(b, d));
        self.crop = [x0, y0, x1, y1];
    }
    /// Width by height of the part that is used.
    pub fn shape(&self, p: &Picture) -> f64 {
        (((self.crop[2] - self.crop[0]) * p.w as f64) / ((self.crop[3] - self.crop[1]) * p.h as f64)).clamp(0.02, 50.0)
    }
}
