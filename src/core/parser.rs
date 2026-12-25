use crate::core::context::{Context, HasContext};
use crate::core::node::ParserNode;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

/// A parser whose successful parses produce a `T`.
///
/// `T` has to implement `Debug`, so the debug tools can print the value of any parse. A type that
/// can't derive `Debug` can be wrapped in one that implements it by hand. A value that isn't
/// `Debug` is rejected where it's made, here by `map`:
///
/// ```compile_fail
/// use rust_petitparser::prelude::*;
///
/// struct Opaque;
///
/// let parser = char('a').map(|_| Opaque);
/// ```
pub trait Parser<T: Debug + 'static>: Debug + ParserNode + 'static {
    fn parse_on(&self, context: &Context) -> ParseResult<T>;

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.parse_on(context).ok().map(|s| s.context.position())
    }

    fn parse(&self, input: &str) -> ParseResult<T> {
        self.parse_on(&Context::new(input, 0))
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>>;
}

impl<T: Debug + 'static, P: Parser<T> + ?Sized> Parser<T> for Rc<P> {
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        (**self).parse_on(context)
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        (**self).fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        P::rebuild(Rc::clone(&self), r)
    }
}
