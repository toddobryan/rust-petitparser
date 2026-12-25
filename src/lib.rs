// The macros name everything by its path in this crate, `::rust_petitparser::prelude`, and the library
// uses some of them itself.
extern crate self as rust_petitparser;

pub use rust_petitparser_macros::grammar;

pub(crate) mod core;
pub(crate) mod debug;
pub(crate) mod expression;
pub(crate) mod indent;
pub(crate) mod matcher;
pub(crate) mod parser;
pub mod prelude;
pub(crate) mod reflection;
