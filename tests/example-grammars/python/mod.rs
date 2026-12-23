//! The Python example from `v7.3.0` of dart-petitparser-examples: a grammar for Python 3.12 that
//! builds an AST (dart's `lib/python.dart`), with match statements, PEP 695 type parameters,
//! f-strings, `except*` and indentation-based suites.

pub mod ast;
pub mod parser;

#[cfg(test)]
mod ast_tests;
#[cfg(test)]
mod parser_tests;
