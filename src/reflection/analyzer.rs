use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::parser::HasChildren,
    parser::misc::epsilon::epsilon,
    reflection::{
        always_succeeds::compute_always_succeeds,
        cycle_set::compute_cycle_sets,
        first_set::compute_first_sets,
        follow_set::compute_follow_sets,
        internal::path::{breadth_first_search, breadth_first_search_target, depth_first_search},
        path::ParserPath,
    },
};

pub(crate) type PtrKey = *const ();

pub(crate) fn ptr(p: &Rc<dyn HasChildren>) -> PtrKey {
    p.identity()
}

pub struct Analyzer {
    pub parsers: Vec<Rc<dyn HasChildren>>,
    sentinel: Rc<dyn HasChildren>, // an EpsilonParser<()> used as nullable marker
    first_sets: HashMap<PtrKey, HashSet<PtrKey>>,
    cycle_sets: HashMap<PtrKey, Vec<Rc<dyn HasChildren>>>,
    follow_sets: HashMap<PtrKey, HashSet<PtrKey>>,
    always_succeeds: HashSet<PtrKey>,
    by_ptr: HashMap<PtrKey, Rc<dyn HasChildren>>, // ptr -> Rc, for lookup
}

impl Analyzer {
    pub fn new(root: Rc<dyn HasChildren>) -> Self {
        let mut stack: Vec<Rc<dyn HasChildren>> = vec![root.clone()];
        let mut seen: HashSet<PtrKey> = HashSet::from([ptr(&root)]);
        let mut parsers: Vec<Rc<dyn HasChildren>> = Vec::new();
        let mut by_ptr: HashMap<PtrKey, Rc<dyn HasChildren>> = HashMap::new();

        while let Some(current) = stack.pop() {
            parsers.push(current.clone());
            by_ptr.insert(ptr(&current), current.clone());
            for child in current.children().into_iter().rev() {
                if seen.insert(ptr(&child)) {
                    stack.push(child);
                }
            }
        }

        let sentinel: Rc<dyn HasChildren> = Rc::new(epsilon());
        by_ptr.insert(ptr(&sentinel), sentinel.clone());

        let first_sets = compute_first_sets(&parsers, &sentinel);
        let cycle_sets = compute_cycle_sets(&parsers, &first_sets, ptr(&sentinel));
        let follow_sets = compute_follow_sets(&root, &parsers, &first_sets, &sentinel);
        let always_succeeds = compute_always_succeeds(&parsers);

        Analyzer {
            parsers,
            sentinel,
            first_sets,
            cycle_sets,
            follow_sets,
            always_succeeds,
            by_ptr,
        }
    }

    pub fn all_children(&self, parser: &Rc<dyn HasChildren>) -> Vec<Rc<dyn HasChildren>> {
        let mut reachable: HashSet<PtrKey> = HashSet::new();
        let mut result: Vec<Rc<dyn HasChildren>> = Vec::new();
        let mut stack: Vec<Rc<dyn HasChildren>> = parser.children(); // start from children, not self
        while let Some(current) = stack.pop() {
            if reachable.insert(ptr(&current)) {
                result.push(current.clone());
                for child in current.children() {
                    if !reachable.contains(&ptr(&child)) {
                        stack.push(child);
                    }
                }
            }
        }
        result
    }

    /// Returns a shortest path from `source` that satisfies `predicate`, if there is one.
    ///
    /// The predicate sees the whole path, so every path shorter than the match has to be tried, and
    /// every path at all if nothing matches. A graph with much sharing can have exponentially many.
    /// If you only want to reach a known parser, use [`find_path_to`](Self::find_path_to).
    ///
    /// # Panics
    /// If `source` is not part of this analyzer.
    pub fn find_path(
        &self,
        source: &Rc<dyn HasChildren>,
        predicate: &impl Fn(&ParserPath) -> bool,
    ) -> Option<ParserPath> {
        assert!(
            self.by_ptr.contains_key(&ptr(source)),
            "source is not part of this analyzer"
        );
        breadth_first_search(source, predicate)
    }

    /// Returns a shortest path from `source` to `target`, if there is one.
    ///
    /// Visits each parser at most once, however many paths lead to it.
    ///
    /// # Panics
    /// If `source` or `target` is not part of this analyzer.
    pub fn find_path_to(
        &self,
        source: &Rc<dyn HasChildren>,
        target: &Rc<dyn HasChildren>,
    ) -> Option<ParserPath> {
        assert!(
            self.by_ptr.contains_key(&ptr(source)),
            "source is not part of this analyzer"
        );
        assert!(
            self.by_ptr.contains_key(&ptr(target)),
            "target is not part of this analyzer"
        );
        breadth_first_search_target(source, |p| ptr(p) == ptr(target))
    }

    /// Returns the paths from `source` that satisfy `predicate`, depth first.
    ///
    /// No path visits a parser twice, so this ends on recursive grammars, and a path that matches is
    /// not extended further. The search is lazy: each path is found only when the iterator is asked
    /// for it, so taking the first few is cheap. Collecting them all can still take exponentially
    /// long, since there can be exponentially many: use [`find_path`](Self::find_path) for the
    /// shortest.
    ///
    /// The iterator doesn't borrow the analyzer or `source`.
    ///
    /// # Panics
    /// If `source` is not part of this analyzer.
    pub fn find_all_paths<P: Fn(&ParserPath) -> bool>(
        &self,
        source: &Rc<dyn HasChildren>,
        predicate: P,
    ) -> impl Iterator<Item = ParserPath> + use<P> {
        assert!(
            self.by_ptr.contains_key(&ptr(source)),
            "source is not part of this analyzer"
        );
        depth_first_search(source.clone(), predicate)
    }

    /// Returns the paths from `source` to `target`, depth first. See
    /// [`find_all_paths`](Self::find_all_paths) for the cost.
    ///
    /// # Panics
    /// If `source` or `target` is not part of this analyzer.
    pub fn find_all_paths_to(
        &self,
        source: &Rc<dyn HasChildren>,
        target: &Rc<dyn HasChildren>,
    ) -> impl Iterator<Item = ParserPath> + use<> {
        assert!(
            self.by_ptr.contains_key(&ptr(target)),
            "target is not part of this analyzer"
        );
        let target = ptr(target);
        self.find_all_paths(source, move |path: &ParserPath| {
            ptr(&path.target()) == target
        })
    }

    pub fn first_set(&self, p: &Rc<dyn HasChildren>) -> Vec<Rc<dyn HasChildren>> {
        let sentinel_ptr = ptr(&self.sentinel);
        self.first_sets[&ptr(p)]
            .iter()
            .filter(|&&k| k != sentinel_ptr)
            .filter_map(|k| self.by_ptr.get(k).cloned())
            .collect()
    }

    pub fn is_nullable(&self, p: &Rc<dyn HasChildren>) -> bool {
        self.first_sets[&ptr(p)].contains(&ptr(&self.sentinel))
    }

    /// Whether `p` never fails, whatever the input.
    ///
    /// This is stricter than [`is_nullable`](Self::is_nullable), which says that `p` can match the
    /// empty input. `any().star_lazy(char(';'))` is nullable, but fails if there is no `;`. May miss
    /// parsers that never fail, but a `true` is always right.
    pub fn always_succeeds(&self, p: &Rc<dyn HasChildren>) -> bool {
        self.always_succeeds.contains(&ptr(p))
    }

    /// The terminals that can come right after `p`, not counting the end of input; see
    /// `is_followed_by_end` for that.
    pub fn follow_set(&self, p: &Rc<dyn HasChildren>) -> Vec<Rc<dyn HasChildren>> {
        let sentinel_ptr = ptr(&self.sentinel);
        self.follow_sets[&ptr(p)]
            .iter()
            .filter(|&&k| k != sentinel_ptr)
            .filter_map(|k| self.by_ptr.get(k).cloned())
            .collect()
    }

    /// Whether the input can end right after `p` (dart's sentinel in `followSet`).
    pub fn is_followed_by_end(&self, p: &Rc<dyn HasChildren>) -> bool {
        self.follow_sets[&ptr(p)].contains(&ptr(&self.sentinel))
    }

    pub fn cycle_set(&self, p: &Rc<dyn HasChildren>) -> &[Rc<dyn HasChildren>] {
        self.cycle_sets
            .get(&ptr(p))
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }
}
