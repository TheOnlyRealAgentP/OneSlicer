//! Joins the Rust crates of the program. Their C interfaces (`platekit.h`, `toolpaths.h`, `printers.h`, `station.h`, `modelsites.h`, `pluginkit.h`, `cadkit.h`) stay where they are.

#[cfg(feature = "plugins")]
extern crate pluginkit as _;
#[cfg(feature = "printers")]
extern crate printers as _;
#[cfg(feature = "printers")]
extern crate station as _;
#[cfg(feature = "design")]
extern crate cadkit as _;
extern crate examples as _;
extern crate modelsites as _;
extern crate platekit as _;
extern crate toolpaths as _;
