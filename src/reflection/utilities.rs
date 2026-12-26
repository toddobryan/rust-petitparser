//! Classification helpers shared by the first-, cycle- and follow-set computations and the linter
//! rules, ported from dart's `lib/src/reflection/internal/utilities.dart`.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::node::{NodeKind, ParserNode},
    reflection::analyzer::PtrKey,
};

pub(crate) fn trim_parts(parser: &Rc<dyn ParserNode>) -> [Rc<dyn ParserNode>; 3] {
    let Ok(parts) = parser.children().try_into() else {
        unreachable!("Trim should always have three children")
    };
    parts
}

pub(crate) fn limited_parts(parser: &Rc<dyn ParserNode>) -> [Rc<dyn ParserNode>; 2] {
    let Ok(parts) = parser.children().try_into() else {
        unreachable!("GreedyRepeating and LazyRepeating should always have two children")
    };
    parts
}

/// A parser that runs each of its `children()` exactly once, in order: our stand-in for dart's
/// `SequentialParser` marker. `Trim` and the separated repeater carry that marker in dart but are
/// left out here, because some of their children can run zero times or repeat.
pub(crate) fn is_sequence(parser: &Rc<dyn ParserNode>) -> bool {
    matches!(parser.kind(), NodeKind::Seq | NodeKind::Skip)
}

/// A repeater: our stand-in for dart's `parser is RepeatingParser`, so it includes the separated
/// repeater, as dart's class does. `CharacterRepeating` is left out because dart's
/// `RepeatingCharacterParser` isn't a `RepeatingParser`; it's a leaf with no delegate.
pub(crate) fn is_repeating(parser: &Rc<dyn ParserNode>) -> bool {
    matches!(
        parser.kind(),
        NodeKind::PossessiveRepeating { .. }
            | NodeKind::GreedyRepeating { .. }
            | NodeKind::LazyRepeating { .. }
            | NodeKind::SeparatedListRepeating { .. }
    )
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
