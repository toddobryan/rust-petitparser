//! Dart's `nfa.dart`: a nondeterministic finite automaton, run with Thompson's algorithm, which
//! takes time linear in the input and never backtracks.

use std::collections::HashSet;
use std::ops::{Index, IndexMut, RangeInclusive};

use super::node::{Node, RegexpError, next_char};
use super::pattern::RegexpPattern;

/// A state's index in its NFA. Dart links state objects to each other; their graph has cycles, so
/// here the NFA owns its states in a `Vec` and they refer to each other by index.
pub type StateId = usize;

/// A state of an [`Nfa`], dart's `NfaState`.
#[derive(Default)]
pub struct NfaState {
    pub is_end: bool,
    /// The state each range of characters leads to. Dart keeps one entry per UTF-16 code unit;
    /// a range keeps a complement, which here covers every `char`, to a few entries.
    pub transitions: Vec<(RangeInclusive<char>, StateId)>,
    /// States reached without reading anything.
    pub epsilons: Vec<StateId>,
    /// States reached by reading any character.
    pub dots: Vec<StateId>,
    /// States reached without reading anything, at the start of the input.
    pub start_anchors: Vec<StateId>,
    /// States reached without reading anything, at the end of the input.
    pub end_anchors: Vec<StateId>,
}

/// The states of an NFA while [`Node::to_nfa`] makes them.
#[derive(Default)]
pub struct NfaBuilder {
    states: Vec<NfaState>,
}

impl NfaBuilder {
    /// A new start state and a new accepting end state, unconnected.
    pub fn fragment(&mut self) -> (StateId, StateId) {
        let start = self.states.len();
        self.states.push(NfaState::default());
        self.states.push(NfaState {
            is_end: true,
            ..NfaState::default()
        });
        (start, start + 1)
    }

    /// Connects the end of one fragment to the start of the next, which stops `from` accepting.
    pub fn chain(&mut self, from: StateId, to: StateId) {
        self.states[from].epsilons.push(to);
        self.states[from].is_end = false;
    }

    /// Dart's `_collectAcceptedCodePoints`: the characters that take the fragment from `start`
    /// to `end` in one step, with only epsilons before and after. Returned sorted and merged.
    /// Dart remembers which states reach the end across calls, but can remember a wrong `false`
    /// for a state it reached through a cycle; this searches again from each state instead.
    pub fn accepted_chars(&self, start: StateId, end: StateId) -> Vec<RangeInclusive<char>> {
        let mut ranges = vec![];
        for state in self.epsilon_closure(start) {
            for (range, target) in &self.states[state].transitions {
                if self
                    .epsilon_closure(*target)
                    .iter()
                    .any(|&s| s == end || self.states[s].is_end)
                {
                    ranges.push(range.clone());
                }
            }
        }
        merge(ranges)
    }

    /// `state` and every state reached from it through epsilons alone.
    fn epsilon_closure(&self, state: StateId) -> Vec<StateId> {
        let mut seen = HashSet::from([state]);
        let mut stack = vec![state];
        let mut result = vec![];
        while let Some(state) = stack.pop() {
            result.push(state);
            for &next in &self.states[state].epsilons {
                if seen.insert(next) {
                    stack.push(next);
                }
            }
        }
        result
    }

    pub fn finish(self, start: StateId) -> Nfa {
        Nfa {
            states: self.states,
            start,
        }
    }
}

impl Index<StateId> for NfaBuilder {
    type Output = NfaState;

    fn index(&self, id: StateId) -> &NfaState {
        &self.states[id]
    }
}

impl IndexMut<StateId> for NfaBuilder {
    fn index_mut(&mut self, id: StateId) -> &mut NfaState {
        &mut self.states[id]
    }
}

/// Sorts `ranges` and merges the ones that overlap or touch.
fn merge(mut ranges: Vec<RangeInclusive<char>>) -> Vec<RangeInclusive<char>> {
    ranges.sort_by_key(|range| *range.start());
    let mut merged: Vec<RangeInclusive<char>> = vec![];
    for range in ranges {
        match merged.last_mut() {
            Some(last) if next_char(*last.end()).is_none_or(|next| *range.start() <= next) => {
                if range.end() > last.end() {
                    *last = *last.start()..=*range.end();
                }
            }
            _ => merged.push(range),
        }
    }
    merged
}

/// A compiled regular expression, dart's `Nfa`. Positions are in chars, where dart's are in
/// UTF-16 code units.
pub struct Nfa {
    states: Vec<NfaState>,
    start: StateId,
}

impl Nfa {
    /// Compiles `regexp`, dart's `Nfa.fromString`.
    pub fn from_string(regexp: &str) -> Result<Nfa, RegexpError> {
        Node::from_string(regexp)?.to_nfa()
    }

    /// Adds `state` and what it reaches without reading, at `index`, to `states`.
    fn add_states(&self, state: StateId, states: &mut StateSet, index: usize, end: usize) {
        let mut stack = vec![state];
        while let Some(state) = stack.pop() {
            if !states.insert(state) {
                continue;
            }
            let s = &self.states[state];
            stack.extend(&s.epsilons);
            // As in dart, `^` is the start of the whole input, not of where matching starts.
            if index == 0 {
                stack.extend(&s.start_anchors);
            }
            if index == end {
                stack.extend(&s.end_anchors);
            }
        }
    }

    fn any_end(&self, states: &StateSet) -> bool {
        states.list.iter().any(|&s| self.states[s].is_end)
    }
}

impl RegexpPattern for Nfa {
    fn try_match(&self, input: &[char], start: usize, end: usize) -> Option<usize> {
        let mut result = None;
        let mut current = StateSet::new(self.states.len());
        let mut next = StateSet::new(self.states.len());
        self.add_states(self.start, &mut current, start, end);
        if self.any_end(&current) {
            result = Some(start);
        }
        for (i, &c) in input.iter().enumerate().take(end).skip(start) {
            next.clear();
            for &state in &current.list {
                let s = &self.states[state];
                for (range, target) in &s.transitions {
                    if range.contains(&c) {
                        self.add_states(*target, &mut next, i + 1, end);
                    }
                }
                for &target in &s.dots {
                    self.add_states(target, &mut next, i + 1, end);
                }
            }
            if next.list.is_empty() {
                break;
            }
            std::mem::swap(&mut current, &mut next);
            if self.any_end(&current) {
                result = Some(i + 1);
            }
        }
        result
    }
}

/// A set of states that keeps the order they were added in, as dart's `Set` does.
struct StateSet {
    list: Vec<StateId>,
    member: Vec<bool>,
}

impl StateSet {
    fn new(size: usize) -> StateSet {
        StateSet {
            list: vec![],
            member: vec![false; size],
        }
    }

    fn insert(&mut self, state: StateId) -> bool {
        if self.member[state] {
            return false;
        }
        self.member[state] = true;
        self.list.push(state);
        true
    }

    fn clear(&mut self) {
        for &state in &self.list {
            self.member[state] = false;
        }
        self.list.clear();
    }
}
