//! solidkit-lab <command> ... : stress tests and measurements.

mod bench;
mod blends;
mod cuts;
mod fields;
mod files;
mod hands;
mod hollows;
mod messy;
mod picture;
mod referee;
mod shapes;
mod stress;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize, d: u64| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    match args.first().map(String::as_str) {
        // pairs FIRST COUNT
        Some("pairs") => stress::pairs(num(1, 0), num(2, 10_000)),
        // chains FIRST COUNT
        Some("chains") => stress::chains(num(1, 0), num(2, 1000)),
        // hands FIRST COUNT: direct changes of random parts, by amounts of every size
        Some("hands") => hands::hands(num(1, 0), num(2, 10_000)),
        Some("hand") => println!("{:?}", hands::hand(num(1, 0), true)),
        // blends FIRST COUNT: rounding and beveling random edges
        Some("blends") => blends::many(num(1, 0), num(2, 10_000)),
        Some("blend") => println!("{:?}", blends::one(num(1, 0), true)),
        // hollows FIRST COUNT: hollow parts with random walls and openings
        Some("hollows") => hollows::many(num(1, 0), num(2, 10_000)),
        Some("twice") => hollows::twice(num(1, 0), num(2, 1000)),
        Some("hollow") => println!("{:?}", hollows::one(num(1, 0), true)),
        // fields FIRST COUNT: hollowing parts with faces of free form
        Some("fields") => fields::many(num(1, 0), num(2, 1000)),
        Some("field") => println!("{:?}", fields::one(num(1, 0), true)),
        // messy FIRST COUNT: opening closed meshes with slivers, noise, split sides and overlapping shells
        Some("messy") => messy::many(num(1, 0), num(2, 10_000)),
        Some("mess") => println!("{:?}", messy::one(num(1, 0), true)),
        // two A.sk B.sk: joins, cuts and common of two saved solids, with all faults
        Some("two") => {
            let load = |p: &String| solidkit::Solid::from_bytes(&std::fs::read(p).unwrap(), &solidkit::Job::new()).unwrap();
            let (a, b) = (load(&args[1]), load(&args[2]));
            for op in [solidkit::combine::Op::Join, solidkit::combine::Op::Cut, solidkit::combine::Op::Common] {
                let r = solidkit::combine::combine(&a, &b, op, &solidkit::Job::new());
                let Ok(r) = r else {
                    println!("{op:?} {:?}", r.err());
                    continue;
                };
                let c = r.solid.check(&solidkit::Job::new()).unwrap();
                println!(
                    "{op:?} volume {:.6} crossings {} contacts {} misplaced {}",
                    r.solid.volume(),
                    c.crossings,
                    c.contacts,
                    c.misplaced_shells
                );
                for (t, u, p) in c.places.iter().take(12) {
                    let at = |t: u32| r.solid.triangles()[t as usize].map(|v| r.solid.positions()[v as usize]);
                    let o = |t: u32| r.solid.patches()[r.solid.patch_of_triangle()[t as usize] as usize].origin;
                    println!("  {p:.5?}\n    {t} {:?} {:.5?}\n    {u} {:?} {:.5?}", o(*t), at(*t), o(*u), at(*u));
                }
            }
        }
        Some("one") => stress::one(num(1, 0)),
        // referee FIRST COUNT: the same pairs with Manifold
        Some("referee") => referee::compare_manifold(num(1, 0), num(2, 1000)),
        Some("occt") => referee::compare_occt(num(1, 0), num(2, 1000)),
        // changes FIRST COUNT: rounding, beveling and hollowing with OpenCASCADE
        Some("changes") => referee::compare_changes(num(1, 0), num(2, 1000)),
        // balls TRIANGLES [1: Manifold too]
        Some("balls") => bench::balls(num(1, 500_000) as usize, num(2, 0) > 0),
        Some("files") => files::look(&args[1..]),
        // picture FILE OUT.ppm: what was recognized, in colors
        Some("picture") => picture::draw(&args[1], &args[2], num(3, 700) as usize),
        // faces FILES: all faces with the angles along their borders
        Some("faces") => files::faces(&args[1..]),
        // cuts FIRST COUNT: planes through vases. vases THICK 0/1: hollow ones.
        Some("cuts") => cuts::cuts(num(1, 0), num(2, 50)),
        Some("vases") => cuts::vases(args[1].parse().unwrap(), num(2, 1) == 1),
        // hollow-file FILE THICKNESS [1: open at the lowest flat face]
        Some("hollow-file") => files::hollow_file(&args[1], args[2].parse().unwrap(), num(3, 0) == 1),
        // stop FILE THICK 0/1: how long it goes on after being stopped
        Some("stop") => files::stop(&args[1], args[2].parse().unwrap(), num(3, 0) == 1),
        // slicer-mesh FILES: the mesh with 32 bit numbers
        Some("slicer-mesh") => files::slicer(&args[1..]),
        // first-steps FILES: a hole, a box, a flat cut
        Some("first-steps") => files::first_steps(&args[1..]),
        Some("change-files") => files::change(&args[1..]),
        Some("edits") => bench::edits(),
        Some("bench-changes") => bench::changes(),
        Some("asks") => bench::asks(),
        Some("drag") => bench::drag(num(1, 0) > 0),
        _ => eprintln!(
            "commands: pairs FIRST COUNT | chains FIRST COUNT | one SEED | referee FIRST COUNT | balls N [1] | drag [1]"
        ),
    }
}
