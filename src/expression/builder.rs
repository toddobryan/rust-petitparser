use std::{fmt::Debug, rc::Rc};

use rust_petitparser_macros::seq;

use crate::core::context::Context;
use crate::core::kind::ParserKind;
use crate::core::parser::HasChildren;
use crate::core::result::ParseResult;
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

        // Pass 1, from the loosest group to the tightest: an infix group with a looser prefix group
        // after it gets a placeholder, which pass 3 sets to the strict prefixes of those looser
        // groups. Neighbouring infix groups with no prefix group between them share one.
        let mut placeholders: Vec<SettableParser<T>> = Vec::new();
        let mut placeholder_of: Vec<Option<usize>> = vec![None; self.groups.len()];
        let mut current: Option<usize> = None;
        let mut has_lower_prefix = false;
        for (i, group) in self.groups.iter().enumerate().rev() {
            if has_lower_prefix && (!group.rights.is_empty() || !group.lefts.is_empty()) {
                let index = *current.get_or_insert_with(|| {
                    placeholders.push(SettableParser::undefined());
                    placeholders.len() - 1
                });
                placeholder_of[i] = Some(index);
            }
            if !group.prefixes.is_empty() {
                has_lower_prefix = true;
                current = None;
            }
        }

        // Pass 2, from the tightest group to the loosest: build each group around the one before.
        // A prefix group that comes after a group with a placeholder also builds its strict prefix.
        // Wrappers come before primitives, as upstream's `buildChoice([...wrappers, ...primitives])`.
        let mut parser = choice_of(self.wrappers.into_iter().chain(self.primitives).collect());
        let mut strict_prefixes = Vec::with_capacity(self.groups.len());
        let mut has_higher_infix = false;
        for (group, placeholder) in self.groups.into_iter().zip(&placeholder_of) {
            let lower_prefix = placeholder.map(|index| placeholders[index].borrow());
            let built = group.build(parser, lower_prefix, has_higher_infix);
            parser = built.parser;
            strict_prefixes.push(built.strict_prefix);
            has_higher_infix |= placeholder.is_some();
        }

        // Pass 3, from the loosest group to the tightest: set each placeholder to the choice of the
        // strict prefixes after it, loosest first. A shared placeholder is set once, at its loosest
        // group; the groups that share it have no prefixes between them, so it would be the same
        // choice each time. `lower` is never empty here: a placeholder means a looser prefix group
        // follows, and that group was built after a group with a placeholder, so it built a strict
        // prefix.
        let mut lower: Vec<Rc<dyn Parser<T>>> = Vec::new();
        let mut is_set = vec![false; placeholders.len()];
        for (placeholder, strict_prefix) in placeholder_of.iter().zip(strict_prefixes).rev() {
            if let Some(index) = *placeholder
                && !is_set[index]
            {
                placeholders[index].set(choice_of(lower.clone()));
                is_set[index] = true;
            }
            if let Some(strict_prefix) = strict_prefix {
                lower.push(strict_prefix);
            }
        }

        self.loopback.set(parser);
        ExpressionParser {
            loopback: self.loopback,
            placeholders,
        }
    }
}

#[derive(Debug)]
pub struct ExpressionParser<T> {
    loopback: SettableParser<T>,
    // Never read: the parser only refers to the placeholders with `.borrow()`, so this keeps them
    // alive for as long as the parser is.
    #[allow(dead_code)]
    placeholders: Vec<SettableParser<T>>,
}

impl<T: Debug + 'static> HasChildren for ExpressionParser<T> {
    fn kind(&self) -> ParserKind<'_> {
        self.loopback.kind()
    }

    fn children(&self) -> Vec<Rc<dyn HasChildren>> {
        self.loopback.children()
    }
}

impl<T: Debug + 'static> Parser<T> for ExpressionParser<T> {
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        self.loopback.parse_on(context)
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.loopback.fast_parse_on(context)
    }
}
