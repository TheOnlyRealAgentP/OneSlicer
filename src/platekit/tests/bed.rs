use platekit::bed::*;
use std::path::Path;

fn a1() -> Plate {
    Plate { width: 256.0, depth: 256.0, ..Default::default() }
}

#[test]
fn a_plate_of_256_mm_has_the_labels_where_bambu_puts_them() {
    let l = labels(&a1(), Kind::TexturedPei);
    assert_eq!(
        l,
        [
            Label { file: "bbl_bed_pte_left.svg".into(), place: [10.0, 80.0, 10.0, 160.0] },
            Label { file: "bbl_bed_pte_bottom.svg".into(), place: [74.0, -10.0, 148.0, 12.0] },
        ]
    );
}

#[test]
fn the_labels_shrink_with_the_plate() {
    let mini = Plate { width: 180.0, depth: 180.0, ..Default::default() };
    for l in labels(&mini, Kind::SmoothPei) {
        assert!(l.place[0] + l.place[2] <= 180.0 && l.place[1] + l.place[3] <= 180.0, "{l:?}");
    }
}

#[test]
fn a_wide_plate_uses_the_places_of_its_model() {
    let p = Plate { width: 350.0, depth: 320.0, wide: true, bottom_longer: "45, -14.5, 240, 8".into(), ..Default::default() };
    assert_eq!(labels(&p, Kind::Engineering)[1], Label { file: "bbl_bed_ep_left_bottom.svg".into(), place: [45.0, -14.5, 240.0, 8.0] });
    assert_eq!(labels(&p, Kind::TexturedPei)[1].place, [45.0, -14.5, 70.0, 8.0]);
    let x2d = Plate { end_name: "n".into(), bottom: "74,-10,148,12".into(), middle: "13,240,236.12,10".into(), ..p };
    let l = labels(&x2d, Kind::TexturedPei);
    assert_eq!((l[0].place, l[1].file.as_str()), ([13.0, 240.0, 236.12, 10.0], "bbl_bed_pte_bottom_n.svg"));
}

#[test]
fn damaged_places_are_left_out() {
    for bad in ["", "1,2,3", "a,b,c,d", "1,2,0,4", "1,2,3,4,5", "nan,1,2,3", "1,2,inf,4"] {
        let p = Plate { wide: true, middle: bad.into(), ..a1() };
        assert_eq!(labels(&p, Kind::Cool)[0].place, [57.0, 300.0, 236.12, 10.0], "{bad}");
    }
    assert!(labels(&Plate::default(), Kind::Cool).is_empty());
    assert!(labels(&Plate { width: f32::NAN, ..a1() }, Kind::Cool).is_empty());
}

#[test]
fn every_label_is_a_file_we_have() {
    let images = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/images");
    let mut n = 0;
    for kind in (0..9).filter_map(Kind::from_number) {
        for (wide, end) in [(false, ""), (false, "n"), (true, ""), (true, "n")] {
            let p = Plate { wide, end_name: end.into(), bottom: "74,-10,148,12".into(), ..a1() };
            for l in labels(&p, kind) {
                assert!(images.join(&l.file).is_file(), "{}", l.file);
                n += 1;
            }
        }
    }
    assert_eq!(n, 6 * 4 * 2);
    for l in nozzle_labels([0.0, 0.0, 350.0, 320.0], [0.0, 0.0, 325.0, 320.0], [25.0, 0.0, 350.0, 320.0], true) {
        assert!(images.join(&l.file).is_file(), "{}", l.file);
    }
}

#[test]
fn the_strips_of_one_nozzle_have_their_names_in_the_middle() {
    let l = nozzle_labels([0.0, 0.0, 350.0, 320.0], [0.0, 0.0, 325.0, 320.0], [25.0, 0.0, 350.0, 320.0], false);
    assert_eq!(l.len(), 2);
    assert_eq!(l[0].place, [6.5, 85.0, 12.0, 150.0]);
    assert_eq!(l[1].place, [331.5, 85.0, 12.0, 150.0]);
    // both reach everything: no strips, no names
    let all = [0.0, 0.0, 300.0, 300.0];
    assert!(nozzle_labels(all, all, all, false).is_empty());
    assert!(nozzle_labels([0.0, 0.0, f32::NAN, 1.0], all, all, false).is_empty());
}

#[test]
fn white_becomes_dark_and_red_stays_red() {
    let mut p = [255, 255, 255, 255, 220, 20, 20, 128, 0, 0, 0, 255, 9, 9, 9, 0, 7, 7];
    for_light_plate(&mut p);
    assert_eq!(p[..4], [0, 0, 0, 255]);
    assert!(p[4] > 200 && p[5] < 60 && p[6] < 60 && p[7] == 128, "{p:?}");
    assert_eq!(p[8..12], [255, 255, 255, 255]);
    // what is not there stays as it is, and so does a rest that is no whole pixel
    assert_eq!(p[12..], [9, 9, 9, 0, 7, 7]);
}
