//! A table of numbers that were seen before, with a yes or no to each. Growing a face asks for a few hundred numbers, again and
//! again: this table is emptied in one go and used once more, where a new set would be made each time.

use std::cell::RefCell;

/// Places to begin with.
const FEW: usize = 1 << 10;
/// A table with more places than this is not kept for the next time.
const MANY: usize = 1 << 16;
/// Rounds that fit beside a number in one place.
const ROUNDS: u64 = (1 << 31) - 1;

pub(super) struct Known {
    /// Round in which it was written (31 bits), number (32), yes or no (1). What is from another round is free.
    slots: Vec<u64>,
    round: u64,
    used: usize,
}

impl Known {
    const fn new() -> Known {
        Known { slots: Vec::new(), round: 0, used: 0 }
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        if self.slots.is_empty() || self.slots.len() > MANY || self.round == ROUNDS {
            self.slots = vec![0; FEW];
            self.round = 0;
        }
        self.round += 1;
        self.used = 0;
    }

    /// Where the number stands, or the free place for it.
    #[inline]
    fn place(&self, key: u32) -> (usize, bool) {
        let mask = self.slots.len() - 1;
        let mut i = ((key as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as usize & mask;
        loop {
            let s = self.slots[i];
            if s >> 33 != self.round {
                return (i, false);
            }
            if (s >> 1) as u32 == key {
                return (i, true);
            }
            i = (i + 1) & mask;
        }
    }

    #[inline]
    fn write(&mut self, place: usize, key: u32, yes: bool) {
        self.slots[place] = self.round << 33 | (key as u64) << 1 | yes as u64;
        self.used += 1;
        if self.used * 2 > self.slots.len() {
            self.larger();
        }
    }

    #[cold]
    fn larger(&mut self) {
        let old = std::mem::take(&mut self.slots);
        self.slots = vec![0; old.len() * 2];
        for s in old.into_iter().filter(|s| s >> 33 == self.round) {
            let (i, _) = self.place((s >> 1) as u32);
            self.slots[i] = s;
        }
    }

    /// Notes the number; is it new?
    #[inline]
    pub fn insert(&mut self, key: u32) -> bool {
        let (i, there) = self.place(key);
        if !there {
            self.write(i, key, true);
        }
        !there
    }

    pub fn has(&self, key: u32) -> bool {
        self.place(key).1
    }

    /// The answer for this number, found only once.
    #[inline]
    pub fn ask(&mut self, key: u32, find: impl FnOnce() -> bool) -> bool {
        let (i, there) = self.place(key);
        if there {
            return self.slots[i] & 1 == 1;
        }
        let yes = find();
        self.write(i, key, yes);
        yes
    }
}

/// Two empty tables of this thread. Not to be asked for again within `f`.
pub(super) fn tables<R>(f: impl FnOnce(&mut Known, &mut Known) -> R) -> R {
    thread_local!(static TABLES: RefCell<(Known, Known)> = const { RefCell::new((Known::new(), Known::new())) });
    TABLES.with_borrow_mut(|(a, b)| {
        a.clear();
        b.clear();
        f(a, b)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn the_table_answers_like_a_map() {
        let mut r = crate::rng::Rng::new(5);
        let mut k = Known::new();
        for round in 0..300 {
            k.clear();
            let mut m: HashMap<u32, bool> = HashMap::new();
            // few numbers and many, close together and far apart, and the last round that fits
            let (count, among) = ([3, 400, 9000, 60_000][round % 4], [50, 1000, 100_000, u32::MAX][r.below(4) as usize]);
            if round % 50 == 49 {
                k.round = ROUNDS;
            }
            for _ in 0..count {
                let key = r.below(among);
                match r.below(3) {
                    0 => assert_eq!(k.insert(key), m.insert(key, *m.get(&key).unwrap_or(&true)).is_none()),
                    1 => assert_eq!(k.has(key), m.contains_key(&key)),
                    _ => {
                        let new = key.is_multiple_of(3);
                        let mut asked = false;
                        let there = m.contains_key(&key);
                        let yes = *m.entry(key).or_insert(new);
                        assert_eq!(
                            k.ask(key, || {
                                asked = true;
                                new
                            }),
                            yes
                        );
                        assert_eq!(asked, !there);
                    }
                }
            }
            assert_eq!(k.used, m.len());
        }
    }

    #[test]
    fn the_largest_numbers_fit() {
        tables(|a, b| {
            assert!(a.insert(u32::MAX) && !a.insert(u32::MAX) && a.insert(0) && !b.has(0));
            assert!(!b.ask(u32::MAX, || false) && !b.ask(u32::MAX, || true));
        });
        tables(|a, b| assert!(!a.has(u32::MAX) && !b.has(u32::MAX)));
    }
}
