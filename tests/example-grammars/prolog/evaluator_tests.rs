//! The `Forrester family` and `Einstein's Problem` groups from dart's `test/prolog_test.dart`.
//!
//! Answers are compared as printed text, so `Database::query` can return `Node`s or `Term`s.

use super::ast::Term;
use super::evaluator::Database;
use super::parser::PrologGrammar;
use googletest::prelude::*;
use rust_petitparser::prelude::*;

fn term(source: &str) -> Term {
    PrologGrammar::new()
        .term()
        .end()
        .parse(source)
        .unwrap_or_else(|e| panic!("expected success for {source:?}, got {e:?}"))
        .value
}

fn query(database: &str, goal: &str) -> Vec<String> {
    Database::parse(database)
        .expect("database should parse")
        .query(&term(goal))
        .iter()
        .map(|answer| answer.to_string())
        .collect()
}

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

#[gtest]
fn eric_son_of_thorne() {
    assert_that!(
        query(FORRESTER_FAMILY, "father_child(eric, thorne)"),
        elements_are![eq("father_child(eric, thorne)")]
    );
}

#[gtest]
fn children_of_stephanie() {
    assert_that!(
        query(FORRESTER_FAMILY, "mother_child(stephanie, X)"),
        elements_are![
            eq("mother_child(stephanie, thorne)"),
            eq("mother_child(stephanie, kristen)"),
            eq("mother_child(stephanie, felicia)"),
        ]
    );
}

#[gtest]
fn fathers_and_children() {
    assert_that!(
        query(FORRESTER_FAMILY, "father_child(X, Y)"),
        elements_are![
            eq("father_child(massimo, ridge)"),
            eq("father_child(eric, thorne)"),
            eq("father_child(thorne, alexandria)"),
        ]
    );
}

#[gtest]
fn parents_of_thorne() {
    assert_that!(
        query(FORRESTER_FAMILY, "parent_child(X, thorne)"),
        elements_are![
            eq("parent_child(eric, thorne)"),
            eq("parent_child(stephanie, thorne)"),
        ]
    );
}

#[gtest]
fn parents_and_children() {
    assert_that!(
        query(FORRESTER_FAMILY, "parent_child(X, Y)"),
        elements_are![
            eq("parent_child(massimo, ridge)"),
            eq("parent_child(eric, thorne)"),
            eq("parent_child(thorne, alexandria)"),
            eq("parent_child(stephanie, thorne)"),
            eq("parent_child(stephanie, kristen)"),
            eq("parent_child(stephanie, felicia)"),
        ]
    );
}

#[gtest]
fn siblings_of_felicia() {
    assert_that!(
        query(FORRESTER_FAMILY, "sibling(X, felicia)"),
        elements_are![
            eq("sibling(thorne, felicia)"),
            eq("sibling(kristen, felicia)"),
            eq("sibling(felicia, felicia)"),
        ]
    );
}

#[gtest]
fn ancestors_of_alexandria() {
    assert_that!(
        query(FORRESTER_FAMILY, "ancestor(X, alexandria)"),
        elements_are![
            eq("ancestor(thorne, alexandria)"),
            eq("ancestor(eric, alexandria)"),
            eq("ancestor(stephanie, alexandria)"),
        ]
    );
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
    assert_that!(
        query(EINSTEINS_PROBLEM, "solution(FishOwner)"),
        elements_are![eq("solution(german)")]
    );
}
