//! The shelf of the app and the page reads the list of the makers from a file: it has to be the list that is here, the built-in ones
//! and those that are files. `WRITE=1` writes it.
use cadkit::maker;
use serde_json::Value;

#[test]
fn the_shelf_knows_every_maker() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/makers/index.json");
    let q = |v: &Value| v.to_string();
    let list: Vec<String> = maker::list().as_array().unwrap().iter().map(|m| {
        let words = m["words"].as_array().unwrap().iter().map(q).collect::<Vec<_>>().join(", ");
        format!("{{\"id\": {}, \"name\": {}, \"line\": {}, \"words\": [{words}]}}", q(&m["id"]), q(&m["name"]), q(&m["line"]))
    }).collect();
    let want = format!("[\n  {}\n]\n", list.join(",\n  "));
    if std::env::var("WRITE").is_ok() { std::fs::write(file, &want).unwrap() }
    assert_eq!(std::fs::read_to_string(file).unwrap(), want);
}

#[test]
fn a_maker_that_is_a_file_goes_through_the_same_desk() {
    maker::open("box_lid").unwrap();
    assert!(maker::take_sample().is_err(), "it takes no picture");
    maker::set("lid", "screw", false).unwrap();
    assert!(maker::set("diameter", "900", false).is_err());
    maker::set("diameter", "3 in", true).unwrap();
    maker::build(1, None);
    let m = maker::made().unwrap();
    assert_eq!(m.parts.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Box", "Lid"]);
    assert!(m.parts.iter().all(|p| p.mesh.is_closed() && p.color.is_none()));
    let seen = maker::seen(true);
    assert_eq!(seen["maker"]["id"], "box_lid");
    assert!(seen["fields"].as_array().unwrap().iter().any(|f| f["key"] == "diameter" && f["value"] == "3" && f["unit"] == "in"));
    assert!(seen["fields"].as_array().unwrap().iter().all(|f| f["key"] != "width"), "the screwed box is round");
    maker::set("colored", "on", false).unwrap();
    maker::build(2, None);
    assert!(maker::made().unwrap().parts.iter().all(|p| p.color.is_some()));
    maker::close();
}

/// A thread on a smooth wall draws no lines down the wall (thin triangles once did).
#[test]
fn a_screwed_jar_is_drawn_with_its_true_edges_only() {
    maker::open("box_lid").unwrap();
    maker::set("lid", "screw", false).unwrap();
    maker::build(100, None);
    let (_, scene) = maker::scene().unwrap();
    let jar = &scene.layers[0];
    assert!(jar.lines.len() % 2 == 0 && jar.lines.len() > 100);
    let down = jar.lines.chunks(2).filter(|l| (l[0][2] - l[1][2]).abs() > 2.0).count();
    assert!(down < 20, "{down} lines run down the wall");
    maker::close();
}

/// Every maker can draw its own card; the one whose colors the app can't show has its card from here (`WRITE=1`).
#[test]
fn a_maker_draws_its_card() {
    let font = cadkit::letters::Font::new(std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/fonts/HarmonyOS_Sans_SC_Regular.ttf")).unwrap()).unwrap();
    for id in ["box_lid", "layers", "vase", "name_letters"] {
        let png = maker::card_png(id, Some(&font)).unwrap();
        assert!(png.starts_with(b"\x89PNG") && png.len() > 2000, "{id}: {}", png.len());
        if std::env::var("WRITE").is_ok() {
            if id == "layers" { std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/makers/layers.png"), &png).unwrap() }
            if let Ok(to) = std::env::var("CARDS") { std::fs::write(format!("{to}/{id}.png"), &png).unwrap() }
        }
    }
}
