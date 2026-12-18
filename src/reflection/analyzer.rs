use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    core::parser::HasChildren,
    parser::misc::epsilon::epsilon,
    reflection::{
        cycle_set::compute_cycle_sets,
        first_set::compute_first_sets,
        follow_set::compute_follow_sets,
        path::{ParserPath, depth_first_search},
    },
};

pub(crate) type PtrKey = *const ();

pub(crate) fn ptr(p: &Rc<dyn HasChildren>) -> PtrKey {
    Rc::as_ptr(p) as PtrKey
}

pub struct Analyzer {
    pub parsers: Vec<Rc<dyn HasChildren>>,
    sentinel: Rc<dyn HasChildren>, // an EpsilonParser<()> used as nullable marker
    first_sets: HashMap<PtrKey, HashSet<PtrKey>>,
    cycle_sets: HashMap<PtrKey, Vec<Rc<dyn HasChildren>>>,
    follow_sets: HashMap<PtrKey, HashSet<PtrKey>>,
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

        Analyzer {
            parsers,
            sentinel,
            first_sets,
            cycle_sets,
            follow_sets,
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

    pub fn find_path(
        &self,
        source: &Rc<dyn HasChildren>,
        predicate: &impl Fn(&ParserPath) -> bool,
    ) -> Option<ParserPath> {
        let mut path: Option<ParserPath> = None;
        for current in self.find_all_paths(source, predicate) {
            if path.is_none() || current.len() < path.as_ref()?.len() {
                path = Some(current);
            }
        }
        path
    }

    pub fn find_all_paths(
        &self,
        source: &Rc<dyn HasChildren>,
        predicate: &impl Fn(&ParserPath) -> bool,
    ) -> Vec<ParserPath> {
        assert!(
            self.by_ptr.contains_key(&ptr(source)),
            "source is not part of this analyzer"
        );
        depth_first_search(
            &mut ParserPath::new(vec![source.clone()], Vec::new()),
            predicate,
        )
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
