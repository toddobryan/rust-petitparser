//! Follow-set computation, ported from dart's `lib/src/reflection/internal/follow_set.dart`.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::node::{NodeShape, ParserNode},
    reflection::{
        analyzer::{PtrKey, ptr},
        first_set::first,
        utilities::add_all,
    },
};

/// Grows the follow sets of every parser by walking the shapes that contain it.
#[derive(Debug)]
struct FollowFinder<'a> {
    first_sets: &'a HashMap<PtrKey, HashSet<PtrKey>>,
    follow_sets: HashMap<PtrKey, HashSet<PtrKey>>,
    nullable_parsers: &'a HashSet<PtrKey>,
    sentinel: &'a Rc<dyn ParserNode>,
    /// Whether any follow set has grown since this was last cleared.
    changed: bool,
}

impl<'a> FollowFinder<'a> {
    /// Adds `after`, what can come after `shape`, to the follow set of every child that can end it,
    /// and what can come between the children to the others. Returns what can come where `shape`
    /// starts: its own first set, plus `after` if it can match the empty input. The shape has to be
    /// [`unrolled`](NodeShape::unrolled).
    ///
    /// The sentinel means "can match the empty input" in a first set, so it's filtered out of those,
    /// but "the input can end here" in `after`, so it's kept there.
    fn visit(&mut self, shape: &NodeShape, after: &HashSet<PtrKey>) -> HashSet<PtrKey> {
        let mut set: HashSet<PtrKey> = HashSet::new();
        match shape {
            NodeShape::Leaf {
                nullable: is_nullable,
            } => {
                if *is_nullable {
                    set.extend(after);
                }
            }
            NodeShape::Child(c) => {
                self.changed |= add_all(&mut self.follow_sets, ptr(c), after.iter().copied());
                set.extend(self.first_sets[&ptr(c)].difference(self.nullable_parsers));
                if self.first_sets[&ptr(c)].contains(&ptr(self.sentinel)) {
                    set.extend(after);
                }
            }
            NodeShape::Choice(choices) => {
                for c in choices {
                    set.extend(self.visit(c, after));
                }
            }
            NodeShape::Seq(ps) => {
                let mut acc = after.clone();
                for p in ps.iter().rev() {
                    acc = self.visit(p, &acc);
                }
                set.extend(acc);
            }
            NodeShape::Repeat { max: Some(0), .. } => {
                set.extend(after);
            }
            NodeShape::Repeat { body, min, max, .. } => {
                let mut after_body = after.clone();
                // The body can be followed by another round of itself, unless it runs at most once.
                if *max != Some(1) {
                    let body_first = first(
                        body,
                        self.first_sets,
                        self.nullable_parsers,
                        ptr(self.sentinel),
                    );
                    after_body.extend(body_first.difference(self.nullable_parsers));
                }
                set.extend(self.visit(body, &after_body));
                if *min == 0 {
                    set.extend(after);
                }
            }
            NodeShape::PositiveLookahead(p) => {
                set.extend(self.visit(p, after));
            }
            NodeShape::NegativeLookahead(p) => {
                self.visit(p, after);
                set.extend(after);
            }
        }
        set
    }
}

/// Computes the follow set of every parser in `parsers`: the terminals that can come right after
/// it, plus `sentinel` if the input can end after it. Only `root` starts out followed by the end.
/// Iterates to a fixed point, like the first sets it is built from.
pub(crate) fn compute_follow_sets(
    shapes: &HashMap<PtrKey, NodeShape>,
    root: &Rc<dyn ParserNode>,
    parsers: &[Rc<dyn ParserNode>],
    first_sets: &HashMap<PtrKey, HashSet<PtrKey>>,
    nullable_parsers: &HashSet<PtrKey>,
    sentinel: &Rc<dyn ParserNode>,
) -> HashMap<PtrKey, HashSet<PtrKey>> {
    let mut follow_sets: HashMap<PtrKey, HashSet<PtrKey>> = HashMap::new();
    for p in parsers {
        let mut p_follow_set: HashSet<PtrKey> = HashSet::new();
        if ptr(p) == ptr(root) {
            p_follow_set.insert(ptr(sentinel));
        }
        follow_sets.insert(ptr(p), p_follow_set);
    }
    let mut finder = FollowFinder {
        first_sets,
        follow_sets,
        nullable_parsers,
        sentinel,
        changed: true,
    };
    while finder.changed {
        finder.changed = false;
        for p in parsers {
            let after = finder.follow_sets[&ptr(p)].clone();
            finder.visit(&shapes[&ptr(p)], &after);
        }
    }
    finder.follow_sets
}
