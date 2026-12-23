//! Lisp values: dart's `cons.dart`, `name.dart`, `quote.dart` and `types.dart`, plus the `Value`
//! enum that stands in for dart's `dynamic`.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt::{self, Debug, Display, Formatter};
use std::rc::Rc;

use rust_petitparser::prelude::*;

use super::environment::Environment;

/// A native function or a lambda, dart's `Lambda`. It gets the caller's environment and its
/// arguments unevaluated, so a special form like `if` is an ordinary function.
pub type Function = Rc<dyn Fn(&Rc<Environment>, &Value) -> Result<Value, LispError>>;

/// What Lisp code works with. Dart's evaluator uses `dynamic`; these are the types it can meet.
/// `Null` is both dart's `null` and the empty list, as in dart.
#[derive(Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(Rc<str>),
    Name(Name),
    Cons(Rc<Cons>),
    /// A quoted datum, dart's `Quote`. The parser makes one for `'x`, and evaluating it gives the
    /// datum.
    Quote(Rc<Value>),
    Function(Function),
}

impl Value {
    pub fn name(name: &str) -> Value {
        Value::Name(Name::new(name))
    }

    pub fn string(string: &str) -> Value {
        Value::String(string.into())
    }

    pub fn cons(car: Value, cdr: Value) -> Value {
        Value::Cons(Cons::new(car, cdr))
    }

    /// A proper list of `items`, ending in `Null`.
    pub fn list(items: impl IntoIterator<Item = Value, IntoIter: DoubleEndedIterator>) -> Value {
        items
            .into_iter()
            .rev()
            .fold(Value::Null, |cdr, car| Value::cons(car, cdr))
    }

    pub fn function(
        f: impl Fn(&Rc<Environment>, &Value) -> Result<Value, LispError> + 'static,
    ) -> Value {
        Value::Function(Rc::new(f))
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// The first element of a list. Dart calls `.head` on a `dynamic`, which fails at runtime for
    /// anything but a `Cons`.
    pub fn head(&self) -> Result<Value, LispError> {
        match self {
            Value::Cons(cons) => Ok(cons.head()),
            other => Err(LispError::Type(format!("{other} has no head"))),
        }
    }

    /// The rest of a list: `Null` or a `Cons`.
    pub fn tail(&self) -> Result<Value, LispError> {
        match self {
            Value::Cons(cons) => cons.tail(),
            other => Err(LispError::Type(format!("{other} has no tail"))),
        }
    }

    pub fn as_bool(&self) -> Result<bool, LispError> {
        match self {
            Value::Bool(b) => Ok(*b),
            other => Err(LispError::Type(format!("{other} is not a boolean"))),
        }
    }

    pub fn as_number(&self) -> Result<Number, LispError> {
        match self {
            Value::Number(n) => Ok(*n),
            other => Err(LispError::Type(format!("{other} is not a number"))),
        }
    }

    pub fn as_name(&self) -> Result<Name, LispError> {
        match self {
            Value::Name(name) => Ok(name.clone()),
            other => Err(LispError::Type(format!("{other} is not a name"))),
        }
    }

    /// Dart's `Comparable.compareTo`, which `<` and its relatives use: numbers with numbers and
    /// strings with strings.
    pub fn compare(&self, other: &Value) -> Result<Ordering, LispError> {
        match (self, other) {
            (Value::Number(a), Value::Number(b)) => Ok(a.compare(*b)),
            (Value::String(a), Value::String(b)) => Ok(a.cmp(b)),
            (a, b) => Err(LispError::Type(format!("can't compare {a} and {b}"))),
        }
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Value {
        Value::Number(Number::Int(value))
    }
}

impl From<f64> for Value {
    fn from(value: f64) -> Value {
        Value::Number(Number::Float(value))
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Value {
        Value::Bool(value)
    }
}

/// Dart's `==` on the values: numbers by value (`1 == 1.0`), strings by content, conses by their
/// parts (dart's `Cons` overrides `==`), and quotes and functions by identity.
impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Name(a), Value::Name(b)) => a == b,
            (Value::Cons(a), Value::Cons(b)) => Rc::ptr_eq(a, b) || a == b,
            (Value::Quote(a), Value::Quote(b)) => Rc::ptr_eq(a, b),
            (Value::Function(a), Value::Function(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// What `print` writes and the REPL shows, following dart's `toString`. Two differences: a quote
/// shows as `'datum`, where dart's is `Instance of 'Quote'`, and a function as `<function>`.
impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => write!(f, "null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Number(n) => write!(f, "{n}"),
            Value::String(s) => write!(f, "{s}"),
            Value::Name(name) => write!(f, "{name}"),
            Value::Cons(cons) => write!(f, "{cons}"),
            Value::Quote(datum) => write!(f, "'{datum}"),
            Value::Function(_) => write!(f, "<function>"),
        }
    }
}

/// `Display`, except that strings are quoted, so a test failure shows `"1"` apart from `1`.
impl Debug for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Value::String(s) => write!(f, "{s:?}"),
            other => write!(f, "{other}"),
        }
    }
}

/// Dart's `num`: an `int` or a `double`. Arithmetic on two ints gives an int, except `/`, which
/// always gives a double, as in dart.
#[derive(Clone, Copy, Debug)]
pub enum Number {
    Int(i64),
    Float(f64),
}

impl Number {
    /// Dart's `num.parse` for text the number token matched: an int if it fits, otherwise a
    /// double.
    pub fn parse(text: &str) -> Number {
        text.parse()
            .map(Number::Int)
            .unwrap_or_else(|_| Number::Float(text.parse().expect("the token is a number")))
    }

    pub fn to_f64(self) -> f64 {
        match self {
            Number::Int(i) => i as f64,
            Number::Float(x) => x,
        }
    }

    fn combine(
        self,
        other: Number,
        int: fn(i64, i64) -> i64,
        float: fn(f64, f64) -> f64,
    ) -> Number {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => Number::Int(int(a, b)),
            (a, b) => Number::Float(float(a.to_f64(), b.to_f64())),
        }
    }

    /// Dart's ints wrap around on overflow, so these do too.
    pub fn add(self, other: Number) -> Number {
        self.combine(other, i64::wrapping_add, |a, b| a + b)
    }

    pub fn sub(self, other: Number) -> Number {
        self.combine(other, i64::wrapping_sub, |a, b| a - b)
    }

    pub fn mul(self, other: Number) -> Number {
        self.combine(other, i64::wrapping_mul, |a, b| a * b)
    }

    pub fn div(self, other: Number) -> Number {
        Number::Float(self.to_f64() / other.to_f64())
    }

    /// Dart's `%`, which is Euclidean: the result is never negative. Dart throws
    /// `IntegerDivisionByZeroException` for an int divided by zero.
    pub fn rem(self, other: Number) -> Result<Number, LispError> {
        match (self, other) {
            (Number::Int(_), Number::Int(0)) => Err(LispError::DivisionByZero),
            (Number::Int(a), Number::Int(b)) => Ok(Number::Int(a.wrapping_rem_euclid(b))),
            (a, b) => Ok(Number::Float(a.to_f64().rem_euclid(b.to_f64()))),
        }
    }

    pub fn neg(self) -> Number {
        match self {
            Number::Int(i) => Number::Int(i.wrapping_neg()),
            Number::Float(x) => Number::Float(-x),
        }
    }

    /// Dart's `num.compareTo`: NaN is above everything, and -0.0 is below 0.0.
    pub fn compare(self, other: Number) -> Ordering {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => a.cmp(&b),
            (a, b) => a.to_f64().total_cmp(&b.to_f64()),
        }
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Number) -> bool {
        match (self, other) {
            (Number::Int(a), Number::Int(b)) => a == b,
            (a, b) => a.to_f64() == b.to_f64(),
        }
    }
}

/// As dart's `toString` does, a double always shows a decimal point (`8.0`). Large and small
/// doubles use Rust's exponent form (`1e21`), not dart's (`1e+21`).
impl Display for Number {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Number::Int(i) => write!(f, "{i}"),
            Number::Float(x) if x.is_nan() => write!(f, "NaN"),
            Number::Float(x) if x.is_infinite() => {
                write!(f, "{}Infinity", if *x < 0.0 { "-" } else { "" })
            }
            Number::Float(x) => write!(f, "{x:?}"),
        }
    }
}

thread_local! {
    static INTERNED: RefCell<HashSet<Rc<str>>> = RefCell::new(HashSet::new());
}

/// A symbol, dart's `Name`. Names are interned, so the same text is always the same `Rc`, as in
/// dart, where `Name('foo')` is `identical` to another `Name('foo')`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Name(Rc<str>);

impl Name {
    pub fn new(name: &str) -> Name {
        INTERNED.with_borrow_mut(|interned| match interned.get(name) {
            Some(existing) => Name(existing.clone()),
            None => {
                let new: Rc<str> = name.into();
                interned.insert(new.clone());
                Name(new)
            }
        })
    }

    /// Dart's `identical`: whether both are the same interned string.
    pub fn is_identical(&self, other: &Name) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Display for Name {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Debug for Name {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A pair, dart's `Cons`. `car!` and `cdr!` change one in place, so both halves are `RefCell`s.
pub struct Cons {
    car: RefCell<Value>,
    cdr: RefCell<Value>,
}

impl Cons {
    pub fn new(car: Value, cdr: Value) -> Rc<Cons> {
        Rc::new(Cons {
            car: RefCell::new(car),
            cdr: RefCell::new(cdr),
        })
    }

    pub fn car(&self) -> Value {
        self.car.borrow().clone()
    }

    pub fn cdr(&self) -> Value {
        self.cdr.borrow().clone()
    }

    pub fn set_car(&self, value: Value) {
        *self.car.borrow_mut() = value;
    }

    pub fn set_cdr(&self, value: Value) {
        *self.cdr.borrow_mut() = value;
    }

    pub fn head(&self) -> Value {
        self.car()
    }

    /// The rest of the list, `Null` or a `Cons`. Dart throws a `StateError` for anything else.
    pub fn tail(&self) -> Result<Value, LispError> {
        match self.cdr() {
            tail @ (Value::Cons(_) | Value::Null) => Ok(tail),
            _ => Err(LispError::State(format!("{self} does not have a tail."))),
        }
    }
}

impl PartialEq for Cons {
    fn eq(&self, other: &Cons) -> bool {
        self.car() == other.car() && self.cdr() == other.cdr()
    }
}

/// Dart's `toString`: `(1 2 3)` for a list and `(1 2 . 3)` for one that doesn't end in `Null`.
impl Display for Cons {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "({}", self.car())?;
        let mut rest = self.cdr();
        loop {
            match rest {
                Value::Null => return write!(f, ")"),
                Value::Cons(cons) => {
                    write!(f, " {}", cons.car())?;
                    rest = cons.cdr();
                }
                other => return write!(f, " . {other})"),
            }
        }
    }
}

impl Debug for Cons {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

/// What dart throws while evaluating.
#[derive(Debug)]
pub enum LispError {
    /// The script doesn't parse: dart's `ParserException`.
    Parse(Failure),
    /// Dart's `ArgumentError`: an unknown binding, or a malformed `define` or `let`.
    Argument(String),
    /// Dart's `StateError`: the tail of a pair that isn't a list.
    State(String),
    /// A value of the wrong type, such as calling a number. Dart fails with a `TypeError` or a
    /// `NoSuchMethodError` from its `dynamic` calls.
    Type(String),
    /// An int `%` zero, dart's `IntegerDivisionByZeroException`.
    DivisionByZero,
}

impl Display for LispError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            LispError::Parse(failure) => write!(f, "{failure}"),
            LispError::Argument(message) | LispError::State(message) | LispError::Type(message) => {
                write!(f, "{message}")
            }
            LispError::DivisionByZero => write!(f, "Integer division by zero"),
        }
    }
}

impl std::error::Error for LispError {}
