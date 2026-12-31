use platekit::{Area, free_place};

const BED: Area = Area { min_x: 0.0, min_y: 0.0, max_x: 256.0, max_y: 256.0 };

fn area(min_x: f64, min_y: f64, max_x: f64, max_y: f64) -> Area {
    Area { min_x, min_y, max_x, max_y }
}

/// Inside the bed and `gap` away from everything, with a hair of tolerance for rounding.
fn fits(bed: Area, taken: &[Area], size: (f64, f64), gap: f64, at: (f64, f64)) -> bool {
    const HAIR: f64 = 1e-9;
    let me = area(at.0 - size.0 / 2.0, at.1 - size.1 / 2.0, at.0 + size.0 / 2.0, at.1 + size.1 / 2.0);
    let inside =
        me.min_x >= bed.min_x - HAIR && me.min_y >= bed.min_y - HAIR && me.max_x <= bed.max_x + HAIR && me.max_y <= bed.max_y + HAIR;
    inside
        && taken.iter().all(|t| {
            me.max_x + gap <= t.min_x + HAIR
                || t.max_x + gap <= me.min_x + HAIR
                || me.max_y + gap <= t.min_y + HAIR
                || t.max_y + gap <= me.min_y + HAIR
        })
}

#[test]
fn an_empty_plate_gives_the_wanted_place() {
    assert_eq!(free_place(BED, &[], (50.0, 30.0), 5.0, (128.0, 128.0)), Some((128.0, 128.0)));
}

#[test]
fn a_wanted_place_too_near_to_the_side_moves_in() {
    assert_eq!(free_place(BED, &[], (50.0, 30.0), 5.0, (0.0, 300.0)), Some((25.0, 241.0)));
}

#[test]
fn the_second_of_two_big_models_goes_beside_the_first() {
    let first = area(78.0, 103.0, 178.0, 153.0); // 100 x 50 in the middle
    let at = free_place(BED, &[first], (100.0, 50.0), 5.0, (128.0, 128.0)).unwrap();
    assert_eq!(at, (128.0, 183.0)); // 55 above; beside it there is no room for 100
}

#[test]
fn no_room_is_said() {
    assert_eq!(free_place(BED, &[area(28.0, 28.0, 228.0, 228.0)], (100.0, 100.0), 5.0, (128.0, 128.0)), None);
    assert_eq!(free_place(BED, &[], (257.0, 10.0), 0.0, (128.0, 128.0)), None);
}

#[test]
fn a_model_that_fits_exactly_fits() {
    assert_eq!(free_place(BED, &[], (256.0, 256.0), 5.0, (3.0, 3.0)), Some((128.0, 128.0)));
    // the gap left between two walls is exactly what it needs
    let walls = [area(0.0, 0.0, 100.0, 256.0), area(130.0, 0.0, 256.0, 256.0)];
    assert_eq!(free_place(BED, &walls, (20.0, 20.0), 5.0, (10.0, 128.0)), Some((115.0, 128.0)));
    assert_eq!(free_place(BED, &walls, (20.5, 20.0), 5.0, (10.0, 128.0)), None);
}

#[test]
fn broken_numbers_are_refused() {
    let nan = f64::NAN;
    assert_eq!(free_place(BED, &[], (nan, 1.0), 0.0, (0.0, 0.0)), None);
    assert_eq!(free_place(BED, &[], (1.0, 1.0), -1.0, (0.0, 0.0)), None);
    assert_eq!(free_place(area(1.0, 0.0, 0.0, 1.0), &[], (0.0, 0.0), 0.0, (0.0, 0.0)), None);
    assert_eq!(free_place(BED, &[area(nan, 0.0, 1.0, 1.0)], (1.0, 1.0), 0.0, (9.0, 9.0)), Some((9.0, 9.0)));
}

/// Against the plain way: try every whole millimeter. The answer must fit, and no point of the grid may be closer.
#[test]
fn never_worse_than_trying_every_millimeter() {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let (mut found, mut none) = (0, 0);
    for _ in 0..3000 {
        let bed = area(0.0, 0.0, 40.0 + next(30) as f64, 40.0 + next(30) as f64);
        let taken: Vec<Area> = (0..next(9))
            .map(|_| {
                let (x, y) = (next(70) as f64 - 8.0, next(70) as f64 - 8.0);
                area(x, y, x + next(30) as f64, y + next(30) as f64)
            })
            .collect();
        let (size, gap, wanted) =
            ((2.0 * next(16) as f64, 2.0 * next(16) as f64), next(4) as f64, (next(80) as f64 - 5.0, next(80) as f64 - 5.0));
        let from = (
            wanted.0.clamp((size.0 / 2.0).min(bed.max_x), (bed.max_x - size.0 / 2.0).max(size.0 / 2.0)),
            wanted.1.clamp((size.1 / 2.0).min(bed.max_y), (bed.max_y - size.1 / 2.0).max(size.1 / 2.0)),
        );
        let far = |p: (f64, f64)| (p.0 - from.0).hypot(p.1 - from.1);
        let mut grid: Option<f64> = None;
        for x in 0..=70 {
            for y in 0..=70 {
                let p = (x as f64, y as f64);
                if fits(bed, &taken, size, gap, p) {
                    grid = Some(grid.map_or(far(p), |g| g.min(far(p))));
                }
            }
        }
        match free_place(bed, &taken, size, gap, wanted) {
            Some(p) => {
                assert!(fits(bed, &taken, size, gap, p), "{p:?} {bed:?} {taken:?} {size:?} {gap}");
                assert!(grid.is_none_or(|g| far(p) <= g + 1e-9), "{p:?} is {} away, the grid has {grid:?}", far(p));
                found += 1;
            }
            None => {
                assert_eq!(grid, None, "{bed:?} {taken:?} {size:?} {gap}");
                none += 1;
            }
        }
    }
    assert!(found > 500 && none > 100, "the cases are too one-sided: {found} found, {none} not");
}

#[test]
fn a_plate_with_thousands_of_parts_is_quick() {
    let taken: Vec<Area> = (0..2500)
        .map(|i| area((i % 50) as f64 * 5.0, (i / 50) as f64 * 5.0, (i % 50) as f64 * 5.0 + 4.0, (i / 50) as f64 * 5.0 + 4.0))
        .collect();
    let start = std::time::Instant::now();
    assert_eq!(free_place(BED, &taken, (30.0, 30.0), 1.0, (128.0, 128.0)), None);
    assert!(start.elapsed().as_secs() < 5);
}
