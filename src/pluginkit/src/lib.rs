//! pluginkit: everything around the slicer's Python plugins that is not Python. Reading and checking their text, colors
//! and help for the editor, templates, packages from strangers, kept versions, limits for time and memory, and the note
//! about the plugin that was running when the app ended.
//!
//! The C++ side (app/core/src/PluginMaker.cpp) only passes commands through: see `commands.rs` and `ffi.rs`.

pub mod api;
pub mod check;
pub mod color;
pub mod commands;
pub mod diff;
pub mod edit;
pub mod explain;
pub mod ffi;
pub mod files;
pub mod guard;
pub mod header;
pub mod knobs;
pub mod names;
pub mod needs;
pub mod output;
pub mod package;
pub mod reach;
pub mod scope;
pub mod scripts;
pub mod session;
pub mod store;
pub mod suggest;
pub mod templates;
pub mod text;

use ruff_python_ast::{ModModule, PythonVersion};
use ruff_python_parser::{Mode, ParseOptions, Parsed, parse_unchecked};

/// The Python inside the app.
pub const PYTHON: PythonVersion = PythonVersion::PY314;

/// Reads a program. Never fails: what cannot be understood is in `errors()`, the rest is there.
pub fn parse(text: &str) -> Parsed<ModModule> {
    parse_unchecked(text, ParseOptions::from(Mode::Module).with_target_version(PYTHON)).try_into_module().expect("a module was asked for")
}
