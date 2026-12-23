use googletest::prelude::*;
use rust_petitparser::prelude::*;
use std::collections::HashMap;

/// Ported from dart-petitparser-examples' `lib/src/math/ast.dart`. `Application` carries its
/// own evaluation function directly (`fn(&[f64]) -> f64`) rather than dart's
/// `Function.apply(function, args)` dynamic dispatch — Rust has no runtime-variadic apply, and
/// every application here is fixed at 1 or 2 arguments anyway (see `create_binding`).
#[derive(Debug, Clone)]
pub enum Expr {
    Value(f64),
    Variable(String),
    Application(String, Vec<Expr>, fn(&[f64]) -> f64),
}

impl Expr {
    pub fn eval(&self, variables: &HashMap<String, f64>) -> f64 {
        match self {
            Expr::Value(v) => *v,
            Expr::Variable(name) => *variables
                .get(name)
                .unwrap_or_else(|| panic!("Unknown variable: {}", name)),
            Expr::Application(_, args, f) => {
                let values: Vec<f64> = args.iter().map(|a| a.eval(variables)).collect();
                f(&values)
            }
        }
    }
}

impl std::fmt::Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Expr::Value(v) => write!(f, "Value{{{}}}", v),
            Expr::Variable(name) => write!(f, "Variable{{{}}}", name),
            Expr::Application(name, ..) => write!(f, "Application{{{}}}", name),
        }
    }
}

// --- common.dart ---

fn constant(name: &str) -> Option<f64> {
    match name {
        "e" => Some(std::f64::consts::E),
        "pi" => Some(std::f64::consts::PI),
        _ => None,
    }
}

fn function1(name: &str) -> Option<fn(&[f64]) -> f64> {
    match name {
        "acos" => Some(|a| a[0].acos()),
        "asin" => Some(|a| a[0].asin()),
        "atan" => Some(|a| a[0].atan()),
        "cos" => Some(|a| a[0].cos()),
        "exp" => Some(|a| a[0].exp()),
        "log" => Some(|a| a[0].ln()),
        "sin" => Some(|a| a[0].sin()),
        "sqrt" => Some(|a| a[0].sqrt()),
        "tan" => Some(|a| a[0].tan()),
        "abs" => Some(|a| a[0].abs()),
        "ceil" => Some(|a| a[0].ceil()),
        "floor" => Some(|a| a[0].floor()),
        "round" => Some(|a| a[0].round()),
        "sign" => Some(|a| a[0].signum()),
        "truncate" => Some(|a| a[0].trunc()),
        _ => None,
    }
}

fn function2(name: &str) -> Option<fn(&[f64]) -> f64> {
    match name {
        "atan2" => Some(|a| a[0].atan2(a[1])),
        "max" => Some(|a| a[0].max(a[1])),
        "min" => Some(|a| a[0].min(a[1])),
        "pow" => Some(|a| a[0].powf(a[1])),
        _ => None,
    }
}

fn throw_unknown(name: &str) -> ! {
    panic!("Unknown function: {}", name);
}

fn create_binding(name: String, args: Vec<Expr>) -> Expr {
    match args.len() {
        0 => match constant(&name) {
            Some(v) => Expr::Value(v),
            None => Expr::Variable(name),
        },
        1 => {
            let f = function1(&name).unwrap_or_else(|| throw_unknown(&name));
            Expr::Application(name, args, f)
        }
        2 => {
            let f = function2(&name).unwrap_or_else(|| throw_unknown(&name));
            Expr::Application(name, args, f)
        }
        _ => throw_unknown(&name),
    }
}

// --- parser.dart ---

pub fn math_parser() -> impl Parser<Expr> {
    let mut builder: ExpressionBuilder<Expr> = ExpressionBuilder::new();

    // Numbers
    builder.primitive(
        seq3(
            digit().plus(),
            seq2(char('.'), digit().plus()).opt(),
            seq3(pattern("eE"), any_of("+-").opt(), digit().plus()).opt(),
        )
        .input_with_message("number expected".to_string())
        .trim()
        .map(|s: String| Expr::Value(s.parse::<f64>().unwrap())),
    );
    // Constants, variables and functions
    let recursive = builder.loopback.borrow();
    builder.primitive(seq!(
        seq2(letter(), word().star_string())
            .input_with_message("name expected".to_string())
            .trim(),
        recursive
            .star_sep(char(',').trim(), Trailing::Disallowed)
            .skip(char('(').trim(), char(')').trim())
            .opt_with(Vec::new()),
        => create_binding,
    ));

    // Parentheses (highest precedence wrapper)
    builder.wrapper(char('(').trim(), char(')').trim(), |_, value, _| value);

    // Exponentiation (right-associative). Since v7.3.0 it binds tighter than the prefix
    // operators below, so `-2 ^ 2` is `-(2 ^ 2)`.
    builder
        .group()
        .right(char('^').trim(), |a: &Expr, _, b: &Expr| {
            Expr::Application("^".to_string(), vec![a.clone(), b.clone()], |args| {
                args[0].powf(args[1])
            })
        });

    // Unary prefix operators (+, -)
    {
        let group = builder.group();
        group.prefix(char('+').trim(), |_, a: &Expr| a.clone());
        group.prefix(char('-').trim(), |_, a: &Expr| {
            Expr::Application("-".to_string(), vec![a.clone()], |args| -args[0])
        });
    }

    // Multiplicative operators (*, /, left-associative)
    {
        let group = builder.group();
        group.left(char('*').trim(), |a: &Expr, _, b: &Expr| {
            Expr::Application("*".to_string(), vec![a.clone(), b.clone()], |args| {
                args[0] * args[1]
            })
        });
        group.left(char('/').trim(), |a: &Expr, _, b: &Expr| {
            Expr::Application("/".to_string(), vec![a.clone(), b.clone()], |args| {
                args[0] / args[1]
            })
        });
    }

    // Additive operators (+, -, left-associative)
    {
        let group = builder.group();
        group.left(char('+').trim(), |a: &Expr, _, b: &Expr| {
            Expr::Application("+".to_string(), vec![a.clone(), b.clone()], |args| {
                args[0] + args[1]
            })
        });
        group.left(char('-').trim(), |a: &Expr, _, b: &Expr| {
            Expr::Application("-".to_string(), vec![a.clone(), b.clone()], |args| {
                args[0] - args[1]
            })
        });
    }

    builder.build().end()
}

// --- math_test.dart ---

#[gtest]
fn linter_reports_nothing() {
    // Dart runs its linter with its info rules left out, as `linter` does by default there.
    let rules: Vec<&dyn LinterRule> = ALL_LINTER_RULES
        .iter()
        .copied()
        .filter(|rule| rule.severity() != LinterType::Info)
        .collect();
    let issues: Vec<String> = linter(std::rc::Rc::new(math_parser()), &rules)
        .into_iter()
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect();
    expect_that!(issues, is_empty());
}

fn verify_with(input: &str, expected: f64, variables: &HashMap<String, f64>) {
    let parser = math_parser();
    let result = parser
        .parse(input)
        .unwrap_or_else(|f| panic!("expected success parsing {:?}, got {:?}", input, f));
    let actual = result.value.eval(variables);
    assert_that!(
        (actual - expected).abs(),
        le(1e-5),
        "evaluating {:?}: expected {} but got {}",
        input,
        expected,
        actual
    );
    assert_that!(result.value.to_string().is_empty(), is_false());
}

fn verify(input: &str, expected: f64) {
    verify_with(input, expected, &HashMap::new());
}

#[gtest]
#[allow(clippy::approx_constant)]
fn number() {
    verify("0", 0.0);
    verify("42", 42.0);
    verify("3.141", 3.141);
    verify("1.2e5", 1.2e5);
    verify("3.4e-1", 3.4e-1);
}

#[gtest]
fn variable() {
    let mut vars = HashMap::new();
    vars.insert("x".to_string(), 42.0);
    verify_with("x", 42.0, &vars);

    let mut vars = HashMap::new();
    vars.insert("x".to_string(), 1.0);
    vars.insert("y".to_string(), 2.0);
    verify_with("x / y", 0.5, &vars);
}

#[gtest]
#[should_panic(expected = "Unknown variable: x")]
fn variable_unknown_panics() {
    verify("x", f64::NAN);
}

#[gtest]
fn constants() {
    verify("pi", std::f64::consts::PI);
    verify("e", std::f64::consts::E);
}

#[gtest]
fn functions_one_arg() {
    verify("acos(0.5)", 0.5_f64.acos());
    verify("asin(0.5)", 0.5_f64.asin());
    verify("atan(0.5)", 0.5_f64.atan());
    verify("cos(7)", 7.0_f64.cos());
    verify("exp(7)", 7.0_f64.exp());
    verify("log(7)", 7.0_f64.ln());
    verify("sin(7)", 7.0_f64.sin());
    verify("sqrt(2)", 2.0_f64.sqrt());
    verify("tan(7)", 7.0_f64.tan());
    verify("abs(-1)", 1.0);
    verify("ceil(1.2)", 2.0);
    verify("floor(1.2)", 1.0);
    verify("round(1.6)", 2.0);
    verify("sign(-2)", -1.0);
    verify("truncate(-1.2)", -1.0);
}

#[gtest]
fn functions_two_args() {
    verify("atan2(2, 3)", 2.0_f64.atan2(3.0));
    verify("max(2, 3)", 3.0);
    verify("min(2, 3)", 2.0);
    verify("pow(2, 3)", 8.0);
}

// Dart throws an `ArgumentError` from inside the parse; ours panics.
#[gtest]
fn unknown_functions_panic() {
    for input in ["unknown(1)", "unknown(1, 2)", "foo(1, 2, 3)"] {
        let parsed = std::panic::catch_unwind(|| math_parser().parse(input).is_ok());
        expect_true!(parsed.is_err(), "{input:?}");
    }
}

#[gtest]
fn prefix() {
    verify("+2", 2.0);
    verify("-pi", -std::f64::consts::PI);
}

fn vars(entries: &[(&str, f64)]) -> HashMap<String, f64> {
    entries.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

#[gtest]
fn power() {
    for (input, expected) in [
        ("2 ^ 3", 8.0),
        ("2 ^ 2", 4.0),
        ("2 ^ 0", 1.0),
        ("2 ^ (-3)", 0.125),
        ("2 ^ -3", 0.125),
        ("2 ^ +3", 8.0),
        ("2 ^ --3", 8.0),
        ("-2 ^ 2", -4.0),
        ("(-2) ^ 2", 4.0),
        ("-2 ^ 3", -8.0),
        ("(-2) ^ 3", -8.0),
        ("-2 ^ (-3)", -0.125),
        ("-2 ^ -3", -0.125),
        ("-(2 ^ 2)", -4.0),
        ("2 ^ 2 ^ 3", 256.0),
        ("-2 ^ 2 ^ 3", -256.0),
        ("2 ^ -2 ^ 3", 2.0_f64.powf(-8.0)),
        ("-2 ^ -2 ^ 3", -(2.0_f64.powf(-8.0))),
    ] {
        verify(input, expected);
    }
    let x = vars(&[("x", 4.0)]);
    verify_with("-x ^ 2", -16.0, &x);
    verify_with("(-x) ^ 2", 16.0, &x);
    verify_with("-(x ^ 2)", -16.0, &x);
    verify_with("+x ^ 2", 16.0, &x);
    verify_with("e ^ - x ^ 2", (-4.0_f64).exp(), &vars(&[("x", 2.0)]));
    verify_with(
        "e ^ -(x ^ 2 + y ^ 2)",
        (-5.0_f64).exp(),
        &vars(&[("x", 1.0), ("y", 2.0)]),
    );
}

#[gtest]
fn power_binds_tighter_than_negation() {
    let ast = math_parser().parse("e ^ - x ^ 2").unwrap().value;
    let Expr::Application(name, args, _) = &ast else {
        panic!("expected an application, got {ast:?}");
    };
    expect_that!(name, eq("^"));
    assert_that!(args.len(), eq(2));
    expect_true!(matches!(args[0], Expr::Value(v) if v == std::f64::consts::E));
    let Expr::Application(neg, neg_args, _) = &args[1] else {
        panic!("expected an application, got {:?}", args[1]);
    };
    expect_that!(neg, eq("-"));
    assert_that!(neg_args.len(), eq(1));
    let Expr::Application(inner, inner_args, _) = &neg_args[0] else {
        panic!("expected an application, got {:?}", neg_args[0]);
    };
    expect_that!(inner, eq("^"));
    assert_that!(inner_args.len(), eq(2));
    expect_true!(matches!(&inner_args[0], Expr::Variable(x) if x == "x"));
    expect_true!(matches!(inner_args[1], Expr::Value(v) if v == 2.0));
}

#[gtest]
fn multiply() {
    verify("2 * 3", 6.0);
    verify("2 * 3 * 4", 24.0);
    verify("6 / 3", 2.0);
    verify("6 / 3 / 2", 1.0);
}

#[gtest]
fn addition() {
    verify("2 + 3", 5.0);
    verify("2 + 3 + 4", 9.0);
    verify("5 - 3", 2.0);
    verify("5 - 3 - 2", 0.0);
}

#[gtest]
fn priority() {
    verify("1 + 2 * 3", 7.0);
    verify("1 + (2 * 3)", 7.0);
    verify("(1 + 2) * 3", 9.0);
    verify("-2 ^ 2", -4.0);
    verify("(-2) ^ 2", 4.0);
    verify("2 * -3 ^ 2", -18.0);
    verify("-2 * 3 ^ 2", -18.0);
    verify("10 - 2 ^ 3", 2.0);
    verify("10 - -2 ^ 3", 18.0);
}

// failures

fn fails(inputs: &[&str]) {
    let parser = math_parser();
    for input in inputs {
        expect_true!(parser.parse(input).is_err(), "{input:?}");
        expect_that!(
            parser.fast_parse_on(&Context::new(input, 0)),
            none(),
            "fast path for {input:?}"
        );
    }
}

#[gtest]
fn failure_empty() {
    fails(&[""]);
}

#[gtest]
fn failure_trailing_operator() {
    fails(&["1 +", "2 *", "2 ^", "2 ^ -", "2 ^ +"]);
}

#[gtest]
fn failure_unbalanced_parentheses() {
    fails(&["(", "(1 + 2", "1 + 2)", "()"]);
}

#[gtest]
fn failure_invalid_tokens() {
    fails(&["1.", "@", "1 & 2", "^ 2"]);
}
