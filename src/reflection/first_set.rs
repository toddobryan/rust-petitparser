//! First-set computation, ported from dart's `lib/src/reflection/internal/first_set.dart`.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::parser::HasChildren,
    reflection::{
        analyzer::{PtrKey, ptr},
        utilities::{is_directly_nullable, is_sequence},
    },
};

/// Computes the first set of every parser in `parsers`: the terminals it can start with, plus
/// `sentinel` if it can match the empty input. Iterates to a fixed point, since recursive grammars
/// make the sets depend on each other.
pub(crate) fn compute_first_sets(
    parsers: &[Rc<dyn HasChildren>],
    sentinel: &Rc<dyn HasChildren>,
) -> HashMap<PtrKey, HashSet<PtrKey>> {
    let sentinel_ptr = ptr(sentinel);
    let mut first_sets: HashMap<PtrKey, HashSet<PtrKey>> = HashMap::new();
    for p in parsers {
        let mut p_first_set: HashSet<PtrKey> = HashSet::new();
        if p.children().is_empty() {
            p_first_set.insert(ptr(p));
        }
        if is_directly_nullable(p) {
            p_first_set.insert(sentinel_ptr);
        }
        first_sets.insert(ptr(p), p_first_set);
    }
    loop {
        let mut changed: bool = false;
        for p in parsers {
            changed |= expand_first_set(p, &mut first_sets, sentinel_ptr);
        }
        if !changed {
            break;
        }
    }
    first_sets
}

fn expand_first_set(
    parser: &Rc<dyn HasChildren>,
    first_sets: &mut HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel_ptr: PtrKey,
) -> bool {
    let mut changed: bool = false;
    if is_sequence(parser) {
        for child in parser.children() {
            let mut is_nullable = false;
            let to_add: Vec<PtrKey> = first_sets[&ptr(&child)].iter().copied().collect();
            let first_set = first_sets.get_mut(&ptr(parser)).unwrap();
            for pk in to_add {
                if pk == sentinel_ptr {
                    is_nullable = true;
                } else {
                    changed |= first_set.insert(pk);
                }
            }
            if !is_nullable {
                return changed;
            }
        }
        changed |= first_sets
            .get_mut(&ptr(parser))
            .unwrap()
            .insert(sentinel_ptr);
    } else {
        for child in parser.children() {
            let to_add: Vec<PtrKey> = first_sets[&ptr(&child)].iter().copied().collect();
            let first_set = first_sets.get_mut(&ptr(parser)).unwrap();
            for pk in to_add {
                changed |= first_set.insert(pk);
            }
        }
    }
    changed
}
