//! The moves of a sliced print, kept in little memory and given back bit for bit.
//!
//! A print has millions of moves with many values each, and most values barely change from one move to the next.
//! The moves are cut into blocks; in each block every column takes the smallest of a few exact encodings, and any
//! move can still be read without touching the ones before it.

mod ffi;
mod marks;
mod store;

pub use marks::{KINDS, Marks};
pub use store::{BLOCK, Kind, Store};
