use std::{fmt::Debug, rc::Rc};

use rust_petitparser_macros::seq;

use crate::expression::group::choice_of;
use crate::parser::combinator::sequence::seq3;
use crate::parser::ext::MapTuple3;
use crate::{
    core::parser::Parser, expression::group::ExpressionGroup,
    parser::combinator::settable::SettableParser,
};

/// Builds a parser for expressions out of primitives and groups of operators.
///
/// This type deliberately isn't `Clone`. A clone would share `loopback` with the original, so
/// building one would change the parser already built from the other. To build several similar
/// parsers, write a function that returns a new builder and call it once for each.
///
/// ```compile_fail
/// use rust_petitparser::prelude::*;
///
/// let builder: ExpressionBuilder<String> = ExpressionBuilder::new();
/// let copy: ExpressionBuilder<String> = builder.clone();
/// ```
#[derive(Debug)]
pub struct ExpressionBuilder<T> {
    pub primitives: Vec<Rc<dyn Parser<T>>>,
    pub groups: Vec<ExpressionGroup<T>>,
    pub loopback: SettableParser<T>,
    pub wrappers: Vec<Rc<dyn Parser<T>>>,
}

impl<T: Clone + Debug + 'static> Default for ExpressionBuilder<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone + Debug + 'static> ExpressionBuilder<T> {
    pub fn new() -> Self {
        ExpressionBuilder {
            primitives: Vec::new(),
            groups: Vec::new(),
            loopback: SettableParser::undefined(),
            wrappers: Vec::new(),
        }
    }

    pub fn primitive(&mut self, parser: impl Parser<T> + 'static) {
        self.primitives.push(Rc::new(parser));
    }

    pub fn wrapper<L: Debug + 'static, R: Debug + 'static>(
        &mut self,
        left: impl Parser<L> + 'static,
        right: impl Parser<R> + 'static,
        callback: fn(L, T, R) -> T,
    ) {
        let p = seq!(left, self.loopback.borrow(), right => callback);
        self.wrappers.push(Rc::new(p));
    }

    pub fn group(&mut self) -> &mut ExpressionGroup<T> {
        self.groups.push(ExpressionGroup::new());
        self.groups.last_mut().unwrap()
    }

    pub fn build(mut self) -> impl Parser<T> {
        assert!(
            !self.primitives.is_empty(),
            "At least one primitive parser required"
        );
        // Wrappers come before primitives, as upstream's `buildChoice([...wrappers, ...primitives])`.
        let base = choice_of(self.wrappers.into_iter().chain(self.primitives).collect());
        let parser = self
            .groups
            .into_iter()
            .fold(base, |parser, group| group.build(parser));
        self.loopback.set(parser);
        self.loopback
    }
}
