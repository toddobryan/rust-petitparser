//! Follow-set computation, ported from dart's `lib/src/reflection/internal/follow_set.dart`.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::parser::HasChildren,
    reflection::{
        analyzer::{PtrKey, ptr},
        utilities::{SequenceStep, add_all, follow_steps, nullable_terminals},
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
    let nullable = nullable_terminals(parsers, sentinel);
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
    if let Some(steps) = follow_steps(parser) {
        expand_follow_set_of_sequence(parser, &steps, follow_sets, first_sets, nullable)
    } else {
        inherit_follow_set(parser, follow_sets)
    }
}

/// Each step's parser is followed by the first sets of the steps after it, up to and including the
/// first one that must run and can't match empty; if there is none, it is also followed by whatever
/// follows `parser` itself.
fn expand_follow_set_of_sequence(
    parser: &Rc<dyn HasChildren>,
    steps: &[SequenceStep],
    follow_sets: &mut HashMap<PtrKey, HashSet<PtrKey>>,
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    nullable: &HashSet<PtrKey>,
) -> bool {
    // Copied, because a child can be the parser itself (a self-referencing rule).
    let parent: Vec<PtrKey> = follow_sets[&ptr(parser)].iter().copied().collect();
    let mut changed = false;
    for (i, step) in steps.iter().enumerate() {
        let mut following: Vec<PtrKey> = Vec::new();
        let mut reaches_end = true;
        for next in &steps[i + 1..] {
            let next_first = &first_sets[&ptr(&next.parser)];
            following.extend(next_first.iter().filter(|k| !nullable.contains(k)));
            if !next.optional && !next_first.iter().any(|k| nullable.contains(k)) {
                reaches_end = false;
                break;
            }
        }
        if reaches_end {
            changed |= add_all(follow_sets, ptr(&step.parser), parent.iter().copied());
        }
        changed |= add_all(follow_sets, ptr(&step.parser), following);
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
