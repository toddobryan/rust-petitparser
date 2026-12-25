use crate::core::context::{Context, HasContext};
use crate::core::node::{NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct LazyRepeatingParser<T, L> {
    pub delegate: Rc<dyn Parser<T>>,
    pub limit: Rc<dyn Parser<L>>,
    pub min: usize,
    pub max: Option<usize>,
}

impl<T: Debug + 'static, L: Debug + 'static> ParserNode for LazyRepeatingParser<T, L> {
    fn shape(&self) -> NodeShape {
        NodeShape::Seq(vec![
            NodeShape::repeat(NodeShape::Child(self.delegate.clone()), self.min, self.max),
            NodeShape::Lookahead(Box::new(NodeShape::Child(self.limit.clone()))),
        ])
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone(), self.limit.clone()]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::LazyRepeating {
            min: self.min,
            max: self.max,
        }
    }
}

impl<T, L> Parser<Vec<T>> for LazyRepeatingParser<T, L>
where
    T: Debug + 'static,
    L: Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<Vec<T>> {
        let mut elements: Vec<T> = Vec::new();
        let mut current = context.clone();

        while elements.len() < self.min {
            let result = self.delegate.parse_on(&current)?;
            assert!(
                current.position() < result.position(),
                "{:?} must always consume",
                self.delegate
            );
            elements.push(result.value);
            current = result.context;
        }
        loop {
            let limiter = self.limit.parse_on(&current);
            match limiter {
                Ok(_) => return current.success(elements),
                Err(f) => {
                    if self.max.is_some() && elements.len() >= self.max.unwrap() {
                        return Err(f);
                    } else {
                        let result = self.delegate.parse_on(&current);
                        match result {
                            Err(_) => return Err(f),
                            Ok(success) => {
                                assert!(
                                    current.position() < success.position(),
                                    "{:?} must always consume",
                                    self.delegate
                                );
                                current = success.context;
                                elements.push(success.value);
                            }
                        }
                    }
                }
            }
        }
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        let mut count: usize = 0;
        let mut current: usize = context.position();
        while count < self.min {
            let result = self
                .delegate
                .fast_parse_on(&context.with_position(current))?;
            assert!(current < result, "{:?} must always consume", self.delegate);
            current = result;
            count += 1;
        }
        loop {
            let limiter = self.limit.fast_parse_on(&context.with_position(current));
            match limiter {
                Some(_) => return Some(current),
                None => {
                    if self.max.is_some() && count >= self.max.unwrap() {
                        return None;
                    }
                    let result = self
                        .delegate
                        .fast_parse_on(&context.with_position(current))?;
                    assert!(current < result, "{:?} must always consume", self.delegate);
                    current = result;
                    count += 1;
                }
            }
        }
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<Vec<T>>> {
        Rc::new(LazyRepeatingParser {
            delegate: r.transformed(&self.delegate),
            limit: r.transformed(&self.limit),
            min: self.min,
            max: self.max,
        })
    }
}
