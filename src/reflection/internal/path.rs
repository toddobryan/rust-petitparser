use std::{
    collections::{HashMap, VecDeque, hash_map::Entry},
    rc::Rc,
};

use crate::{
    core::{kind::PtrKey, parser::HasChildren},
    reflection::{analyzer::ptr, path::ParserPath},
};

/// The paths from `source` that satisfy `predicate`, depth first, each found only when asked for,
/// as dart's `depthFirstSearch` (a `sync*` generator) does. A path that matches isn't extended,
/// and no path visits a parser twice.
pub(crate) fn depth_first_search<P: Fn(&ParserPath) -> bool>(
    source: Rc<dyn HasChildren>,
    predicate: P,
) -> impl Iterator<Item = ParserPath> + use<P> {
    DepthFirstSearch::new(source, predicate)
}

/// The iterator [`depth_first_search`] returns. Rust has no stable generators, so this keeps the
/// stack a recursive search would: `path` and, for each of its parsers whose children are being
/// tried, a frame.
struct DepthFirstSearch<P> {
    /// The path so far. It always holds at least the source.
    path: ParserPath,
    /// For each parser on `path` whose children are being tried: its children, and the index of the
    /// next one to try.
    frames: Vec<(Vec<Rc<dyn HasChildren>>, usize)>,
    /// Whether `path`'s last parser has yet to be checked against `predicate`. It has no frame.
    fresh: bool,
    predicate: P,
}

impl<P> DepthFirstSearch<P> {
    fn new(source: Rc<dyn HasChildren>, predicate: P) -> Self {
        Self {
            path: ParserPath::new(vec![source], Vec::new()),
            frames: Vec::new(),
            fresh: true,
            predicate,
        }
    }

    /// Takes the last parser off `path`, unless it's the source: a path is never empty.
    fn retreat(&mut self) {
        if self.path.parsers.len() > 1 {
            self.path.pop();
        }
    }
}

impl<P: Fn(&ParserPath) -> bool> Iterator for DepthFirstSearch<P> {
    type Item = ParserPath;

    fn next(&mut self) -> Option<ParserPath> {
        loop {
            if self.fresh {
                self.fresh = false;
                if (self.predicate)(&self.path) {
                    let found = self.path.clone();
                    self.retreat(); // a match isn't extended
                    return Some(found);
                }
                self.frames.push((self.path.target().children(), 0));
            }
            let (children, next) = self.frames.last_mut()?;
            match children.get(*next) {
                None => {
                    self.frames.pop();
                    self.retreat();
                }
                Some(child) => {
                    let (child, index) = (child.clone(), *next);
                    *next += 1;
                    if !self.path.contains(&child) {
                        self.path.push(child, index);
                        self.fresh = true;
                    }
                }
            }
        }
    }
}

pub(crate) fn breadth_first_search(
    source: &Rc<dyn HasChildren>,
    predicate: impl Fn(&ParserPath) -> bool,
) -> Option<ParserPath> {
    let mut queue: VecDeque<ParserPath> = VecDeque::new();
    queue.push_back(ParserPath {
        parsers: vec![source.clone()],
        indexes: Vec::new(),
    });
    while let Some(path) = queue.pop_front() {
        if predicate(&path) {
            return Some(path);
        }
        let children = path.target().children();
        for (i, child) in children.into_iter().enumerate() {
            if !path.contains(&child) {
                let mut new_path = path.clone();
                new_path.push(child, i);
                queue.push_back(new_path);
            }
        }
    }
    None
}

type ParentMap = HashMap<PtrKey, Option<(Rc<dyn HasChildren>, usize)>>;

pub(crate) fn breadth_first_search_target(
    source: &Rc<dyn HasChildren>,
    predicate: impl Fn(&Rc<dyn HasChildren>) -> bool,
) -> Option<ParserPath> {
    if predicate(source) {
        return Some(ParserPath {
            parsers: vec![source.clone()],
            indexes: Vec::new(),
        });
    }
    let mut queue: VecDeque<Rc<dyn HasChildren>> = VecDeque::new();
    queue.push_back(source.clone());
    let mut parents: ParentMap = ParentMap::new();
    parents.insert(ptr(source), None);

    while let Some(current) = queue.pop_front() {
        let children = current.children();
        for (i, child) in children.into_iter().enumerate() {
            if let Entry::Vacant(e) = parents.entry(ptr(&child)) {
                e.insert(Some((current.clone(), i)));
                if predicate(&child) {
                    let mut node = ptr(&child);
                    let mut parsers = vec![child];
                    let mut indexes: Vec<usize> = vec![];
                    while let Some(Some((parent, index))) = parents.get(&node) {
                        parsers.push(parent.clone());
                        indexes.push(*index);
                        node = ptr(parent);
                    }
                    parsers.reverse();
                    indexes.reverse();
                    return Some(ParserPath { parsers, indexes });
                }
                queue.push_back(child);
            }
        }
    }
    None
}
