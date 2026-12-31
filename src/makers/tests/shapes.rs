//! What the makers make: closed, of the right size, as thick as the picture says, and codes that another program can read.
use makers::{Ask, Letters, Made, Maker, Printer, maker, form::{Kind, Values}, litho, mesh::Mesh, picture::Picture, qr, sheet::{Loop, Pose, Rim, Sheet, sheet}, tone::Grid};
use solidkit::{Job, make::Path2, rng::Rng, vec2};

/// brighter from left to right, with a black bar and some noise
fn photo(w: usize, h: usize) -> Picture {
    let mut r = Rng::new(9);
    Picture { w, h, came: (w as u32, h as u32), rgba: (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| { let v = if y > h / 2 && y < h * 6 / 10 { 0 } else { (x * 235 / w) as u8 + r.below(20) as u8 }; [v, v, v, 255] }).collect() }
}
/// boxes instead of letters
struct Boxes;
impl Letters for Boxes {
    fn line(&self, text: &str, h: f64) -> Option<(Vec<Path2>, f64)> {
        let n = text.chars().count() as f64;
        Some(((0..text.chars().count()).map(|i| Path2::rectangle(vec2(i as f64 * h * 0.7, 0.0), vec2(i as f64 * h * 0.7 + h * 0.5, h))).collect(), n * h * 0.7))
    }
}
const ALL: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
fn made(id: &str, values: &Values, picture: Option<&Picture>, crop: [f64; 4], nozzle: f64, job: &Job) -> makers::Result<Made> {
    (maker(id).unwrap().make)(&Ask { values, picture, crop, letters: Some(&Boxes), printer: Printer { nozzle }, job })
}
fn coded(v: &Values) -> Made {
    made("qr", v, None, ALL, 0.4, &Job::new()).unwrap()
}
fn sound(m: &Mesh, what: &str) {
    assert!(m.is_closed(), "{what} is open");
    assert!(m.volume() > 0.0, "{what} is inside out");
    assert!(m.pos.iter().flatten().all(|v| v.is_finite()));
    let (p, whose) = m.picture(30.0);
    assert_eq!(whose.len(), p.positions.len());
    assert!(whose.iter().zip(&p.positions).all(|(w, q)| m.pos[*w as usize] == *q));
    assert_eq!(p.triangles.len(), m.tri.len());
    assert!(p.normals.iter().all(|n| (n.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-3), "{what}");
}
fn size(m: &Mesh) -> [f64; 3] {
    let (l, h) = m.bounds().unwrap();
    std::array::from_fn(|i| h[i] - l[i])
}
fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}");
}
fn grid(w: usize, h: usize, f: impl Fn(usize, usize) -> f32) -> Grid {
    Grid { w, h, v: (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| f(x, y)).collect() }
}

#[test]
fn sheets_are_closed_and_have_their_volume() {
    let even = grid(21, 11, |_, _| 2.0);
    let s = |g: &Grid, rim, hang, pose| sheet(&Sheet { thick: g, size: (40.0, 20.0), rim, hang, pose }, &Job::new()).unwrap();
    // a plain plate
    let m = s(&even, None, None, Pose::Lying);
    sound(&m, "plate");
    near(m.volume(), 40.0 * 20.0 * 2.0, 1e-3);
    assert_eq!(size(&m), [40.0, 20.0, 2.0]);
    let up = s(&even, None, None, Pose::Standing);
    assert_eq!(size(&up), [40.0, 2.0, 20.0]);
    near(up.volume(), m.volume(), 1e-3);
    assert_eq!(up.bounds().unwrap().0[2], 0.0);
    // with a rim
    let rim = Some(Rim { wide: 3.0, thick: 5.0 });
    let m = s(&even, rim, None, Pose::Lying);
    sound(&m, "rim");
    near(m.volume(), 46.0 * 26.0 * 5.0 - 40.0 * 20.0 * 3.0, 1e-2);
    // as thick as the picture in places, so that walls come to nothing there
    let mut r = Rng::new(3);
    let v: Vec<f32> = (0..21 * 11).map(|_| [5.0, 2.0, 0.5, 5.0][r.below(4) as usize]).collect();
    for pose in [Pose::Lying, Pose::Standing, Pose::Bent(90.0), Pose::Bent(360.0)] {
        for rim in [None, rim] { sound(&s(&Grid { w: 21, h: 11, v: v.clone() }, rim, None, pose), &format!("{pose:?} {rim:?}")) }
    }
    // a loop: half a disk with a foot, less its hole
    let l = Loop { wide: 12.0, hole: 4.0 };
    let with = s(&even, rim, Some(l), Pose::Standing);
    sound(&with, "loop");
    let more = with.volume() - s(&even, rim, None, Pose::Standing).volume();
    let (wide, hole) = (size(&with), 2.0f64);
    let foot = wide[2] - 26.0;
    assert!(foot > 8.0 && more > 5.0 * 40.0, "{foot} {more}");
    let _ = hole;
    // the smallest one there is
    sound(&s(&grid(3, 3, |_, _| 1.0), rim, Some(l), Pose::Standing), "smallest");
}

#[test]
fn bent_sheets_keep_their_length() {
    let g = grid(201, 41, |_, _| 2.0);
    let one = |pose| sheet(&Sheet { thick: &g, size: (100.0, 20.0), rim: None, hang: None, pose }, &Job::new()).unwrap();
    for a in [20.0f64, 90.0, 180.0, 360.0] {
        let m = one(Pose::Bent(a));
        sound(&m, &format!("bent by {a}"));
        // a piece of a ring: its inside is as long as the picture is wide
        let r = 100.0 / a.to_radians();
        near(m.volume(), a.to_radians() / 2.0 * ((r + 2.0).powi(2) - r * r) * 20.0, 5.0);
        near(m.bounds().unwrap().0[2], 0.0, 1e-9);
    }
    let tube = size(&one(Pose::Bent(360.0)));
    near(tube[0], 2.0 * (100.0 / std::f64::consts::TAU + 2.0), 0.02);
}

/// Measured on the finished shape: at each place it is as thick as the picture's brightness says.
#[test]
fn a_lithophane_is_as_thick_as_the_picture_is_dark() {
    let p = photo(400, 300);
    let mut v = Values::new(&litho::LITHO);
    v.set("pose", "lying").unwrap();
    v.set("width", "100").unwrap();
    v.set("thin", "0.6").unwrap();
    v.set("thick", "2.6").unwrap();
    let made = made("lithophane", &v, Some(&p), ALL, 0.4, &Job::new()).unwrap();
    let m = &made.parts[0].mesh;
    sound(m, "lithophane");
    let [w, h, t] = size(m);
    // 94 mm of picture, a frame of 3 mm around it and 4 mm high
    near(w, 100.0, 1e-3);
    near(h, 94.0 * 0.75 + 6.0, 1e-3);
    near(t, 4.0, 1e-6);
    let mut n = 0;
    let mut worst = 0.0f64;
    for c in m.pos.iter().filter(|c| c[2] > 0.01 && c[0].abs() < 46.9 && c[1].abs() < 35.2) {
        // where on the picture that is, and what is there: the average around it, for the picture has noise
        let (x, y) = ((f64::from(c[0]) + 47.0) / 94.0 * 400.0 - 0.5, (35.25 - f64::from(c[1])) / 70.5 * 300.0 - 0.5);
        let (i, k) = (x.floor().clamp(0.0, 398.0), y.floor().clamp(0.0, 298.0));
        let at = |i: f64, k: f64| f64::from(p.rgba[(k as usize * 400 + i as usize) * 4]) / 255.0;
        let (fx, fy) = ((x - i).clamp(0.0, 1.0), (y - k).clamp(0.0, 1.0));
        let light = (at(i, k) * (1.0 - fx) + at(i + 1.0, k) * fx) * (1.0 - fy) + (at(i, k + 1.0) * (1.0 - fx) + at(i + 1.0, k + 1.0) * fx) * fy;
        worst = worst.max((f64::from(c[2]) - (2.6 - 2.0 * light)).abs());
        n += 1;
    }
    assert!(n > 100_000 && worst < 0.01, "{n} places, at most {worst} mm beside it");
    assert_eq!(made.settings, vec![("layer_height", "0.12".to_string()), ("sparse_infill_density", "100%".to_string())]);
    assert!(m.tri.len() < 400_000, "{}", m.tri.len());
    // seen with light behind it, it is as bright as the picture: the thinnest places most, the back not at all
    let glow = made.parts[0].glow.as_ref().unwrap();
    assert_eq!(glow.len(), m.pos.len());
    let at = |x: f32, y: f32| m.pos.iter().zip(glow).filter(|(c, _)| c[2] > 0.01 && (c[0] - x).abs() < 1.0 && (c[1] - y).abs() < 1.0).map(|(_, g)| *g).fold(0.0, f32::max);
    assert!(at(45.0, 20.0) > 0.9 && at(-45.0, 20.0) < 0.5 && at(45.0, -5.0) < 0.5, "{} {} {}", at(45.0, 20.0), at(-45.0, 20.0), at(45.0, -5.0));
    assert!(m.pos.iter().zip(glow).filter(|(c, _)| c[2] == 0.0).all(|(_, g)| *g < 0.01));
}

#[test]
fn every_choice_makes_a_closed_lithophane_or_relief() {
    let p = photo(90, 120);
    let mut r = Rng::new(21);
    let mut made_all = 0;
    for round in 0..220 {
        let Maker { id, fields, .. } = maker(if round % 3 == 0 { "relief" } else { "lithophane" }).unwrap();
        let mut v = Values::new(fields);
        for f in *fields {
            let t = match f.kind {
                // small ones, or it takes long; sometimes the ends
                Kind::Size(a, b) => if r.chance(0.2) { a } else if r.chance(0.1) && f.key != "width" && f.key != "across" { b } else { r.range(a, a + (b - a) * 0.15) }.to_string(),
                Kind::Slider(a, b, _) => r.range(a, b).to_string(),
                Kind::Choice(l) => l[r.below(l.len() as u32) as usize].0.to_string(),
                _ => if r.chance(0.5) { "on" } else { "off" }.to_string(),
            };
            v.set(f.key, &t).unwrap();
        }
        let crop = [r.unit(), r.unit(), r.unit(), r.unit()];
        match made(id, &v, Some(&p), crop, [0.2, 0.4, 0.6, 0.8][r.below(4) as usize], &Job::new()) {
            Ok(m) => { sound(&m.parts[0].mesh, &format!("{round}: {:?} {crop:?}", fields.iter().map(|f| (f.key, v.text(f.key))).collect::<Vec<_>>())); near(m.parts[0].mesh.bounds().unwrap().0[2], 0.0, 1e-6); made_all += 1 }
            Err(e) => assert!(e.msg.contains("too narrow"), "{e:?}"),
        }
    }
    assert!(made_all > 150, "{made_all}");
    let v = Values::new(&litho::LITHO);
    assert!(made("lithophane", &v, None, ALL, 0.4, &Job::new()).unwrap_err().msg.contains("Choose a picture"));
    let job = Job::new();
    job.cancel();
    assert_eq!(made("lithophane", &v, Some(&p), ALL, 0.4, &job).unwrap_err().msg, makers::CANCELED);
}

/// What a camera above it sees: dark where something dark is on top. `per` points for a millimeter.
fn seen_from_above(m: &Made, per: f64) -> (usize, usize, Vec<u8>) {
    let all: Vec<_> = m.parts.iter().filter(|p| p.name != "Foot").collect();
    let (mut l, mut h) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in &all { let (a, b) = p.mesh.bounds().unwrap(); for i in 0..2 { l[i] = l[i].min(a[i]); h[i] = h[i].max(b[i]) } }
    let (w, k) = (((h[0] - l[0]) * per) as usize, ((h[1] - l[1]) * per) as usize);
    let (mut top, mut out) = (vec![-1.0f64; w * k], vec![120u8; w * k]);
    for p in &all {
        let c = p.color.unwrap();
        for t in &p.mesh.tri {
            let q = t.map(|i| { let v = p.mesh.pos[i as usize].map(f64::from); [(v[0] - l[0]) * per, (h[1] - v[1]) * per, v[2]] });
            let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[1][1] - q[0][1]) * (q[2][0] - q[0][0]);
            if area.abs() < 1e-9 { continue }
            let (x0, x1) = (q.iter().map(|v| v[0]).fold(f64::MAX, f64::min).max(0.0) as usize, q.iter().map(|v| v[0]).fold(0.0, f64::max) as usize);
            let (y0, y1) = (q.iter().map(|v| v[1]).fold(f64::MAX, f64::min).max(0.0) as usize, q.iter().map(|v| v[1]).fold(0.0, f64::max) as usize);
            for y in y0..=y1.min(k - 1) { for x in x0..=x1.min(w - 1) {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let e = |a: usize, b: usize| ((q[b][0] - q[a][0]) * (py - q[a][1]) - (q[b][1] - q[a][1]) * (px - q[a][0])) / area;
                let (u, v, s) = (e(1, 2), e(2, 0), e(0, 1));
                if u < 0.0 || v < 0.0 || s < 0.0 { continue }
                let z = u * q[0][2] + v * q[1][2] + s * q[2][2];
                if z > top[y * w + x] { top[y * w + x] = z; out[y * w + x] = (u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])).div_euclid(3) as u8 }
            } }
        }
    }
    (w, k, out)
}
fn read(m: &Made, per: f64) -> Vec<String> {
    let (w, h, v) = seen_from_above(m, per);
    // around the plate there is a table
    let edge = 20;
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w + 2 * edge, h + 2 * edge, |x, y| if x < edge || y < edge || x >= w + edge || y >= h + edge { 120 } else { v[(y - edge) * w + x - edge] });
    img.detect_grids().into_iter().filter_map(|g| g.decode().ok().map(|d| d.1)).collect()
}
fn chosen(l: &[(&str, &str)]) -> Values {
    let mut v = Values::new(&qr::QR);
    for (k, t) in l { v.set(k, t).unwrap() }
    v
}

#[test]
fn codes_are_read_back_from_the_finished_shape() {
    let all: [(&[(&str, &str)], &str); 7] = [
        (&[("link", "example.com")], "https://example.com"),
        (&[("link", "https://www.example.com/a/long/way?to=somewhere&and=further"), ("sure", "H")], "https://www.example.com/a/long/way?to=somewhere&and=further"),
        (&[("what", "wifi"), ("net", "My; \"net\""), ("word", "a:b,c\\d;e")], r#"WIFI:T:WPA;S:My\; \"net\";P:a\:b\,c\\d\;e;;"#),
        (&[("what", "wifi"), ("net", "Guests"), ("safe", "nopass"), ("word", "left over"), ("hidden", "on")], "WIFI:T:nopass;S:Guests;H:true;;"),
        (&[("what", "contact"), ("first", "Ada"), ("last", "Love;lace"), ("phone", "+44 20 0000"), ("mail", "ada@example.com")], "BEGIN:VCARD\nVERSION:3.0\nN:Love\\;lace;Ada;;;\nFN:Ada Love\\;lace\nTEL:+44 20 0000\nEMAIL:ada@example.com\nEND:VCARD"),
        (&[("what", "text"), ("words", "Grüße, 你好 and 12345")], "Grüße, 你好 and 12345"),
        (&[("what", "text"), ("words", "0123456789012345678901234567890")], "0123456789012345678901234567890"),
    ];
    for (l, says) in all {
        for (form, size) in [("tag", "20"), ("tag", "40"), ("key", "35"), ("stand", "60"), ("tag", "150")] {
            let mut v = chosen(l);
            v.set("form", form).unwrap();
            v.set("size", size).unwrap();
            if form == "stand" { v.set("label", "Scan me").unwrap() }
            let m = coded(&v);
            for p in &m.parts { sound(&p.mesh, &p.name) }
            let per = 260.0 / v.number("size");
            assert_eq!(read(&m, per), [says], "{form} of {size} mm");
            assert_eq!(m.changes.len(), 1);
        }
    }
}

#[test]
fn a_code_has_the_size_that_was_asked_for() {
    let mut v = chosen(&[("link", "example.com"), ("size", "50")]);
    let m = coded(&v);
    let [plate, code] = &m.parts[..] else { panic!("{:?}", m.parts.iter().map(|p| &p.name).collect::<Vec<_>>()) };
    let s = size(&code.mesh);
    near(s[0], 50.0, 0.02);
    near(s[1], 50.0, 0.02);
    near(s[2], 0.8, 1e-6);
    // the code stands on the plate, and the plate has room for four squares around it
    assert_eq!((code.mesh.bounds().unwrap().0[2], plate.mesh.bounds().unwrap().1[2]), (2.0, 2.0));
    let n = qr::squares(&v).unwrap().len() as f64;
    near(size(&plate.mesh)[0], 50.0 * (n + 8.0) / n, 0.02);
    // as much as the dark squares, less the corners that were cut
    let dark = qr::squares(&v).unwrap().iter().flatten().filter(|d| **d).count() as f64;
    let one = 50.0 / n;
    let want = dark * one * one * 0.8;
    assert!(code.mesh.volume() <= want + 1e-3 && code.mesh.volume() > want * 0.999, "{} {want}", code.mesh.volume());
    assert!(m.notes.iter().all(|n| !n.msg.contains("small for this nozzle")));
    v.set("size", "15").unwrap();
    assert!(coded(&v).notes.iter().any(|n| n.msg.contains("small for this nozzle")));
    v.set("light", "#000000").unwrap();
    v.set("dark", "#ffffff").unwrap();
    assert!(coded(&v).notes.iter().any(|n| n.msg.contains("wrong way round")));
    // two materials: nothing changes at a height
    v.set("colors", "parts").unwrap();
    assert!(coded(&v).changes.is_empty());
}

#[test]
fn what_is_missing_or_too_much_is_said_and_secrets_stay_secret() {
    for (l, says) in [(&[][..], "web address"), (&[("what", "wifi")], "name of the network"), (&[("what", "wifi"), ("net", "a")], "password"), (&[("what", "contact")], "Type a name"), (&[("what", "text")], "Type a text")] {
        assert!(qr::content(&chosen(l)).unwrap_err().msg.contains(says), "{says}");
    }
    let long = "😀".repeat(600);
    let e = qr::squares(&chosen(&[("what", "text"), ("words", &long), ("sure", "H")])).unwrap_err();
    assert!(e.msg.contains("too much"));
    for (t, want) in [("example.com:8080/x", "https://example.com:8080/x"), ("mailto:a@b.c", "mailto:a@b.c"), ("tel:123", "tel:123"), ("localhost:80", "https://localhost:80"), ("HTTP://A.B", "HTTP://A.B")] { assert_eq!(qr::content(&chosen(&[("link", t)])).unwrap(), want) }
    let v = chosen(&[("what", "wifi"), ("net", "Home"), ("word", "s3cret-word")]);
    assert!(!format!("{v:?}").contains("s3cret"));
    let m = coded(&v);
    assert!(!format!("{:?} {:?} {:?}", m.notes, m.settings, m.parts.iter().map(|p| &p.name).collect::<Vec<_>>()).contains("s3cret"));
}

#[test]
fn values_keep_to_their_limits() {
    let mut v = Values::new(&litho::LITHO);
    for (k, t, is) in [("width", "9999", "400"), ("width", "-3", "20"), ("width", "33,5", "33.5"), ("angle", "77.777", "77.78"), ("hang", "true", "on"), ("shape", "bent", "bent")] { v.set(k, t).unwrap(); assert_eq!(v.text(k), is) }
    for (k, t) in [("width", "much"), ("width", "inf"), ("shape", "star"), ("nothing", "1")] { assert!(v.set(k, t).is_err(), "{k}") }
    // the loop is only for flat ones
    let hole = litho::LITHO.iter().find(|f| f.key == "hole").unwrap();
    assert!(!v.shows(hole));
    v.set("shape", "flat").unwrap();
    assert!(v.shows(hole));
    for m in &makers::ALL {
        for f in m.fields {
            let mut v = Values::new(m.fields);
            let b = v.text(f.key).to_string();
            v.set(f.key, &b).unwrap();
            assert_eq!(v.text(f.key), b, "{} of {} begins outside of its limits", f.key, m.id);
            assert_eq!(m.fields.iter().filter(|g| g.key == f.key).count(), 1, "{} is there twice in {}", f.key, m.id);
            for (k, these) in f.when { let Some(Kind::Choice(l)) = m.fields.iter().find(|g| g.key == *k).map(|g| g.kind) else { continue }; assert!(these.iter().all(|t| l.iter().any(|x| x.0 == *t)), "{} of {}", f.key, m.id) }
        }
    }
}

/// The shelf of the app and the page reads its list from a file: it has to be the list that is here. `WRITE=1` writes it.
#[test]
fn the_shelf_knows_every_maker() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/makers/index.json");
    let q = |s: &str| format!("\"{s}\"");
    let list: Vec<String> = makers::ALL.iter().map(|m| format!("{{\"id\": {}, \"name\": {}, \"line\": {}, \"words\": [{}]}}", q(m.id), q(m.name), q(m.line), m.words.iter().map(|w| q(w)).collect::<Vec<_>>().join(", "))).collect();
    let want = format!("[\n  {}\n]\n", list.join(",\n  "));
    if std::env::var("WRITE").is_ok() { std::fs::write(file, &want).unwrap() }
    assert_eq!(std::fs::read_to_string(file).unwrap(), want);
}

/// What the screens never show nobody can choose.
#[test]
fn every_field_can_be_reached() {
    for m in &makers::ALL {
        for f in m.fields {
            // choose what this field waits for, and what those wait for
            let mut v = Values::new(m.fields);
            let mut todo = vec![f];
            while let Some(f) = todo.pop() { for (key, these) in f.when { v.set(key, these[0]).unwrap(); todo.push(m.fields.iter().find(|g| g.key == *key).unwrap_or_else(|| panic!("{}: {} waits for {key}", m.id, f.key))) } }
            assert!(v.shows(f), "{}: {} is never shown", m.id, f.key);
        }
    }
}
