use crate::core::context::{Context, HasContext};
use crate::core::node::{KeyedFn, NodeKind, NodeShape, ParserNode, keyed_fn};
use crate::core::parser::Parser;
use crate::core::result::{Failure, ParseResult};
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

/// Matches the next `length` chars when `predicate` accepts them, and returns them.
#[derive(Clone)]
pub struct PredicateParser {
    pub length: usize,
    predicate: KeyedFn<dyn Fn(&str) -> bool>,
    pub message: String,
}

impl Debug for PredicateParser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PredicateParser")
            .field("length", &self.length)
            .field("predicate", &self.predicate)
            .field("message", &self.message)
            .finish()
    }
}

impl PredicateParser {
    /// A parser for the next `length` chars, which fails with `message` unless `predicate` accepts
    /// them.
    pub fn new(
        length: usize,
        predicate: impl Fn(&str) -> bool + 'static,
        message: impl Into<String>,
    ) -> Self {
        Self {
            length,
            predicate: keyed_fn!(predicate),
            message: message.into(),
        }
    }

    pub fn with_message(&self, message: String) -> Self {
        Self {
            length: self.length,
            predicate: self.predicate.clone(),
            message,
        }
    }
}

impl ParserNode for PredicateParser {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf { nullable: false }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Predicate {
            predicate: self.predicate.key,
            length: self.length,
            message: &self.message,
        }
    }

    fn is_result_producing(&self) -> bool {
        matches!(
            self.kind(),
            NodeKind::Constant { .. }
                | NodeKind::Input { .. }
                | NodeKind::Map(_)
                | NodeKind::ElementsAt { .. }
                | NodeKind::Pick { .. }
                | NodeKind::Token
                | NodeKind::OnlyIf { .. }
        )
    }

    fn identity(&self) -> crate::core::node::PtrKey {
        (self as *const Self).cast()
    }
}

impl Parser<String> for PredicateParser {
    fn parse_on(&self, context: &Context) -> ParseResult<String> {
        let start = context.position();
        let end = start + self.length;
        if end <= context.buffer().len() {
            let substring: String = context.buffer()[start..end].iter().collect();
            if (self.predicate.f)(&substring) {
                context.success_with_position(substring, context.position() + self.length)
            } else {
                Err(Failure {
                    context: context.clone(),
                    message: self.message.clone(),
                })
            }
        } else {
            Err(Failure {
                context: context.clone(),
                message: self.message.clone(),
            })
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        let end = context.position() + self.length;
        if end <= context.buffer().len() {
            let substring: String = context.buffer()[context.position()..end].iter().collect();
            if (self.predicate.f)(&substring) {
                return Some(end);
            }
        }
        None
    }

    fn rebuild(self: Rc<Self>, _r: &mut Rebuilder<'_>) -> Rc<dyn Parser<String>> {
        self
    }
}
