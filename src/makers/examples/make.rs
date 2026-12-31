//! Makes one thing and says how large it is and how long it took.
//! usage: cargo run --release --example make -- MAKER [key=value]... [picture=FILE] [out=FILE.stl]     (without a picture: the maker's sample)
use makers::{Ask, Printer, form::Values, maker, picture::Picture};
use solidkit::Job;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let id = args.first().map_or("", String::as_str);
    let maker = maker(id).unwrap_or_else(|| panic!("one of {:?}", makers::ALL.iter().map(|m| m.id).collect::<Vec<_>>()));
    let mut v = Values::new(maker.fields);
    let (mut picture, mut out) = (maker.sample.map(|f| f()), None);
    for a in &args[1..] {
        let (k, t) = a.split_once('=').expect("key=value");
        match k {
            "picture" => { let b = std::fs::read(t).expect(t); let at = Instant::now(); picture = Some(Picture::open(&b).unwrap_or_else(|e| panic!("{e:?}"))); println!("{t}: {:?} read in {} ms", picture, at.elapsed().as_millis()) }
            "out" => out = Some(t.to_string()),
            _ => v.set(k, t).unwrap_or_else(|e| panic!("{k}: {e:?}")),
        }
    }
    let at = Instant::now();
    let m = (maker.make)(&Ask { values: &v, picture: picture.as_ref(), crop: [0.0, 0.0, 1.0, 1.0], letters: None, printer: Printer::default(), job: &Job::new() }).unwrap_or_else(|e| panic!("{e:?}"));
    let ms = at.elapsed().as_millis();
    for p in &m.parts { println!("{}: {} triangles, {:.6} mm3, {:?}, closed: {}", p.name, p.mesh.tri.len(), p.mesh.volume(), p.mesh.bounds().unwrap(), p.mesh.is_closed()) }
    println!("all: {:.6} mm3", m.parts.iter().map(|p| p.mesh.volume()).sum::<f64>());
    let at = Instant::now();
    let n: usize = m.parts.iter().map(|p| p.mesh.picture(30.0).0.positions.len()).sum();
    println!("made in {ms} ms, drawn in {} ms ({n} corners), {:?}, {:?}", at.elapsed().as_millis(), m.settings, m.notes);
    if let Some(f) = out {
        let mut o = vec![0u8; 80];
        let all: Vec<_> = m.parts.iter().flat_map(|p| p.mesh.tri.iter().map(|t| t.map(|c| p.mesh.pos[c as usize]))).collect();
        o.extend((all.len() as u32).to_le_bytes());
        for t in all { o.extend([0u8; 12]); for v in t.iter().flatten() { o.extend(v.to_le_bytes()) } o.extend([0u8; 2]) }
        std::fs::write(f, o).unwrap();
    }
}
