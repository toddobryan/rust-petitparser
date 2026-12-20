//! Classification helpers shared by the first-, cycle- and follow-set computations and the linter
//! rules, ported from dart's `lib/src/reflection/internal/utilities.dart`.

use std::{
    collections::{HashMap, HashSet},
    iter,
    rc::Rc,
};

use crate::{
    core::{kind::ParserKind, parser::HasChildren},
    parser::repeater::separated::Trailing,
    reflection::analyzer::{PtrKey, ptr},
};

/// One step of a parser that runs its children in order (see [`sequence_steps`] and
/// [`follow_steps`]).
pub(crate) struct SequenceStep {
    pub parser: Rc<dyn HasChildren>,
    /// The step may run zero times, so the next step can come first even if `parser` itself can't
    /// match empty.
    pub optional: bool,
}

impl SequenceStep {
    fn required(parser: Rc<dyn HasChildren>) -> Self {
        SequenceStep {
            parser,
            optional: false,
        }
    }

    fn optional(parser: Rc<dyn HasChildren>) -> Self {
        SequenceStep {
            parser,
            optional: true,
        }
    }
}

/// The steps `parser` runs in order, for first-set and cycle-set analysis, or `None` if it isn't
/// sequential and any of its children can come first.
///
/// `Trim`'s trimmers are optional because each repeats zero or more times. The separated repeater's
/// separator is optional because a single element needs none; like dart, this ignores `min`. A lazy
/// or greedy repeater's delegate is optional only when `min` is 0. Its limit is optional because it's
/// a lookahead that consumes nothing.
pub(crate) fn sequence_steps(parser: &Rc<dyn HasChildren>) -> Option<Vec<SequenceStep>> {
    match parser.kind() {
        ParserKind::Trim => {
            let [before, delegate, after] = trim_parts(parser);
            Some(vec![
                SequenceStep::optional(before),
                SequenceStep::required(delegate),
                SequenceStep::optional(after),
            ])
        }
        ParserKind::SeparatedListRepeating { .. } => {
            let [delegate, separator] = separated_parts(parser);
            Some(vec![
                SequenceStep::required(delegate),
                SequenceStep::optional(separator),
            ])
        }
        ParserKind::GreedyRepeating { min, .. } | ParserKind::LazyRepeating { min, .. } => {
            let [delegate, limit] = limited_parts(parser);
            Some(vec![
                if min == 0 {
                    SequenceStep::optional(delegate)
                } else {
                    SequenceStep::required(delegate)
                },
                SequenceStep::optional(limit),
            ])
        }
        _ if is_sequence(parser) => Some(each_child_once(parser)),
        _ => None,
    }
}

/// The steps `parser` runs in order, for follow-set analysis, or `None` if its children are simply
/// followed by whatever follows `parser`. Unlike [`sequence_steps`], a part that can repeat is
/// listed more than once, which is how the analysis learns what can follow it on the next round.
pub(crate) fn follow_steps(parser: &Rc<dyn HasChildren>) -> Option<Vec<SequenceStep>> {
    match parser.kind() {
        ParserKind::Trim => {
            let [before, delegate, after] = trim_parts(parser);
            Some(vec![
                SequenceStep::optional(before.clone()),
                SequenceStep::optional(before),
                SequenceStep::required(delegate),
                SequenceStep::optional(after.clone()),
                SequenceStep::optional(after),
            ])
        }
        ParserKind::SeparatedListRepeating { trailing, .. } => {
            let [delegate, separator] = separated_parts(parser);
            let mut steps = vec![
                SequenceStep::required(delegate.clone()),
                SequenceStep::required(separator.clone()),
                SequenceStep::required(delegate.clone()),
                SequenceStep::required(separator.clone()),
                SequenceStep::required(delegate),
            ];
            // Dart has no trailing separators, so its steps always end with an element.
            match trailing {
                Trailing::Disallowed => (),
                Trailing::Allowed => steps.push(SequenceStep::optional(separator)),
                Trailing::Required => steps.push(SequenceStep::required(separator)),
            }
            Some(steps)
        }
        // Dart's `OptionalParser` isn't a repeater, but our `opt()` is `rep(0, Some(1))`. A
        // repeater that runs at most once can't be followed by its own delegate.
        ParserKind::PossessiveRepeating { max: Some(1), .. }
        | ParserKind::GreedyRepeating { max: Some(1), .. }
        | ParserKind::LazyRepeating { max: Some(1), .. } => Some(each_child_once(parser)),
        _ if is_sequence(parser) => Some(each_child_once(parser)),
        // [delegate, delegate, limit?]: the delegate can be followed by itself.
        _ if is_repeating(parser) => {
            let mut steps = each_child_once(parser);
            steps.insert(0, SequenceStep::required(steps[0].parser.clone()));
            Some(steps)
        }
        _ => None,
    }
}

pub(crate) fn trim_parts(parser: &Rc<dyn HasChildren>) -> [Rc<dyn HasChildren>; 3] {
    let Ok(parts) = parser.children().try_into() else {
        unreachable!("Trim should always have three children")
    };
    parts
}

fn separated_parts(parser: &Rc<dyn HasChildren>) -> [Rc<dyn HasChildren>; 2] {
    let Ok(parts) = parser.children().try_into() else {
        unreachable!("SeparatedListRepeating should always have two children")
    };
    parts
}

fn limited_parts(parser: &Rc<dyn HasChildren>) -> [Rc<dyn HasChildren>; 2] {
    let Ok(parts) = parser.children().try_into() else {
        unreachable!("GreedyRepeating and LazyRepeating should always have two children")
    };
    parts
}

fn each_child_once(parser: &Rc<dyn HasChildren>) -> Vec<SequenceStep> {
    let children = parser.children();
    children.into_iter().map(SequenceStep::required).collect()
}

/// A parser that matches the empty input on its own — the leaf/repeater cases the analyzer's
/// first-set seeding needs (dart's `isNullable`). Replaces the old
/// `HasChildren::is_directly_nullable` flag; classified straight off `kind()`.
pub(crate) fn is_directly_nullable(p: &Rc<dyn HasChildren>) -> bool {
    matches!(
        p.kind(),
        ParserKind::Position
            | ParserKind::Epsilon(_)
            | ParserKind::Success(_)
            | ParserKind::PossessiveRepeating { min: 0, .. }
            | ParserKind::GreedyRepeating { min: 0, .. }
            | ParserKind::LazyRepeating { min: 0, .. }
            | ParserKind::SeparatedListRepeating { min: 0, .. }
            | ParserKind::CharacterRepeating { min: 0, .. }
            | ParserKind::String { literal: "", .. }
    )
}

/// A parser that runs each of its `children()` exactly once, in order: our stand-in for dart's
/// `SequentialParser` marker. `Trim` and the separated repeater carry that marker in dart but are
/// left out here, because some of their children can run zero times or repeat; [`sequence_steps`]
/// and [`follow_steps`] handle them separately.
pub(crate) fn is_sequence(parser: &Rc<dyn HasChildren>) -> bool {
    matches!(parser.kind(), ParserKind::Seq | ParserKind::Skip)
}

/// A repeater: our stand-in for dart's `parser is RepeatingParser`, so it includes the separated
/// repeater, as dart's class does. `CharacterRepeating` is left out because dart's
/// `RepeatingCharacterParser` isn't a `RepeatingParser`; it's a leaf with no delegate.
pub(crate) fn is_repeating(parser: &Rc<dyn HasChildren>) -> bool {
    matches!(
        parser.kind(),
        ParserKind::PossessiveRepeating { .. }
            | ParserKind::GreedyRepeating { .. }
            | ParserKind::LazyRepeating { .. }
            | ParserKind::SeparatedListRepeating { .. }
    )
}

/// The first-set members that match the empty input: every directly nullable leaf in `parsers`, plus
/// `sentinel`. Dart filters members with `isNullable`, which drops `epsilon()` leaves as well as the
/// sentinel. Our sets hold pointers, which have no `kind()` to ask, so collect those pointers once up
/// front.
pub(crate) fn nullable_terminals(
    parsers: &[Rc<dyn HasChildren>],
    sentinel: &Rc<dyn HasChildren>,
) -> HashSet<PtrKey> {
    parsers
        .iter()
        .filter(|p| p.children().is_empty() && is_directly_nullable(p))
        .map(ptr)
        .chain(iter::once(ptr(sentinel)))
        .collect()
}

/// Adds `elements` to the set of `target` in `sets`, returning whether it grew (dart's `addAll`).
pub(crate) fn add_all(
    sets: &mut HashMap<PtrKey, HashSet<PtrKey>>,
    target: PtrKey,
    elements: impl IntoIterator<Item = PtrKey>,
) -> bool {
    let set = sets.get_mut(&target).unwrap();
    let mut changed = false;
    for element in elements {
        changed |= set.insert(element);
    }
    changed
}
