//! The BibTeX example from dart-petitparser-examples `v7.3.0`: `lib/src/bibtex/` and
//! `test/bibtex/`. A file is read into typed nodes (entries, `@string` macros, preambles and
//! comments), and each field's value can be normalized from LaTeX to plain text.

pub mod definition;
pub mod node;
pub mod normalize;

#[cfg(test)]
mod definition_tests;
#[cfg(test)]
mod field_tests;
#[cfg(test)]
mod node_tests;
#[cfg(test)]
mod normalize_tests;
#[cfg(test)]
mod parser_tests;

#[cfg(test)]
mod helpers {
    use std::fmt::Debug;
    use std::rc::Rc;

    use rust_petitparser::prelude::*;

    use super::definition::BibTeXDefinition;
    use super::node::BibTeXNode;

    thread_local! {
        static DEFINITION: BibTeXDefinition = BibTeXDefinition::new();
    }

    /// The nodes of `input`: Dart's `BibTeXDefinition().build().parse(input).value`. Checks that
    /// the fast path also reaches the end.
    pub fn parse_document(input: &str) -> Vec<BibTeXNode> {
        DEFINITION.with(|definition| {
            let end = definition.fast_parse_on(&Context::new(input, 0));
            assert_eq!(end, Some(input.chars().count()), "fast path for {input:?}");
            definition
                .parse(input)
                .unwrap_or_else(|e| panic!("expected success for {input:?}, got {e}"))
                .value
        })
    }

    /// Whether the whole document `input` fails, checking that both paths agree.
    pub fn document_fails(input: &str) -> bool {
        DEFINITION.with(|definition| {
            let failed = definition.parse(input).is_err();
            let fast_failed = definition.fast_parse_on(&Context::new(input, 0)).is_none();
            assert_eq!(failed, fast_failed, "both paths for {input:?}");
            failed
        })
    }

    /// The node at the start of `input`: Dart's `bibtexNodeParser.parse(input).value`.
    pub fn parse_node(input: &str) -> BibTeXNode {
        DEFINITION.with(|definition| {
            definition
                .node()
                .parse(input)
                .unwrap_or_else(|e| panic!("expected success for {input:?}, got {e}"))
                .value
        })
    }

    /// Every issue `parser` has, Info ones included, except for the rules titled in `excluded`:
    /// Dart's `linter(parser, excludedRules: .., excludedTypes: {})`.
    pub fn lint<T: Debug + 'static>(parser: impl Parser<T>, excluded: &[&str]) -> Vec<String> {
        let rules: Vec<&dyn LinterRule> = ALL_LINTER_RULES
            .iter()
            .copied()
            .filter(|rule| !excluded.contains(&rule.title()))
            .collect();
        linter(Rc::new(parser), &rules)
            .into_iter()
            .map(|issue| format!("{}: {}", issue.title, issue.description))
            .collect()
    }
}
