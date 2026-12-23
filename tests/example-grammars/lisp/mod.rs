//! The Lisp interpreter from `dart-petitparser-examples` at `v7.3.0` (`lib/src/lisp/`): a grammar
//! that reads Lisp values, an evaluator, the native forms and a standard library in Lisp.

mod environment;
mod evaluator;
mod native;
mod parser;
mod repl;
mod standard;
mod value;

#[cfg(test)]
mod evaluator_tests;
#[cfg(test)]
mod parser_tests;

/// The `Cell` and `Environment` groups from dart's `test/lisp_test.dart`, and the
/// `evalInteractive` tests from `test/bin/lisp_test.dart`. Its other four tests run the command
/// line, which isn't ported.
#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use googletest::prelude::*;

    use super::environment::{Environment, Heap};
    use super::evaluator::eval_string;
    use super::native::native_environment;
    use super::parser::LispGrammar;
    use super::repl::eval_interactive;
    use super::standard::standard_environment;
    use super::value::{Cons, LispError, Name, Value};

    #[gtest]
    fn cell_name() {
        let cell1 = Name::new("foo");
        let cell2 = Name::new("foo");
        let cell3 = Name::new("bar");
        expect_that!(cell1, eq(&cell2));
        expect_true!(cell1.is_identical(&cell2));
        expect_that!(cell1, not(eq(&cell3)));
        expect_false!(cell1.is_identical(&cell3));
    }

    /// Dart's test also checks that `hashCode` isn't 0; `Value` isn't `Hash`, since it holds
    /// doubles and functions.
    #[gtest]
    fn cell_cons() {
        let cell = Cons::new(1.into(), 2.into());
        expect_that!(cell.car(), eq(&Value::from(1)));
        expect_that!(cell.head(), eq(&Value::from(1)));
        expect_that!(cell.cdr(), eq(&Value::from(2)));
        expect_that!(cell.tail(), err(matches_pattern!(LispError::State(_))));
        cell.set_car(3.into());
        expect_that!(cell.car(), eq(&Value::from(3)));
        expect_that!(cell.head(), eq(&Value::from(3)));
        expect_that!(cell.cdr(), eq(&Value::from(2)));
        expect_that!(cell.tail(), err(matches_pattern!(LispError::State(_))));
        cell.set_cdr(Value::cons(4.into(), 5.into()));
        expect_that!(cell.car(), eq(&Value::from(3)));
        let tail = cell.tail().unwrap();
        expect_that!(tail.head(), ok(eq(&Value::from(4))));
        let Value::Cons(tail) = tail else {
            panic!("expected a cons, got {tail}")
        };
        expect_that!(tail.cdr(), eq(&Value::from(5)));
        expect_true!(*cell == *cell);
        expect_that!(cell.to_string(), eq("(3 4 . 5)"));
    }

    /// Dart's test also quotes a `List`, which isn't a Lisp value; a quoted list is a `Cons`.
    #[gtest]
    fn cell_quote() {
        let datum = |quote: &Value| match quote {
            Value::Quote(datum) => (**datum).clone(),
            other => panic!("expected a quote, got {other}"),
        };
        let quote = Value::Quote(Rc::new(Value::string("datum_value")));
        expect_that!(datum(&quote), eq(&Value::string("datum_value")));
        expect_that!(
            datum(&Value::Quote(Rc::new(42.into()))),
            eq(&Value::from(42))
        );
        expect_that!(datum(&Value::Quote(Rc::new(Value::Null))), eq(&Value::Null));
        let list = Value::list([Value::string("nested"), Value::string("list")]);
        expect_that!(datum(&Value::Quote(Rc::new(list.clone()))), eq(&list));
        let outer = Value::Quote(Rc::new(Value::Quote(Rc::new(Value::string("inner")))));
        expect_that!(datum(&datum(&outer)), eq(&Value::string("inner")));
    }

    fn standard(heap: &Heap) -> Environment<'_> {
        standard_environment(native_environment(heap))
    }

    #[gtest]
    fn environment_standard() {
        let heap = Heap::new();
        let env = standard(&heap).create();
        expect_true!(env.owner().is_some());
        expect_that!(env.keys(), is_empty());
        expect_that!(env.owner().unwrap().keys(), not(is_empty()));
    }

    #[gtest]
    fn environment_create() {
        let heap = Heap::new();
        let env = standard(&heap).create();
        let sub = env.create();
        expect_that!(sub.owner().map(Environment::id), some(eq(env.id())));
        expect_that!(sub.keys(), is_empty());
    }

    #[gtest]
    fn environment_get_and_set() {
        let heap = Heap::new();
        let root = Environment::new(&heap, None);
        let key = Name::new("x");
        root.define(key.clone(), 123.into());
        expect_that!(root.get(&key), ok(eq(&Value::from(123))));

        let null_key = Name::new("n");
        root.define(null_key.clone(), Value::Null);
        expect_that!(root.get(&null_key), ok(eq(&Value::Null)));

        let child = root.create();
        expect_that!(child.get(&key), ok(eq(&Value::from(123))));

        child.set(&key, 456.into()).unwrap();
        expect_that!(child.get(&key), ok(eq(&Value::from(456))));
        expect_that!(root.get(&key), ok(eq(&Value::from(456))));

        let missing = Name::new("unbound");
        let message = |result: std::result::Result<Value, LispError>| match result {
            Err(LispError::Argument(message)) => message,
            other => panic!("expected an argument error, got {other:?}"),
        };
        expect_that!(
            message(root.get(&missing)),
            eq("Unknown binding for unbound")
        );
        expect_that!(
            message(root.set(&missing, 1.into())),
            eq("Unknown binding for unbound")
        );
    }

    /// A function defined in the environment it was made in, and so bound in the environment it
    /// keeps, is freed with the heap. When environments were held by `Rc`, that was a cycle.
    #[gtest]
    fn dropping_the_heap_frees_functions() {
        let heap = Heap::new();
        let env = standard(&heap).create();
        let function = eval_string(
            &LispGrammar::new(),
            env,
            "(define (f x) (* 2 x)) (define g (lambda () (f 1))) f",
        )
        .unwrap();
        let weak = match &function {
            Value::Function(function) => Rc::downgrade(function),
            other => panic!("expected a function, got {other}"),
        };
        expect_that!(
            eval_string(&LispGrammar::new(), env, "(g)"),
            ok(eq(&Value::from(2)))
        );
        drop(function);
        expect_true!(weak.upgrade().is_some());
        drop(heap);
        expect_true!(weak.upgrade().is_none());
    }

    /// Runs `inputs` through the REPL and returns what it wrote to its output and error.
    fn run_interactive(inputs: &[&str]) -> (String, String) {
        let heap = Heap::new();
        let env = standard(&heap).create();
        let input = inputs.join("\n");
        let (mut out, mut err) = (vec![], vec![]);
        eval_interactive(
            &LispGrammar::new(),
            env,
            input.as_bytes(),
            &mut out,
            &mut err,
        )
        .unwrap();
        (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[gtest]
    fn eval_interactive_writes_prompt_and_result() {
        let (out, err) = run_interactive(&["(+ 2 3)", "(define x 42)", "x"]);
        expect_that!(out, contains_substring(">> "));
        expect_that!(out, contains_substring("=> 5"));
        expect_that!(out, contains_substring("=> 42"));
        expect_that!(err, eq(""));
    }

    #[gtest]
    fn eval_interactive_reports_parser_and_evaluation_errors() {
        let (_, err) = run_interactive(&["(+ 1 2", "(unknown_func 1)"]);
        expect_that!(err, contains_substring("Parser error:"));
        expect_that!(err, contains_substring("Argument error:"));
    }
}
