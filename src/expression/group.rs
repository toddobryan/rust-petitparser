use std::{
    fmt::{Debug, Result},
    rc::Rc,
};

use rust_petitparser_macros::seq;

use crate::{
    core::parser::Parser,
    parser::{
        combinator::{
            choice::{ChoiceParser, SELECT_LAST},
            sequence::seq2,
            settable::SettableParserRef,
        },
        ext::{MapTuple2, ParserExt},
        repeater::separated::{SeparatedList, Trailing},
    },
};

#[derive(Clone, Debug)]
pub struct ExpressionGroup<T> {
    pub(crate) prefixes: Vec<Rc<dyn Parser<UnaryOp<T>>>>,
    pub(crate) postfixes: Vec<Rc<dyn Parser<UnaryOp<T>>>>,
    pub(crate) rights: Vec<Rc<dyn Parser<BinaryOp<T>>>>,
    pub(crate) lefts: Vec<Rc<dyn Parser<BinaryOp<T>>>>,
    pub(crate) optional_value: Option<T>,
}

impl<T: Debug + 'static> ExpressionGroup<T> {
    pub(crate) fn new() -> Self {
        Self {
            prefixes: Vec::new(),
            postfixes: Vec::new(),
            rights: Vec::new(),
            lefts: Vec::new(),
            optional_value: None,
        }
    }

    pub fn prefix<O: Debug + 'static>(&mut self, op: impl Parser<O> + 'static, f: fn(&O, &T) -> T) {
        let p = op.map(move |operator| UnaryOp(Box::new(move |value: &T| f(&operator, value))));
        self.prefixes.push(Rc::new(p));
    }

    pub fn postfix<O: Debug + 'static>(
        &mut self,
        op: impl Parser<O> + 'static,
        f: fn(&T, &O) -> T,
    ) {
        let p = op.map(move |operator| UnaryOp(Box::new(move |value: &T| f(value, &operator))));
        self.postfixes.push(Rc::new(p));
    }

    pub fn right<O: Debug + 'static>(
        &mut self,
        op: impl Parser<O> + 'static,
        f: fn(&T, &O, &T) -> T,
    ) {
        let p = op.map(move |operator| BinaryOp(Box::new(move |l, r| f(l, &operator, r))));
        self.rights.push(Rc::new(p));
    }

    pub fn left<O: Debug + 'static>(
        &mut self,
        op: impl Parser<O> + 'static,
        f: fn(&T, &O, &T) -> T,
    ) {
        let p = op.map(move |operator| BinaryOp(Box::new(move |l, r| f(l, &operator, r))));
        self.lefts.push(Rc::new(p));
    }

    pub fn optional(&mut self, value: T)
    where
        T: Clone + 'static,
    {
        assert!(
            self.optional_value.is_none(),
            "At most one optional value expected"
        );
        self.optional_value = Some(value);
    }

    /// Builds this group around `inner`, as upstream's `_buildGroup`. Returns the group's parser,
    /// and, when `build_strict_prefix` is set and the group has prefix operators, its strict prefix
    /// parser, which needs at least one of them. `lower_prefix` is the placeholder for the strict
    /// prefixes of looser groups, which may follow this group's infix operators.
    pub(crate) fn build(
        self,
        inner: Rc<dyn Parser<T>>,
        lower_prefix: Option<SettableParserRef<T>>,
        build_strict_prefix: bool,
    ) -> BuiltGroup<T>
    where
        T: Clone,
    {
        let prefix = if self.prefixes.is_empty() {
            None
        } else {
            Some(choice_of(self.prefixes))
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
        let parser = build_postfix(self.postfixes, prefixed);
        let parser = build_right(self.rights, parser, lower_prefix.clone());
        let parser = build_left(self.lefts, parser, lower_prefix);
        BuiltGroup {
            parser: build_optional(self.optional_value, parser),
            strict_prefix,
        }
    }
}

/// What `ExpressionGroup::build` returns, as upstream's `({parser, strictPrefix})` record.
pub(crate) struct BuiltGroup<T> {
    pub(crate) parser: Rc<dyn Parser<T>>,
    pub(crate) strict_prefix: Option<Rc<dyn Parser<T>>>,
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

type UnaryBox<T> = Box<dyn FnOnce(&T) -> T>;

pub struct UnaryOp<T>(UnaryBox<T>);

impl<T> Debug for UnaryOp<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        f.write_str("<unary operation>")
    }
}

impl<T> UnaryOp<T> {
    fn call(self, value: &T) -> T {
        self.0(value)
    }
}

type BinaryBox<T> = Box<dyn FnOnce(&T, &T) -> T>;

pub struct BinaryOp<T>(BinaryBox<T>);

impl<T> Debug for BinaryOp<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result {
        f.write_str("<binary operation>")
    }
}

impl<T> BinaryOp<T> {
    fn call(self, left: &T, right: &T) -> T {
        self.0(left, right)
    }
}

/// Builds dart's `buildChoice`: one parser stays as it is, and several become a choice. If they
/// all fail, it reports the failure of the last one, as dart's `ChoiceParser` does by default
/// (`selectLast`), and not the one that got farthest, as our `choice!` does. That matters for a
/// `wrapper()` like `(`..`)`: it can recurse deep into the input before failing, and that failure
/// must not hide the shallower failure of the primitive tried after it.
pub(crate) fn choice_of<T: Debug + 'static>(
    mut parsers: Vec<Rc<dyn Parser<T>>>,
) -> Rc<dyn Parser<T>> {
    if parsers.len() == 1 {
        parsers
            .pop()
            .expect("pop is guaranteed to work due to len() == 1 check")
    } else {
        Rc::new(ChoiceParser::new(parsers).with_joiner(SELECT_LAST))
    }
}
