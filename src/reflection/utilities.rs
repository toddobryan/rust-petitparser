//! Classification helpers shared by the first-set and cycle-set computations, ported from dart's
//! `lib/src/reflection/internal/utilities.dart`.

use std::rc::Rc;

use crate::core::{kind::ParserKind, parser::HasChildren};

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
    )
}

/// A parser that runs its `children()` one after another, in order: our stand-in for dart's
/// `SequentialParser` marker. `Trim` is left out on purpose: its trimmers can match zero times, so
/// treating them as required parts would hide the delegate. It waits for upstream `a57b1ad`, which
/// replaces this with `sequence_steps`, where each part carries an `optional` flag.
pub(crate) fn is_sequence(p: &Rc<dyn HasChildren>) -> bool {
    matches!(p.kind(), ParserKind::Seq | ParserKind::Skip)
}
