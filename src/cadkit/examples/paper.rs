//! The sheet of a model, for looking at it: paper MODEL.stl OUT.pdf|OUT.dxf [a4|a3|letter|tabloid] [cut] [holes] [plain] [lines] [FONT.ttf]
use cadkit::leaf::{Known, Leaf, Views, draw};
use cadkit::letters::Font;
use cadkit::sheet::Paper;
use solidkit::Job;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let b = std::fs::read(&a[0]).expect("the file");
    // binary STL
    let n = u32::from_le_bytes(b[80..84].try_into().unwrap()) as usize;
    let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let (mut c, mut t) = (Vec::new(), Vec::new());
    for k in 0..n { let o = 84 + 50 * k + 12; let i = c.len() as u32; for v in 0..3 { c.push([f(o + v * 12), f(o + v * 12 + 4), f(o + v * 12 + 8)]) } t.push([i, i + 1, i + 2]) }
    let s = solidkit::open::triangles(&c, &t, &Default::default(), &Job::new()).expect("opened").solid;
    let has = |w: &str| a.iter().any(|x| x == w);
    let paper = if has("a3") { Paper::A3 } else if has("letter") { Paper::Letter } else if has("tabloid") { Paper::Tabloid } else { Paper::A4 };
    let leaf = Leaf { paper, cut: has("cut"), holes: has("holes"), material: "PLA".into(), date: "2026-12-30".into(), ..Leaf::default() };
    let time = std::time::Instant::now();
    let hidden = !has("plain") && !cadkit::views::is_busy(&s);
    let v = Views::of(&leaf, &s, hidden, &mut Known::default(), &Job::new(), &|_| {}).unwrap();
    let name = std::path::Path::new(&a[0]).file_stem().unwrap().to_string_lossy().into_owned();
    let mut d = draw(&leaf, &name, false, &v, hidden);
    if has("lines") { d.sheet.words.clear() }
    println!("{} lines, {} words, {} to touch, scale {}:{}, {:?} {:?}", d.sheet.lines.len(), d.sheet.words.len(), d.hits.len(), d.scale.0, d.scale.1, d.said.map(|t| t.to_string()), time.elapsed());
    let font = a.iter().find(|x| x.ends_with(".ttf")).map(|f| Font::new(std::fs::read(f).unwrap()).unwrap());
    std::fs::write(&a[1], if a[1].ends_with(".dxf") { d.sheet.dxf().into_bytes() } else { d.sheet.pdf(paper, font.as_ref()) }).unwrap();
}
