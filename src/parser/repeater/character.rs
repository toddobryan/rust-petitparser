use crate::core::{node::NodeShape, quote::quoted_char};
use std::fmt::Debug;
use std::rc::Rc;

use crate::core::{
    context::{Context, HasContext},
    node::{KeyedFn, NodeKind, ParserNode},
    parser::Parser,
    result::ParseResult,
};
use crate::reflection::transform::Rebuilder;

#[derive(Clone)]
pub struct CharacterRepeatingParser {
    pub(crate) test: KeyedFn<dyn Fn(char) -> bool>,
    pub description: String,
    pub message: Option<String>,
    pub min: usize,
    pub max: Option<usize>,
}

impl CharacterRepeatingParser {
    fn message_for(&self, found: Option<char>) -> String {
        if let Some(m) = &self.message {
            m.clone()
        } else {
            match found {
                Some(c) => format!(
                    "expected {}, but found {}",
                    self.description,
                    quoted_char(c)
                ),
                None => format!("expected {}, but reached end of input", self.description),
            }
        }
    }
}

impl Debug for CharacterRepeatingParser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CharacterRepeatingParser")
            .field("test", &self.test)
            .field("description", &self.description)
            .field("message", &self.message)
            .field("min", &self.min)
            .field("max", &self.max)
            .finish()
    }
}

impl ParserNode for CharacterRepeatingParser {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf {
            nullable: self.min == 0,
        }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::CharacterRepeating {
            test: self.test.key,
            message: self.message.as_deref(),
            min: self.min,
            max: self.max,
        }
    }
}

impl Parser<String> for CharacterRepeatingParser {
    fn parse_on(&self, context: &Context) -> ParseResult<String> {
        let buffer = context.buffer();
        let start = context.position();
        let end = buffer.len();
        let mut current: usize = context.position();
        let mut count: usize = 0;

        while (self.max.is_none() || count < self.max.unwrap())
            && current < end
            && (self.test.f)(buffer[current])
        {
            current += 1;
            count += 1;
        }

        if count >= self.min {
            context.success_with_position(buffer[start..current].iter().collect(), current)
        } else {
            context.failure_with_position(self.message_for(buffer.get(current).copied()), current)
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        let end = context.buffer().len();
        let mut current = context.position();
        let mut count = 0_usize;
        while (self.max.is_none() || count < self.max.unwrap())
            && current < end
            && (self.test.f)(context.buffer()[current])
        {
            current += 1;
            count += 1;
        }
        if count >= self.min {
            Some(current)
        } else {
            None
        }
    }

    fn rebuild(self: Rc<Self>, _r: &mut Rebuilder<'_>) -> Rc<dyn Parser<String>> {
        self
    }
}
