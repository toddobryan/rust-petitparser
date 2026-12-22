use crate::core::context::{Context, HasContext};
use crate::core::parser::Parser;
use std::fmt::Debug;
use std::marker::PhantomData;

pub struct MatchesIterator<T, P> {
    pub parser: P,
    pub context: Context,
    pub overlapping: bool,
    start: usize,
    _parsed: PhantomData<T>,
}

impl<T, P> Iterator for MatchesIterator<T, P>
where
    P: Parser<T>,
    T: Debug + 'static,
{
    type Item = T;

    fn next(&mut self) -> Option<Self::Item> {
        while self.start <= self.context.buffer().len() {
            let context = self.context.with_position(self.start);
            match self.parser.parse_on(&context) {
                Ok(s) => {
                    if self.overlapping || self.start == s.position() {
                        self.start += 1;
                    } else {
                        self.start = s.position();
                    }
                    return Some(s.value);
                }
                Err(_) => {
                    self.start += 1;
                }
            }
        }
        None
    }
}

pub struct MatchesIterable<T, P> {
    pub parser: P,
    pub context: Context,
    pub overlapping: bool,
    pub parser_type: PhantomData<T>,
}

impl<T, P> IntoIterator for MatchesIterable<T, P>
where
    P: Parser<T>,
    T: Debug + 'static,
{
    type Item = T;
    type IntoIter = MatchesIterator<Self::Item, P>;

    fn into_iter(self) -> Self::IntoIter {
        MatchesIterator {
            parser: self.parser,
            start: self.context.position(),
            context: self.context,
            overlapping: self.overlapping,
            _parsed: PhantomData,
        }
    }
}
