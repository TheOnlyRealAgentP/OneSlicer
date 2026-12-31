//! Writes the sample bracket as files for trying the app: a clean one, and one in inches with triangles missing.
//! usage: files FOLDER
use std::fs;

fn stl(corners: &[[f32; 3]], triangles: &[[u32; 3]], scale: f32) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    out.extend((triangles.len() as u32).to_le_bytes());
    for t in triangles {
        out.extend([0u8; 12]);
        for c in t.map(|i| corners[i as usize]) {
            for v in c {
                out.extend((v * scale).to_le_bytes());
            }
        }
        out.extend([0u8; 2]);
    }
    out
}
fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    let (c, mut t) = cadkit::teach::sample().expect("the sample");
    fs::write(folder.join("bracket.stl"), stl(&c, &t, 1.0)).expect("written");
    t.swap_remove(40);
    t.swap_remove(7);
    fs::write(folder.join("bracket-inch-torn.stl"), stl(&c, &t, 1.0 / 25.4)).expect("written");
}
