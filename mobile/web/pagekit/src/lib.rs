//! The page around the slicing engine. `view` turns the state into HTML, `words` says things, `draw` draws; none of them needs a
//! browser, so they are tested like any other Rust. `page` (WebAssembly only) wires them to the document and to the engine's worker.
#[path = "../../../lookkit/src/color.rs"]
pub mod color;
pub mod draw;
#[path = "../../../lookkit/src/easy.rs"]
pub mod easy;
#[path = "../../../lookkit/src/find.rs"]
pub mod find;
#[cfg(target_arch = "wasm32")]
mod page;
#[path = "../../../lookkit/src/scheme.rs"]
pub mod scheme;
pub mod project;
pub mod state;
pub mod view;
pub mod words;

pub const APP: &str = env!("APP_NAME");
