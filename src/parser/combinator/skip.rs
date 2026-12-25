use crate::core::context::{Context, HasContext};
use crate::core::node::{NodeKind, NodeShape, ParserNode};
use crate::core::parser::Parser;
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct SkipParser<Aft, Bef, T> {
    pub delegate: Rc<dyn Parser<T>>,
    pub before: Rc<dyn Parser<Bef>>,
    pub after: Rc<dyn Parser<Aft>>,
}

impl<Aft: Debug + 'static, Bef: Debug + 'static, T: Debug + 'static> ParserNode
    for SkipParser<Aft, Bef, T>
{
    fn shape(&self) -> NodeShape {
        NodeShape::Seq(vec![
            NodeShape::Child(self.before.clone()),
            NodeShape::Child(self.delegate.clone()),
            NodeShape::Child(self.after.clone()),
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
        NodeKind::Skip
    }
}

impl<Aft, Bef, T> Parser<T> for SkipParser<Aft, Bef, T>
where
    T: Debug + 'static,
    Bef: Debug + 'static,
    Aft: Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        let before = self.before.parse_on(context)?;
        let result = self.delegate.parse_on(&before.context)?;

        let after = self.after.parse_on(&result.context)?;
        after
            .context
            .success_with_position(result.value, after.context.position())
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        let before = self.before.fast_parse_on(context)?;
        let result = self
            .delegate
            .fast_parse_on(&context.with_position(before))?;
        self.after.fast_parse_on(&context.with_position(result))
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(SkipParser {
            delegate: r.transformed(&self.delegate),
            before: r.transformed(&self.before),
            after: r.transformed(&self.after),
        })
    }
}
