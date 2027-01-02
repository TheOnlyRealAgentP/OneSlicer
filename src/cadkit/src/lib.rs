//! The design tool of the slicer, without its screens. The geometry comes from `solidkit`.
//!
//! A design is a list of steps. The screens show what this crate tells them and send back what the user did. So whole
//! designs, tools and lessons run in tests without a device.

pub mod area;
pub mod coming;
pub mod compare;
pub mod design;
pub mod dxf;
pub mod formula;
pub mod gear;
pub mod leaf;
pub mod maker;
pub mod many;
pub mod letters;
pub mod light;
pub mod ffi;
pub mod objects;
pub mod pack;
pub mod prims;
pub mod own;
pub mod recipe;
pub mod session;
pub mod sketch;
pub mod solve;
pub mod source;
pub mod shapes;
pub mod sheet;
pub mod teach;
pub mod svg;
pub mod text;
pub mod thread;
pub mod tools;
pub mod view;
pub mod views;
pub mod weigh;
