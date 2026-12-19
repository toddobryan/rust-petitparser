use crate::core::result::{Failure, ParseResult, Success};
use crate::core::token::position_string;
use std::fmt::{Debug, Display, Formatter};
use std::rc::Rc;

#[derive(Clone, PartialEq, Eq)]
pub struct Context {
    text: Rc<String>,
    buffer: Rc<[char]>,
    position: usize,
}

pub trait HasContext {
    fn text(&self) -> &Rc<String>;
    fn buffer(&self) -> &Rc<[char]>;
    fn position(&self) -> usize;

    fn success<T>(&self, value: T) -> ParseResult<T> {
        self.success_with_position(value, self.position())
    }

    fn success_with_position<T>(&self, value: T, position: usize) -> ParseResult<T> {
        check_position(self.buffer(), position);
        Ok(Success {
            context: Context {
                text: self.text().clone(),
                buffer: self.buffer().clone(),
                position,
            },
            value,
        })
    }

    fn failure<T>(&self, message: impl Into<String>) -> ParseResult<T> {
        self.failure_with_position(message, self.position())
    }

    fn failure_with_position<T>(
        &self,
        message: impl Into<String>,
        position: usize,
    ) -> ParseResult<T> {
        check_position(self.buffer(), position);
        Err(Failure {
            context: Context {
                text: self.text().clone(),
                buffer: self.buffer().clone(),
                position,
            },
            message: message.into(),
        })
    }

    fn with_position(&self, new_pos: usize) -> Context {
        check_position(self.buffer(), new_pos);
        Context {
            text: self.text().clone(),
            buffer: self.buffer().clone(),
            position: new_pos,
        }
    }

    fn to_position_string(&self) -> String {
        position_string(&Context {
            text: self.text().clone(),
            buffer: self.buffer().clone(),
            position: self.position(),
        })
    }
}

fn check_position(buffer: &[char], position: usize) {
    debug_assert!(
        position <= buffer.len(),
        "position {position} is past the end of the input (length {})",
        buffer.len()
    );
}

impl Context {
    pub fn new(input: &str, position: usize) -> Self {
        let buffer: Rc<[char]> = input.chars().collect::<Vec<_>>().into();
        assert!(
            position <= buffer.len(),
            "position {position} is past the end of the input (length {})",
            buffer.len()
        );
        Self {
            text: Rc::new(input.to_string()),
            buffer,
            position,
        }
    }
}

impl HasContext for Context {
    fn text(&self) -> &Rc<String> {
        &self.text
    }

    fn buffer(&self) -> &Rc<[char]> {
        &self.buffer
    }

    fn position(&self) -> usize {
        self.position
    }
}

impl Display for Context {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Context[{}={}]",
            self.position,
            self.to_position_string()
        )
    }
}

impl Debug for Context {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self)
    }
}
