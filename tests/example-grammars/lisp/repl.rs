//! `evalInteractive` from dart's `bin/lisp/lisp.dart`. The command line around it isn't ported,
//! since the examples here are tests, not binaries.

use std::io::{self, BufRead, Write};
use std::rc::Rc;

use rust_petitparser::prelude::*;

use super::environment::Environment;
use super::evaluator::eval_string;
use super::value::{LispError, Value};

/// Reads lines from `input` and evaluates each, writing `=> value` to `output`, or the error to
/// `error`, and a `>> ` prompt before each line.
pub fn eval_interactive(
    parser: &impl Parser<Vec<Value>>,
    env: &Rc<Environment>,
    input: impl BufRead,
    output: &mut impl Write,
    error: &mut impl Write,
) -> io::Result<()> {
    write!(output, ">> ")?;
    output.flush()?;
    for line in input.lines() {
        match eval_string(parser, env, &line?) {
            Ok(value) => writeln!(output, "=> {value}")?,
            Err(e @ LispError::Parse(_)) => writeln!(error, "Parser error: {e}")?,
            Err(e @ LispError::Argument(_)) => writeln!(error, "Argument error: {e}")?,
            Err(e @ LispError::State(_)) => writeln!(error, "State error: {e}")?,
            Err(e @ LispError::Type(_)) => writeln!(error, "Type error: {e}")?,
            Err(e @ LispError::DivisionByZero) => writeln!(error, "{e}")?,
        }
        write!(output, ">> ")?;
        output.flush()?;
    }
    Ok(())
}
