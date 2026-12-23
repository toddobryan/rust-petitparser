//! The `Natives`, `Library` and `Examples` groups from dart's `test/lisp_test.dart`.

use std::cell::RefCell;
use std::rc::Rc;

use googletest::prelude::*;

use super::environment::{Environment, Heap};
use super::evaluator::eval_string;
use super::native::{native_environment, native_environment_with};
use super::parser::LispGrammar;
use super::standard::standard_environment;
use super::value::{LispError, Name, Value};

fn standard(heap: &Heap) -> Environment<'_> {
    standard_environment(native_environment(heap))
}

/// Evaluates `source` in `env`.
fn exec_in(source: &str, env: Environment<'_>) -> Value {
    eval_string(&LispGrammar::new(), env, source)
        .unwrap_or_else(|e| panic!("expected {source:?} to evaluate, got {e:?}"))
}

/// Evaluates `source` in a new environment nested in the standard library, as dart's `exec` does.
fn exec(source: &str) -> Value {
    let heap = Heap::new();
    exec_in(source, standard(&heap).create())
}

fn exec_err(source: &str) -> LispError {
    let heap = Heap::new();
    match eval_string(&LispGrammar::new(), standard(&heap).create(), source) {
        Ok(value) => panic!("expected {source:?} to fail, got {value}"),
        Err(error) => error,
    }
}

fn int(i: i64) -> Value {
    Value::from(i)
}

/// Checks each `(source, expected)` pair.
fn check_all(cases: &[(&str, Value)]) {
    for (source, expected) in cases {
        expect_that!(exec(source), eq(expected), "for {source:?}");
    }
}

#[gtest]
fn define() {
    check_all(&[
        ("(define a 1)", int(1)),
        ("(define a 2) a", int(2)),
        ("((define (a) 3))", int(3)),
        ("(define (a) 4) (a)", int(4)),
        ("((define (a x) x) 5)", int(5)),
        ("(define (a x) x) (a 6)", int(6)),
    ]);
    expect_that!(
        exec_err("(define 12)"),
        matches_pattern!(LispError::Argument(_))
    );
}

#[gtest]
fn lambda() {
    check_all(&[
        ("((lambda () 1) 2)", int(1)),
        ("((lambda (x) x) 2)", int(2)),
        ("((lambda (x) (+ x x)) 2)", int(4)),
        ("((lambda (x y) (+ x y)) 2 4)", int(6)),
        ("((lambda (x y z) (+ x y z)) 2 4 6)", int(12)),
    ]);
}

#[gtest]
fn quote() {
    check_all(&[
        ("(quote 1)", int(1)),
        ("(quote a)", Value::name("a")),
        ("(quote (+ 1))", Value::list([Value::name("+"), int(1)])),
    ]);
}

#[gtest]
fn quote_syntax() {
    check_all(&[
        ("'()", Value::Null),
        ("'a", Value::name("a")),
        ("'(1)", Value::list([int(1)])),
        ("'(+ 1)", Value::list([Value::name("+"), int(1)])),
    ]);
}

#[gtest]
fn eval() {
    check_all(&[("(eval (quote (+ 1 2)))", int(3))]);
}

#[gtest]
fn apply() {
    check_all(&[
        ("(apply + 1 2 3)", int(6)),
        ("(apply + 1 2 3 (+ 2 2))", int(10)),
    ]);
}

#[gtest]
fn let_binds() {
    check_all(&[
        ("(let ((a 1)) a)", int(1)),
        ("(let ((a 1) (b 2)) a)", int(1)),
        ("(let ((a 1) (b 2)) b)", int(2)),
        ("(let ((a 1) (b 2)) (+ a b))", int(3)),
        ("(let ((a 1) (b 2)) (+ a b) 4)", int(4)),
    ]);
    expect_that!(
        exec_err("(let (12) 1)"),
        matches_pattern!(LispError::Argument(_))
    );
}

/// Evaluates `source` with a `print` that writes to a buffer, and returns its value and the buffer.
fn exec_printing(source: &str) -> (Value, String) {
    let buffer = Rc::new(RefCell::new(String::new()));
    let printer = {
        let buffer = buffer.clone();
        Rc::new(move |text: &str| buffer.borrow_mut().push_str(text))
    };
    let heap = Heap::new();
    let env = standard_environment(native_environment_with(&heap, None, printer)).create();
    let value = exec_in(source, env);
    let printed = buffer.borrow().clone();
    (value, printed)
}

#[gtest]
fn print_empty() {
    expect_that!(exec_printing("(print)"), eq(&(Value::Null, String::new())));
}

#[gtest]
fn print_elements() {
    expect_that!(
        exec_printing("(print 1 2 3)"),
        eq(&(Value::Null, "123".to_string()))
    );
}

#[gtest]
fn print_expression() {
    expect_that!(
        exec_printing(r#"(print (+ 1 2) " " (+ 3 4))"#),
        eq(&(Value::Null, "3 7".to_string()))
    );
}

/// Not in dart: how values print.
#[gtest]
fn print_shows_values_as_dart_does() {
    expect_that!(
        exec_printing(
            r#"(print (/ 24 3) " " 1.5 " " '(1 "a" b) " " (cons 1 2) " " true " " null)"#
        )
        .1,
        eq("8.0 1.5 (1 a b) (1 . 2) true null")
    );
}

#[gtest]
fn set() {
    let heap = Heap::new();
    let env = standard(&heap).create();
    env.define(Name::new("a"), Value::Null);
    expect_that!(exec_in("(set! a 1)", env), eq(&int(1)));
    expect_that!(exec_in("(set! a (+ 1 2))", env), eq(&int(3)));
    expect_that!(exec_in("(set! a (+ 1 2)) (+ a 1)", env), eq(&int(4)));
}

#[gtest]
fn set_undefined() {
    let heap = Heap::new();
    let standard = standard(&heap);
    let result = eval_string(&LispGrammar::new(), standard.create(), "(set! a 1)");
    expect_that!(result, err(matches_pattern!(LispError::Argument(_))));
    expect_that!(
        standard.get(&Name::new("a")),
        err(matches_pattern!(LispError::Argument(_)))
    );
}

#[gtest]
fn if_form() {
    check_all(&[
        ("(if true)", Value::Null),
        ("(if false)", Value::Null),
        ("(if true 1)", int(1)),
        ("(if false 1)", Value::Null),
        ("(if true 1 2)", int(1)),
        ("(if false 1 2)", int(2)),
    ]);
}

#[gtest]
fn if_laziness() {
    check_all(&[("(if (= 1 1) 3 4)", int(3)), ("(if (= 1 2) 3 4)", int(4))]);
}

#[gtest]
fn while_form() {
    let heap = Heap::new();
    let env = standard(&heap).create();
    env.define(Name::new("a"), int(0));
    exec_in("(while (< a 3) (set! a (+ a 1)))", env);
    expect_that!(env.get(&Name::new("a")), ok(eq(&int(3))));
}

#[gtest]
fn true_and_false() {
    check_all(&[("true", Value::Bool(true)), ("false", Value::Bool(false))]);
}

/// Every combination of `true` and `false` with up to three arguments, given `op`'s truth table.
fn check_logic(op: &str, empty: bool, truth: fn(&[bool]) -> bool) {
    expect_that!(exec(&format!("({op})")), eq(&Value::Bool(empty)));
    for n in 1..=3 {
        for bits in 0..(1 << n) {
            let args: Vec<bool> = (0..n).map(|i| bits & (1 << i) != 0).collect();
            let source = format!(
                "({op} {})",
                args.iter()
                    .map(bool::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            expect_that!(
                exec(&source),
                eq(&Value::Bool(truth(&args))),
                "for {source}"
            );
        }
    }
}

#[gtest]
fn and() {
    check_logic("and", true, |args| args.iter().all(|&b| b));
}

#[gtest]
fn and_laziness() {
    let heap = Heap::new();
    let env = standard(&heap).create();
    env.define(Name::new("a"), Value::Null);
    exec_in("(and false (set! a true))", env);
    expect_that!(env.get(&Name::new("a")), ok(eq(&Value::Null)));
    exec_in("(and true (set! a true))", env);
    expect_that!(env.get(&Name::new("a")), ok(eq(&Value::Bool(true))));
}

#[gtest]
fn or() {
    check_logic("or", false, |args| args.iter().any(|&b| b));
}

#[gtest]
fn or_laziness() {
    let heap = Heap::new();
    let env = standard(&heap).create();
    env.define(Name::new("a"), Value::Null);
    exec_in("(or true (set! a true))", env);
    expect_that!(env.get(&Name::new("a")), ok(eq(&Value::Null)));
    exec_in("(or false (set! a true))", env);
    expect_that!(env.get(&Name::new("a")), ok(eq(&Value::Bool(true))));
}

#[gtest]
fn not() {
    check_all(&[
        ("(not true)", Value::Bool(false)),
        ("(not false)", Value::Bool(true)),
    ]);
}

#[gtest]
fn add() {
    check_all(&[
        ("(+ 1)", int(1)),
        ("(+ 1 2)", int(3)),
        ("(+ 1 2 3)", int(6)),
        ("(+ 1 2 3 4)", int(10)),
    ]);
}

#[gtest]
fn sub() {
    check_all(&[
        ("(- 1)", int(-1)),
        ("(- 1 2)", int(-1)),
        ("(- 1 2 3)", int(-4)),
        ("(- 1 2 3 4)", int(-8)),
    ]);
}

#[gtest]
fn mul() {
    check_all(&[
        ("(* 2)", int(2)),
        ("(* 2 3)", int(6)),
        ("(* 2 3 4)", int(24)),
    ]);
}

#[gtest]
fn div() {
    check_all(&[
        ("(/ 24)", int(24)),
        ("(/ 24 3)", int(8)),
        ("(/ 24 3 2)", int(4)),
    ]);
}

#[gtest]
fn modulo() {
    check_all(&[
        ("(% 24)", int(24)),
        ("(% 24 5)", int(4)),
        ("(% 24 5 3)", int(1)),
    ]);
}

/// Not in dart: the int and double rules dart's `num` follows.
#[gtest]
fn arithmetic_follows_darts_num() {
    check_all(&[
        ("(+ 1 0.5)", Value::from(1.5)),
        ("(/ 1 2)", Value::from(0.5)),
        ("(% -7 3)", int(2)),
        ("(% 7.5 -2)", Value::from(1.5)),
    ]);
    expect_that!(
        exec_err("(% 1 0)"),
        matches_pattern!(LispError::DivisionByZero)
    );
    expect_that!(
        exec_err("(+ 1 \"a\")"),
        matches_pattern!(LispError::Type(_))
    );
}

/// Checks a comparison on numbers and on strings: `expected` is its result for
/// `(1 2) (1 1) (2 1)`, and for `"a"` and `"b"` in the same order.
fn check_comparison(op: &str, expected: [bool; 3]) {
    for (i, (a, b)) in [("1", "2"), ("1", "1"), ("2", "1")].into_iter().enumerate() {
        let numbers = format!("({op} {a} {b})");
        expect_that!(
            exec(&numbers),
            eq(&Value::Bool(expected[i])),
            "for {numbers}"
        );
        let strings = format!("({op} \"{}\" \"{}\")", letter(a), letter(b));
        expect_that!(
            exec(&strings),
            eq(&Value::Bool(expected[i])),
            "for {strings}"
        );
    }
}

fn letter(digit: &str) -> &str {
    if digit == "1" { "a" } else { "b" }
}

#[gtest]
fn less() {
    check_comparison("<", [true, false, false]);
}

#[gtest]
fn less_equal() {
    check_comparison("<=", [true, true, false]);
}

#[gtest]
fn equal() {
    check_comparison("=", [false, true, false]);
}

#[gtest]
fn not_equal() {
    check_comparison("!=", [true, false, true]);
}

#[gtest]
fn larger() {
    check_comparison(">", [false, false, true]);
}

#[gtest]
fn larger_equal() {
    check_comparison(">=", [false, true, true]);
}

#[gtest]
fn cons() {
    check_all(&[
        ("(cons 1 2)", Value::cons(int(1), int(2))),
        ("(cons 1 null)", Value::list([int(1)])),
        ("(cons null 2)", Value::cons(Value::Null, int(2))),
        ("(cons null null)", Value::cons(Value::Null, Value::Null)),
        (
            "(cons 1 (cons 2 (cons 3 null)))",
            Value::list([int(1), int(2), int(3)]),
        ),
    ]);
}

#[gtest]
fn car() {
    check_all(&[("(car null)", Value::Null), ("(car (cons 1 2))", int(1))]);
}

#[gtest]
fn car_set() {
    check_all(&[
        ("(car! null 3)", Value::Null),
        ("(car! (cons 1 2) 3)", Value::cons(int(3), int(2))),
    ]);
}

#[gtest]
fn cdr() {
    check_all(&[("(cdr null)", Value::Null), ("(cdr (cons 1 2))", int(2))]);
}

#[gtest]
fn cdr_set() {
    check_all(&[
        ("(cdr! null 3)", Value::Null),
        ("(cdr! (cons 1 2) 3)", Value::cons(int(1), int(3))),
    ]);
}

/// Not in dart, where these throw `TypeError`s and `NoSuchMethodError`s.
#[gtest]
fn type_errors() {
    for source in [
        "(1 2)",
        "(if 1 2)",
        "(+)",
        "(not 1)",
        "(< 1 \"a\")",
        "((lambda (1) 1) 2)",
    ] {
        expect_that!(
            exec_err(source),
            matches_pattern!(LispError::Type(_)),
            "for {source}"
        );
    }
}

#[gtest]
fn library_null() {
    check_all(&[("null", Value::Null)]);
}

#[gtest]
fn library_null_p_true() {
    check_all(&[
        ("(null? '())", Value::Bool(true)),
        ("(null? null)", Value::Bool(true)),
    ]);
}

#[gtest]
fn library_null_p_false() {
    for source in [
        "(null? 1)",
        "(null? \"a\")",
        "(null? (quote a))",
        "(null? true)",
        "(null? false)",
    ] {
        expect_that!(exec(source), eq(&Value::Bool(false)), "for {source}");
    }
}

#[gtest]
fn library_length() {
    check_all(&[
        ("(length '())", int(0)),
        ("(length '(1))", int(1)),
        ("(length '(1 1))", int(2)),
        ("(length '(1 1 1))", int(3)),
        ("(length '(1 1 1 1))", int(4)),
        ("(length '(1 1 1 1 1))", int(5)),
    ]);
}

#[gtest]
fn library_append() {
    for (source, expected) in [
        ("(append '() '())", "'()"),
        ("(append '(1) '())", "'(1)"),
        ("(append '() '(1))", "'(1)"),
        ("(append '(1) '(2))", "'(1 2)"),
        ("(append '(1 2) '(3))", "'(1 2 3)"),
        ("(append '(1) '(2 3))", "'(1 2 3)"),
    ] {
        expect_that!(exec(source), eq(&exec(expected)), "for {source}");
    }
}

#[gtest]
fn library_list_head() {
    check_all(&[
        ("(list-head '(5 6 7) 0)", int(5)),
        ("(list-head '(5 6 7) 1)", int(6)),
        ("(list-head '(5 6 7) 2)", int(7)),
        ("(list-head '(5 6 7) 3)", Value::Null),
    ]);
}

#[gtest]
fn library_list_tail() {
    check_all(&[
        ("(list-tail '(5 6 7) 0)", Value::list([int(6), int(7)])),
        ("(list-tail '(5 6 7) 1)", Value::list([int(7)])),
        ("(list-tail '(5 6 7) 2)", Value::Null),
    ]);
}

#[gtest]
fn library_map() {
    for (source, expected) in [
        ("(map '() (lambda (x) (* 2 x)))", "'()"),
        ("(map '(2) (lambda (x) (* 2 x)))", "'(4)"),
        ("(map '(2 3) (lambda (x) (* 2 x)))", "'(4 6)"),
        ("(map '(2 3 4) (lambda (x) (* 2 x)))", "'(4 6 8)"),
    ] {
        expect_that!(exec(source), eq(&exec(expected)), "for {source}");
    }
}

#[gtest]
fn library_inject() {
    check_all(&[
        ("(inject '() 5 (lambda (s e) (+ s e 1)))", int(5)),
        ("(inject '(2) 5 (lambda (s e) (+ s e 1)))", int(8)),
        ("(inject '(2 3) 5 (lambda (s e) (+ s e 1)))", int(12)),
    ]);
}

/// Not in dart's tests, though the standard library defines it.
#[gtest]
fn library_for_each() {
    let (_, printed) = exec_printing("(for-each '(1 2 3) (lambda (x) (print x \",\")))");
    expect_that!(printed, eq("1,2,3,"));
}

#[gtest]
fn example_fibonacci() {
    let heap = Heap::new();
    let env = standard(&heap).create();
    exec_in(
        "(define (fib n)
           (if (<= n 1)
             1
             (+ (fib (- n 1)) (fib (- n 2)))))",
        env,
    );
    for (n, expected) in [1, 1, 2, 3, 5, 8].into_iter().enumerate() {
        expect_that!(exec_in(&format!("(fib {n})"), env), eq(&int(expected)));
    }
}

#[gtest]
fn example_closure() {
    let heap = Heap::new();
    let env = standard(&heap).create();
    exec_in("(define (mul n) (lambda (x) (* n x)))", env);
    expect_that!(exec_in("((mul 2) 3)", env), eq(&int(6)));
    expect_that!(exec_in("((mul 3) 4)", env), eq(&int(12)));
    expect_that!(exec_in("((mul 4) 5)", env), eq(&int(20)));
}

#[gtest]
fn example_object() {
    let heap = Heap::new();
    let env = standard(&heap).create();
    exec_in(
        "(define (counter start)
           (let ((count start))
             (lambda ()
               (set! count (+ count 1)))))",
        env,
    );
    exec_in("(define a (counter 10))", env);
    exec_in("(define b (counter 20))", env);
    for expected in [11, 21, 12, 22, 13, 23] {
        let counter = if expected < 20 { "(a)" } else { "(b)" };
        expect_that!(exec_in(counter, env), eq(&int(expected)));
    }
}
