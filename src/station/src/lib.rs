//! The print station: a web page cannot reach most printers, so a device in the same network takes the finished print
//! file from the page and prints it.
//!
//! - [`crypt`]: pairing with a short code (SPAKE2) and the encrypted session of every later connection (Noise)
//! - [`wire`]: what is said
//! - [`talk`]: the page's side of the conversation, without any network. Tests, the command line and the page use the same
//! - `server`: the service (feature `server`), `web`: the client for a web page (feature `web`)
//!
//! Nothing here knows a printer's access code or address by heart, and nothing of the kind is ever sent to the page.

pub mod crypt;
/// The groups of the page "Device" in words, also from the same file.
#[path = "../../printers/src/desk.rs"]
pub mod desk;
pub mod direct;
#[path = "../../printers/src/dry.rs"]
mod dry;
#[cfg(feature = "server")]
mod ffi;
/// What is said about a filament and its slot, also from the same file.
#[path = "../../printers/src/joining.rs"]
pub mod joining;
/// The conversation with Marlin over a cable, also from the same file: the page speaks it through Web Serial.
#[path = "../../printers/src/marlin.rs"]
pub mod marlin;
/// How high a plate is, and the picture of it, also from the same file.
#[path = "../../printers/src/mesh.rs"]
pub mod mesh;
#[cfg(feature = "server")]
pub mod native;
/// The parts of a print by Klipper's names, also from the same file.
#[path = "../../printers/src/objects.rs"]
pub mod objects;
/// The same rule as in the app, from the same file.
#[path = "../../printers/src/pick.rs"]
mod pick;
#[cfg(feature = "server")]
pub mod server;
/// The settings in the print files of other slicers, also from the same file: the page has no other way to the engine's crates.
#[path = "../../printers/src/settings.rs"]
pub mod settings;
/// How a Spoolman is asked, also from the same file.
#[path = "../../printers/src/spoolman.rs"]
pub mod spoolman;
pub mod talk;
/// The table of filament units, also from the same file.
#[path = "../../printers/src/units.rs"]
pub mod units;
#[cfg(feature = "web")]
pub mod web;
pub mod wire;
