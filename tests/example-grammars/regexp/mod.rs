//! The regular expression engine from `dart-petitparser-examples` at `v7.3.0`
//! (`lib/src/regexp/`): a parser from regular expression syntax to an AST, built with
//! `ExpressionBuilder`, and an NFA that runs it with Thompson's algorithm.

mod escape;
mod nfa;
mod node;
mod parser;
mod pattern;

#[cfg(test)]
mod tests;
