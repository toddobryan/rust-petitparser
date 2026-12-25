use std::fmt::Debug;
use std::marker::PhantomData;
use std::rc::Rc;

use crate::{
    core::{
        context::Context,
        node::{NodeKind, NodeShape, ParserNode},
        parser::Parser,
        result::{ParseResult, Success},
    },
    reflection::transform::Rebuilder,
};

#[derive(Clone, Debug)]
pub struct ElementsAtParser<I, T> {
    pub delegate: Rc<dyn Parser<I>>,
    pub indexes: Vec<i32>,
    pub item_type: PhantomData<T>,
}

impl<I: Debug + 'static, T: Debug> ParserNode for ElementsAtParser<I, T> {
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.delegate.clone()]
    }

    fn kind(&self) -> NodeKind<'_> {
        NodeKind::ElementsAt {
            indexes: &self.indexes,
        }
    }

    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.delegate.clone())
    }
}

impl<I, T> Parser<Vec<T>> for ElementsAtParser<I, T>
where
    I: Debug + IntoIterator<Item = T> + 'static,
    T: Clone + Debug + 'static,
{
    fn parse_on(&self, context: &Context) -> ParseResult<Vec<T>> {
        let success: Success<I> = self.delegate.parse_on(context)?;
        let values: Vec<T> = success.value.into_iter().collect();
        let mut return_values: Vec<T> = Vec::new();
        for index in self.indexes.iter() {
            let norm_index: usize = if *index < 0 {
                (values.len() as i32 + *index) as usize
            } else {
                *index as usize
            };
            return_values.push(values[norm_index].clone());
        }
        Ok(Success {
            context: success.context,
            value: return_values,
        })
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.delegate.fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<Vec<T>>> {
        Rc::new(Self {
            delegate: r.transformed(&self.delegate),
            indexes: self.indexes.clone(),
            item_type: PhantomData,
        })
    }
}
