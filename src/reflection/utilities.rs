//! Classification helpers shared by the first-, cycle- and follow-set computations and the linter
//! rules, ported from dart's `lib/src/reflection/internal/utilities.dart`.

use std::{
    collections::{HashMap, HashSet},
    iter,
    rc::Rc,
};

use crate::{
    core::{kind::ParserKind, parser::HasChildren},
    reflection::analyzer::{PtrKey, ptr},
};

/// One step of a parser that runs its children in order (see [`sequence_steps`]).
pub(crate) struct SequenceStep {
    pub parser: Rc<dyn HasChildren>,
    /// The step may run zero times, so the next step can come first even if `parser` itself can't
    /// match empty.
    pub optional: bool,
}

/// The steps `parser` runs in order, for first-set and cycle-set analysis, or `None` if it isn't
/// sequential and any of its children can come first.
///
/// `Trim`'s trimmers are optional because each repeats zero or more times. The separated repeater's
/// separator is optional because a single element needs none; like dart, this ignores `min`.
pub(crate) fn sequence_steps(parser: &Rc<dyn HasChildren>) -> Option<Vec<SequenceStep>> {
    match parser.kind() {
        ParserKind::Trim => {
            let Ok([before, delegate, after]) = <[_; 3]>::try_from(parser.children()) else {
                unreachable!("Trim should always have three children")
            };
            Some(vec![
                SequenceStep {
                    parser: before,
                    optional: true,
                },
                SequenceStep {
                    parser: delegate,
                    optional: false,
                },
                SequenceStep {
                    parser: after,
                    optional: true,
                },
            ])
        }
        ParserKind::SeparatedListRepeating { .. } => {
            let Ok([delegate, separator]) = <[_; 2]>::try_from(parser.children()) else {
                unreachable!("SeparatedListRepeating should always have two children")
            };
            Some(vec![
                SequenceStep {
                    parser: delegate,
                    optional: false,
                },
                SequenceStep {
                    parser: separator,
                    optional: true,
                },
            ])
        }
        _ if is_sequence(parser) => Some(
            parser
                .children()
                .into_iter()
                .map(|p| SequenceStep {
                    parser: p,
                    optional: false,
                })
                .collect(),
        ),
        _ => None,
    }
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
/// handles them separately.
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
