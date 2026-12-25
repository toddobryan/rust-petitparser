use crate::core::context::{Context, HasContext};
use crate::core::node::{NeverEq, NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct EpsilonParser<T: Clone + Debug> {
    pub result: T,
}

impl<T: Clone + Debug> ParserNode for EpsilonParser<T> {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf { nullable: true }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Epsilon(NeverEq)
    }
}

impl<T> Parser<T> for EpsilonParser<T>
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

pub fn epsilon() -> EpsilonParser<()> {
    EpsilonParser { result: () }
}

pub fn epsilon_with<T: Clone + Debug>(result: T) -> EpsilonParser<T> {
    EpsilonParser { result }
}
