use crate::{
    core::{
        context::Context,
        node::{NodeKind, NodeShape, ParserNode},
        parser::Parser,
        result::{Failure, ParseResult},
    },
    reflection::transform::Rebuilder,
};
use std::{fmt::Debug, rc::Rc};

pub trait Hook {
    fn enter(&self, context: &Context);
    fn exit(&self, context: &Context, outcome: Outcome<'_>);
}

pub enum Outcome<'a> {
    Success {
        context: &'a Context,
        value: &'a dyn Debug,
    },
    Failure(&'a Failure),
}

impl<'a> Outcome<'a> {
    pub(crate) fn from_result<T: Debug>(result: &'a ParseResult<T>) -> Self {
        match result {
            Ok(success) => Outcome::Success {
                context: &success.context,
                value: &success.value,
            },
            Err(failure) => Outcome::Failure(failure),
        }
    }
}

pub(crate) struct HookedParser<T> {
    pub(crate) delegate: Rc<dyn Parser<T>>,
    pub(crate) hook: Rc<dyn Hook>,
}

impl<T> Debug for HookedParser<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HookedParser")
            .field("delegate", &self.delegate)
            .finish_non_exhaustive()
    }
}

impl<T: Debug + 'static> Parser<T> for HookedParser<T> {
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        self.hook.enter(context);
        let result = self.delegate.parse_on(context);
        self.hook.exit(context, Outcome::from_result(&result));
        result
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(HookedParser {
            delegate: r.transformed(&self.delegate),
            hook: self.hook.clone(),
        })
    }
}

impl<T: Debug + 'static> ParserNode for HookedParser<T> {
    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Hooked
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }
}
