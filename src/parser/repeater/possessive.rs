use crate::core::context::{Context, HasContext};
use crate::core::node::{NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct PossessiveRepeatingParser<T> {
    pub delegate: Rc<dyn Parser<T>>,
    pub min: usize,
    pub max: Option<usize>,
}

impl<T: Debug + 'static> ParserNode for PossessiveRepeatingParser<T> {
    fn shape(&self) -> NodeShape {
        NodeShape::repeat(NodeShape::Child(self.delegate.clone()), self.min, self.max)
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::PossessiveRepeating {
            min: self.min,
            max: self.max,
        }
    }
}

impl<T> Parser<Vec<T>> for PossessiveRepeatingParser<T>
where
    T: Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<Vec<T>> {
        let mut elements: Vec<T> = vec![];
        let mut ctx: Context = context.clone();

        while elements.len() < self.min {
            let result = self.delegate.parse_on(&ctx)?;
            assert!(
                ctx.position() < result.position(),
                "{:?} must always consume",
                self.delegate
            );
            elements.push(result.value);
            ctx = result.context;
        }
        while self.max.is_none() || elements.len() < self.max.unwrap() {
            let result = self.delegate.parse_on(&ctx);
            match result {
                Ok(s) => {
                    assert!(
                        ctx.position() < s.position(),
                        "{:?} must always consume",
                        self.delegate
                    );
                    elements.push(s.value);
                    ctx = s.context;
                }
                Err(_) => break,
            }
        }
        ctx.success(elements)
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        let mut count: usize = 0;
        let mut current = context.position();
        while count < self.min {
            let new_pos: usize = self
                .delegate
                .fast_parse_on(&context.with_position(current))?;
            assert!(current < new_pos, "{:?} must always consume", self.delegate);
            count += 1;
            current = new_pos;
        }
        while self.max.is_none() || count < self.max.unwrap() {
            let result: Option<usize> =
                self.delegate.fast_parse_on(&context.with_position(current));
            match result {
                None => break,
                Some(new_pos) => {
                    assert!(current < new_pos, "{:?} must always consume", self.delegate);
                    count += 1;
                    current = new_pos;
                }
            }
        }
        Some(current)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<Vec<T>>> {
        Rc::new(PossessiveRepeatingParser {
            delegate: r.transformed(&self.delegate),
            min: self.min,
            max: self.max,
        })
    }
}
