use crate::core::context::{Context, HasContext};
use crate::core::node::{NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::{ParseResult, Success};
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

/// Collapses the delegate's matched span into the underlying `String`, discarding its value.
/// This is dart-petitparser's `FlattenParser` (constructed via `.flatten()`) — renamed here
/// since "flatten" reads as collapsing a nested structure, whereas this returns the raw
/// consumed input text. See [`crate::parser::ext::ParserExt::input`] for the constructor, and
/// its `.flatten()`/`.flatten_with_message()` aliases for anyone coming from dart.
#[derive(Clone, Debug)]
pub struct InputParser<T: Debug> {
    pub delegate: Rc<dyn Parser<T>>,
    pub message: Option<String>,
}

impl<T: Debug + 'static> ParserNode for InputParser<T> {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Input {
            message: self.message.as_deref(),
        }
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }
}

impl<T: Debug + 'static> Parser<String> for InputParser<T> {
    fn parse_on(&self, context: &Context) -> ParseResult<String> {
        match &self.message {
            Some(m) => {
                let position = self.delegate.fast_parse_on(context);
                match position {
                    None => context.failure(m.clone()),
                    Some(pos) => context.success_with_position(
                        context.buffer()[context.position()..pos].iter().collect(),
                        pos,
                    ),
                }
            }
            None => {
                let result = self.delegate.parse_on(context);
                match result {
                    Err(f) => Err(f),
                    Ok(s) => {
                        let substring = context.buffer()[context.position()..s.context.position()]
                            .iter()
                            .collect::<String>();
                        Ok(Success {
                            context: s.context.clone(),
                            value: substring,
                        })
                    }
                }
            }
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate.fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<String>> {
        Rc::new(Self {
            delegate: r.transformed(&self.delegate),
            message: self.message.clone(),
        })
    }
}
