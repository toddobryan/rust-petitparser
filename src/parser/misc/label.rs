use crate::core::context::Context;
use crate::core::node::{NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct LabeledParser<T> {
    pub delegate: Rc<dyn Parser<T>>,
    pub label: String,
}

impl<T: Clone + Debug + 'static> ParserNode for LabeledParser<T> {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Labeled { label: &self.label }
    }
}

impl<T> Parser<T> for LabeledParser<T>
where
    T: Clone + Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        self.delegate.parse_on(context).map_err(|mut f| {
            f.message = self.label.clone();
            f
        })
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate.fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(LabeledParser {
            delegate: r.transformed(&self.delegate),
            label: self.label.clone(),
        })
    }
}
