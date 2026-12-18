//! Follow-set computation, ported from dart's `lib/src/reflection/internal/follow_set.dart`
//! (v7.0.2).

use std::{
    collections::{HashMap, HashSet},
    iter,
    rc::Rc,
};

use crate::{
    core::{kind::ParserKind, parser::HasChildren},
    reflection::{
        analyzer::{PtrKey, ptr},
        utilities::{is_directly_nullable, is_repeating, is_sequence},
    },
};

/// Computes the follow set of every parser in `parsers`: the terminals that can come right after
/// it, plus `sentinel` if the input can end after it. Only `root` starts out followed by the end.
/// Iterates to a fixed point, like the first sets it is built from.
pub(crate) fn compute_follow_sets(
    root: &Rc<dyn HasChildren>,
    parsers: &[Rc<dyn HasChildren>],
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel: &Rc<dyn HasChildren>,
) -> HashMap<PtrKey, HashSet<PtrKey>> {
    let mut follow_sets: HashMap<PtrKey, HashSet<PtrKey>> = HashMap::new();
    for p in parsers {
        let mut p_follow_set: HashSet<PtrKey> = HashSet::new();
        if ptr(p) == ptr(root) {
            p_follow_set.insert(ptr(sentinel));
        }
        follow_sets.insert(ptr(p), p_follow_set);
    }
    // Dart filters first-set members with `isNullable`, which drops `epsilon()` leaves as well as
    // the sentinel. Our sets hold pointers, so collect those members' pointers once up front.
    let nullable: HashSet<PtrKey> = parsers
        .iter()
        .filter(|p| p.children().is_empty() && is_directly_nullable(p))
        .map(ptr)
        .chain(iter::once(ptr(sentinel)))
        .collect();
    loop {
        let mut changed: bool = false;
        for p in parsers {
            changed |= expand_follow_set(p, &mut follow_sets, first_sets, &nullable);
        }
        if !changed {
            break;
        }
    }
    follow_sets
}

/// Grows the follow sets of `parser`'s children from `parser`'s own follow set and its children's
/// first sets. Returns whether any set grew.
fn expand_follow_set(
    parser: &Rc<dyn HasChildren>,
    follow_sets: &mut HashMap<PtrKey, HashSet<PtrKey>>,
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    nullable: &HashSet<PtrKey>,
) -> bool {
    match parser.kind() {
        // In v7.0.2 dart's `isSequence` check catches the separated repeater first and treats it
        // as the plain sequence [delegate, separator]. Ours is in neither `is_sequence` nor the
        // repeating case below, matching how first sets treat it; upstream a57b1ad unrolls it.
        ParserKind::SeparatedListRepeating { .. } => inherit_follow_set(parser, follow_sets),
        // Dart's `OptionalParser` isn't a repeater, but our `opt()` is `rep(0, Some(1))`. A
        // repeater that runs at most once can't be followed by its own delegate.
        ParserKind::PossessiveRepeating { max: Some(1), .. }
        | ParserKind::GreedyRepeating { max: Some(1), .. }
        | ParserKind::LazyRepeating { max: Some(1), .. } => inherit_follow_set(parser, follow_sets),
        _ if is_sequence(parser) => expand_follow_set_of_sequence(
            parser,
            &parser.children(),
            follow_sets,
            first_sets,
            nullable,
        ),
        // A repeater is the sequence [delegate, delegate, limit?]: listing the delegate twice says
        // it can be followed by itself (dart's `[parser.children[0], ...parser.children]`).
        _ if is_repeating(parser) => {
            let children = parser.children();
            let steps: Vec<Rc<dyn HasChildren>> =
                iter::once(children[0].clone()).chain(children).collect();
            expand_follow_set_of_sequence(parser, &steps, follow_sets, first_sets, nullable)
        }
        _ => inherit_follow_set(parser, follow_sets),
    }
}

/// Each child of a sequence is followed by the first sets of the children after it, up to and
/// including the first one that can't match empty; if all of them can, it is also followed by
/// whatever follows the sequence itself.
///
/// Dart's v7.0.2 handles the last child separately, but that case falls out of the general one:
/// with no children after it, nothing stops it reaching the end.
fn expand_follow_set_of_sequence(
    parser: &Rc<dyn HasChildren>,
    children: &[Rc<dyn HasChildren>],
    follow_sets: &mut HashMap<PtrKey, HashSet<PtrKey>>,
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    nullable: &HashSet<PtrKey>,
) -> bool {
    // Copied, because a child can be the parser itself (a self-referencing rule).
    let parent: Vec<PtrKey> = follow_sets[&ptr(parser)].iter().copied().collect();
    let mut changed = false;
    for (i, child) in children.iter().enumerate() {
        let mut following: Vec<PtrKey> = Vec::new();
        let mut reaches_end = true;
        for next in &children[i + 1..] {
            let next_first = &first_sets[&ptr(next)];
            following.extend(next_first.iter().filter(|k| !nullable.contains(k)));
            if !next_first.iter().any(|k| nullable.contains(k)) {
                reaches_end = false;
                break;
            }
        }
        if reaches_end {
            changed |= add_all(follow_sets, ptr(child), parent.iter().copied());
        }
        changed |= add_all(follow_sets, ptr(child), following);
    }
    changed
}

/// Every child is followed by whatever follows `parser` (a choice, a wrapper, a reference, ...).
fn inherit_follow_set(
    parser: &Rc<dyn HasChildren>,
    follow_sets: &mut HashMap<PtrKey, HashSet<PtrKey>>,
) -> bool {
    // Copied, because a child can be the parser itself (a self-referencing rule).
    let parent: Vec<PtrKey> = follow_sets[&ptr(parser)].iter().copied().collect();
    let mut changed = false;
    for child in parser.children() {
        changed |= add_all(follow_sets, ptr(&child), parent.iter().copied());
    }
    changed
}

/// Adds `elements` to the follow set of `target`, returning whether it grew (dart's `addAll`).
fn add_all(
    follow_sets: &mut HashMap<PtrKey, HashSet<PtrKey>>,
    target: PtrKey,
    elements: impl IntoIterator<Item = PtrKey>,
) -> bool {
    let set = follow_sets.get_mut(&target).unwrap();
    let mut changed = false;
    for element in elements {
        changed |= set.insert(element);
    }
    changed
}
