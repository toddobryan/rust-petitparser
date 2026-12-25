use crate::core::context::{Context, HasContext};
use crate::core::node::{NeverEq, NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub struct SuccessParser<T: Clone + Debug> {
    result: T,
}

impl<T> Parser<T> for SuccessParser<T>
where
    T: Clone + Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        context.success(self.result.clone())
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        Some(context.position())
    }

    fn rebuild(self: Rc<Self>, _r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        self
    }
}

impl<T: Clone + Debug> ParserNode for SuccessParser<T> {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf { nullable: true }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Success(NeverEq)
    }
}

pub fn success<T: Clone + Debug>(result: T) -> SuccessParser<T> {
    SuccessParser { result }
}
