//! Tall, thin parts: the ratio against what is known, and the speeds that come of it.
use toolpaths::{TallRule as Rule, TallSection as Section, TallShare as Share, tall_advice as advice, tall_bed_moves as bed_moves, tall_ratios as ratios, tall_slower_text as slower_text, tall_speed as speed};

type Ring = Vec<[f64; 2]>;
fn rect(x: f64, y: f64, w: f64, h: f64) -> Ring {
    vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}
fn circle(r: f64) -> Ring {
    (0..720).map(|i| (i as f64 * std::f64::consts::PI / 360.).sin_cos()).map(|(s, c)| [r * c, r * s]).collect()
}
/// layers of 0.2 mm; `at` gives the islands at the middle of each
fn tower(high: f64, at: impl Fn(f64) -> Vec<Vec<Ring>>) -> Vec<Section> {
    let n = (high / 0.2).round() as usize;
    (0..n).map(|i| Section { top: 0.2 * (i + 1) as f64, height: 0.2, islands: at(0.2 * i as f64 + 0.1) }).collect()
}
fn near(a: f64, b: f64, off: f64) {
    assert!((a - b).abs() <= off * b.abs(), "{a} instead of {b}");
}

#[test]
fn a_straight_column_is_its_height_divided_by_its_thickness() {
    // far away from zero as well, and the thin side counts whichever way it is turned
    for (x, y) in [(0., 0.), (170., -230.)] {
        for (w, h) in [(10., 10.), (10., 40.), (40., 10.)] {
            let r = ratios(&tower(200., |_| vec![vec![rect(x, y, w, h)]]));
            for (i, r) in r.iter().enumerate().skip(4) {
                near(*r, 0.2 * (i + 1) as f64 / 10., 2e-2);
            }
            near(r[999], 20., 1e-6);
        }
    }
    // clockwise and turned by 45 degrees: a square is equally thick all around
    let turned: Ring = vec![[0., 0.], [-7., 7.], [0., 14.], [7., 7.]];
    near(*ratios(&tower(100., |_| vec![vec![turned.clone()]])).last().unwrap(), 100. / 98f64.sqrt(), 1e-6);
    // a round bar of radius r is as stiff for its area as a square bar of r times the root of 3
    near(*ratios(&tower(100., |_| vec![vec![circle(5.)]])).last().unwrap(), 100. / (5. * 3f64.sqrt()), 1e-3);
}

#[test]
fn a_pipe_is_stiffer_than_a_bar_of_its_wall() {
    let pipe = |_| vec![vec![rect(0., 0., 20., 20.), rect(1., 1., 18., 18.)]];
    let mut other_way = pipe(0.);
    other_way[0][1].reverse();
    let r = *ratios(&tower(100., pipe)).last().unwrap();
    // 12 (20⁴ - 18⁴) / 12 / (20² - 18²) = 20² + 18²
    near(r, 100. / 724f64.sqrt(), 1e-6);
    near(*ratios(&tower(100., |_| other_way.clone())).last().unwrap(), r, 1e-12);
}

#[test]
fn a_neck_counts_more_the_lower_it_is() {
    let neck = |from: f64| tower(100., move |z| vec![vec![if z > from && z < from + 10. { rect(8., 8., 4., 4.) } else { rect(0., 0., 20., 20.) }]]);
    let r = |from: f64| *ratios(&neck(from)).last().unwrap();
    assert!(r(5.) > r(40.) && r(40.) > r(80.) && r(80.) > 5.0, "{} {} {}", r(5.), r(40.), r(80.));
    // by hand: 3/100 (∫ (100-z)²/400 over all but the neck + ∫ over the neck /16)
    let part = |a: f64, b: f64| ((100. - a) as f64).powi(3) / 3. - (100f64 - b).powi(3) / 3.;
    near(r(5.), (0.03 * ((part(0., 5.) + part(15., 100.)) / 400. + part(5., 15.) / 16.)).sqrt(), 1e-3);
    // below the neck nothing is changed by it
    near(ratios(&neck(40.))[150], 30.2 / 20., 1e-3);
}

#[test]
fn islands_go_their_own_way_and_legs_help_each_other() {
    // a wide block and a thin pin beside it: the pin decides, and once it has ended the block alone
    let r = ratios(&tower(60., |z| {
        let mut l = vec![vec![rect(0., 0., 60., 60.)]];
        if z < 50. { l.push(vec![rect(80., 0., 3., 3.)]) }
        l
    }));
    near(r[249], 50. / 3., 1e-6);
    near(r[299], 1., 1e-6);
    // a table: two equal legs are as good as one of them, with a stiff top a bit better than the leg alone
    let table = |z: f64| if z < 50. { vec![vec![rect(0., 0., 4., 4.)], vec![rect(36., 0., 4., 4.)]] } else { vec![vec![rect(0., 0., 40., 4.)]] };
    let leg = |_: f64| vec![vec![rect(0., 0., 4., 4.)]];
    near(ratios(&tower(60., table))[299], ratios(&tower(60., leg))[299], 1e-6);
    // one leg is thin, the other thick: the thick one carries
    let uneven = |z: f64| if z < 50. { vec![vec![rect(0., 0., 1., 1.)], vec![rect(10., 0., 20., 20.)]] } else { vec![vec![rect(0., 0., 30., 20.)]] };
    let r = ratios(&tower(60., uneven));
    assert!(r[249] > 49. && r[299] < 4., "{} {}", r[249], r[299]);
    // a branch carries on what the trunk has
    let tree = |z: f64| if z < 50. { vec![vec![rect(0., 0., 5., 5.)]] } else { vec![vec![rect(0., 0., 2.4, 5.)], vec![rect(2.6, 0., 2.4, 5.)]] };
    let r = ratios(&tower(60., tree));
    assert!(r[260] > r[249] * 0.95 && r[299] > r[260], "{} {} {}", r[249], r[260], r[299]);
}

#[test]
fn odd_layers_are_survived() {
    assert!(ratios(&[]).is_empty());
    let odd = vec![
        Section { top: 0.2, height: 0.2, islands: vec![] },
        Section { top: 0.4, height: 0.2, islands: vec![vec![], vec![vec![]], vec![vec![[1., 1.]]], vec![vec![[0., 0.], [1., 0.]]]] },
        Section { top: 0.6, height: 0.2, islands: vec![vec![rect(0., 0., 0.01, 50.)]] },
        Section { top: 0.8, height: 0., islands: vec![vec![rect(0., 0., 5., 5.)]] },
        Section { top: 1.0, height: 0.2, islands: vec![vec![vec![[f64::NAN, 0.], [1., f64::INFINITY], [3., 3.]]]] },
        Section { top: 1.2, height: 0.2, islands: vec![vec![vec![[0., 0.], [1e300, 0.], [0., 1e300]]]] },
        Section { top: 1.4, height: 0.2, islands: vec![vec![rect(0., 0., 5., 5.)]] },
    ];
    let r = ratios(&odd);
    assert!(r.len() == 7 && r.iter().all(|x| x.is_finite() && *x >= 0.), "{r:?}");
    // a part that starts in the air, on supports, counts from where it starts
    let r = ratios(&tower(100., |z| if z < 60. { vec![] } else { vec![vec![rect(0., 0., 10., 10.)]] }));
    near(r[499], 4., 1e-6);
    // a gap between two pieces: the upper one stands on the lower one
    let r = ratios(&tower(100., |z| if (40.0..41.).contains(&z) { vec![] } else { vec![vec![rect(0., 0., 10., 10.)]] }));
    near(r[499], 10., 0.02);
}

#[test]
fn speeds_fall_evenly_and_never_rise() {
    let r = Rule { start: 5., end: 15., speed: 0.6, acceleration: 0.25 };
    assert_eq!((r.at(0.), r.at(5.), r.at(f64::NAN)), (Share::ALL, Share::ALL, Share::ALL));
    assert_eq!(r.at(10.), Share { speed: 0.8, acceleration: 0.625 });
    assert_eq!((r.at(15.), r.at(1e9)), (Share { speed: 0.6, acceleration: 0.25 }, Share { speed: 0.6, acceleration: 0.25 }));
    // a wrong order of the two makes a step, a share above 1 nothing
    let odd = Rule { start: 15., end: 5., speed: 3., acceleration: f64::NAN };
    assert_eq!((odd.at(10.), odd.at(20.)), (Share::ALL, Share::ALL));
    assert_eq!(Rule { start: 9., end: 9., speed: 0.5, acceleration: 0.5 }.at(9.1).speed, 0.5);

    assert_eq!((speed(200., 1., 20., 100.), speed(200., 0.5, 20., 100.)), (200., 100.));
    // the outer wall stops at the lowest speed, the inner one keeps its relation to it
    assert_eq!((speed(50., 0.1, 20., 50.), speed(100., 0.1, 20., 50.)), (20., 40.));
    // slower already: stays; a small wall is not taken below the lowest speed
    assert_eq!((speed(10., 0.5, 20., 100.), speed(30., 0.5, 20., 100.)), (10., 20.));
    assert_eq!((speed(0., 0.5, 20., 100.), speed(-1., 0.5, 20., 100.), speed(80., 0.5, 0., 0.)), (0., -1., 40.));
    for i in 0..2000 {
        let (now, share, least, outer) = (i as f64 % 97. * 5., i as f64 % 13. / 12., i as f64 % 7. * 5., i as f64 % 31. * 10.);
        let s = speed(now, share, least, outer);
        assert!(s <= now && (s >= least.min(now)), "{now} {share} {least} {outer}: {s}");
        assert!(outer <= 0. || now < outer || s >= speed(outer, share, least, outer), "faster than the inner wall");
    }
}

#[test]
fn printers_whose_plate_moves() {
    for m in ["Creality Ender-3 V2", "Prusa MK4S", "Prusa MINI IS", "Elegoo Neptune 4", " anycubic Kobra 3 "] { assert!(bed_moves(m), "{m}"); }
    for m in ["", "Creality K1C", "Creality Ender-5 S1", "Prusa XL", "Prusa CORE One", "Anycubic Kobra S1", "Voron 2.4 300", "Sovol SV08", "Artillery M1 Pro", "Bambu Lab P1S"] { assert!(!bed_moves(m), "{m}"); }
}

/// The numbers in `advice` against the presets themselves: every printer with the switch on, and what its limit comes to.
#[test]
fn the_advice_is_what_the_presets_say() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/profiles/BBL/process");
    let mut read = std::collections::HashMap::new();
    for f in std::fs::read_dir(dir).unwrap() {
        let t = std::fs::read_to_string(f.unwrap().path()).unwrap();
        // the first value of a key, without a JSON reader: the files are flat
        let get = |k: &str| -> Option<String> {
            let rest = &t[t.find(&format!("\"{k}\""))? + k.len() + 2..];
            Some(rest.trim_start_matches([':', ' ', '[', '\n', '\r', '\t', '"']).split('"').next()?.to_string())
        };
        let keys = ["inherits", "instantiation", "enable_height_slowdown", "slowdown_start_height", "slowdown_end_height", "slowdown_start_acc", "slowdown_end_acc"];
        read.insert(get("name").unwrap(), keys.map(get));
    }
    let find = |name: &str, k: usize| {
        let mut n = name.to_string();
        loop {
            let p = read.get(&n)?;
            if let Some(v) = &p[k] { return Some(v.clone()) }
            n = p[0].clone()?;
        }
    };
    let mut seen = 0;
    for name in read.keys().filter(|n| read[*n][1].as_deref() == Some("true") && find(n, 2).as_deref() == Some("1")) {
        assert!(name.contains("@BBL A2L"), "{name} slows down as well: add it to advice()");
        let v = [3, 4, 5, 6].map(|k| find(name, k).unwrap().parse::<f64>().unwrap());
        // some start from 100000, which only matters at the very top
        if v[2] < 1e5 {
            let a = advice("Bambu Lab A2L", name, 8000.).unwrap();
            assert_eq!((a.start, a.end, a.least), (v[0], v[1], v[3]), "{name}");
            seen += 1;
        }
    }
    assert!(seen > 5, "{seen}");
    assert_eq!(advice("Bambu Lab A2L", "0.20mm Standard @BBL A2L", 6000.), Some(toolpaths::TallAdvice { start: 64., end: 225., speed: 100., acceleration: 17., least: 1000. }));
    assert_eq!((advice("Bambu Lab A1", "", 6000.), advice("Bambu Lab A2L", "", 0.), advice("Bambu Lab A2L", "", 900.)), (None, None, None));
}

#[test]
fn written_moves_get_slower_and_nothing_else_changes() {
    let half = Share { speed: 0.5, acceleration: 0.25 };
    let text = "; TYPE\nM204 S6000\nG1  X10.5 Y3 F9000\nG1 E-2 F1800\nG1 F5400 ; now\nG1 X1 E.5\nSET_VELOCITY_LIMIT ACCEL=4000 ACCEL_TO_DECEL=2000\n[change_filament_gcode]\nG1 Z3 F600\nM106 S255\nG4 S0\nG1 X2 F30\nG1 E2 F100";
    let want = "; TYPE\nM204 S1500\nG1  X10.5 Y3 F4500\nG1 E-2 F1800\nG1 F2700 ; now\nG1 X1 E.5\nSET_VELOCITY_LIMIT ACCEL=1000 ACCEL_TO_DECEL=500\n[change_filament_gcode]\nG1 Z3 F600\nM106 S255\nG4 S0\nG1 X2 F30\nG1 E2 F100";
    assert_eq!(slower_text(text, half), want);
    assert_eq!(slower_text(text, Share::ALL), text);
    assert_eq!((slower_text("", half), slower_text("M204\r\nM204 S\n\n", half)), (String::new(), "M204\r\nM204 S\n\n".into()));
}
