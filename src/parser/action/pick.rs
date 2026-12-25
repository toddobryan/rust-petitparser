use std::fmt::Debug;
use std::marker::PhantomData;
use std::rc::Rc;

use crate::core::{
    context::Context,
    node::{NodeKind, NodeShape, ParserNode},
    parser::Parser,
    result::{ParseResult, Success},
};
use crate::reflection::transform::Rebuilder;

#[derive(Clone, Debug)]
pub struct PickParser<I, T> {
    pub delegate: Rc<dyn Parser<I>>,
    pub index: i32,
    pub item_type: PhantomData<T>,
}

impl<I: Debug + 'static, T: Debug> ParserNode for PickParser<I, T> {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::Pick { index: self.index }
    }
}

impl<I, T> Parser<T> for PickParser<I, T>
where
    I: Debug + IntoIterator<Item = T> + 'static,
    T: Clone + Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        let success = self.delegate.parse_on(context)?;
        let values: Vec<T> = success.value.into_iter().collect();
        let norm_index: usize = if self.index < 0 {
            (values.len() as i32 + self.index) as usize
        } else {
            self.index as usize
        };
        Ok(Success {
            context: success.context,
            value: values[norm_index].clone(),
        })
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate.fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(PickParser {
            delegate: r.transformed(&self.delegate),
            index: self.index,
            item_type: PhantomData,
        })
    }
}
