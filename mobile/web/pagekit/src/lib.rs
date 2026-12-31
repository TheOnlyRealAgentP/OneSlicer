//! The page around the slicing engine. `view` turns the state into HTML, `words` says things, `draw` draws; none of them needs a
//! browser, so they are tested like any other Rust. `page` (WebAssembly only) wires them to the document and to the engine's worker.
#[path = "../../../lookkit/src/color.rs"]
pub mod color;
#[path = "../../../lookkit/src/cost.rs"]
pub mod cost;
pub mod costs;
pub mod design;
pub mod draw;
pub mod arrange_box;
pub mod brim;
pub mod code;
pub mod combine;
pub mod export;
pub mod extra;
pub mod groove;
pub mod measure;
pub mod part_menu;
pub mod plate_box;
pub mod simplify;
pub mod svg;
pub mod text;
#[path = "../../../lookkit/src/doctor.rs"]
pub mod doctor;
#[path = "../../../lookkit/src/drawings.rs"]
pub mod drawings;
#[path = "../../../lookkit/src/easy.rs"]
pub mod easy;
#[path = "../../../lookkit/src/find.rs"]
pub mod find;
#[path = "../../../lookkit/src/mark.rs"]
pub mod mark;
#[path = "../../../lookkit/src/middle.rs"]
pub mod middle;
#[path = "../../../lookkit/src/order.rs"]
pub mod order;
#[cfg(target_arch = "wasm32")]
mod page;
pub mod calib;
pub mod changes;
pub mod heights;
pub mod inside;
pub mod keys;
pub mod learn;
pub mod mixing;
pub mod models;
pub mod network;
pub mod own_plate;
pub mod panel;
pub mod paper;
#[path = "../../../lookkit/src/purge.rs"]
pub mod purge;
#[path = "../../../lookkit/src/scheme.rs"]
pub mod scheme;
pub mod settings;
pub mod project;
pub mod purging;
pub mod state;
pub mod sizes;
pub mod step;
pub mod table;
pub mod tools;
#[path = "../../../lookkit/src/units.rs"]
pub mod units;
pub mod view;
pub mod wiki;
pub mod words;

pub const APP: &str = env!("APP_NAME");

include!(concat!(env!("OUT_DIR"), "/sites.rs"));
