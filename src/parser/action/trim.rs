use std::fmt::Debug;
use std::rc::Rc;

use crate::core::{
    context::{Context, HasContext},
    node::{NodeKind, NodeShape, ParserNode},
    parser::Parser,
};
use crate::reflection::transform::Rebuilder;

#[derive(Clone, Debug)]
pub struct TrimmingParser<T, Bef, Aft> {
    pub delegate: Rc<dyn Parser<T>>,
    pub before: Rc<dyn Parser<Bef>>,
    pub after: Rc<dyn Parser<Aft>>,
}

impl<T: Debug + 'static, Bef: Debug + 'static, Aft: Debug + 'static> ParserNode
    for TrimmingParser<T, Bef, Aft>
{
    fn shape(&self) -> NodeShape {
        NodeShape::Seq(vec![
            NodeShape::repeat(NodeShape::Child(self.before.clone()), 0, None),
            NodeShape::Child(self.delegate.clone()),
            NodeShape::repeat(NodeShape::Child(self.after.clone()), 0, None),
        ])
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![
            self.before.clone(),
            self.delegate.clone(),
            self.after.clone(),
        ]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Trim
    }
}

impl<T, Bef, Aft> Parser<T> for TrimmingParser<T, Bef, Aft>
where
    T: Debug + 'static,
    Bef: Debug + 'static,
    Aft: Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> crate::prelude::ParseResult<T> {
        let pos_after_prefix = trim(self.before.as_ref(), context);
        let result = self
            .delegate
            .parse_on(&context.with_position(pos_after_prefix))?;
        let end_pos = trim(self.after.as_ref(), &result.context);
        result.context.success_with_position(result.value, end_pos)
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        let pos_after_prefix = trim(self.before.as_ref(), context);
        let pos_after_delegate = self
            .delegate
            .fast_parse_on(&context.with_position(pos_after_prefix))?;
        Some(trim(
            self.after.as_ref(),
            &context.with_position(pos_after_delegate),
        ))
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(TrimmingParser {
            delegate: r.transformed(&self.delegate),
            before: r.transformed(&self.before),
            after: r.transformed(&self.after),
        })
    }
}

fn trim<X: Debug + 'static>(parser: &dyn Parser<X>, context: &Context) -> usize {
    let mut pos = context.position();
    loop {
        match parser.fast_parse_on(&context.with_position(pos)) {
            None => {
                break pos;
            }
            Some(new_pos) => {
                assert!(pos < new_pos, "{:?} must always consume", parser);
                pos = new_pos;
            }
        }
    }
}
