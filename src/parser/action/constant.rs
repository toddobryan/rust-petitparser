use crate::core::context::Context;
use crate::core::node::{NeverEq, NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::{ParseResult, Success};
use crate::reflection::transform::Rebuilder;
use std::any::TypeId;
use std::fmt::Debug;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct ConstantParser<T, V> {
    pub delegate: Rc<dyn Parser<T>>,
    pub value: V,
}

impl<T: Debug + 'static, V: Debug + 'static> ParserNode for ConstantParser<T, V> {
    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Constant {
            value: NeverEq,
            is_unit: TypeId::of::<V>() == TypeId::of::<()>(),
        }
    }
}

impl<T, V> Parser<V> for ConstantParser<T, V>
where
    T: Debug + 'static,
    V: Clone + Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<V> {
        self.delegate.parse_on(context).map(|s| Success {
            context: s.context,
            value: self.value.clone(),
        })
    }

    // The replacement value doesn't depend on the delegate's value, so the fast path never
    // needs to clone `self.value` — it only needs to know where the delegate stopped.
    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate.fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<V>> {
        Rc::new(Self {
            delegate: r.transformed(&self.delegate),
            value: self.value.clone(),
        })
    }
}
