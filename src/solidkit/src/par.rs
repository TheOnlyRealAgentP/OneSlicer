//! Small helpers for work on many cores. Results never depend on the number of threads.

use rayon::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// Below this many simple items, waking other threads costs more than it brings.
pub const SMALL: usize = 32_768;

/// Puts lists together, in order.
pub fn concat<T: Copy + Send + Sync + Default>(parts: &[Vec<T>]) -> Vec<T> {
    let n: usize = parts.iter().map(Vec::len).sum();
    if n < 1 << 16 {
        let mut out = Vec::with_capacity(n);
        for p in parts {
            out.extend_from_slice(p);
        }
        return out;
    }
    let mut out = vec![T::default(); n];
    let mut rest = out.as_mut_slice();
    let mut jobs = Vec::with_capacity(parts.len());
    for p in parts {
        let (head, tail) = rest.split_at_mut(p.len());
        rest = tail;
        // Long pieces are cut, so that one of them cannot hold up the rest.
        jobs.extend(head.chunks_mut(1 << 15).zip(p.chunks(1 << 15)));
    }
    jobs.into_par_iter().for_each(|(d, s)| d.copy_from_slice(s));
    out
}

/// A list made by a function of the position, in parallel when it is long.
pub fn make<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
    if n < SMALL { (0..n).map(f).collect() } else { (0..n).into_par_iter().with_min_len(4096).map(f).collect() }
}

/// The same for work that takes around a microsecond per item.
pub fn make_slow<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
    if n < 512 { (0..n).map(f).collect() } else { (0..n).into_par_iter().with_min_len(64).map(f).collect() }
}

/// Runs `f(first position, piece)` on pieces of a list.
pub fn pieces<T: Send>(list: &mut [T], f: impl Fn(usize, &mut [T]) + Sync + Send) {
    if list.len() < SMALL {
        f(0, list);
    } else {
        list.par_chunks_mut(16_384).enumerate().for_each(|(i, c)| f(i * 16_384, c));
    }
}

/// Numbers those that `keep` says yes to, in order, starting with `first`; the others get `u32::MAX`. Also returns the next
/// free number.
pub fn number(n: usize, first: u32, keep: impl Fn(usize) -> bool + Sync + Send) -> (Vec<u32>, u32) {
    if n < SMALL {
        let mut k = first;
        let out = (0..n)
            .map(|i| {
                if keep(i) {
                    k += 1;
                    k - 1
                } else {
                    u32::MAX
                }
            })
            .collect();
        return (out, k);
    }
    let step = 16_384;
    let counts: Vec<u32> = (0..n.div_ceil(step))
        .into_par_iter()
        .map(|c| (c * step..((c + 1) * step).min(n)).filter(|&i| keep(i)).count() as u32)
        .collect();
    let starts = running_sum(counts.iter().copied(), counts.len());
    // Zeros cost nothing until they are touched, and that happens on all threads.
    let mut out = vec![0; n];
    out.par_chunks_mut(step).enumerate().for_each(|(c, o)| {
        let mut k = first + starts[c];
        for (i, x) in o.iter_mut().enumerate() {
            if keep(c * step + i) {
                *x = k;
                k += 1;
            } else {
                *x = u32::MAX;
            }
        }
    });
    (out, first + starts[counts.len()])
}

/// Positions at which `keep` says yes, in order.
pub fn which(n: usize, keep: impl Fn(usize) -> bool + Sync + Send) -> Vec<u32> {
    if n < SMALL {
        return (0..n).filter(|&i| keep(i)).map(|i| i as u32).collect();
    }
    let step = 1 << 14;
    let parts: Vec<Vec<u32>> = (0..n.div_ceil(step))
        .into_par_iter()
        .map(|c| (c * step..((c + 1) * step).min(n)).filter(|&i| keep(i)).map(|i| i as u32).collect())
        .collect();
    concat(&parts)
}

/// Running sum: `out[i]` is the sum of everything before i; the last entry is the total.
pub fn running_sum(counts: impl Iterator<Item = u32>, n: usize) -> Vec<u32> {
    let mut out = Vec::with_capacity(n + 1);
    let mut s = 0u32;
    out.push(0);
    for c in counts {
        s += c;
        out.push(s);
    }
    out
}

pub fn sort<T: Ord + Send + Copy>(v: &mut [T]) {
    if v.len() < SMALL / 4 { v.sort_unstable() } else { v.par_sort_unstable() }
}

/// Like `Groups`, but many threads can join at once. After `settled` every number knows its leader, the smallest number of
/// its group, whatever the threads did.
pub struct SharedGroups(Vec<AtomicU32>);

impl SharedGroups {
    pub fn new(n: usize) -> SharedGroups {
        SharedGroups(make(n, |i| AtomicU32::new(i as u32)))
    }
    #[inline]
    fn find(&self, mut i: u32) -> u32 {
        loop {
            let up = self.0[i as usize].load(Relaxed);
            if up == i {
                return i;
            }
            let upper = self.0[up as usize].load(Relaxed);
            if upper == up {
                return up;
            }
            // Shorten the way. If another thread was faster, nothing is lost.
            self.0[i as usize].store(upper, Relaxed);
            i = upper;
        }
    }
    #[inline]
    pub fn join(&self, a: u32, b: u32) {
        let (mut a, mut b) = (a, b);
        loop {
            a = self.find(a);
            b = self.find(b);
            if a == b {
                return;
            }
            let (hi, lo) = (a.max(b), a.min(b));
            if self.0[hi as usize].compare_exchange(hi, lo, Relaxed, Relaxed).is_ok() {
                return;
            }
        }
    }
    pub fn settled(self) -> Vec<u32> {
        make(self.0.len(), |i| self.find(i as u32))
    }
}

/// Groups of numbers that belong together (union-find with path halving; the smaller number leads).
#[derive(Clone, Default)]
pub struct Groups(Vec<u32>);

impl Groups {
    pub fn new(n: usize) -> Groups {
        Groups((0..n as u32).collect())
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn grow(&mut self, n: usize) {
        self.0.extend(self.0.len() as u32..n as u32);
    }
    #[inline]
    pub fn find(&mut self, mut i: u32) -> u32 {
        while self.0[i as usize] != i {
            let up = self.0[self.0[i as usize] as usize];
            self.0[i as usize] = up;
            i = up;
        }
        i
    }
    /// Like `find`, without shortening the way.
    #[inline]
    pub fn leader(&self, mut i: u32) -> u32 {
        while self.0[i as usize] != i {
            i = self.0[i as usize];
        }
        i
    }
    pub fn join(&mut self, a: u32, b: u32) -> bool {
        let (a, b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        self.0[a.max(b) as usize] = a.min(b);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concat_and_which_keep_the_order() {
        let parts: Vec<Vec<u32>> = (0..50).map(|k| (0..k * 200).map(|i| k * 100_000 + i).collect()).collect();
        assert_eq!(concat(&parts), parts.concat());
        let w = which(100_000, |i| i % 7 == 3);
        assert_eq!(w, (0..100_000u32).filter(|i| i % 7 == 3).collect::<Vec<_>>());
        let (n, next) = number(100_000, 5, |i| i % 7 == 3);
        assert_eq!(next as usize, 5 + w.len());
        assert!(w.iter().enumerate().all(|(k, &i)| n[i as usize] == k as u32 + 5) && n[4] == u32::MAX);
        let mut g = Groups::new(5);
        assert!(g.join(4, 2) && g.join(2, 3) && !g.join(3, 4));
        assert_eq!((g.find(4), g.find(3), g.find(1)), (2, 2, 1));
    }

    #[test]
    fn shared_groups_agree_with_plain_ones() {
        let mut r = crate::rng::Rng::new(9);
        for n in [10u32, 1000, 100_000] {
            let pairs: Vec<(u32, u32)> = (0..n * 9 / 10).map(|_| (r.below(n), r.below(n))).collect();
            let (mut a, b) = (Groups::new(n as usize), SharedGroups::new(n as usize));
            pairs.iter().for_each(|p| {
                a.join(p.0, p.1);
            });
            pairs.par_iter().for_each(|p| b.join(p.0, p.1));
            assert_eq!(b.settled(), (0..n).map(|i| a.find(i)).collect::<Vec<_>>());
        }
    }
}
