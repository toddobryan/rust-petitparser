//! The Dart example from `v7.3.0` of dart-petitparser-examples: a grammar for Dart 3 that builds
//! an AST (dart's `lib/dart.dart`), with records, patterns, switch expressions, class modifiers,
//! extension types and collection `if`/`for`.

pub mod ast;
pub mod parser;

#[cfg(test)]
mod ast_tests;
#[cfg(test)]
mod parser_tests;
