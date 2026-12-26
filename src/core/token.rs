use crate::core::context::{Context, HasContext, check_position};
use crate::core::location::{TextLocation, location_at};
use std::cmp::{max, min};
use std::fmt::{Debug, Display};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token<T> {
    pub value: T,
    pub context: Context,
    end: usize,
}

impl<T> Token<T> {
    /// Makes a token for the input from `context`'s position up to `end`. Debug builds panic if the
    /// start is after the end, or the end is past the end of the input.
    pub fn new(value: T, context: Context, end: usize) -> Self {
        debug_assert!(
            end >= context.position(),
            "token start {} is after its end {}",
            context.position(),
            end
        );
        check_position(context.buffer(), end);
        Self {
            value,
            context,
            end,
        }
    }

    pub fn start(&self) -> usize {
        self.context.position()
    }

    /// The position just after the token's last char.
    pub fn end(&self) -> usize {
        self.end
    }

    /// Where the token is in the input, in chars. It's empty if the parser consumed nothing.
    pub fn range(&self) -> Range<usize> {
        self.start()..self.end
    }

    pub fn input(&self) -> &[char] {
        &self.context.buffer()[self.context.position()..self.end]
    }

    pub fn length(&self) -> usize {
        self.end - self.context.position()
    }

    /// The line and column where the token starts.
    pub fn start_location(&self) -> TextLocation {
        self.context.location()
    }

    /// The line and column just after the token's last char.
    pub fn end_location(&self) -> TextLocation {
        location_at(self.context.buffer(), self.end)
    }

    /// Changes the value with `f`, and keeps the same place in the input.
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Token<U> {
        Token {
            value: f(self.value),
            context: self.context,
            end: self.end,
        }
    }

    pub fn join(tokens: impl IntoIterator<Item = Token<T>>) -> Token<Vec<T>> {
        let mut iter = tokens.into_iter();
        let first_token = iter
            .next()
            .expect("Token::join requires at least one token");
        let buffer = first_token.context.buffer().clone();
        let mut start: usize = first_token.context.position();
        let mut end: usize = first_token.end;
        let mut values: Vec<T> = vec![first_token.value];

        for tok in iter {
            assert!(
                tok.context.buffer() == &buffer,
                "Token::join requires all tokens use the same buffer"
            );
            start = min(start, tok.context.position());
            end = max(end, tok.end);
            values.push(tok.value);
        }
        Token {
            value: values,
            context: first_token.context.with_position(start),
            end,
        }
    }
}

impl<T: Display> Display for Token<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Token[{}]: {}", self.context.location(), self.value)
    }
}
