use crate::core::context::{Context, HasContext};
use crate::core::node::{NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::rc::Rc;

pub fn eof() -> EndOfInputParser {
    EndOfInputParser {
        message: "end of input expected".to_string(),
    }
}

pub fn eof_with_message(message: String) -> EndOfInputParser {
    EndOfInputParser { message }
}

#[derive(Clone, Debug)]
pub struct EndOfInputParser {
    pub message: String,
}

impl ParserNode for EndOfInputParser {
    fn shape(&self) -> NodeShape {
        NodeShape::Leaf { nullable: false }
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::EndOfInput {
            message: &self.message,
        }
    }
}

impl Parser<()> for EndOfInputParser {
    fn parse_on(&self, context: &Context) -> ParseResult<()> {
        if context.position() < context.buffer().len() {
            context.failure(self.message.clone())
        } else {
            context.success(())
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        if context.position() < context.buffer().len() {
            None
        } else {
            Some(context.position())
        }
    }

    fn rebuild(self: Rc<Self>, _r: &mut Rebuilder<'_>) -> Rc<dyn Parser<()>> {
        self
    }
}
