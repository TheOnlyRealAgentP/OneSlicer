use toolpaths::{BLOCK, Kind, Store};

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

fn check(rows: usize, seed: u64, runs: bool, valid_words: Option<usize>) {
    let mut r = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut store = Store::new(&[Kind::Float, Kind::Bits]);
    let mut value = 3;
    let values: Vec<u32> = (0..rows)
        .map(|_| {
            if !runs || r.below(1500) == 0 {
                value = r.below(16) << 8 | r.below(20) | r.below(4) << 16;
            }
            value
        })
        .collect();
    for (n, &v) in values.iter().enumerate() {
        store.push(&[n as u32, v]);
    }
    store.finish();
    let mut kinds = vec![0u8; 1 << 16];
    kinds.iter_mut().for_each(|k| *k = r.below(3) as u8);
    let valid: Vec<u64> = (0..valid_words.unwrap_or(rows / 64 + 1)).map(|_| u64::from(r.next()) << 32 | u64::from(r.next())).collect();
    let kind_of = |n: usize| match kinds[(values[n] & 0xffff) as usize] {
        1 if valid.get(n / 64).is_some_and(|w| w >> (n % 64) & 1 == 1) => Some(0),
        2 => Some(1),
        _ => None,
    };
    let mut marks = store.mark(1, &kinds, &valid);
    for kind in 0..2 {
        let wanted: Vec<u32> = (0..rows).filter(|&n| kind_of(n) == Some(kind)).map(|n| n as u32).collect();
        assert!(marks.list(kind) == wanted, "{rows} rows, seed {seed}, kind {kind}");
        let places: Vec<usize> = (0..40).map(|_| r.below(rows as u32 + 1) as usize).chain([0, rows, rows + 1, usize::MAX, BLOCK, BLOCK - 1, BLOCK + 1]).collect();
        for &row in &places {
            assert_eq!(marks.before(&store, kind, row), wanted.partition_point(|&n| (n as usize) < row), "before {row}");
        }
    }
    marks.drop_lists();
    assert!(marks.list(0).is_empty() && marks.list(1).is_empty());
    let all = (0..rows).filter(|&n| kind_of(n) == Some(0)).count();
    assert_eq!(marks.before(&store, 0, rows), all);
}

#[test]
fn lists_and_counts_are_right() {
    for seed in 1..=if cfg!(miri) { 2 } else { 60 } {
        for rows in if cfg!(miri) { vec![1, 70] } else { vec![1, 63, 64, 65, 1023, 1024, 1025, 7777] } {
            check(rows, seed, seed % 2 == 0, None);
        }
    }
}

#[test]
#[cfg_attr(miri, ignore)]
fn many_blocks_on_several_threads() {
    check(300_000, 7, true, None);
    check(300_001, 8, false, None);
    check(65 * BLOCK, 9, true, None);
}

#[test]
fn missing_validity_counts_as_invalid() {
    check(500, 3, true, Some(2));
    check(500, 4, false, Some(0));
}

#[test]
fn an_empty_store_has_no_marks() {
    let mut store = Store::new(&[Kind::Bits]);
    store.finish();
    let marks = store.mark(0, &[1; 1 << 16], &[]);
    assert!(marks.list(0).is_empty());
    assert_eq!(marks.before(&store, 0, 5), 0);
}
