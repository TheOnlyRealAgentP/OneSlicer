#![forbid(unsafe_code)]
//! Which lines inside of a print can be seen all the same, from above or from below: an inner wall where the outside slopes gently, the filling of a
//! print without a lid. A line counts as seen when nothing at all is over it, or nothing at all under it, on some piece of its way.
//!
//! The print is looked at as a grid from above. From the last layer to the first the grid collects where there is material; what a layer has where the
//! grid is still empty is seen from above. Then the same from the first layer up.

use crate::light::{Columns, HIDDEN, INNER, THIN};
use crate::store::{BLOCK, Store};

/// Cells along the longer side at most, and the smallest cell in mm: about as wide as a line, so that lines side by side leave no gap.
const CELLS: f32 = 1400.;
const CELL_MM: f32 = 0.45;

struct Grid {
    low: [f32; 2],
    cell: f32,
    size: [usize; 2],
    words: Vec<u64>,
}
impl Grid {
    fn new(low: [f32; 2], high: [f32; 2]) -> Self {
        let side = (high[0] - low[0]).max(high[1] - low[1]).max(1.);
        let cell = (side / CELLS).max(CELL_MM);
        let size = [0, 1].map(|k| ((high[k] - low[k]) / cell) as usize + 1);
        Grid { low, cell, size, words: vec![0; (size[0] * size[1]).div_ceil(64)] }
    }
    fn at(&self, p: [f32; 2]) -> usize {
        let [x, y] = [0, 1].map(|k| (((p[k] - self.low[k]) / self.cell) as usize).min(self.size[k] - 1));
        y * self.size[0] + x
    }
    /// Is there nothing yet in this cell or right beside it? A line counts for the cell of its middle only, but it is as wide as a cell.
    fn free(&self, cell: usize) -> bool {
        let (w, x) = (self.size[0], cell % self.size[0]);
        let empty = |c: usize| self.words[c / 64] >> (c % 64) & 1 == 0;
        empty(cell) || x > 0 && empty(cell - 1) || x + 1 < w && empty(cell + 1) || cell >= w && empty(cell - w) || cell + w < w * self.size[1] && empty(cell + w)
    }
    /// Calls `f` for the cells along a line, until it says that it is enough.
    fn along(&self, a: [f32; 2], b: [f32; 2], mut f: impl FnMut(usize) -> bool) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let steps = ((dx.abs().max(dy.abs()) / self.cell).ceil() as usize).max(1);
        let mut last = usize::MAX;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let cell = self.at([a[0] + t * dx, a[1] + t * dy]);
            if cell != last && f(cell) {
                return;
            }
            last = cell;
        }
    }
}

/// The lines of a piece of the print, from row to row.
struct Lines<'a> {
    store: &'a Store,
    columns: Columns,
    kinds: &'a [u8],
    x: Vec<u32>,
    y: Vec<u32>,
    look: Vec<u32>,
}
impl<'a> Lines<'a> {
    /// Calls `f(row, from, to, inside)` for every line of material that begins in `first..last`.
    fn each(&mut self, first: usize, last: usize, mut f: impl FnMut(usize, [f32; 2], [f32; 2], bool)) {
        let mut row = first;
        while row < last {
            let count = (last - row).min(BLOCK);
            // with the row after the last one, where its line ends
            let read = (count + 1).min(self.store.len() - row);
            for (column, to) in [(self.columns.position[0], &mut self.x), (self.columns.position[1], &mut self.y), (self.columns.look, &mut self.look)] {
                to.resize(BLOCK + 1, 0);
                self.store.read_column(column, row, &mut to[..read]);
            }
            for i in 0..count.min(read.saturating_sub(1)) {
                let kind = self.kinds[(self.look[i] & 0xffff) as usize];
                if kind == HIDDEN || kind == THIN || self.look[i] & 0xff00 != self.look[i + 1] & 0xff00 {
                    continue;
                }
                let p = |i: usize| [f32::from_bits(self.x[i]), f32::from_bits(self.y[i])];
                let (a, b) = (p(i), p(i + 1));
                if a != b && a.iter().chain(&b).all(|v| v.is_finite()) {
                    f(row + i, a, b, kind == INNER);
                }
            }
            row += count;
        }
    }
}

/// One bit for each row: a line of the inside begins there that can be seen.
pub fn seen_from_outside(store: &Store, columns: Columns, kinds: &[u8]) -> Vec<u64> {
    let rows = store.len();
    let mut seen = vec![0u64; rows.div_ceil(64)];
    // the layers, one after the other as they are printed, and how far the print reaches
    let mut layers: Vec<usize> = vec![];
    let mut values = vec![0u32; BLOCK];
    let mut layer = None;
    for first in (0..rows).step_by(BLOCK) {
        let n = BLOCK.min(rows - first);
        store.read_column(columns.layer, first, &mut values[..n]);
        for (i, &v) in values[..n].iter().enumerate() {
            if layer != Some(v) {
                layer = Some(v);
                layers.push(first + i);
            }
        }
    }
    layers.push(rows);
    let mut lines = Lines { store, columns, kinds, x: vec![], y: vec![], look: vec![] };
    let (mut low, mut high, mut inside) = ([f32::MAX; 2], [f32::MIN; 2], false);
    lines.each(0, rows, |_, a, b, inner| {
        for k in 0..2 {
            low[k] = low[k].min(a[k]).min(b[k]);
            high[k] = high[k].max(a[k]).max(b[k]);
        }
        inside |= inner;
    });
    if !inside {
        return seen;
    }
    let mut look = |order: &mut dyn Iterator<Item = (usize, usize)>| {
        let mut grid = Grid::new(low, high);
        for (first, last) in order {
            lines.each(first, last, |row, a, b, inner| {
                if inner && seen[row / 64] >> (row % 64) & 1 == 0 {
                    let mut free = false;
                    grid.along(a, b, |cell| { free = grid.free(cell); free });
                    if free {
                        seen[row / 64] |= 1 << (row % 64);
                    }
                }
            });
            // what this layer covers
            let mut words = std::mem::take(&mut grid.words);
            lines.each(first, last, |_, a, b, _| grid.along(a, b, |cell| { words[cell / 64] |= 1 << (cell % 64); false }));
            grid.words = words;
        }
    };
    look(&mut layers.windows(2).rev().map(|w| (w[0], w[1])));
    look(&mut layers.windows(2).map(|w| (w[0], w[1])));
    seen
}
