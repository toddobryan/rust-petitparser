//! Dart's `native.dart`: the special forms and primitives.

use std::cmp::Ordering;
use std::rc::Rc;

use super::environment::{Environment, Heap};
use super::evaluator::{eval, eval_arguments, eval_list};
use super::value::{Cons, LispError, Name, Number, Value};

type Result = std::result::Result<Value, LispError>;

/// A primitive that needs no state of its own.
type Native = fn(Environment<'_>, &Value) -> Result;

/// Where `print` writes, dart's `Printer`.
pub type Printer = Rc<dyn Fn(&str)>;

/// An environment with the built-in forms and primitives, whose `print` writes a line to stdout,
/// as dart's `print` does.
pub fn native_environment(heap: &Heap) -> Environment<'_> {
    native_environment_with(heap, None, Rc::new(|text| println!("{text}")))
}

/// Dart's `NativeEnvironment(owner, printer)`, in `heap`.
pub fn native_environment_with<'h>(
    heap: &'h Heap,
    owner: Option<Environment<'h>>,
    printer: Printer,
) -> Environment<'h> {
    let env = Environment::new(heap, owner);
    let natives: &[(&str, Native)] = &[
        // basic functions
        ("define", define),
        ("lambda", lambda),
        ("quote", quote),
        ("eval", eval_native),
        ("apply", apply),
        ("let", let_native),
        ("set!", set),
        // control structures
        ("if", if_native),
        ("while", while_native),
        ("and", and),
        ("or", or),
        ("not", not),
        // arithmetic operators
        ("+", plus),
        ("-", minus),
        ("*", multiply),
        ("/", divide),
        ("%", modulo),
        // arithmetic comparators
        ("<", smaller),
        ("<=", smaller_or_equal),
        ("=", equal),
        ("!=", not_equal),
        (">", larger),
        (">=", larger_or_equal),
        // list operators
        ("cons", cons),
        ("car", car),
        ("car!", car_set),
        ("cdr", cdr),
        ("cdr!", cdr_set),
    ];
    for (name, function) in natives {
        env.define(Name::new(name), Value::function(*function));
    }
    // `print` is the one primitive that needs state, the printer, so it's a closure.
    env.define(
        Name::new("print"),
        Value::function(move |env, args| print(env, args, &printer)),
    );
    env
}

fn define(env: Environment<'_>, args: &Value) -> Result {
    match args.head()? {
        Value::Name(name) => return Ok(env.define(name, eval_list(env, &args.tail()?)?)),
        Value::Cons(head) => {
            if let Value::Name(name) = head.head() {
                let function = lambda(env, &Value::cons(head.tail()?, args.tail()?))?;
                return Ok(env.define(name, function));
            }
        }
        _ => {}
    }
    Err(LispError::Argument(format!("Invalid define: {args}")))
}

/// Makes a function that binds `(names...)`, the head of `args`, to its evaluated arguments in a
/// new environment nested in `env`, and then evaluates the rest of `args`.
///
/// The function keeps only `env`'s id, not a handle, which would borrow the heap that will hold
/// the function. It finds the heap again through the environment it's called in.
fn lambda(env: Environment<'_>, args: &Value) -> Result {
    let lambda_env = env.id();
    let lambda_args = args.clone();
    Ok(Value::function(move |eval_env, eval_args| {
        let inner = Environment::at(eval_env.heap(), lambda_env).create();
        let mut names = lambda_args.head()?;
        let mut values = eval_arguments(eval_env, eval_args)?;
        while !names.is_null() && !values.is_null() {
            inner.define(names.head()?.as_name()?, values.head()?);
            names = names.tail()?;
            values = values.tail()?;
        }
        eval_list(inner, &lambda_args.tail()?)
    }))
}

fn quote(_: Environment<'_>, args: &Value) -> Result {
    args.head()
}

fn eval_native(env: Environment<'_>, args: &Value) -> Result {
    eval(env.create(), &eval(env, &args.head()?)?)
}

fn apply(env: Environment<'_>, args: &Value) -> Result {
    match eval(env, &args.head()?)? {
        Value::Function(function) => function(env.create(), &args.tail()?),
        other => Err(LispError::Type(format!("{other} is not a function"))),
    }
}

fn let_native(env: Environment<'_>, args: &Value) -> Result {
    let inner = env.create();
    let mut binding = args.head()?;
    while let Value::Cons(cell) = &binding {
        match cell.head() {
            Value::Cons(definition) => {
                // Dart's `definition.tail?.head`: `(let ((a)) ..)` binds `a` to null.
                let expr = match definition.tail()? {
                    Value::Null => Value::Null,
                    tail => tail.head()?,
                };
                inner.define(definition.head().as_name()?, eval(env, &expr)?);
            }
            _ => return Err(LispError::Argument(format!("Invalid let: {args}"))),
        }
        binding = cell.tail()?;
    }
    eval_list(inner, &args.tail()?)
}

fn set(env: Environment<'_>, args: &Value) -> Result {
    let name = args.head()?.as_name()?;
    let value = eval(env, &args.tail()?.head()?)?;
    env.set(&name, value)
}

fn print(env: Environment<'_>, args: &Value, printer: &Printer) -> Result {
    let mut buffer = String::new();
    let mut args = args.clone();
    while !args.is_null() {
        buffer.push_str(&eval(env, &args.head()?)?.to_string());
        args = args.tail()?;
    }
    printer(&buffer);
    Ok(Value::Null)
}

fn if_native(env: Environment<'_>, args: &Value) -> Result {
    let condition = eval(env, &args.head()?)?.as_bool()?;
    let rest = args.tail()?;
    if condition {
        if !rest.is_null() {
            return eval(env, &rest.head()?);
        }
    } else if !rest.is_null() {
        let otherwise = rest.tail()?;
        if !otherwise.is_null() {
            return eval(env, &otherwise.head()?);
        }
    }
    Ok(Value::Null)
}

fn while_native(env: Environment<'_>, args: &Value) -> Result {
    let condition = args.head()?;
    let body = args.tail()?;
    let mut result = Value::Null;
    while eval(env, &condition)?.as_bool()? {
        result = eval_list(env, &body)?;
    }
    Ok(result)
}

fn and(env: Environment<'_>, args: &Value) -> Result {
    let mut args = args.clone();
    while !args.is_null() {
        if !eval(env, &args.head()?)?.as_bool()? {
            return Ok(Value::Bool(false));
        }
        args = args.tail()?;
    }
    Ok(Value::Bool(true))
}

fn or(env: Environment<'_>, args: &Value) -> Result {
    let mut args = args.clone();
    while !args.is_null() {
        if eval(env, &args.head()?)?.as_bool()? {
            return Ok(Value::Bool(true));
        }
        args = args.tail()?;
    }
    Ok(Value::Bool(false))
}

fn not(env: Environment<'_>, args: &Value) -> Result {
    Ok(Value::Bool(!eval(env, &args.head()?)?.as_bool()?))
}

/// Evaluates the first argument, then combines each later one into it with `op`.
fn fold(
    env: Environment<'_>,
    args: &Value,
    op: fn(Number, Number) -> std::result::Result<Number, LispError>,
) -> Result {
    let mut value = eval(env, &args.head()?)?.as_number()?;
    let mut rest = args.tail()?;
    while !rest.is_null() {
        value = op(value, eval(env, &rest.head()?)?.as_number()?)?;
        rest = rest.tail()?;
    }
    Ok(Value::Number(value))
}

fn plus(env: Environment<'_>, args: &Value) -> Result {
    fold(env, args, |a, b| Ok(a.add(b)))
}

/// With one argument, negates it.
fn minus(env: Environment<'_>, args: &Value) -> Result {
    if args.tail()?.is_null() {
        return Ok(Value::Number(eval(env, &args.head()?)?.as_number()?.neg()));
    }
    fold(env, args, |a, b| Ok(a.sub(b)))
}

fn multiply(env: Environment<'_>, args: &Value) -> Result {
    fold(env, args, |a, b| Ok(a.mul(b)))
}

fn divide(env: Environment<'_>, args: &Value) -> Result {
    fold(env, args, |a, b| Ok(a.div(b)))
}

fn modulo(env: Environment<'_>, args: &Value) -> Result {
    fold(env, args, Number::rem)
}

/// Compares the first two arguments' values.
fn compare(env: Environment<'_>, args: &Value) -> std::result::Result<Ordering, LispError> {
    let a = eval(env, &args.head()?)?;
    let b = eval(env, &args.tail()?.head()?)?;
    a.compare(&b)
}

fn smaller(env: Environment<'_>, args: &Value) -> Result {
    Ok(Value::Bool(compare(env, args)?.is_lt()))
}

fn smaller_or_equal(env: Environment<'_>, args: &Value) -> Result {
    Ok(Value::Bool(compare(env, args)?.is_le()))
}

fn larger(env: Environment<'_>, args: &Value) -> Result {
    Ok(Value::Bool(compare(env, args)?.is_gt()))
}

fn larger_or_equal(env: Environment<'_>, args: &Value) -> Result {
    Ok(Value::Bool(compare(env, args)?.is_ge()))
}

fn equal(env: Environment<'_>, args: &Value) -> Result {
    let a = eval(env, &args.head()?)?;
    let b = eval(env, &args.tail()?.head()?)?;
    Ok(Value::Bool(a == b))
}

fn not_equal(env: Environment<'_>, args: &Value) -> Result {
    let a = eval(env, &args.head()?)?;
    let b = eval(env, &args.tail()?.head()?)?;
    Ok(Value::Bool(a != b))
}

fn cons(env: Environment<'_>, args: &Value) -> Result {
    let head = eval(env, &args.head()?)?;
    let tail = eval(env, &args.tail()?.head()?)?;
    Ok(Value::Cons(Cons::new(head, tail)))
}

fn car(env: Environment<'_>, args: &Value) -> Result {
    match eval(env, &args.head()?)? {
        Value::Cons(cons) => Ok(cons.head()),
        _ => Ok(Value::Null),
    }
}

/// Sets the car of the first argument's value, if it's a pair, and returns that value.
fn car_set(env: Environment<'_>, args: &Value) -> Result {
    let value = eval(env, &args.head()?)?;
    if let Value::Cons(cons) = &value {
        cons.set_car(eval(env, &args.tail()?.head()?)?);
    }
    Ok(value)
}

fn cdr(env: Environment<'_>, args: &Value) -> Result {
    match eval(env, &args.head()?)? {
        Value::Cons(cons) => Ok(cons.cdr()),
        _ => Ok(Value::Null),
    }
}

fn cdr_set(env: Environment<'_>, args: &Value) -> Result {
    let value = eval(env, &args.head()?)?;
    if let Value::Cons(cons) = &value {
        cons.set_cdr(eval(env, &args.tail()?.head()?)?);
    }
    Ok(value)
}
