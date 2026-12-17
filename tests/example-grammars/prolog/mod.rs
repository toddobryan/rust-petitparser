mod ast;
mod evaluator;
mod parser;

#[cfg(test)]
mod evaluator_tests;

/// The `database` and `term` groups from dart's `test/prolog_test.dart`.
#[cfg(test)]
mod tests {
    use super::ast::{Node, Term};
    use super::evaluator::Database;
    use super::parser::PrologGrammar;
    use googletest::prelude::*;
    use rust_petitparser::prelude::*;
    use std::rc::Rc;

    fn database(source: &str) -> String {
        Database::parse(source)
            .unwrap_or_else(|e| panic!("expected success for {source:?}, got {e:?}"))
            .to_string()
    }

    fn term(source: &str) -> Term {
        PrologGrammar::new()
            .term()
            .end()
            .parse(source)
            .unwrap_or_else(|e| panic!("expected success for {source:?}, got {e:?}"))
            .value
    }

    /// The ids of each rule's variables, in source order, with the head's before the body's.
    fn variable_ids(source: &str) -> Vec<Vec<usize>> {
        fn collect(term: &Term, ids: &mut Vec<usize>) {
            for argument in &term.arguments {
                match argument {
                    Node::Var(variable) => ids.push(variable.id),
                    Node::Term(term) => collect(term, ids),
                }
            }
        }

        PrologGrammar::new()
            .parse(source)
            .unwrap_or_else(|e| panic!("expected success for {source:?}, got {e:?}"))
            .value
            .iter()
            .map(|rule| {
                let mut ids = vec![];
                collect(&rule.head, &mut ids);
                collect(&rule.body, &mut ids);
                ids
            })
            .collect()
    }

    /// Titles of all linter issues except "Duplicate parser", which dart excludes too.
    fn lint(parser: Rc<dyn HasChildren>) -> Vec<String> {
        linter(parser, ALL_LINTER_RULES)
            .into_iter()
            .map(|issue| issue.title)
            .filter(|title| title != "Duplicate parser")
            .collect()
    }

    #[gtest]
    #[ignore = "false NullableRepeater report until the analyzer treats SkipParser as a sequence"]
    fn database_linter() {
        assert_that!(lint(Rc::new(PrologGrammar::new())), is_empty());
    }

    #[gtest]
    fn database_empty() {
        assert_that!(database("foo."), eq("foo :- true."));
    }

    #[gtest]
    fn database_single() {
        assert_that!(database("foo(a, b)."), eq("foo(a, b) :- true."));
    }

    #[gtest]
    fn database_multiple() {
        let source = "
            foo(X, Y) :- foo(Y, X).
            foo(X, Z) :- foo(X, Y), foo(Y, Z).
        ";
        assert_that!(
            database(source),
            eq("foo(X, Y) :- foo(Y, X).\n\
                foo(X, Z) :- foo(X, Y), foo(Y, Z).")
        );
    }

    #[gtest]
    fn database_two() {
        let source = "
            foo(a, b).
            foo(X, Y) :- foo(Y, X).
            foo(X, Z) :- foo(X, Y), foo(Y, Z).
        ";
        assert_that!(
            database(source),
            eq("foo(a, b) :- true.\n\
                foo(X, Y) :- foo(Y, X).\n\
                foo(X, Z) :- foo(X, Y), foo(Y, Z).")
        );
    }

    #[gtest]
    fn database_parse_error() {
        assert_failure!(PrologGrammar::new(), "1", "Expected end of input", 0);
    }

    /// Not in dart: groups keep their first-seen order, with a blank line between them.
    #[gtest]
    fn database_groups() {
        assert_that!(
            database("foo(a). bar(b). foo(c)."),
            eq("foo(a) :- true.\nfoo(c) :- true.\n\nbar(b) :- true.")
        );
    }

    /// Not in dart: its pinned version rejects the multi-line form.
    #[gtest]
    fn database_comments() {
        assert_that!(
            database("/* one */ foo. % two\nbar(a, /* three */ b). % four"),
            eq("foo :- true.\n\nbar(a, b) :- true.")
        );
    }

    #[gtest]
    fn term_linter() {
        let grammar = PrologGrammar::new();
        assert_that!(lint(Rc::new(grammar.term().end())), is_empty());
    }

    #[gtest]
    fn term_empty() {
        assert_that!(term("foo").to_string(), eq("foo"));
    }

    #[gtest]
    fn term_one() {
        assert_that!(term("foo(bar)").to_string(), eq("foo(bar)"));
    }

    #[gtest]
    fn term_two() {
        assert_that!(term("foo(bar, zork)").to_string(), eq("foo(bar, zork)"));
    }

    #[gtest]
    fn term_parse_error() {
        let grammar = PrologGrammar::new();
        assert_failure!(grammar.term().end(), "1", "Value expected", 0);
    }

    // The `numbering_*` tests aren't in dart, which tells variables apart by object identity.

    #[gtest]
    fn numbering_shares_ids_between_head_and_body() {
        let rules = variable_ids("foo(X, Y) :- foo(Y, X).");
        assert_that!(rules, len(eq(1)));
        let ids = &rules[0];
        assert_that!(ids, len(eq(4)));
        expect_that!(ids[0], not(eq(ids[1])));
        expect_that!(ids[2], eq(ids[1]));
        expect_that!(ids[3], eq(ids[0]));
    }

    #[gtest]
    fn numbering_shares_ids_across_goals() {
        // Y is only in the body, once in each goal.
        let rules = variable_ids("foo(X, Z) :- foo(X, Y), foo(Y, Z).");
        assert_that!(rules, len(eq(1)));
        let ids = &rules[0];
        assert_that!(ids, len(eq(6)));
        expect_that!(ids[2], eq(ids[0]));
        expect_that!(ids[4], eq(ids[3]));
        expect_that!(ids[5], eq(ids[1]));
        expect_that!(ids[3], not(eq(ids[0])));
        expect_that!(ids[3], not(eq(ids[1])));
        expect_that!(ids[0], not(eq(ids[1])));
    }

    #[gtest]
    fn numbering_reaches_nested_terms() {
        let rules = variable_ids("foo(X, bar(X, baz(X))).");
        assert_that!(rules, len(eq(1)));
        let ids = &rules[0];
        assert_that!(ids, len(eq(3)));
        // 0 means "not numbered yet".
        expect_that!(ids[0], not(eq(0)));
        expect_that!(ids[1], eq(ids[0]));
        expect_that!(ids[2], eq(ids[0]));
    }

    #[gtest]
    fn numbering_gives_each_rule_its_own_ids() {
        let rules = variable_ids("foo(X). foo(X).");
        assert_that!(rules, len(eq(2)));
        assert_that!(rules[0], len(eq(1)));
        assert_that!(rules[1], len(eq(1)));
        expect_that!(rules[0][0], not(eq(rules[1][0])));
    }

    #[gtest]
    fn numbering_never_reuses_an_underscore_id() {
        let rules = variable_ids("foo(_, _) :- bar(_).");
        assert_that!(rules, len(eq(1)));
        let ids = &rules[0];
        assert_that!(ids, len(eq(3)));
        expect_that!(ids[0], not(eq(ids[1])));
        expect_that!(ids[0], not(eq(ids[2])));
        expect_that!(ids[1], not(eq(ids[2])));
    }

    #[gtest]
    fn numbering_treats_only_a_bare_underscore_as_anonymous() {
        let rules = variable_ids("foo(_a, _a).");
        assert_that!(rules, len(eq(1)));
        let ids = &rules[0];
        assert_that!(ids, len(eq(2)));
        expect_that!(ids[0], eq(ids[1]));
    }
}
