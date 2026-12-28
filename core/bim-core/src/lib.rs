//! The modelling core of the web BIM editor.
//!
//! Everything here is a pure function of the project: no I/O, no clock, no
//! randomness of its own. The editor's interface calls it through the
//! WebAssembly bindings in `bim-core-wasm`; the same code runs natively for
//! tests and for any future command-line or server use.

pub mod clash;
pub mod drawing;
pub mod dxf;
pub mod dxf_out;
pub mod editor;
pub mod expr;
pub mod families;
pub mod geometry;
pub mod ifc;
pub mod library;
pub mod mesh;
pub mod model;
pub mod openings;
pub mod parse;
pub mod patch;
pub mod plan;
pub mod points;
pub mod query;
pub mod quick;
pub mod rooms;
pub mod schedule;
pub mod solids;

pub use editor::Editor;
pub use model::Project;
