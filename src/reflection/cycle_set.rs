//! Cycle-set computation, ported from dart's `lib/src/reflection/internal/cycle_set.dart`.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::parser::HasChildren,
    reflection::{
        analyzer::{PtrKey, ptr},
        utilities::sequence_steps,
    },
};

/// Computes the cycle set of every parser in `parsers`: the parsers on a cycle it is part of that
/// can be followed without consuming input (left recursion), or empty if there is none.
pub(crate) fn compute_cycle_sets(
    parsers: &[Rc<dyn HasChildren>],
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel_ptr: PtrKey,
) -> HashMap<PtrKey, Vec<Rc<dyn HasChildren>>> {
    let mut cycle_sets: HashMap<PtrKey, Vec<Rc<dyn HasChildren>>> = HashMap::new();
    for p in parsers {
        // The stack starts with `p` itself, as dart's `stack ??= [parser]` does, so a cycle back
        // to `p` is closed on first sight and listed starting from `p`.
        compute_cycle_set(
            p,
            first_sets,
            sentinel_ptr,
            &mut cycle_sets,
            &mut vec![p.clone()],
        );
    }
    cycle_sets
}

fn compute_cycle_set(
    parser: &Rc<dyn HasChildren>,
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel_ptr: PtrKey,
    cycle_sets: &mut HashMap<PtrKey, Vec<Rc<dyn HasChildren>>>,
    stack: &mut Vec<Rc<dyn HasChildren>>,
) {
    let p_ptr = ptr(parser);

    if cycle_sets.contains_key(&p_ptr) {
        return;
    }
    if parser.children().is_empty() {
        cycle_sets.insert(p_ptr, Vec::new());
        return;
    }
    let children = &compute_cycle_children(parser, first_sets, sentinel_ptr);
    for child in children {
        let index = stack.iter().position(|p| ptr(p) == ptr(child));
        match index {
            Some(index) => {
                let cycle = &stack[index..];
                for p in cycle {
                    cycle_sets.insert(ptr(p), cycle.to_vec());
                }
                return;
            }
            None => {
                stack.push(child.clone());
                compute_cycle_set(child, first_sets, sentinel_ptr, cycle_sets, stack);
                stack.pop();
            }
        }
    }
    if !cycle_sets.contains_key(&ptr(parser)) {
        cycle_sets.insert(p_ptr, Vec::new());
    }
}

/// The children of `parser` that can be reached without consuming input. If `parser` runs them in
/// steps, that's every step up to and including the first one that must run and can't match empty;
/// otherwise it's all of them.
fn compute_cycle_children(
    parser: &Rc<dyn HasChildren>,
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel_ptr: PtrKey,
) -> Vec<Rc<dyn HasChildren>> {
    if let Some(steps) = sequence_steps(parser) {
        let mut children: Vec<Rc<dyn HasChildren>> = Vec::new();
        for step in steps {
            let is_nullable = first_sets[&ptr(&step.parser)].contains(&sentinel_ptr);
            children.push(step.parser);
            if !step.optional && !is_nullable {
                break;
            }
        }
        children
    } else {
        parser.children()
    }
}
