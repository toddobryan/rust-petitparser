use crate::core::context::Context;
use crate::core::node::{NeverEq, NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::{ParseResult, Success};
use crate::reflection::transform::Rebuilder;
use std::fmt::{Debug, Formatter};
use std::rc::Rc;

pub struct MapParser<T, F> {
    pub delegate: Rc<dyn Parser<T>>,
    pub f: Rc<F>,
}

impl<T, F> Clone for MapParser<T, F> {
    fn clone(&self) -> Self {
        Self {
            delegate: Rc::clone(&self.delegate),
            f: Rc::clone(&self.f),
        }
    }
}

impl<T: 'static, F> Debug for MapParser<T, F> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MapParser")
            .field("delegate", &self.delegate)
            .field("f", &"<mapping function>")
            .finish()
    }
}

impl<T: 'static, F> ParserNode for MapParser<T, F> {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Map(NeverEq)
    }
}

impl<T, U, F> Parser<U> for MapParser<T, F>
where
    T: Debug + 'static,
    U: Debug + 'static,
    F: Fn(T) -> U + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<U> {
        self.delegate.parse_on(context).map(|s| Success {
            context: s.context,
            value: (self.f)(s.value),
        })
    }

    // `fast_parse_on` only needs the resulting position, never the mapped value, so the
    // mapping function `f` never needs to run on this path.
    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate.fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<U>> {
        Rc::new(Self {
            delegate: r.transformed(&self.delegate),
            f: Rc::clone(&self.f),
        })
    }
}
