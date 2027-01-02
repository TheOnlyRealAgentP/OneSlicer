//! The moves of a sliced print, kept in little memory and given back bit for bit.
//!
//! A print has millions of moves with many values each, and most values barely change from one move to the next.
//! The moves are cut into blocks; in each block every column takes the smallest of a few exact encodings, and any
//! move can still be read without touching the ones before it.

/// How many threads this library starts for a large job. In a web page a new thread is brought to life by the page's own thread, which may be
/// the one that waits here: then it would wait forever. And each one costs far more there than it brings.
pub(crate) fn cores() -> usize {
    if cfg!(target_os = "emscripten") { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) }
}

mod arcs;
pub mod change;
pub mod check;
mod ffi;
pub mod exposure;
mod graded;
mod inside;
pub mod light;
mod marks;
pub mod changes;
pub mod sections;
pub mod nesting;
mod stands;
mod store;
mod tall;
mod thin;
mod undersides;
mod ways;

pub use arcs::{Arcs, Rule as ArcRule, arcs};
pub use inside::{NOWHERE as INSIDE_NOWHERE, Place as InsidePlace, Plan as InsidePlan, density_for, least as inside_least, plan as plan_inside, shines_through};
pub use marks::{KINDS, Marks};
pub use stands::{Mesh as StandsMesh, Stands, add as stands_add_up, add_object as stands_add_object};
pub use store::{BLOCK, Kind, Store};
pub use tall::{Advice as TallAdvice, Rule as TallRule, advice as tall_advice, bed_moves as tall_bed_moves, Section as TallSection, Share as TallShare, ratios as tall_ratios, slower_text as tall_slower_text, speed as tall_speed};
pub use undersides::{Undersides, undersides};
pub use ways::{Way, pins, ways};
pub use thin::radius as thin_tip_radius;
pub use graded::{Family as GradedFamily, Grading, Line as GradedLine, Object as GradedObject, steps as graded_steps};
