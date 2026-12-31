//! Makes the models of the examples that are plain shapes: `cargo run --example models`. Binary STL, mm, on z = 0.
//! The others come from the design tool (cadkit/examples/objects).
use std::f64::consts::TAU;

type P = [f64; 3];

fn stl(t: &[[P; 3]]) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    out.extend((t.len() as u32).to_le_bytes());
    for tri in t {
        out.extend([0u8; 12]);
        for v in tri.iter().flatten() {
            out.extend((*v as f32).to_le_bytes());
        }
        out.extend([0u8; 2]);
    }
    out
}

/// A solid turned around the upright axis: `radius(height, angle)` over `high` mm, closed below and above.
fn turned(around: usize, up: usize, high: f64, radius: impl Fn(f64, f64) -> f64) -> Vec<[P; 3]> {
    let at = |i: usize, k: usize| {
        let (a, z) = ((i % around) as f64 / around as f64 * TAU, high * k as f64 / up as f64);
        let r = radius(z, a);
        [r * a.cos(), r * a.sin(), z]
    };
    let mut t = Vec::new();
    for i in 0..around {
        t.push([[0.0, 0.0, 0.0], at(i + 1, 0), at(i, 0)]);
        t.push([[0.0, 0.0, high], at(i, up), at(i + 1, up)]);
        for k in 0..up {
            t.push([at(i, k), at(i + 1, k), at(i + 1, k + 1)]);
            t.push([at(i, k), at(i + 1, k + 1), at(i, k + 1)]);
        }
    }
    t
}

fn block(w: f64, d: f64, h: f64) -> Vec<[P; 3]> {
    let c = |i: usize| [if i & 1 > 0 { w } else { 0.0 }, if i & 2 > 0 { d } else { 0.0 }, if i & 4 > 0 { h } else { 0.0 }];
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    faces.iter().flat_map(|f| [[c(f[0]), c(f[1]), c(f[2])], [c(f[0]), c(f[2]), c(f[3])]]).collect()
}

fn main() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("models");
    // a dome whose top is nearly flat: where thick layers show
    let dome = turned(64, 32, 24.0, |z, _| (30.0f64 * 30.0 - (z * 30.0 / 25.0).powi(2)).max(0.0).sqrt());
    // a twisted vase with eight soft flutes
    let vase = turned(96, 45, 90.0, |z, a| (26.0 + 8.0 * (z / 90.0 * 2.6).sin()) * (1.0 + 0.07 * (8.0 * (a + z / 90.0 * 1.6)).sin()));
    // a post taller than most printers go: its halves fit even a 180 mm printer
    let rail = block(24.0, 12.0, 300.0);
    // a thin post on a small foot: the first layer has little to hold on to
    let post = block(12.0, 12.0, 70.0);
    for (name, t) in [("dome", dome), ("vase", vase), ("rail", rail), ("post", post)] {
        std::fs::write(folder.join(name).with_extension("stl"), stl(&t)).expect("written");
    }
}
