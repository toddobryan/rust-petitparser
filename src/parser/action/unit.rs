use std::fmt::Debug;
use std::rc::Rc;

use crate::core::{
    context::Context,
    kind::ParserKind,
    parser::{HasChildren, Parser},
    result::{ParseResult, Success},
};
use crate::reflection::transform::Rebuilder;

/// Matches what its delegate does, but discards the value and returns `()`.
///
/// Unlike [`ConstantParser`](crate::parser::action::constant::ConstantParser), it compares equal to
/// another `UnitParser` with an equal delegate, and the linter doesn't count its `()` as a result.
#[derive(Debug)]
pub struct UnitParser<T> {
    pub delegate: Rc<dyn Parser<T>>,
}

impl<T: Debug + 'static> HasChildren for UnitParser<T> {
    fn kind(&self) -> ParserKind<'_> {
        ParserKind::Unit
    }

    fn children(&self) -> Vec<Rc<dyn HasChildren>> {
        vec![self.delegate.clone()]
    }
}

impl<T: Debug + 'static> Parser<()> for UnitParser<T> {
    fn parse_on(&self, context: &Context) -> ParseResult<()> {
        self.delegate.parse_on(context).map(|s| Success {
            context: s.context,
            value: (),
        })
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate.fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<()>> {
        Rc::new(UnitParser {
            delegate: r.transformed(&self.delegate),
        })
    }
}
