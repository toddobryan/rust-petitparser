//! The Markdown example from `v7.3.0` of dart-petitparser-examples: a grammar that builds an AST,
//! an HTML renderer and a syntax highlighter (dart's `lib/markdown.dart`). Dart's `web/` page isn't
//! ported.

pub mod ast;
pub mod highlighter;
pub mod parser;
pub mod renderer;

#[cfg(test)]
mod ast_tests;
#[cfg(test)]
mod highlighter_tests;
#[cfg(test)]
mod parser_tests;
#[cfg(test)]
mod renderer_tests;
