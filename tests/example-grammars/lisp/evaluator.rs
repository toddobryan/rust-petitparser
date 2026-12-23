//! Dart's `evaluator.dart`.

use std::rc::Rc;

use rust_petitparser::prelude::*;

use super::environment::Environment;
use super::value::{LispError, Value};

/// Evaluates `expr`: a quote gives its datum, a list calls its evaluated head with its tail,
/// unevaluated, a name gives its binding, and anything else is itself.
pub fn eval(env: &Rc<Environment>, expr: &Value) -> Result<Value, LispError> {
    match expr {
        Value::Quote(datum) => Ok((**datum).clone()),
        Value::Cons(cons) => match eval(env, &cons.head())? {
            Value::Function(function) => function(env, &cons.tail()?),
            other => Err(LispError::Type(format!("{other} is not a function"))),
        },
        Value::Name(name) => env.get(name),
        _ => Ok(expr.clone()),
    }
}

/// Evaluates each element of a list and returns the last value, or `Null` for an empty list.
pub fn eval_list(env: &Rc<Environment>, expr: &Value) -> Result<Value, LispError> {
    let mut result = Value::Null;
    let mut expr = expr.clone();
    while let Value::Cons(cons) = &expr {
        result = eval(env, &cons.head())?;
        expr = cons.tail()?;
    }
    Ok(result)
}

/// A list of each argument's value.
pub fn eval_arguments(env: &Rc<Environment>, args: &Value) -> Result<Value, LispError> {
    match args {
        Value::Cons(cons) => Ok(Value::cons(
            eval(env, &cons.head())?,
            eval_arguments(env, &cons.tail()?)?,
        )),
        _ => Ok(Value::Null),
    }
}

/// Parses `script` and evaluates each top-level value, returning the last.
pub fn eval_string(
    parser: &impl Parser<Vec<Value>>,
    env: &Rc<Environment>,
    script: &str,
) -> Result<Value, LispError> {
    let cells = parser.parse(script).map_err(LispError::Parse)?.value;
    let mut result = Value::Null;
    for cell in &cells {
        result = eval(env, cell)?;
    }
    Ok(result)
}
