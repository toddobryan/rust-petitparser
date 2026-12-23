//! Dart's `test/prolog_test.dart`, and our own tests of what Dart doesn't check: database groups,
//! comments, and how variables share ids.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use googletest::prelude::*;
use rust_petitparser::prelude::*;

use super::evaluator::{Database, Node, Rule, Term, Variable};
use super::parser::PrologParserDefinition;

fn database(source: &str) -> String {
    Database::parse(source)
        .unwrap_or_else(|e| panic!("expected success for {source:?}, got {e}"))
        .to_string()
}

fn term(source: &str) -> Term {
    Term::parse(source).unwrap_or_else(|e| panic!("expected success for {source:?}, got {e}"))
}

fn terms(sources: &[&str]) -> Vec<Term> {
    sources.iter().map(|source| term(source)).collect()
}

fn hash_of<T: Hash>(value: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Titles of all linter issues except "Duplicate parser", which Dart's test leaves out too.
fn lint(parser: Rc<dyn HasChildren>) -> Vec<String> {
    linter(parser, ALL_LINTER_RULES)
        .into_iter()
        .map(|issue| issue.title)
        .filter(|title| title != "Duplicate parser")
        .collect()
}

mod database {
    use super::*;

    #[gtest]
    fn linter() {
        expect_that!(lint(Rc::new(PrologParserDefinition::new())), is_empty());
    }

    #[gtest]
    fn empty() {
        expect_that!(database("foo."), eq("foo :- true."));
    }

    #[gtest]
    fn single() {
        expect_that!(database("foo(a, b)."), eq("foo(a, b) :- true."));
    }

    #[gtest]
    fn multiple() {
        let source = "
            foo(X, Y) :- foo(Y, X).
            foo(X, Z) :- foo(X, Y), foo(Y, Z).
        ";
        expect_that!(
            database(source),
            eq("foo(X, Y) :- foo(Y, X).\n\
                foo(X, Z) :- foo(X, Y), foo(Y, Z).")
        );
    }

    #[gtest]
    fn two() {
        let source = "
            foo(a, b).
            foo(X, Y) :- foo(Y, X).
            foo(X, Z) :- foo(X, Y), foo(Y, Z).
        ";
        expect_that!(
            database(source),
            eq("foo(a, b) :- true.\n\
                foo(X, Y) :- foo(Y, X).\n\
                foo(X, Z) :- foo(X, Y), foo(Y, Z).")
        );
    }

    #[gtest]
    fn parse_error() {
        let failure = Database::parse("1").expect_err("expected a failure");
        expect_that!(failure.message, eq("end of input expected"));
        expect_that!(failure.position(), eq(0));
    }

    // Dart's "rules map and lists are unmodifiable" checks that changing `db.rules` throws. Ours
    // keeps its rules private and has no way to change them.

    /// Not in Dart: groups keep their first-seen order, with a blank line between them.
    #[gtest]
    fn groups() {
        expect_that!(
            database("foo(a). bar(b). foo(c)."),
            eq("foo(a) :- true.\nfoo(c) :- true.\n\nbar(b) :- true.")
        );
    }

    /// Not in Dart: both kinds of comment.
    #[gtest]
    fn comments() {
        expect_that!(
            database("/* one */ foo. % two\nbar(a, /* three */ b). % four"),
            eq("foo :- true.\n\nbar(a, b) :- true.")
        );
    }
}

mod term {
    use super::*;

    #[gtest]
    fn linter() {
        let definition = PrologParserDefinition::new();
        expect_that!(lint(Rc::new(definition.term().end())), is_empty());
    }

    #[gtest]
    fn empty() {
        expect_that!(term("foo").to_string(), eq("foo"));
    }

    #[gtest]
    fn one() {
        expect_that!(term("foo(bar)").to_string(), eq("foo(bar)"));
    }

    #[gtest]
    fn two() {
        expect_that!(term("foo(bar, zork)").to_string(), eq("foo(bar, zork)"));
    }

    #[gtest]
    fn parse_error() {
        let failure = Term::parse("1").expect_err("expected a failure");
        expect_that!(failure.message, eq("Value expected"));
        expect_that!(failure.position(), eq(0));
    }

    /// Not in Dart's tests, checked against Dart: a missing punctuation token's message is Dart's
    /// `token`'s, without quotes.
    #[gtest]
    fn token_messages() {
        let definition = PrologParserDefinition::new();
        assert_failure!(definition.parameters().end(), "(a", ") expected", 2);
        assert_failure!(definition.rule().end(), "foo :- bar", ". expected", 10);
    }

    #[gtest]
    fn name_and_arguments() {
        let term = term("foo(bar, X)");
        expect_that!(term.name(), eq("foo"));
        expect_that!(term.arguments(), len(eq(2)));
    }
}

mod forrester_family {
    use super::*;

    const FORRESTER_FAMILY: &str = "
        father_child(massimo, ridge).
        father_child(eric, thorne).
        father_child(thorne, alexandria).
    
        mother_child(stephanie, thorne).
        mother_child(stephanie, kristen).
        mother_child(stephanie, felicia).
    
        parent_child(X, Y) :- father_child(X, Y).
        parent_child(X, Y) :- mother_child(X, Y).
    
        sibling(X, Y) :- parent_child(Z, X), parent_child(Z, Y).
    
        ancestor(X, Y) :- parent_child(X, Y).
        ancestor(X, Y) :- parent_child(X, Z), ancestor(Z, Y).
    ";

    fn query(goal: &str) -> Vec<Term> {
        Database::parse(FORRESTER_FAMILY)
            .unwrap()
            .query(&term(goal))
    }

    #[gtest]
    fn eric_son_of_thorne() {
        expect_that!(
            query("father_child(eric, thorne)"),
            eq(&terms(&["father_child(eric, thorne)"]))
        );
    }

    #[gtest]
    fn children_of_stephanie() {
        expect_that!(
            query("mother_child(stephanie, X)"),
            eq(&terms(&[
                "mother_child(stephanie, thorne)",
                "mother_child(stephanie, kristen)",
                "mother_child(stephanie, felicia)",
            ]))
        );
    }

    #[gtest]
    fn fathers_and_children() {
        expect_that!(
            query("father_child(X, Y)"),
            eq(&terms(&[
                "father_child(massimo, ridge)",
                "father_child(eric, thorne)",
                "father_child(thorne, alexandria)",
            ]))
        );
    }

    #[gtest]
    fn parents_of_thorne() {
        expect_that!(
            query("parent_child(X, thorne)"),
            eq(&terms(&[
                "parent_child(eric, thorne)",
                "parent_child(stephanie, thorne)"
            ]))
        );
    }

    #[gtest]
    fn parents_and_children() {
        expect_that!(
            query("parent_child(X, Y)"),
            eq(&terms(&[
                "parent_child(massimo, ridge)",
                "parent_child(eric, thorne)",
                "parent_child(thorne, alexandria)",
                "parent_child(stephanie, thorne)",
                "parent_child(stephanie, kristen)",
                "parent_child(stephanie, felicia)",
            ]))
        );
    }

    #[gtest]
    fn siblings_of_felicia() {
        expect_that!(
            query("sibling(X, felicia)"),
            eq(&terms(&[
                "sibling(thorne, felicia)",
                "sibling(kristen, felicia)",
                "sibling(felicia, felicia)",
            ]))
        );
    }

    #[gtest]
    fn ancestors_of_alexandria() {
        expect_that!(
            query("ancestor(X, alexandria)"),
            eq(&terms(&[
                "ancestor(thorne, alexandria)",
                "ancestor(eric, alexandria)",
                "ancestor(stephanie, alexandria)",
            ]))
        );
    }
}

/// <https://mathforum.org/library/drmath/view/60971.html>
const EINSTEINS_PROBLEM: &str = "
    exists(A, list(A, _, _, _, _)).
    exists(A, list(_, A, _, _, _)).
    exists(A, list(_, _, A, _, _)).
    exists(A, list(_, _, _, A, _)).
    exists(A, list(_, _, _, _, A)).

    rightOf(R, L, list(L, R, _, _, _)).
    rightOf(R, L, list(_, L, R, _, _)).
    rightOf(R, L, list(_, _, L, R, _)).
    rightOf(R, L, list(_, _, _, L, R)).

    middle(A, list(_, _, A, _, _)).

    first(A, list(A, _, _, _, _)).

    nextTo(A, B, list(B, A, _, _, _)).
    nextTo(A, B, list(_, B, A, _, _)).
    nextTo(A, B, list(_, _, B, A, _)).
    nextTo(A, B, list(_, _, _, B, A)).
    nextTo(A, B, list(A, B, _, _, _)).
    nextTo(A, B, list(_, A, B, _, _)).
    nextTo(A, B, list(_, _, A, B, _)).
    nextTo(A, B, list(_, _, _, A, B)).

    puzzle(Houses) :-
      exists(house(red, british, _, _, _), Houses),
      exists(house(_, swedish, _, _, dog), Houses),
      exists(house(green, _, coffee, _, _), Houses),
      exists(house(_, danish, tea, _, _), Houses),
      rightOf(house(white, _, _, _, _), house(green, _, _, _, _), Houses),
      exists(house(_, _, _, pall_mall, bird), Houses),
      exists(house(yellow, _, _, dunhill, _), Houses),
      middle(house(_, _, milk, _, _), Houses),
      first(house(_, norwegian, _, _, _), Houses),
      nextTo(house(_, _, _, blend, _), house(_, _, _, _, cat), Houses),
      nextTo(house(_, _, _, dunhill, _),house(_, _, _, _, horse), Houses),
      exists(house(_, _, beer, bluemaster, _), Houses),
      exists(house(_, german, _, prince, _), Houses),
      nextTo(house(_, norwegian, _, _, _), house(blue, _, _, _, _), Houses),
      nextTo(house(_, _, _, blend, _), house(_, _, water_, _, _), Houses).

    solution(FishOwner) :-
      puzzle(Houses),
      exists(house(_, FishOwner, _, _, fish), Houses).
";

#[gtest]
fn who_owns_the_fish() {
    let database = Database::parse(EINSTEINS_PROBLEM).unwrap();
    expect_that!(
        database.query(&term("solution(FishOwner)")),
        eq(&terms(&["solution(german)"]))
    );
}

mod ast_nodes_and_evaluation_methods {
    use super::*;

    fn var(name: &str) -> Node {
        Node::Var(Variable::new(name))
    }

    fn value(name: &str) -> Node {
        Node::Term(Term::value(name))
    }

    #[gtest]
    fn variable_equality_and_hash() {
        let v1 = Variable::new("X");
        let v2 = Variable::new("X");
        let v3 = Variable::new("Y");
        expect_that!(v1, eq(&v2));
        expect_that!(hash_of(&v1), eq(hash_of(&v2)));
        expect_that!(v1, not(eq(&v3)));
        expect_that!(hash_of(&v1), not(eq(hash_of(&v3))));
        expect_that!(v1.to_string(), eq("X"));
    }

    #[gtest]
    fn term_equality_and_hash() {
        let t1 = Term::new("parent", vec![var("X"), value("bob")]);
        let t2 = Term::new("parent", vec![var("X"), value("bob")]);
        let t3 = Term::new("parent", vec![var("Y"), value("bob")]);
        expect_that!(t1, eq(&t2));
        expect_that!(hash_of(&t1), eq(hash_of(&t2)));
        expect_that!(t1, not(eq(&t3)));
        expect_that!(t1.to_string(), eq("parent(X, bob)"));
    }

    #[gtest]
    fn value_equality_hash_and_query() {
        let database = Database::parse("foo(a).").unwrap();
        let val1 = Term::value("apple");
        let val2 = Term::value("apple");
        let val3 = Term::value("banana");
        expect_that!(val1, eq(&val2));
        expect_that!(hash_of(&val1), eq(hash_of(&val2)));
        expect_that!(val1, not(eq(&val3)));
        expect_that!(val1.query(&database), elements_are![eq(&val1)]);
        expect_that!(val1.to_string(), eq("apple"));
    }

    #[gtest]
    fn conjunction_equality_and_hash() {
        let c1 = Term::conjunction(vec![Term::value("a"), Term::value("b")]);
        let c2 = Term::conjunction(vec![Term::value("a"), Term::value("b")]);
        let c3 = Term::conjunction(vec![Term::value("a"), Term::value("c")]);
        let c4 = Term::conjunction(vec![Term::value("a")]);
        expect_that!(c1, eq(&c2));
        expect_that!(hash_of(&c1), eq(hash_of(&c2)));
        expect_that!(c1, not(eq(&c3)));
        expect_that!(c1, not(eq(&c4)));
        expect_that!(c1, not(eq(&Term::value("a"))));
        expect_that!(c1.to_string(), eq("a, b"));
    }

    // Dart's "token helper rejects invalid parser type" checks that its untyped `token(123)`
    // throws. Ours are typed, so there's nothing to check.

    #[gtest]
    fn term_parser_does_not_alias_variables_from_prior_rules_parser_scope() {
        let database = Database::parse(
            "
parent(ann, bob).
ancestor(X, Y) :- parent(X, Y).
",
        )
        .unwrap();
        let answers: Vec<String> = database
            .query(&term("ancestor(Y, X)"))
            .iter()
            .map(Term::to_string)
            .collect();
        expect_that!(answers, elements_are![eq("ancestor(ann, bob)")]);
    }

    /// Not in Dart's tests, checked against Dart: a body written `true` is a goal like any other,
    /// answered from the database, not Dart's `True`.
    #[gtest]
    fn a_written_true_is_an_ordinary_goal() {
        let database = Database::parse("foo :- true. bar.").unwrap();
        expect_that!(database.query(&term("foo")), is_empty());
        expect_that!(
            database.query(&term("bar")),
            elements_are![eq(&term("bar"))]
        );
        let database = Database::parse("foo :- true. true.").unwrap();
        expect_that!(
            database.query(&term("foo")),
            elements_are![eq(&term("foo"))]
        );
    }

    #[gtest]
    fn rule_display() {
        let rule = Rule::new(Term::new("foo", vec![var("X")]), Term::truth());
        expect_that!(rule.to_string(), eq("foo(X) :- true."));
    }
}

// The `numbering_*` tests aren't in Dart, which tells variables apart by object identity.
mod numbering {
    use super::*;

    /// The ids of each rule's variables, in source order, with the head's before the body's.
    fn variable_ids(source: &str) -> Vec<Vec<usize>> {
        fn collect(term: &Term, ids: &mut Vec<usize>) {
            for argument in term.arguments() {
                match argument {
                    Node::Var(variable) => ids.push(variable.id),
                    Node::Term(term) => collect(term, ids),
                }
            }
        }

        PrologParserDefinition::new()
            .parse(source)
            .unwrap_or_else(|e| panic!("expected success for {source:?}, got {e}"))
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

    #[gtest]
    fn shares_ids_between_head_and_body() {
        let rules = variable_ids("foo(X, Y) :- foo(Y, X).");
        assert_that!(rules, len(eq(1)));
        let ids = &rules[0];
        assert_that!(ids, len(eq(4)));
        expect_that!(ids[0], not(eq(ids[1])));
        expect_that!(ids[2], eq(ids[1]));
        expect_that!(ids[3], eq(ids[0]));
    }

    #[gtest]
    fn shares_ids_across_goals() {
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
    fn reaches_nested_terms() {
        let rules = variable_ids("foo(X, bar(X, baz(X))).");
        assert_that!(rules, len(eq(1)));
        let ids = &rules[0];
        assert_that!(ids, len(eq(3)));
        expect_that!(ids[1], eq(ids[0]));
        expect_that!(ids[2], eq(ids[0]));
    }

    #[gtest]
    fn gives_each_rule_its_own_ids() {
        let rules = variable_ids("foo(X). foo(X).");
        assert_that!(rules, len(eq(2)));
        assert_that!(rules[0], len(eq(1)));
        assert_that!(rules[1], len(eq(1)));
        expect_that!(rules[0][0], not(eq(rules[1][0])));
    }

    #[gtest]
    fn never_shares_an_underscore_id() {
        let rules = variable_ids("foo(_, _) :- bar(_).");
        assert_that!(rules, len(eq(1)));
        let ids = &rules[0];
        assert_that!(ids, len(eq(3)));
        expect_that!(ids[0], not(eq(ids[1])));
        expect_that!(ids[0], not(eq(ids[2])));
        expect_that!(ids[1], not(eq(ids[2])));
    }

    #[gtest]
    fn treats_only_a_bare_underscore_as_anonymous() {
        let rules = variable_ids("foo(_a, _a).");
        assert_that!(rules, len(eq(1)));
        let ids = &rules[0];
        assert_that!(ids, len(eq(2)));
        expect_that!(ids[0], eq(ids[1]));
    }

    #[gtest]
    fn shares_ids_in_a_query() {
        let goal = term("foo(X, Y, X)");
        let ids: Vec<usize> = goal
            .arguments()
            .iter()
            .map(|argument| match argument {
                Node::Var(variable) => variable.id,
                Node::Term(term) => panic!("expected a variable, got {term}"),
            })
            .collect();
        expect_that!(ids[2], eq(ids[0]));
        expect_that!(ids[1], not(eq(ids[0])));
    }

    #[gtest]
    fn hand_built_variables_are_distinct() {
        // As each Dart `Variable('X')` is a new object, so `X` here matches two different atoms.
        let database = Database::parse("pair(a, b).").unwrap();
        let goal = Term::new(
            "pair",
            vec![Node::Var(Variable::new("X")), Node::Var(Variable::new("X"))],
        );
        expect_that!(
            database.query(&goal),
            elements_are![eq(&term("pair(a, b)"))]
        );
    }
}
