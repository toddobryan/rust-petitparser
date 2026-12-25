use crate::core::context::{Context, HasContext};
use crate::core::node::{NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::{self, Debug, Formatter};
use std::marker::PhantomData;
use std::rc::Rc;

/// Always fails, as a parser of any value type `T`: dart's `failure<R>()`.
pub struct FailureParser<T> {
    message: Option<String>,
    result_type: PhantomData<T>,
}

// By hand, since deriving would require `T: Clone` and `T: Debug`, and no `T` is stored.
impl<T> Clone for FailureParser<T> {
    fn clone(&self) -> Self {
        FailureParser {
            message: self.message.clone(),
            result_type: PhantomData,
        }
    }
}

impl<T> Debug for FailureParser<T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("FailureParser")
            .field("message", &self.message)
            .finish()
    }
}

impl<T: Debug + 'static> Parser<T> for FailureParser<T> {
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        context.failure(
            self.message
                .clone()
                .unwrap_or("unable to parse".to_string()),
        )
    }

    fn rebuild(self: Rc<Self>, _r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        self
    }
}

impl<T> ParserNode for FailureParser<T> {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf { nullable: false }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Failure {
            message: self.message.as_deref(),
        }
    }
}

/// A parser that always fails with "unable to parse". Its value type comes from where it's
/// used, such as the other alternatives of a `choice!`; if nothing there fixes it, use
/// [`failure_unit`].
pub fn failure<T>() -> FailureParser<T> {
    FailureParser {
        message: None,
        result_type: PhantomData,
    }
}

/// [`failure`] for a parser of `()`, for where nothing fixes the value type, as in a test.
pub fn failure_unit() -> FailureParser<()> {
    failure()
}

/// A parser that always fails with `message`. As with [`failure`], its value type comes from
/// where it's used; write `failure_with_message::<()>(..)` if nothing fixes it.
pub fn failure_with_message<T>(message: String) -> FailureParser<T> {
    FailureParser {
        message: Some(message),
        result_type: PhantomData,
    }
}
