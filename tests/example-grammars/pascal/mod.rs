//! The Pascal example from `v7.3.0` of dart-petitparser-examples: a grammar for Apple Pascal that
//! builds an AST (dart's `lib/pascal.dart`), with a visitor over it.

pub mod ast;
pub mod parser;

#[cfg(test)]
mod ast_tests;
#[cfg(test)]
mod parser_tests;
