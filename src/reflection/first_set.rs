//! First-set computation, ported from dart's `lib/src/reflection/internal/first_set.dart`.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::node::{NodeShape, ParserNode},
    reflection::{
        analyzer::{PtrKey, ptr},
        utilities::add_all,
    },
};

/// The first set of a parser with this shape, going by its children's sets so far. The shape has to
/// be [`unrolled`](NodeShape::unrolled). A `Leaf` gives an empty set, because the leaf itself is
/// already in its set when [`compute_first_sets`] starts.
///
/// The sentinel means "look past this to see what comes next", which isn't the same as nullable (see
/// `nullable.rs`). `&y` is nullable, but its set has no sentinel unless `y`'s does, because whatever
/// comes next has to start with `y`.
pub(crate) fn first(
    shape: &NodeShape,
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    nullable_leaves: &HashSet<PtrKey>,
    sentinel: PtrKey,
) -> HashSet<PtrKey> {
    match shape {
        NodeShape::Leaf { .. } => HashSet::new(),
        NodeShape::Child(c) => first_sets[&ptr(c)].clone(),
        NodeShape::Choice(choices) => choices
            .iter()
            .flat_map(|choice| first(choice, first_sets, nullable_leaves, sentinel))
            .collect(),
        NodeShape::Seq(shapes) => {
            let mut set: HashSet<PtrKey> = HashSet::new();
            for part in shapes {
                let firsts: HashSet<PtrKey> = first(part, first_sets, nullable_leaves, sentinel);
                set.extend(
                    firsts
                        .iter()
                        .copied()
                        .filter(|p| !nullable_leaves.contains(p)),
                );
                if !firsts.contains(&sentinel) {
                    return set;
                }
            }
            set.insert(sentinel);
            set
        }
        NodeShape::Repeat { max: Some(0), .. } => HashSet::from([sentinel]),
        NodeShape::Repeat {
            body,
            separator,
            min,
            max: _,
        } => {
            debug_assert!(
                separator.is_none(),
                "NodeShape.unrolled should never have a separator"
            );
            let mut set = first(body, first_sets, nullable_leaves, sentinel);
            if min == &0 {
                set.insert(sentinel);
            }
            set
        }
        NodeShape::PositiveLookahead(expected) => {
            first(expected, first_sets, nullable_leaves, sentinel)
        }
        NodeShape::NegativeLookahead(_) => HashSet::from([sentinel]),
    }
}

/// Computes the first set of every parser in `parsers`: the terminals it can start with, plus
/// `sentinel` if what comes after it can come next instead. Iterates to a fixed point, since
/// recursive grammars make the sets depend on each other.
pub(crate) fn compute_first_sets(
    shapes: &HashMap<PtrKey, NodeShape>,
    parsers: &[Rc<dyn ParserNode>],
    nullable_leaves: &HashSet<PtrKey>,
    sentinel: &Rc<dyn ParserNode>,
) -> HashMap<PtrKey, HashSet<PtrKey>> {
    let sentinel_ptr = ptr(sentinel);
    let mut first_sets: HashMap<PtrKey, HashSet<PtrKey>> = HashMap::new();
    for p in parsers {
        let mut p_first_set: HashSet<PtrKey> = HashSet::new();
        if p.children().is_empty() {
            p_first_set.insert(ptr(p));
        }
        if nullable_leaves.contains(&ptr(p)) {
            p_first_set.insert(sentinel_ptr);
        }
        first_sets.insert(ptr(p), p_first_set);
    }
    loop {
        let mut changed: bool = false;
        for p in parsers {
            changed |= expand_first_set(shapes, p, &mut first_sets, sentinel_ptr, nullable_leaves);
        }
        if !changed {
            break;
        }
    }
    first_sets
}

fn expand_first_set(
    shapes: &HashMap<PtrKey, NodeShape>,
    parser: &Rc<dyn ParserNode>,
    first_sets: &mut HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel: PtrKey,
    nullable_leaves: &HashSet<PtrKey>,
) -> bool {
    let firsts = first(&shapes[&ptr(parser)], first_sets, nullable_leaves, sentinel);
    add_all(first_sets, ptr(parser), firsts)
}
