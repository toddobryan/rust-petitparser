//! Builds the parser for an `ExpressionBuilder`, as upstream's `lib/src/expression/internal/build.dart`.

use std::{fmt::Debug, rc::Rc};

use rust_petitparser_macros::seq;

use crate::{
    core::{
        context::Context,
        node::{NodeKind, NodeShape, ParserNode},
        parser::Parser,
        result::ParseResult,
    },
    expression::group::{BinaryOp, ExpressionGroup, UnaryOp},
    parser::{
        combinator::{
            choice::{ChoiceParser, SELECT_LAST},
            sequence::seq2,
            settable::{SettableParser, SettableParserRef},
        },
        ext::ParserExt,
        repeater::separated::{SeparatedList, Trailing},
    },
    reflection::transform::Rebuilder,
};

/// Builds the parser for an `ExpressionBuilder`, as upstream's `buildExpression`: from the wrappers
/// and primitives up through each group's prefix, postfix, right, left and optional operators.
///
/// An infix group with a looser prefix group after it also takes that prefix after its operator, so
/// with negation below `^`, `-2^2` is `-(2^2)` and `2^-2^3` is `2^(-(2^3))`. Upstream then copies
/// the graph (`_rewire`) so that no `SettableParser` is left; we keep `loopback` and the
/// placeholders, which is why this returns an `ExpressionParser` that owns them.
pub(super) fn build_expression<T: Clone + Debug + 'static>(
    mut loopback: SettableParser<T>,
    primitives: Vec<Rc<dyn Parser<T>>>,
    wrappers: Vec<Rc<dyn Parser<T>>>,
    groups: Vec<ExpressionGroup<T>>,
) -> ExpressionParser<T> {
    assert!(
        !primitives.is_empty(),
        "At least one primitive parser required"
    );

    // Pass 1, from the loosest group to the tightest: an infix group with a looser prefix group
    // after it gets a placeholder, which pass 3 sets to the strict prefixes of those looser
    // groups. Neighbouring infix groups with no prefix group between them share one.
    let mut placeholders: Vec<SettableParser<T>> = Vec::new();
    let mut placeholder_of: Vec<Option<usize>> = vec![None; groups.len()];
    let mut current: Option<usize> = None;
    let mut has_lower_prefix = false;
    for (i, group) in groups.iter().enumerate().rev() {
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
    let mut parser = choice_of(wrappers.into_iter().chain(primitives).collect());
    let mut strict_prefixes = Vec::with_capacity(groups.len());
    let mut has_higher_infix = false;
    for (group, placeholder) in groups.into_iter().zip(&placeholder_of) {
        let lower_prefix = placeholder.map(|index| placeholders[index].borrow());
        let built = build_group(group, parser, lower_prefix, has_higher_infix);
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

    loopback.set(parser);
    ExpressionParser {
        loopback,
        placeholders,
    }
}

/// The parser `ExpressionBuilder::build` returns. It parses as `loopback` does, and owns the
/// placeholders, which the parser itself only refers to with `.borrow()`.
#[derive(Debug)]
pub struct ExpressionParser<T> {
    loopback: SettableParser<T>,
    // Never read: the parser only refers to the placeholders with `.borrow()`, so this keeps them
    // alive for as long as the parser is.
    #[allow(dead_code)]
    placeholders: Vec<SettableParser<T>>,
}

impl<T: Debug + 'static> ParserNode for ExpressionParser<T> {
    fn shape(&self) -> NodeShape {
        self.loopback.shape()
    }

    fn kind(&self) -> NodeKind<'_> {
        self.loopback.kind()
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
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

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        Rc::new(r.transformed_settable(&self.loopback.delegate))
    }
}

/// Builds `group` around `inner`, as upstream's `_buildGroup`. Returns the group's parser,
/// and, when `build_strict_prefix` is set and the group has prefix operators, its strict prefix
/// parser, which needs at least one of them. `lower_prefix` is the placeholder for the strict
/// prefixes of looser groups, which may follow this group's infix operators.
fn build_group<T: Clone + Debug + 'static>(
    group: ExpressionGroup<T>,
    inner: Rc<dyn Parser<T>>,
    lower_prefix: Option<SettableParserRef<T>>,
    build_strict_prefix: bool,
) -> BuiltGroup<T> {
    let prefix = if group.prefixes.is_empty() {
        None
    } else {
        Some(choice_of(group.prefixes))
    };
    let strict_prefix: Option<Rc<dyn Parser<T>>> = match &prefix {
        Some(prefix) if build_strict_prefix => Some(Rc::new(seq!(
            prefix.clone().plus(),
            inner.clone()
            => fold_prefix
        ))),
        _ => None,
    };
    let prefixed: Rc<dyn Parser<T>> = match prefix {
        None => inner,
        Some(prefix) => Rc::new(seq!(prefix.star(), inner => fold_prefix)),
    };

    let lower_prefix = lower_prefix.map(|p| Rc::new(p) as Rc<dyn Parser<T>>);
    let parser = build_postfix(group.postfixes, prefixed);
    let parser = build_right(group.rights, parser, lower_prefix.clone());
    let parser = build_left(group.lefts, parser, lower_prefix);
    BuiltGroup {
        parser: build_optional(group.optional_value, parser),
        strict_prefix,
    }
}

/// What `build_group` returns, as upstream's `({parser, strictPrefix})` record.
struct BuiltGroup<T> {
    parser: Rc<dyn Parser<T>>,
    strict_prefix: Option<Rc<dyn Parser<T>>>,
}

fn build_postfix<T: Debug + 'static>(
    postfixes: Vec<Rc<dyn Parser<UnaryOp<T>>>>,
    inner: Rc<dyn Parser<T>>,
) -> Rc<dyn Parser<T>> {
    if postfixes.is_empty() {
        return inner;
    }
    Rc::new(seq!(inner, choice_of(postfixes).star() => fold_postfix))
}

fn build_right<T: Debug + 'static>(
    rights: Vec<Rc<dyn Parser<BinaryOp<T>>>>,
    inner: Rc<dyn Parser<T>>,
    lower_prefix: Option<Rc<dyn Parser<T>>>,
) -> Rc<dyn Parser<T>> {
    if rights.is_empty() {
        return inner;
    }
    // One operator choice, shared by the terms and the tail.
    let operator = choice_of(rights);
    let head = inner.plus_with_sep(operator.clone(), Trailing::Disallowed);
    match lower_prefix {
        None => Rc::new(head.map(|sequence| fold_right(sequence, None))),
        Some(lower_prefix) => Rc::new(seq!(head, seq2(operator, lower_prefix).opt() => fold_right)),
    }
}

fn build_left<T: Debug + 'static>(
    lefts: Vec<Rc<dyn Parser<BinaryOp<T>>>>,
    inner: Rc<dyn Parser<T>>,
    lower_prefix: Option<Rc<dyn Parser<T>>>,
) -> Rc<dyn Parser<T>> {
    if lefts.is_empty() {
        return inner;
    }
    // One operator choice, shared by the terms and the tail.
    let operator = choice_of(lefts);
    let head = inner.plus_with_sep(operator.clone(), Trailing::Disallowed);
    match lower_prefix {
        None => Rc::new(head.map(|sequence| fold_left(sequence, None))),
        Some(lower_prefix) => Rc::new(seq!(head, seq2(operator, lower_prefix).opt() => fold_left)),
    }
}

fn build_optional<T>(optional_value: Option<T>, inner: Rc<dyn Parser<T>>) -> Rc<dyn Parser<T>>
where
    T: Clone + Debug + 'static,
{
    match optional_value {
        None => inner,
        Some(value) => Rc::new(inner.opt_with(value)),
    }
}

/// Applies the prefix operators to `value`, the closest one first: `- ~ a` is `-(~a)`.
fn fold_prefix<T>(prefixes: Vec<UnaryOp<T>>, value: T) -> T {
    prefixes
        .into_iter()
        .rfold(value, |value, operator| operator.call(&value))
}

/// Applies the postfix operators to `value`, the closest one first: `a ! ?` is `(a!)?`.
fn fold_postfix<T>(value: T, postfixes: Vec<UnaryOp<T>>) -> T {
    postfixes
        .into_iter()
        .fold(value, |value, operator| operator.call(&value))
}

/// Folds `a op b op c` from the right, as `a op (b op c)`. A tail binds tightest, so it goes on
/// the last term before the fold: `a op b op -c` is `a op (b op (-c))`.
fn fold_right<T>(mut sequence: SeparatedList<T, BinaryOp<T>>, tail: Option<(BinaryOp<T>, T)>) -> T {
    let mut result = sequence
        .elements
        .pop()
        .expect("plus_with_sep always matches at least one term");
    if let Some((operator, right)) = tail {
        result = operator.call(&result, &right);
    }
    // With the last term gone, each remaining term has the operator to its right as its partner.
    sequence
        .elements
        .into_iter()
        .zip(sequence.separators)
        .rfold(result, |right, (left, operator)| {
            operator.call(&left, &right)
        })
}

/// Folds `a op b op c` from the left, as `(a op b) op c`, then applies the tail, if any, to the
/// result: `((a op b) op c) op -d`.
fn fold_left<T>(sequence: SeparatedList<T, BinaryOp<T>>, tail: Option<(BinaryOp<T>, T)>) -> T {
    let result = sequence.fold(|left, operator, right| operator.call(&left, &right));
    match tail {
        None => result,
        Some((operator, right)) => operator.call(&result, &right),
    }
}

/// Builds dart's `buildChoice`: one parser stays as it is, and several become a choice. If they
/// all fail, it reports the failure of the last one, as dart's `ChoiceParser` does by default
/// (`selectLast`), and not the one that got farthest, as our `choice!` does. That matters for a
/// `wrapper()` like `(`..`)`: it can recurse deep into the input before failing, and that failure
/// must not hide the shallower failure of the primitive tried after it.
fn choice_of<T: Debug + 'static>(mut parsers: Vec<Rc<dyn Parser<T>>>) -> Rc<dyn Parser<T>> {
    if parsers.len() == 1 {
        parsers
            .pop()
            .expect("pop is guaranteed to work due to len() == 1 check")
    } else {
        Rc::new(ChoiceParser::new(parsers).with_joiner(SELECT_LAST))
    }
}
