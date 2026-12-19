use std::{
    collections::{HashMap, VecDeque, hash_map::Entry},
    rc::Rc,
};

use crate::{
    core::{kind::PtrKey, parser::HasChildren},
    reflection::{analyzer::ptr, path::ParserPath},
};

pub(crate) fn depth_first_search(
    path: &mut ParserPath,
    predicate: &impl Fn(&ParserPath) -> bool,
) -> Vec<ParserPath> {
    if predicate(path) {
        return vec![path.clone()];
    }
    let mut results = Vec::new();
    let children = path.target().children(); // hoist: owns the Vec, so push/pop below is fine
    for (i, child) in children.iter().enumerate() {
        if !path.contains(child) {
            path.push(child.clone(), i);
            results.extend(depth_first_search(path, predicate));
            path.pop();
        }
    }
    results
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
