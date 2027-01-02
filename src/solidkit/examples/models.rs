//! Opens model files and says what became of each: to compare two versions of this crate. usage: models FILE OR FOLDER...
//! A line for each: name, triangles, faces by kind, volume, area, repairs, a print of all corners and triangles, or why it was not opened.
use solidkit::open::{OpenOptions, file_bytes};
use solidkit::{Job, Limits};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn files(p: PathBuf, out: &mut Vec<PathBuf>) {
    if p.is_dir() {
        let mut l: Vec<PathBuf> = std::fs::read_dir(&p).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        l.sort();
        l.into_iter().for_each(|p| files(p, out));
    } else if p.extension().is_some_and(|e| ["stl", "obj", "3mf", "off", "ply"].contains(&e.to_string_lossy().to_lowercase().as_str())) {
        out.push(p)
    }
}

fn main() {
    let mut all = Vec::new();
    std::env::args().skip(1).for_each(|a| files(a.into(), &mut all));
    for f in all {
        let Ok(b) = std::fs::read(&f) else { continue };
        let t = Instant::now();
        let job = Job::with_limits(Limits { time: Some(Duration::from_secs(120)), ..Limits::default() });
        let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        match file_bytes(&b, &OpenOptions::default(), &job) {
            Ok(o) => println!("{name}: {} triangles, {} faces, {:.1?}, volume {:.4}, area {:.4}, {:?}, {} places, print {:x}", o.solid.triangles().len(), o.solid.faces().len(), o.report.share, o.solid.volume(), o.solid.area(), o.report.repairs, o.report.unresolved.len(), o.solid.fingerprint()),
            Err(e) => println!("{name}: {:?} {}", e.kind, e.detail),
        }
        eprintln!("{name}: {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    }
}
