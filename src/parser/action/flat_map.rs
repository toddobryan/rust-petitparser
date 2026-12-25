use crate::core::context::Context;
use crate::core::node::{KeyedFn, NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::marker::PhantomData;
use std::rc::Rc;

// `P2` is the parser produced on the fly by `f` for each parsed value, not a stored delegate,
// so it stays a generic parameter rather than becoming an `Rc<dyn Parser<..>>` field.
#[derive(Debug)]
pub struct FlatMapParser<P2, T, T2> {
    pub delegate: Rc<dyn Parser<T>>,
    pub f: KeyedFn<dyn Fn(&T) -> P2>,
    pub result_type: PhantomData<T2>,
}

impl<P2, T, T2> Clone for FlatMapParser<P2, T, T2> {
    fn clone(&self) -> Self {
        Self {
            delegate: self.delegate.clone(),
            f: self.f.clone(),
            result_type: PhantomData,
        }
    }
}

impl<P2: Debug, T: Debug + 'static, T2: Debug> ParserNode for FlatMapParser<P2, T, T2> {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::FlatMap { f: self.f.key }
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }
}

impl<P2, T, T2> Parser<T2> for FlatMapParser<P2, T, T2>
where
    P2: Parser<T2>,
    T: Debug + 'static,
    T2: Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<T2> {
        let result = self.delegate.parse_on(context)?;
        let mapped_result = (self.f.f)(&result.value).parse_on(&result.context)?;
        Ok(mapped_result)
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        let success = self.delegate.parse_on(context).ok()?;
        (self.f.f)(&success.value).fast_parse_on(&success.context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T2>> {
        Rc::new(Self {
            delegate: r.transformed(&self.delegate),
            f: self.f.clone(),
            result_type: PhantomData,
        })
    }
}
