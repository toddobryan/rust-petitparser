use crate::core::context::Context;
use crate::core::node::{KeyedFn, NodeKind, NodeShape, ParserNode, keyed_fn};
use crate::core::parser::Parser;
use crate::core::result::{Failure, ParseResult, Success};
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

pub type FactoryFn<T> = dyn Fn(&Context, Success<T>) -> ParseResult<T>;

#[derive(Clone)]
pub struct OnlyIfParser<T> {
    delegate: Rc<dyn Parser<T>>,
    predicate: KeyedFn<dyn Fn(&T) -> bool>,
    message: Option<String>,
    factory: Option<KeyedFn<FactoryFn<T>>>,
}

impl<T> Debug for OnlyIfParser<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OnlyIfParser")
            .field("delegate", &self.delegate)
            .field("predicate", &self.predicate)
            .field("message", &self.message)
            .field("factory", &self.factory)
            .finish()
    }
}

impl<T> OnlyIfParser<T>
where
    T: Debug + 'static,
{
    pub fn new(
        delegate: impl Parser<T>,
        predicate: impl Fn(&T) -> bool + 'static,
        message: Option<String>,
    ) -> Self {
        Self {
            delegate: Rc::new(delegate),
            predicate: keyed_fn!(predicate),
            message,
            factory: None,
        }
    }

    pub fn with_factory(
        mut self,
        factory: impl Fn(&Context, Success<T>) -> ParseResult<T> + 'static,
    ) -> Self {
        self.factory = Some(keyed_fn!(factory));
        self
    }

    fn make_factory(&self, context: &Context, result: Success<T>) -> ParseResult<T> {
        match &self.factory {
            Some(factory) => (factory.f)(context, result),
            None => Err(Failure {
                context: context.clone(),
                message: self
                    .message
                    .clone()
                    .unwrap_or(format!("unexpected `{:?}`", result.value)),
            }),
        }
    }
}

impl<T: Debug + 'static> ParserNode for OnlyIfParser<T> {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::OnlyIf {
            predicate: self.predicate.key,
            factory: self.factory.as_ref().map(|f| f.key),
            message: self.message.as_deref(),
        }
    }
}

impl<T> Parser<T> for OnlyIfParser<T>
where
    T: Clone + Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        let result = self.delegate.parse_on(context)?;
        if !(self.predicate.f)(&result.value) {
            self.make_factory(context, result)
        } else {
            Ok(result)
        }
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(Self {
            delegate: r.transformed(&self.delegate),
            predicate: self.predicate.clone(),
            message: self.message.clone(),
            factory: self.factory.clone(),
        })
    }
}
