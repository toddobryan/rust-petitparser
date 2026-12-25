use crate::core::context::Context;
use crate::core::node::{NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::{Failure, ParseResult, Success};
use crate::prelude::HasContext;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct AndParser<T> {
    pub delegate: Rc<dyn Parser<T>>,
}

impl<T: Debug + 'static> ParserNode for AndParser<T> {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::And
    }
}

impl<T> Parser<T> for AndParser<T>
where
    T: Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        let result = self.delegate.parse_on(context);
        match result {
            Ok(success) => Ok(Success {
                context: context.clone(),
                value: success.value,
            }),
            Err(failure) => Err(failure),
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate
            .fast_parse_on(context)
            .map(|_| context.position())
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(AndParser {
            delegate: r.transformed(&self.delegate),
        })
    }
}

#[derive(Debug, Clone)]
pub struct NotParser<T> {
    pub delegate: Rc<dyn Parser<T>>,
    pub message: String,
}

impl<T: Debug + 'static> ParserNode for NotParser<T> {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Not {
            message: &self.message,
        }
    }
}

impl<T> Parser<Failure> for NotParser<T>
where
    T: Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<Failure> {
        let result = self.delegate.parse_on(context);
        match result {
            Ok(_) => context.failure(self.message.clone()),
            Err(failure) => context.success(failure),
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        match self.delegate.fast_parse_on(context) {
            Some(_) => None,
            None => Some(context.position()),
        }
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<Failure>> {
        Rc::new(NotParser {
            delegate: r.transformed(&self.delegate),
            message: self.message.clone(),
        })
    }
}
