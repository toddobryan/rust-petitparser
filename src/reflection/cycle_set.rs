//! Cycle-set computation, ported from dart's `lib/src/reflection/internal/cycle_set.dart`.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::node::{NodeShape, ParserNode},
    reflection::analyzer::{PtrKey, ptr},
};

/// Finds groups of parsers that can all reach each other without consuming input, with Tarjan's
/// algorithm for strongly connected components. Each group is one cycle set.
struct CycleFinder<'a> {
    shapes: &'a HashMap<PtrKey, NodeShape>,
    first_sets: &'a HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel_ptr: PtrKey,
    /// The order in which parsers were first visited.
    indices: HashMap<PtrKey, usize>,
    /// The visited parsers whose group isn't finished yet.
    stack: Vec<Rc<dyn ParserNode>>,
    /// The members of `stack`, for fast lookup.
    on_stack: HashSet<PtrKey>,
    cycle_sets: HashMap<PtrKey, Vec<Rc<dyn ParserNode>>>,
}

impl<'a> CycleFinder<'a> {
    /// Visits `node` and everything it reaches, and returns `node`'s low value: the lowest index on
    /// the stack that the search found a way back to.
    ///
    /// If that is `node`'s own index, `node` is the first member of its group, and the group is
    /// everything on the stack from `node` up. A child that was visited but is no longer on the stack
    /// is ignored: its group is finished, so it can't lead back to `node`.
    fn strong_connect(&mut self, node: &Rc<dyn ParserNode>) -> usize {
        let index = self.indices.len();
        self.indices.insert(ptr(node), index);
        let mut low = index;
        let stack_start = self.stack.len();
        self.stack.push(node.clone());
        self.on_stack.insert(ptr(node));

        let mut has_self_loop = false;
        for child in compute_cycle_children(self.shapes, node, self.first_sets, self.sentinel_ptr) {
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
    shapes: &HashMap<PtrKey, NodeShape>,
    parsers: &[Rc<dyn ParserNode>],
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel_ptr: PtrKey,
) -> HashMap<PtrKey, Vec<Rc<dyn ParserNode>>> {
    let mut cycle_finder = CycleFinder {
        shapes,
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

/// Adds the children that `shape` can reach without consuming input to `children`, and returns
/// whether `shape` can match the empty input.
fn collect_reachable(
    shape: &NodeShape,
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel: PtrKey,
    children: &mut Vec<Rc<dyn ParserNode>>,
) -> bool {
    match shape {
        NodeShape::Leaf {
            nullable: is_nullable,
        } => *is_nullable,
        NodeShape::Child(c) => {
            children.push(c.clone());
            first_sets[&ptr(c)].contains(&sentinel)
        }
        NodeShape::Choice(choices) => {
            let mut nullable: bool = false;
            for choice in choices {
                nullable |= collect_reachable(choice, first_sets, sentinel, children);
            }
            nullable
        }
        NodeShape::Seq(ps) => ps
            .iter()
            .all(|p| collect_reachable(p, first_sets, sentinel, children)),
        NodeShape::Repeat { max: Some(0), .. } => true,
        NodeShape::Repeat {
            body,
            separator: _,
            min,
            max: _,
        } => collect_reachable(body, first_sets, sentinel, children) || *min == 0,
        NodeShape::PositiveLookahead(p) | NodeShape::NegativeLookahead(p) => {
            collect_reachable(p, first_sets, sentinel, children);
            true
        }
    }
}

/// The children of `parser` that can be reached without consuming input.
fn compute_cycle_children(
    shapes: &HashMap<PtrKey, NodeShape>,
    parser: &Rc<dyn ParserNode>,
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    sentinel_ptr: PtrKey,
) -> Vec<Rc<dyn ParserNode>> {
    let mut cycle_children: Vec<Rc<dyn ParserNode>> = Vec::new();
    collect_reachable(
        &shapes[&ptr(parser)],
        first_sets,
        sentinel_ptr,
        &mut cycle_children,
    );
    cycle_children
}
