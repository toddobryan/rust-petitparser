//! The Prolog example from `v7.3.0` of dart-petitparser-examples (dart's `lib/prolog.dart`): a
//! grammar that reads rules and queries, and a unification-based evaluator. Based on
//! <https://curiosity-driven.org/prolog-interpreter>.

mod evaluator;
mod parser;

#[cfg(test)]
mod tests;
