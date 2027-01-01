//! Unpacks brotli piece by piece. GitHub Pages only sends gzip, and browsers unpack brotli only when the web space says so itself: the engine is a third
//! smaller this way. The service worker (`page/sw.js`) uses it.
use brotli_decompressor::DecompressorWriter;
use std::{
    cell::{Cell, RefCell},
    io::Write,
};

/// The sum of ZIP files, a byte at a time through a table: brotli itself has none, and a torn file could come out as something else without a word.
const TABLE: [u32; 256] = {
    let (mut t, mut i) = ([0u32; 256], 0);
    while i < 256 {
        let (mut c, mut k) = (i as u32, 0);
        while k < 8 { c = (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1)); k += 1; }
        t[i] = c;
        i += 1;
    }
    t
};
/// One stream: what is given is unpacked, and its sum is known at the end.
pub struct Unpacker(DecompressorWriter<Vec<u8>>, u32);
impl Default for Unpacker {
    fn default() -> Self { Unpacker(DecompressorWriter::new(Vec::new(), 1 << 16), !0) }
}
impl Unpacker {
    /// What comes out of the next piece; nothing when it is no brotli.
    pub fn push(&mut self, piece: &[u8]) -> Option<Vec<u8>> {
        self.0.write_all(piece).ok()?;
        Some(self.take())
    }
    fn take(&mut self) -> Vec<u8> {
        let out = std::mem::take(self.0.get_mut());
        self.1 = out.iter().fold(self.1, |c, b| TABLE[((c ^ u32::from(*b)) & 255) as usize] ^ (c >> 8));
        out
    }
    /// The rest, and the sum of all; nothing when the end is missing.
    pub fn end(mut self) -> Option<(Vec<u8>, u32)> {
        self.0.close().ok()?;
        let out = self.take();
        Some((out, !self.1))
    }
}

thread_local! {
    static STREAMS: RefCell<Vec<Option<Unpacker>>> = const { RefCell::new(vec![]) };
    static IN: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(vec![]) };
    static SUM: Cell<u32> = const { Cell::new(0) };
}
/// A new stream; its number.
#[unsafe(no_mangle)]
pub extern "C" fn begin() -> usize {
    STREAMS.with_borrow_mut(|l| { l.push(Some(Unpacker::default())); l.len() - 1 })
}
/// Room for the next piece.
#[unsafe(no_mangle)]
pub extern "C" fn room(len: usize) -> *mut u8 {
    IN.with_borrow_mut(|i| { i.clear(); i.resize(len, 0); i.as_mut_ptr() })
}
/// Takes what was put there; an empty piece is the end. How many bytes came out, or -1 when something is wrong.
#[unsafe(no_mangle)]
pub extern "C" fn push(stream: usize) -> isize {
    let piece = IN.take();
    let out = STREAMS.with_borrow_mut(|l| {
        let s = l.get_mut(stream)?;
        if piece.is_empty() { s.take()?.end().map(|(o, sum)| { SUM.set(sum); o }) } else { s.as_mut()?.push(&piece) }
    });
    out.map_or(-1, |o| OUT.with_borrow_mut(|x| { *x = o; x.len() as isize }))
}
/// The sum (CRC-32) of the stream that ended last.
#[unsafe(no_mangle)]
pub extern "C" fn sum() -> u32 { SUM.get() }
/// Where they are.
#[unsafe(no_mangle)]
pub extern "C" fn out() -> *const u8 {
    OUT.with_borrow(|o| o.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    // "hello hello hello hello hello\n" a hundred times, made by the reference program
    const PACKED: &[u8] = include_bytes!("../tests/hello.br");
    // python: zlib.crc32
    const SUM_OF_IT: u32 = 3785592821;
    fn plain() -> Vec<u8> { b"hello hello hello hello hello\n".repeat(100) }

    #[test]
    fn in_pieces_of_every_size() {
        for n in [1, 2, 3, 7, PACKED.len()] {
            let (mut u, mut all) = (Unpacker::default(), vec![]);
            for p in PACKED.chunks(n) { all.extend(u.push(p).unwrap()); }
            let (rest, sum) = u.end().unwrap();
            all.extend(rest);
            assert_eq!((all, sum), (plain(), SUM_OF_IT), "{n}");
        }
    }

    #[test]
    fn what_is_torn_or_something_else_is_said() {
        let mut u = Unpacker::default();
        u.push(&PACKED[..PACKED.len() - 3]).unwrap();
        assert!(u.end().is_none());
        let mut u = Unpacker::default();
        assert!(u.push(&[0xff; 64]).is_none() || u.end().is_none());
    }

    #[test]
    fn as_the_page_calls_it() {
        let (a, b) = (begin(), begin());
        assert_ne!(a, b);
        IN.set(PACKED.to_vec());
        let n = push(b);
        IN.set(vec![]);
        let more = push(b);
        assert_eq!((n + more, sum()), (plain().len() as isize, SUM_OF_IT));
        IN.set(vec![1]);
        assert_eq!(push(b), -1, "it has ended");
        IN.set(vec![]);
        assert_eq!(push(99), -1);
    }
}
