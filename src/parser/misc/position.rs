use crate::core::context::{Context, HasContext};
use crate::core::node::{NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct PositionParser;

impl ParserNode for PositionParser {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf { nullable: true }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Position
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
