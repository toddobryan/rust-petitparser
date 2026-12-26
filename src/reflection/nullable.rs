//! Finds the nullable parsers: the ones that can succeed without consuming input. Dart has no
//! separate pass for this: its `isNullable` looks for the sentinel in a parser's first set.
//!
//! Nullable doesn't mean that a parser never fails (see `always_succeeds.rs`). `char('a').and()` is
//! nullable, because it consumes nothing when it matches, but it fails unless an `a` comes next.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::node::{NodeShape, ParserNode, PtrKey},
    reflection::analyzer::ptr,
};

/// Computes the parsers in `parsers` that are nullable. Starts with none and adds them until a full
/// pass finds no more, so a recursive rule is added only if it has a way out that consumes nothing.
pub(crate) fn compute_nullable_parsers(
    shapes: &HashMap<PtrKey, NodeShape>,
    parsers: &[Rc<dyn ParserNode>],
) -> HashSet<PtrKey> {
    let mut nullable_parsers: HashSet<PtrKey> = HashSet::new();
    loop {
        let mut changed: bool = false;
        for p in parsers {
            if !nullable_parsers.contains(&ptr(p))
                && is_nullable(&shapes[&ptr(p)], &nullable_parsers)
            {
                changed = true;
                nullable_parsers.insert(ptr(p));
            }
        }
        if !changed {
            break;
        }
    }
    nullable_parsers
}

/// Whether a parser with this shape is nullable, given that everything in `nullable_parsers` is. The
/// shape has to be [`unrolled`](NodeShape::unrolled), because a separator would be ignored here.
fn is_nullable(shape: &NodeShape, nullable_parsers: &HashSet<PtrKey>) -> bool {
    match shape {
        NodeShape::Leaf { nullable } => *nullable,
        NodeShape::Child(c) => nullable_parsers.contains(&ptr(c)),
        NodeShape::Choice(choices) => choices.iter().any(|c| is_nullable(c, nullable_parsers)),
        NodeShape::Seq(ps) => ps.iter().all(|p| is_nullable(p, nullable_parsers)),
        NodeShape::Repeat {
            body,
            separator,
            min,
            ..
        } => {
            debug_assert!(
                separator.is_none(),
                "unrolled Repeat's separator should be None"
            );
            *min == 0 || is_nullable(body, nullable_parsers)
        }
        // Whatever the body does, a lookahead that succeeds has consumed nothing.
        NodeShape::PositiveLookahead(_) | NodeShape::NegativeLookahead(_) => true,
    }
}
