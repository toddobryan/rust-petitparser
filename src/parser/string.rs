use std::{iter::zip, rc::Rc};

use crate::core::node::NodeShape;
use crate::core::quote::quoted;
use crate::reflection::transform::Rebuilder;
use crate::{
    core::{
        context::{Context, HasContext},
        node::{NodeKind, ParserNode},
        parser::Parser,
        result::{Failure, ParseResult},
    },
    parser::character::chars_eq_ignore_case,
};

#[derive(Clone, Debug)]
pub struct StringParser {
    pub literal: String,
    pub chars: Box<[char]>,
    pub message: String,
    pub ignore_case: bool,
}

impl StringParser {
    pub fn with_message(&self, message: String) -> Self {
        StringParser {
            message,
            ..self.clone()
        }
    }

    /// The position just past the literal, if it matches at the context's position.
    fn match_len(&self, context: &Context) -> Option<usize> {
        // `get` instead of indexing, so a start past the end fails instead of panicking.
        let rest = context.buffer().get(context.position()..)?;
        let len = self.chars.len();
        let matched = if self.ignore_case {
            // zip stops at the shorter side, so check the length first.
            rest.len() >= len
                && zip(rest, self.chars.iter()).all(|(&a, &b)| chars_eq_ignore_case(a, b))
        } else {
            rest.starts_with(&self.chars)
        };
        matched.then_some(context.position() + len)
    }
}

impl ParserNode for StringParser {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf {
            nullable: self.literal.is_empty(),
        }
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::String {
            literal: &self.literal,
            message: &self.message,
            ignore_case: self.ignore_case,
        }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![]
    }
}

impl Parser<String> for StringParser {
    fn parse_on(&self, context: &Context) -> ParseResult<String> {
        match self.match_len(context) {
            Some(end) => {
                let value = if self.ignore_case {
                    context.buffer()[context.position()..end].iter().collect()
                } else {
                    self.literal.clone()
                };
                context.success_with_position(value, end)
            }
            None => Err(Failure {
                context: context.clone(),
                message: self.message.clone(),
            }),
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.match_len(context)
    }

    fn rebuild(self: Rc<Self>, _r: &mut Rebuilder<'_>) -> Rc<dyn Parser<String>> {
        self
    }
}

pub fn string(literal: &str) -> StringParser {
    let chars: Box<[char]> = literal.chars().collect();
    StringParser {
        literal: literal.to_string(),
        chars,
        message: format!("{} expected", quoted(literal)),
        ignore_case: false,
    }
}

pub fn string_ignore_case(literal: &str) -> StringParser {
    let chars: Box<[char]> = literal.chars().collect();
    StringParser {
        literal: literal.to_string(),
        chars,
        message: format!("{} (case-insensitive) expected", quoted(literal)),
        ignore_case: true,
    }
}
