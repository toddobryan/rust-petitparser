use std::fmt::Debug;
use std::rc::Rc;

use crate::core::{
    context::{Context, HasContext},
    node::{NeverEq, NodeKind, NodeShape, ParserNode},
    parser::Parser,
    result::ParseResult,
};
use crate::reflection::transform::Rebuilder;

/// Runs `delegate` once and returns `Some` of its value, or `None` without consuming anything if it
/// fails. Built by `opt()`.
///
/// Dart has one class for this and [`OptionalWithParser`], with `null` as the fallback value. A
/// fallback has to be cloned each time it's returned, so sharing a struct here would make `opt()`
/// need `T: Clone`.
#[derive(Clone, Debug)]
pub struct OptionalParser<T> {
    pub delegate: Rc<dyn Parser<T>>,
}

impl<T: Debug + 'static> Parser<Option<T>> for OptionalParser<T> {
    fn parse_on(&self, context: &Context) -> ParseResult<Option<T>> {
        match self.delegate.parse_on(context) {
            Err(_) => context.success(None),
            Ok(ok) => ok.context.success(Some(ok.value)),
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate
            .fast_parse_on(context)
            .or(Some(context.position()))
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<Option<T>>> {
        Rc::new(OptionalParser {
            delegate: r.transformed(&self.delegate),
        })
    }
}

impl<T: Debug + 'static> ParserNode for OptionalParser<T> {
    fn shape(&self) -> NodeShape {
        NodeShape::repeat(NodeShape::Child(self.delegate.clone()), 0, Some(1))
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Optional { otherwise: None }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }
}

/// Runs `delegate` once and returns its value, or a clone of `otherwise` without consuming anything
/// if it fails. Built by `opt_with()`.
#[derive(Clone, Debug)]
pub struct OptionalWithParser<T> {
    pub delegate: Rc<dyn Parser<T>>,
    pub otherwise: T,
}

impl<T: Clone + Debug + 'static> Parser<T> for OptionalWithParser<T> {
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        match self.delegate.parse_on(context) {
            Ok(ok) => Ok(ok),
            Err(_) => context.success(self.otherwise.clone()),
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate
            .fast_parse_on(context)
            .or(Some(context.position()))
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(OptionalWithParser {
            delegate: r.transformed(&self.delegate),
            otherwise: self.otherwise.clone(),
        })
    }
}

impl<T: Debug + 'static> ParserNode for OptionalWithParser<T> {
    fn shape(&self) -> NodeShape {
        NodeShape::repeat(NodeShape::Child(self.delegate.clone()), 0, Some(1))
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Optional {
            otherwise: Some(NeverEq),
        }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }
}
