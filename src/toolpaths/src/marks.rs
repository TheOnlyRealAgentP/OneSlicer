#![forbid(unsafe_code)]

use crate::store::{BLOCK, Block, Store};
use std::thread;

/// Kinds a row can be marked as.
pub const KINDS: usize = 2;

/// Rows sorted out by the value of one column, for drawing: a list of row numbers for each kind, and quick answers to
/// "how many marked rows come before row n", so that a part of the rows is a part of each list.
#[derive(Debug)]
pub struct Marks {
    lists: [Vec<u32>; KINDS],
    /// For each block, how many marked rows come before it; one more entry for the end.
    before: Vec<[u32; KINDS]>,
    rule: Rule,
}

/// Which rows are marked.
#[derive(Debug)]
struct Rule {
    column: usize,
    /// For the lower 16 bits of the value: 0 not marked, 1 first kind if the row's bit in `valid` is set, 2 second kind.
    kinds: Box<[u8]>,
    valid: Box<[u64]>,
}

impl Rule {
    /// Calls `found(kind, row)` for the marked ones of the first `rows` rows of a block, in order.
    #[inline(always)]
    fn apply(&self, block: &Block, index: usize, rows: usize, mut found: impl FnMut(usize, u32)) {
        let first = index * BLOCK;
        let kind = |value: u32| self.kinds[(value & 0xffff) as usize];
        let is_valid = |row: usize| self.valid.get(row / 64).is_some_and(|word| word >> (row % 64) & 1 == 1);
        match block.constant(self.column).map(kind) {
            Some(1) => {
                // most blocks are one long run of lines: go through the bits instead of the rows
                const { assert!(BLOCK.is_multiple_of(64)) };
                for word in 0..rows.div_ceil(64) {
                    let mut bits = self.valid.get(first / 64 + word).copied().unwrap_or(0);
                    if rows - word * 64 < 64 {
                        bits &= (1 << (rows - word * 64)) - 1;
                    }
                    while bits != 0 {
                        found(0, (first + word * 64) as u32 + bits.trailing_zeros());
                        bits &= bits - 1;
                    }
                }
            }
            Some(2) => (first..first + rows).for_each(|row| found(1, row as u32)),
            Some(_) => {}
            None => block.read(self.column, 0, rows, |k, value| match kind(value) {
                1 if is_valid(first + k) => found(0, (first + k) as u32),
                2 => found(1, (first + k) as u32),
                _ => {}
            }),
        }
    }
}

impl Store {
    /// `kinds` has an entry for each value of the lower 16 bits of the column: 0 leaves the row out, 1 marks it as the
    /// first kind if its bit in `valid` is set (bit n % 64 of word n / 64), 2 marks it as the second kind.
    pub fn mark(&self, column: usize, kinds: &[u8], valid: &[u64]) -> Marks {
        assert!(column < self.columns() && kinds.len() == 1 << 16);
        let rule = Rule { column, kinds: kinds.into(), valid: valid.into() };
        let blocks = self.blocks();
        let rows = |index: usize| (self.len() - index * BLOCK).min(BLOCK);
        let threads = crate::cores().min(blocks.len().div_ceil(64)).max(1);
        let share = blocks.len().div_ceil(threads).max(1);

        // count, then fill lists of exactly the right size
        let count = |first: usize, part: &[Block]| -> Vec<[u32; KINDS]> {
            let one = |(k, block)| {
                let mut counts = [0; KINDS];
                rule.apply(block, first + k, rows(first + k), |kind, _| counts[kind] += 1);
                counts
            };
            part.iter().enumerate().map(one).collect()
        };
        let counts: Vec<[u32; KINDS]> = thread::scope(|scope| {
            // the first part is done here, the others by a thread each: with one part none is started
            let workers: Vec<_> = blocks.chunks(share).enumerate().skip(1).map(|(t, part)| scope.spawn(move || count(t * share, part))).collect();
            let mut counts = blocks.chunks(share).next().map_or(Vec::new(), |part| count(0, part));
            for worker in workers {
                counts.extend(worker.join().expect("counting rows"));
            }
            counts
        });
        let mut before = Vec::with_capacity(blocks.len() + 1);
        let mut sum = [0; KINDS];
        before.push(sum);
        for counts in &counts {
            for kind in 0..KINDS {
                sum[kind] += counts[kind];
            }
            before.push(sum);
        }

        let mut lists = sum.map(|n| vec![0; n as usize]);
        thread::scope(|scope| {
            let mut here = None;
            let [mut segments, mut options] = lists.each_mut().map(|list| &mut list[..]);
            for (t, part) in blocks.chunks(share).enumerate() {
                let (from, to) = (before[t * share], before[t * share + part.len()]);
                let (mine, rest) = segments.split_at_mut((to[0] - from[0]) as usize);
                segments = rest;
                let (mine2, rest) = options.split_at_mut((to[1] - from[1]) as usize);
                options = rest;
                let rule = &rule;
                let work = move || {
                    let mut places = [mine.iter_mut(), mine2.iter_mut()];
                    for (k, block) in part.iter().enumerate() {
                        rule.apply(block, t * share + k, rows(t * share + k), |kind, row| {
                            *places[kind].next().expect("as many rows as counted") = row;
                        });
                    }
                };
                if t == 0 {
                    here = Some(work);
                } else {
                    scope.spawn(work);
                }
            }
            if let Some(mut work) = here {
                work();
            }
        });
        Marks { lists, before, rule }
    }
}

impl Marks {
    /// The marked rows of a kind, in order. Empty after `drop_lists`.
    pub fn list(&self, kind: usize) -> &[u32] {
        &self.lists[kind]
    }

    /// Frees the lists, `before` still works.
    pub fn drop_lists(&mut self) {
        self.lists = Default::default();
    }

    /// How many rows below `row` are marked as `kind`. `store` is the one the marks were made from.
    pub fn before(&self, store: &Store, kind: usize, row: usize) -> usize {
        assert_eq!(self.before.len(), store.blocks().len() + 1, "marks of another store");
        let row = row.min(store.len());
        let (block, rows) = (row / BLOCK, row % BLOCK);
        let mut count = self.before[block][kind] as usize;
        if rows > 0 {
            self.rule.apply(&store.blocks()[block], block, rows, |k, _| count += usize::from(k == kind));
        }
        count
    }
}
