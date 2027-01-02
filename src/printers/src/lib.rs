//! Connections to 3D printers in the local network: who they are, what they are doing, sending them files, starting,
//! pausing and stopping prints, temperatures, filament slots and camera pictures, the same way for all of them.
//!
//! Rules that hold everywhere: nothing is sent into the network before a person asked for it; every wait has a time
//! limit and can be ended; the size of everything received is limited; unknown, missing or odd fields never break a
//! connection; codes, keys and passwords never show up in logs or errors; errors say in plain words what to do.
//!
//! [`hub::Hub`] is the interface for the app (commands and events in JSON, see `include/printers.h`), [`session`] keeps
//! one printer connected, [`family`] has one module per sort of printer, [`net`] the protocols underneath.

// the reports of printers are long
#![recursion_limit = "256"]

pub mod cable;
pub mod camera;
pub mod desk;
pub mod error;
pub mod facts;
pub mod family;
mod dry;
mod feed;
pub mod ffi;
pub mod fill;
pub mod find;
pub mod hands;
pub mod hub;
pub mod joining;
pub mod journal;
pub mod json;
pub mod marks;
pub mod marlin;
pub mod mesh;
pub mod model;
pub mod net;
pub mod objects;
mod own_off;
pub mod parts;
pub mod pick;
pub mod queue;
mod records;
pub mod secret;
pub mod send;
pub mod session;
pub mod settings;
pub mod settings_file;
pub mod slots;
pub mod spoolman;
#[cfg(feature = "standins")]
pub mod standin;
pub mod tag;
pub mod units;
pub mod warm;
pub mod zip;

pub use error::{Error, Kind, Result};

/// The name for printers that ask who is there, until the app gives its own.
pub const CLIENT: &str = concat!("printers/", env!("CARGO_PKG_VERSION"));
