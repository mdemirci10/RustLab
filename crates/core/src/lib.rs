//! RustLab core: a MATLAB-compatible interpreter with no external dependencies.
pub mod ast;
pub mod builtins;
pub mod classes;
pub mod controls;
pub mod format;
pub mod index;
pub mod interp;
pub mod lexer;
pub mod linalg;
pub mod ops;
pub mod parser;
pub mod plot;
pub mod regex;
pub mod sim;
pub mod sparse;
pub mod sym;
pub mod value;

pub use interp::{Host, Interp};
pub use value::{MError, Value};
