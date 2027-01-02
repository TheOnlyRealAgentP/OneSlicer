//! Makes the useful objects of the shelf: for each a folder with entry.json, design.json and model.stl.
//! usage: objects OUT_FOLDER [ID...]    OUT_FOLDER is resources/objects; without names all of them
//!        objects --guide OUT_FOLDER    the three models of the guided examples (src/examples/models)
mod fifth;
mod first;
mod fourth;
mod guide;
mod make;
mod makers;
mod second;
mod sixth;
mod third;

use cadkit::letters::Font;
use cadkit::objects;
use solidkit::{Job, SlicerMesh};
use std::io::Write;
use std::path::Path;

fn stl(parts: &[SlicerMesh], path: &Path) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    f.write_all(&[0; 80]).unwrap();
    f.write_all(&(parts.iter().map(|m| m.triangles.len() as u32).sum::<u32>()).to_le_bytes()).unwrap();
    for m in parts { for t in &m.triangles {
        f.write_all(&[0; 12]).unwrap();
        for c in t { for v in m.positions[*c as usize] { f.write_all(&v.to_le_bytes()).unwrap() } }
        f.write_all(&[0; 2]).unwrap();
    } }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let font = Font::new(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap()).unwrap();
    if a[0] == "--makers" {
        std::fs::create_dir_all(&a[1]).unwrap();
        let mut all: Vec<_> = first::all(&font).into_iter().chain(second::all(&font)).chain(third::all(&font)).chain(fourth::all(&font)).chain(fifth::all(&font)).chain(sixth::all(&font)).collect();
        let shelf = makers::FROM_SHELF.map(|(id, name, line, words)| makers::shelf(all.iter_mut().find(|o| o.id == id).unwrap_or_else(|| panic!("no object {id}")), id, name, line, words));
        for m in [makers::box_lid(&font), makers::name(&font), makers::organizer(&font), makers::ornament(&font), makers::token(&font), makers::frame(&font)].into_iter().chain(shelf) {
            let id = m["id"].as_str().unwrap();
            std::fs::write(Path::new(&a[1]).join(format!("{id}.json")), serde_json::to_string(&m).unwrap() + "\n").unwrap();
        }
        return;
    }
    if a[0] == "--guide" {
        for mut o in guide::all(&font) {
            // (as they are, not finer: they are compiled into the program)
            let s = o.state();
            assert_eq!(s.bodies.len(), 1);
            let m = s.bodies[0].solid.slicer_mesh();
            let c = s.bodies[0].solid.check(&Job::new()).unwrap();
            let b = s.bodies[0].solid.bounds();
            assert!(c.is_clean() && m.bad == 0 && b.min.z.abs() < 1e-6, "{}: {c:?} {b:?}", o.id);
            println!("{}: {} triangles, {:.1} x {:.1} x {:.1} mm, {:.1} cm3", o.id, m.triangles.len(), b.size().x, b.size().y, b.size().z, s.bodies[0].solid.volume() / 1000.0);
            stl(&[m], &Path::new(&a[1]).join(format!("{}.stl", o.id)));
        }
        return;
    }
    let mut size = 0;
    let (mut count, mut failed) = (0, 0);
    for o in first::all(&font).into_iter().chain(second::all(&font)).chain(third::all(&font)).chain(fourth::all(&font)).chain(fifth::all(&font)).chain(sixth::all(&font)).filter(|o| a.len() < 2 || a[1..].iter().any(|n| n == o.id)) {
        let mut o = o;
        let dir = Path::new(&a[0]).join(o.id);
        let parts = match objects::build(&o.design, Some(font.clone()), &Job::new()) { Ok(p) => p, Err(e) => { println!("{}: {e}", o.id); failed += 1; continue } };
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("entry.json"), serde_json::to_string_pretty(&o.entry).unwrap() + "\n").unwrap();
        std::fs::write(dir.join("design.json"), serde_json::to_string(&o.design).unwrap() + "\n").unwrap();
        // (not as fine as for the plate: that is made when somebody puts it there)
        let _ = parts;
        stl(&o.state().bodies.iter().map(|b| b.solid.slicer_mesh()).collect::<Vec<_>>(), &dir.join("model.stl"));
        size += ["entry.json", "design.json", "model.stl"].iter().map(|f| std::fs::metadata(dir.join(f)).unwrap().len()).sum::<u64>();
        count += 1;
    }
    println!("{count} objects, {} KB", size / 1024);
    std::process::exit(i32::from(failed > 0));
}
