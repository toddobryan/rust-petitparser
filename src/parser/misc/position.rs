use crate::core::context::{Context, HasContext};
use crate::core::node::ParserKind;
use crate::core::parser::{Parser, ParserNode};
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct PositionParser;

impl ParserNode for PositionParser {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![]
    }

    fn kind(&self) -> ParserKind<'_> {
        ParserKind::Position
    }
}

impl Parser<usize> for PositionParser {
    fn parse_on(&self, context: &Context) -> ParseResult<usize> {
        context.success(context.position())
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        Some(context.position())
    }

    fn rebuild(self: Rc<Self>, _r: &mut Rebuilder<'_>) -> Rc<dyn Parser<usize>> {
        self
    }
}

pub fn position() -> PositionParser {
    PositionParser
}
