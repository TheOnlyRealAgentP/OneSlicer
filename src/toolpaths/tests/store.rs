use toolpaths::{BLOCK, Kind, Store};

/// Small repeatable random numbers (xorshift).
struct Random(u64);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
}

/// A value of the given sort: the sorts cover what each encoding is for, and what breaks it.
fn value(sort: u32, row: usize, r: &mut Random) -> u32 {
    let odd = [0x8000_0000, f32::NAN.to_bits(), f32::INFINITY.to_bits(), f32::NEG_INFINITY.to_bits(), f32::MAX.to_bits(), 1, u32::MAX, 0x7fc0_0001];
    match sort {
        0 => 7,
        1 => row as u32,
        2 => u32::MAX - row as u32,
        3 => r.next(),
        4 => ((f64::from(r.below(250_000)) / 1000.0) as f32).to_bits(),
        5 => ((-f64::from(r.below(1_999_999_999)) / 1000.0) as f32).to_bits(),
        6 => [0.2f32, 0.42, 60.0, 1.5e-9][r.below(4) as usize].to_bits(),
        7 => odd[r.below(8) as usize],
        8 => ((f64::from(r.below(1000)) / 1000.0) as f32).to_bits() ^ u32::from(r.below(500) == 0),
        9 => r.below(256) * 0x0101_0101,
        10 => r.below(257) * 0x0101_0101,
        11 => if row % BLOCK == BLOCK - 1 { u32::MAX } else { 0 },
        _ => (r.below(2000) as f32 * 0.001).to_bits(),
    }
}

fn round_trip(rows: usize, sorts: &[u32], seed: u64) {
    let mut r = Random(seed);
    let kinds: Vec<Kind> = sorts.iter().map(|_| if r.below(2) == 0 { Kind::Float } else { Kind::Bits }).collect();
    let c = sorts.len();
    let wanted: Vec<u32> = (0..rows).flat_map(|row| sorts.iter().map(move |&s| (s, row))).map(|(s, row)| value(s, row, &mut r)).collect();
    let mut store = Store::new(&kinds);
    let mut rest = &wanted[..];
    while !rest.is_empty() {
        let n = (1 + r.below(5000) as usize).min(rest.len() / c);
        store.push(&rest[..n * c]);
        rest = &rest[n * c..];
    }
    store.finish();
    assert_eq!(store.len(), rows);
    let mut got = vec![0; wanted.len()];
    store.read(0, &mut got);
    assert!(got == wanted, "{rows} rows of {sorts:?}, seed {seed}");
    for _ in 0..20 {
        let first = r.below(rows as u32 + 1) as usize;
        let n = r.below((rows - first) as u32 + 1).min(3000) as usize;
        let mut part = vec![0; n * c];
        store.read(first, &mut part);
        assert!(part == wanted[first * c..(first + n) * c]);
        let column = r.below(c as u32) as usize;
        let mut one = vec![0; n];
        store.read_column(column, first, &mut one);
        assert!(one.iter().enumerate().all(|(k, &v)| v == wanted[(first + k) * c + column]));
    }
}

#[test]
fn every_sort_alone_and_at_every_length() {
    for sort in 0..=12 {
        for rows in if cfg!(miri) { vec![1, 33] } else { vec![1, 2, 31, 32, 33, 1023, 1024, 1025, 5000] } {
            round_trip(rows, &[sort], 1 + u64::from(sort) * 977 + rows as u64);
        }
    }
}

#[test]
fn random_mixes() {
    for seed in 1..=if cfg!(miri) { 2 } else { 300 } {
        let mut r = Random(seed * 0x9E37_79B9_7F4A_7C15);
        let sorts: Vec<u32> = (0..1 + r.below(32)).map(|_| r.below(13)).collect();
        round_trip(1 + r.below(if cfg!(miri) { 60 } else { 9000 }) as usize, &sorts, seed);
    }
}

#[test]
#[cfg_attr(miri, ignore)]
fn several_batches_on_several_threads() {
    round_trip(3 * 64 * 1024 + 517, &[1, 4, 6, 3, 7, 11], 42);
}

#[test]
fn nothing_in_it() {
    let mut store = Store::new(&[Kind::Bits]);
    store.finish();
    assert!(store.is_empty());
    store.read(0, &mut []);
}

#[test]
#[should_panic]
fn reading_past_the_end_is_refused() {
    let mut store = Store::new(&[Kind::Bits]);
    store.push(&[1, 2, 3]);
    store.finish();
    store.read(2, &mut [0, 0]);
}

#[test]
#[should_panic]
fn reading_before_the_end_is_refused() {
    let mut store = Store::new(&[Kind::Bits]);
    store.push(&[1, 2, 3]);
    store.read(0, &mut [0]);
}

#[test]
fn an_ordinary_print_gets_small() {
    // walls: x and y in thousandths, one height, few speeds, a counter
    let mut r = Random(5);
    let (mut x, mut y) = (100_000u32, 90_000u32);
    let mut store = Store::new(&[Kind::Float, Kind::Float, Kind::Float, Kind::Float, Kind::Bits, Kind::Float]);
    let rows = if cfg!(miri) { 2048 } else { 200_000 };
    for i in 0..rows {
        x = x + r.below(400) - 200;
        y = y + r.below(400) - 200;
        let mm = |v: u32| ((f64::from(v) / 1000.0) as f32).to_bits();
        store.push(&[mm(x), mm(y), mm(200 + 80 * (i / 2000)), 0.42f32.to_bits(), i * 2, [60.0f32, 120.0, 300.0][r.below(3) as usize].to_bits()]);
    }
    store.finish();
    let each = store.bytes() as f64 / f64::from(rows);
    assert!(each < 8.0, "{each} bytes a row instead of 24");
}
