//! Questions about a finished solid.

mod bytes;
pub(crate) mod check;
mod distance;
mod pick;
mod picture;
mod refine;
mod section;
mod slicer;

pub use check::Check;
pub use distance::{Deviation, Gap};
pub use pick::{Near, Pick, Ray};
pub use picture::{Draw, Picture, Strip};
pub use section::SectionLoop;
pub use slicer::SlicerMesh;
