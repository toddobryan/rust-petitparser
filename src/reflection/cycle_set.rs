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

/// Finds groups of parsers that can all reach each other without consuming input, with Tarjan's
/// algorithm for strongly connected components. Each group is one cycle set.
struct CycleFinder<'a> {
    first_sets: &'a HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel_ptr: PtrKey,
    /// The order in which parsers were first visited.
    indices: HashMap<PtrKey, usize>,
    /// The visited parsers whose group isn't finished yet.
    stack: Vec<Rc<dyn HasChildren>>,
    /// The members of `stack`, for fast lookup.
    on_stack: HashSet<PtrKey>,
    cycle_sets: HashMap<PtrKey, Vec<Rc<dyn HasChildren>>>,
}

impl<'a> CycleFinder<'a> {
    /// Visits `node` and everything it reaches, and returns `node`'s low value: the lowest index on
    /// the stack that the search found a way back to.
    ///
    /// If that is `node`'s own index, `node` is the first member of its group, and the group is
    /// everything on the stack from `node` up. A child that was visited but is no longer on the stack
    /// is ignored: its group is finished, so it can't lead back to `node`.
    fn strong_connect(&mut self, node: &Rc<dyn HasChildren>) -> usize {
        let index = self.indices.len();
        self.indices.insert(ptr(node), index);
        let mut low = index;
        let stack_start = self.stack.len();
        self.stack.push(node.clone());
        self.on_stack.insert(ptr(node));

        let mut has_self_loop = false;
        for child in compute_cycle_children(node, self.first_sets, self.sentinel_ptr) {
            let child_ptr: PtrKey = ptr(&child);
            if child_ptr == ptr(node) {
                has_self_loop = true;
            }
            if !self.indices.contains_key(&child_ptr) {
                low = low.min(self.strong_connect(&child));
            } else if self.on_stack.contains(&child_ptr) {
                low = low.min(self.indices[&child_ptr]);
            }
        }

        if low == index {
            let component = self.stack.split_off(stack_start);
            let cycle = if component.len() > 1 || has_self_loop {
                component.clone()
            } else {
                Vec::new()
            };
            for member in &component {
                self.on_stack.remove(&ptr(member));
                self.cycle_sets.insert(ptr(member), cycle.clone());
            }
        }
        low
    }
}

/// Computes the cycle set of every parser in `parsers`: the parsers on a cycle it is part of that
/// can be followed without consuming input (left recursion), or empty if there is none.
pub(crate) fn compute_cycle_sets(
    parsers: &[Rc<dyn HasChildren>],
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel_ptr: PtrKey,
) -> HashMap<PtrKey, Vec<Rc<dyn HasChildren>>> {
    let mut cycle_finder = CycleFinder {
        first_sets,
        sentinel_ptr,
        indices: HashMap::new(),
        stack: Vec::new(),
        on_stack: HashSet::new(),
        cycle_sets: HashMap::new(),
    };
    for p in parsers {
        if !cycle_finder.indices.contains_key(&ptr(p)) {
            cycle_finder.strong_connect(p);
        }
    }
    cycle_finder.cycle_sets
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
