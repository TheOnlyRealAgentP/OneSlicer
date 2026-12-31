//! Geometry engine for 3D printing. Every solid is a closed triangle mesh that still knows its exact surfaces.
//! See KERNEL.md for the idea, the interface and what works.

#![forbid(unsafe_code)]

pub mod ask;
mod body;
mod bvh;
#[doc(hidden)]
pub mod cdt;
pub mod combine;
pub mod curve;
pub mod edit;
pub mod error;
pub mod exact;
pub mod geom;
mod job;
pub mod make;
mod measure;
mod mend;
pub mod open;
mod par;
#[doc(hidden)]
pub mod rng;
mod specks;
pub mod surface;
mod topology;
mod verify;
#[doc(hidden)]
pub mod watch;

pub use ask::{Check, Deviation, Draw, Gap, Near, Pick, Picture, Ray, SectionLoop, SlicerMesh, Strip};
pub use body::{FARTHEST, GRAIN, Origin, Patch, Solid};
pub use error::{EdgeId, Error, ErrorKind, FaceId, Place, Result};
pub use geom::{Box3, Frame, Transform, Vec2, Vec3, vec2, vec3};
pub use job::{Job, Limits, Progress, Stage};
pub use measure::Mass;
pub use surface::{Kind, Surface};
pub use topology::{Changes, Curve3, Edge, Face, FaceName, changes};
