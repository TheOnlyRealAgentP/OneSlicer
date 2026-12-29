#![forbid(unsafe_code)]

use std::thread;

/// Moves per block.
pub const BLOCK: usize = 1024;
/// Blocks gathered before they are encoded together, on several threads.
const BATCH: usize = 64;
/// Longest list of different values a block column may refer to.
const DICT_MAX: usize = 256;

/// What a column holds. It only decides which encodings are tried: all of them are exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Any 32 bits: counters, packed flags.
    Bits,
    /// A 32-bit float that is often a whole number of thousandths, as print files have them.
    Float,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Coding {
    /// Every row has the value `base`.
    Same,
    /// Row = `base` + packed number.
    Offset,
    /// Row = the float nearest to (`base` + packed number) / 1000.
    Thousandths,
    /// Row = entry of a list of `base` values, stored before the packed numbers.
    List,
    /// Rows stored as they are.
    Plain,
}

#[derive(Clone, Copy, Debug)]
struct Column {
    coding: Coding,
    width: u8,
    start: u32,
    base: u32,
}

#[derive(Debug)]
pub(crate) struct Block {
    columns: Box<[Column]>,
    data: Box<[u32]>,
}

/// Rows of `kinds.len()` 32-bit values. Rows are added at the end and never change.
#[derive(Debug)]
pub struct Store {
    kinds: Box<[Kind]>,
    blocks: Vec<Block>,
    /// Rows not encoded yet, row by row.
    pending: Vec<u32>,
    len: usize,
}

fn bits_for(largest: u32) -> u8 {
    (u32::BITS - largest.leading_zeros()) as u8
}

fn words_for(rows: usize, width: u8) -> usize {
    (rows * usize::from(width)).div_ceil(32)
}

/// Thousandths of a float, if the float is exactly the one nearest to that many thousandths.
fn thousandths(bits: u32) -> Option<i32> {
    let value = f64::from(f32::from_bits(bits));
    let count = (value * 1000.0).round();
    // the bounds also turn away NaN and infinity; negative zero fails the comparison of the bits
    (count.abs() < 1e9 && from_thousandths(count as i32) == bits).then_some(count as i32)
}

fn from_thousandths(count: i32) -> u32 {
    ((f64::from(count) / 1000.0) as f32).to_bits()
}

fn pack(out: &mut Vec<u32>, width: u8, numbers: impl Iterator<Item = u32>) {
    let (mut held, mut used) = (0u64, 0u32);
    for n in numbers {
        held |= u64::from(n) << used;
        used += u32::from(width);
        if used >= 32 {
            out.push(held as u32);
            held >>= 32;
            used -= 32;
        }
    }
    if used > 0 {
        out.push(held as u32);
    }
}

/// Calls `put(k, number)` for the numbers `first + k`, `k < count`.
#[inline(always)]
fn unpack(words: &[u32], width: u8, first: usize, count: usize, mut put: impl FnMut(usize, u32)) {
    let width = usize::from(width);
    let mask = (1u64 << width) - 1;
    let mut at = first * width;
    for k in 0..count {
        let (word, shift) = (at / 32, at % 32);
        let low = u64::from(words[word]);
        let high = if shift + width > 32 { u64::from(words[word + 1]) } else { 0 };
        put(k, (((low | high << 32) >> shift) & mask) as u32);
        at += width;
    }
}

/// The different values of a column, at most `DICT_MAX`, and each row's place in that list.
struct Lister {
    slots: Box<[u16; Lister::SLOTS]>,
    list: Vec<u32>,
    places: Vec<u32>,
}

impl Lister {
    const SLOTS: usize = 1024;

    fn new() -> Self {
        Self { slots: Box::new([0; Self::SLOTS]), list: Vec::with_capacity(DICT_MAX), places: Vec::with_capacity(BLOCK) }
    }

    fn list(&mut self, column: &[u32]) -> bool {
        self.slots.fill(0);
        self.list.clear();
        self.places.clear();
        for &value in column {
            let mut slot = (value.wrapping_mul(0x9E37_79B1) >> 22) as usize;
            let place = loop {
                match self.slots[slot] {
                    0 if self.list.len() == DICT_MAX => return false,
                    0 => {
                        self.list.push(value);
                        self.slots[slot] = self.list.len() as u16;
                        break self.list.len() - 1;
                    }
                    taken if self.list[usize::from(taken) - 1] == value => break usize::from(taken) - 1,
                    _ => slot = (slot + 1) % Self::SLOTS,
                }
            };
            self.places.push(place as u32);
        }
        true
    }
}

fn encode_column(kind: Kind, column: &[u32], lister: &mut Lister, counts: &mut Vec<i32>, data: &mut Vec<u32>) -> Column {
    let start = data.len() as u32;
    let rows = column.len();
    let first = column[0];
    if column.iter().all(|&v| v == first) {
        return Column { coding: Coding::Same, width: 0, start, base: first };
    }
    let (low, high) = column.iter().fold((u32::MAX, 0), |(l, h), &v| (l.min(v), h.max(v)));
    let mut best = Column { coding: Coding::Plain, width: 32, start, base: 0 };
    let mut cost = rows;
    let width = bits_for(high - low);
    if words_for(rows, width) < cost {
        cost = words_for(rows, width);
        best = Column { coding: Coding::Offset, width, start, base: low };
    }
    if kind == Kind::Float {
        counts.clear();
        counts.extend(column.iter().map_while(|&v| thousandths(v)));
        if counts.len() == rows {
            let (low, high) = counts.iter().fold((i32::MAX, i32::MIN), |(l, h), &c| (l.min(c), h.max(c)));
            let width = bits_for(high.wrapping_sub(low) as u32);
            if words_for(rows, width) < cost {
                cost = words_for(rows, width);
                best = Column { coding: Coding::Thousandths, width, start, base: low as u32 };
            }
        }
    }
    // a list of two values already takes a bit per row, so it cannot win over anything that small
    if cost > 2 + words_for(rows, 1) && lister.list(column) {
        let width = bits_for(lister.list.len() as u32 - 1);
        if lister.list.len() + words_for(rows, width) < cost {
            best = Column { coding: Coding::List, width, start, base: lister.list.len() as u32 };
        }
    }
    match best.coding {
        Coding::Same => {}
        Coding::Plain => data.extend_from_slice(column),
        Coding::Offset => pack(data, best.width, column.iter().map(|&v| v - low)),
        Coding::Thousandths => pack(data, best.width, counts.iter().map(|&c| c.wrapping_sub(best.base as i32) as u32)),
        Coding::List => {
            data.extend_from_slice(&lister.list);
            pack(data, best.width, lister.places.iter().copied());
        }
    }
    best
}

fn encode_block(kinds: &[Kind], rows: &[u32], lister: &mut Lister) -> Block {
    let mut data = Vec::new();
    let mut column = Vec::with_capacity(BLOCK);
    let mut counts = Vec::with_capacity(BLOCK);
    let columns = kinds
        .iter()
        .enumerate()
        .map(|(c, &kind)| {
            column.clear();
            column.extend(rows.iter().skip(c).step_by(kinds.len()));
            encode_column(kind, &column, lister, &mut counts, &mut data)
        })
        .collect();
    Block { columns, data: data.into_boxed_slice() }
}

impl Block {
    /// The value of all rows of a column, if they are the same.
    pub(crate) fn constant(&self, c: usize) -> Option<u32> {
        let Column { coding, base, .. } = self.columns[c];
        (coding == Coding::Same).then_some(base)
    }

    /// Gives `put` the rows `first..first + count` of column `c`.
    #[inline(always)]
    pub(crate) fn read(&self, c: usize, first: usize, count: usize, mut put: impl FnMut(usize, u32)) {
        let Column { coding, width, start, base } = self.columns[c];
        let data = &self.data[start as usize..];
        match coding {
            Coding::Same => (0..count).for_each(|k| put(k, base)),
            Coding::Plain => data[first..first + count].iter().enumerate().for_each(|(k, &v)| put(k, v)),
            Coding::Offset => unpack(data, width, first, count, |k, n| put(k, base + n)),
            Coding::Thousandths => unpack(data, width, first, count, |k, n| put(k, from_thousandths((base as i32).wrapping_add(n as i32)))),
            Coding::List => {
                let (list, numbers) = data.split_at(base as usize);
                unpack(numbers, width, first, count, |k, n| put(k, list[n as usize]));
            }
        }
    }
}

impl Store {
    pub fn new(kinds: &[Kind]) -> Self {
        assert!(!kinds.is_empty());
        Self { kinds: kinds.into(), blocks: Vec::new(), pending: Vec::new(), len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn columns(&self) -> usize {
        self.kinds.len()
    }

    /// All rows, `BLOCK` in each block but the last.
    pub(crate) fn blocks(&self) -> &[Block] {
        assert!(self.pending.is_empty(), "finish() first");
        &self.blocks
    }

    /// Bytes held, without the allocator's own.
    pub fn bytes(&self) -> usize {
        self.blocks.iter().map(|b| size_of_val(&*b.data) + size_of_val(&*b.columns)).sum::<usize>()
            + self.blocks.capacity() * size_of::<Block>()
            + self.pending.capacity() * 4
    }

    /// Adds whole rows.
    pub fn push(&mut self, mut rows: &[u32]) {
        assert_eq!(rows.len() % self.kinds.len(), 0);
        let full = BATCH * BLOCK * self.kinds.len();
        while !rows.is_empty() {
            let (now, later) = rows.split_at(rows.len().min(full - self.pending.len()));
            self.pending.extend_from_slice(now);
            self.len += now.len() / self.kinds.len();
            rows = later;
            if self.pending.len() == full {
                self.encode_pending();
            }
        }
    }

    /// Encodes what is still waiting and gives back the room kept for more. More rows can follow only if the
    /// number of rows is a multiple of `BLOCK`.
    pub fn finish(&mut self) {
        self.encode_pending();
        self.pending = Vec::new();
        self.blocks.shrink_to_fit();
    }

    fn encode_pending(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        assert_eq!(self.blocks.len() * BLOCK + self.pending.len() / self.kinds.len(), self.len, "rows after a short block");
        let kinds = &*self.kinds;
        let blocks: Vec<&[u32]> = self.pending.chunks(BLOCK * kinds.len()).collect();
        let threads = thread::available_parallelism().map_or(1, |n| n.get().min(8)).min(blocks.len().div_ceil(4));
        let encode = |part: &[&[u32]]| {
            let mut lister = Lister::new();
            part.iter().map(|rows| encode_block(kinds, rows, &mut lister)).collect::<Vec<_>>()
        };
        if threads < 2 {
            self.blocks.extend(encode(&blocks));
        } else {
            thread::scope(|scope| {
                let workers: Vec<_> = blocks.chunks(blocks.len().div_ceil(threads)).map(|part| scope.spawn(move || encode(part))).collect();
                for worker in workers {
                    self.blocks.extend(worker.join().expect("encoding a block"));
                }
            });
        }
        self.pending.clear();
    }

    /// Splits a range of rows at the blocks: calls `part(block, first row in it, rows, rows before)`.
    fn parts(&self, first: usize, count: usize, mut part: impl FnMut(&Block, usize, usize, usize)) {
        assert!(self.pending.is_empty(), "finish() first");
        assert!(first.checked_add(count).is_some_and(|end| end <= self.len));
        let mut done = 0;
        while done < count {
            let (block, at) = ((first + done) / BLOCK, (first + done) % BLOCK);
            let rows = (BLOCK - at).min(count - done);
            part(&self.blocks[block], at, rows, done);
            done += rows;
        }
    }

    /// Copies whole rows into `out`.
    pub fn read(&self, first: usize, out: &mut [u32]) {
        let columns = self.kinds.len();
        assert_eq!(out.len() % columns, 0);
        self.parts(first, out.len() / columns, |block, at, rows, done| {
            let out = &mut out[done * columns..(done + rows) * columns];
            for c in 0..columns {
                block.read(c, at, rows, |k, v| out[k * columns + c] = v);
            }
        });
    }

    /// Copies one column into `out`.
    pub fn read_column(&self, column: usize, first: usize, out: &mut [u32]) {
        assert!(column < self.kinds.len());
        self.parts(first, out.len(), |block, at, rows, done| {
            let out = &mut out[done..done + rows];
            block.read(column, at, rows, |k, v| out[k] = v);
        });
    }
}
