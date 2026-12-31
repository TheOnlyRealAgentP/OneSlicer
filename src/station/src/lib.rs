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
pub mod direct;
#[cfg(feature = "server")]
mod ffi;
#[cfg(feature = "server")]
pub mod native;
/// The same rule as in the app, from the same file.
#[path = "../../printers/src/pick.rs"]
mod pick;
#[cfg(feature = "server")]
pub mod server;
pub mod talk;
#[cfg(feature = "web")]
pub mod web;
pub mod wire;
