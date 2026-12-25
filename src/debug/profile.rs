use std::cell::{Cell, RefCell};
use std::fmt::{Debug, Display, Formatter};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::core::context::Context;
use crate::core::node::ParserNode;
use crate::core::parser::Parser;
use crate::debug::hook::{Hook, Outcome};
use crate::debug::skips_settables;
use crate::reflection::transform::{Action, Transformed, transform};

/// One node's numbers at the end of a parse with a parser made by [`profile`] or
/// [`profile_with`]. They add up over every parse with the same parser.
#[derive(Clone)]
pub struct ProfileFrame {
    /// The original node, the one the handler saw, so it can be matched against the original graph.
    pub node: Rc<dyn ParserNode>,
    /// How many times the node was called.
    pub count: usize,
    /// How many of those calls succeeded.
    pub success_count: usize,
    /// The time spent in the node, its children included. A recursive node's nested calls are
    /// part of its outermost call's time, not counted again.
    pub elapsed: Duration,
}

impl ProfileFrame {
    /// How many calls failed.
    pub fn failure_count(&self) -> usize {
        self.count - self.success_count
    }
}

/// The calls, successes, failures and microseconds, then the node's kind, separated by tabs, as
/// dart's `ProfileFrame.toString` does.
impl Display for ProfileFrame {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        // `kind()`, not the node's `Debug`, which prints its whole subtree.
        write!(
            f,
            "{}\t{}\t{}\t{}\t{:?}",
            self.count,
            self.success_count,
            self.failure_count(),
            self.elapsed.as_micros(),
            self.node.kind()
        )
    }
}

/// A node's numbers while parsing. It is also the node's hook.
struct FrameState {
    node: Rc<dyn ParserNode>,
    count: Cell<usize>,
    success_count: Cell<usize>,
    /// How many calls of this node are running, so a recursive one is timed once.
    nesting: Cell<usize>,
    started: Cell<Option<Instant>>,
    elapsed: Cell<Duration>,
}

impl FrameState {
    fn new(node: Rc<dyn ParserNode>) -> Self {
        FrameState {
            node,
            count: Cell::new(0),
            success_count: Cell::new(0),
            nesting: Cell::new(0),
            started: Cell::new(None),
            elapsed: Cell::new(Duration::ZERO),
        }
    }

    fn frame(&self) -> ProfileFrame {
        ProfileFrame {
            node: self.node.clone(),
            count: self.count.get(),
            success_count: self.success_count.get(),
            elapsed: self.elapsed.get(),
        }
    }
}

// Dart's `nesting` and `Stopwatch`: only the outermost of a node's running calls starts and stops
// the clock, or a recursive node's nested time would be counted twice.
impl Hook for FrameState {
    fn enter(&self, _context: &Context) {
        self.count.set(self.count.get() + 1);
        if self.nesting.get() == 0 {
            self.started.set(Some(Instant::now()));
        }
        self.nesting.set(self.nesting.get() + 1);
    }

    fn exit(&self, _context: &Context, outcome: Outcome<'_>) {
        if let Outcome::Success { .. } = outcome {
            self.success_count.set(self.success_count.get() + 1);
        }
        self.nesting.set(self.nesting.get() - 1);
        if self.nesting.get() == 0 {
            let started = self.started.take().expect("set by the outermost enter");
            self.elapsed.set(self.elapsed.get() + started.elapsed());
        }
    }
}

/// Where the frames go: `profile_with`'s `output`.
type Output = Box<dyn FnMut(&ProfileFrame)>;

/// The hook around the whole parse, which reports every frame once it's over.
struct ProfileReport {
    /// In the order they were made: root first, then depth first.
    frames: Rc<RefCell<Vec<Rc<FrameState>>>>,
    /// A different `RefCell` from `frames`', so both can be borrowed while reporting.
    output: RefCell<Output>,
}

impl Hook for ProfileReport {
    fn enter(&self, _context: &Context) {}

    fn exit(&self, _context: &Context, _outcome: Outcome<'_>) {
        let mut output = self.output.borrow_mut();
        for frame in self.frames.borrow().iter() {
            (*output)(&frame.frame());
        }
    }
}

/// Returns a copy of `root` that counts each node's calls, successes and failures, and times them.
/// At the end of each parse it prints a line for each node: those numbers, then the microseconds
/// spent in the node and its children, then the node. Settables aren't printed, as with
/// [`trace`](crate::prelude::trace).
///
/// ```
/// use rust_petitparser::prelude::*;
/// use std::rc::Rc;
///
/// let parser: Rc<dyn Parser<(char, Vec<char>)>> = Rc::new(seq2(letter(), word().star()));
/// let value = profile(&parser).parse("f1234567890").unwrap().value;
/// assert_eq!(value.1.len(), 10);
/// ```
///
/// prints something like this, with tabs between the fields, though the times vary:
///
/// ```text
/// 1   1   0   14  Seq
/// 1   1   0   1   Char { kind: Letter, message: None }
/// 1   1   0   9   PossessiveRepeating { min: 0, max: None }
/// 11  10  1   2   Char { kind: Word, message: None }
/// ```
pub fn profile<T: Debug + 'static>(root: &Rc<dyn Parser<T>>) -> Transformed<T> {
    profile_with(root, |frame| println!("{frame}"), skips_settables)
}

/// Like [`profile`], but at the end of each parse every frame goes to `output`, and only the
/// nodes `predicate` accepts are profiled. `predicate` sees every node, settables included.
///
/// `output` must not parse with the parser this returns: it is called while borrowed, so that
/// panics with "already borrowed".
pub fn profile_with<T: Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    output: impl FnMut(&ProfileFrame) + 'static,
    predicate: impl Fn(&Rc<dyn ParserNode>) -> bool,
) -> Transformed<T> {
    let frames = Rc::new(RefCell::new(Vec::new()));
    let made = frames.clone();
    // The handler is called once for each original node, before its children.
    let profiled = transform(root, move |node| {
        if predicate(node) {
            let frame = Rc::new(FrameState::new(node.clone()));
            made.borrow_mut().push(frame.clone());
            Action::Hook(frame)
        } else {
            Action::Keep
        }
    });
    profiled.hooked(Rc::new(ProfileReport {
        frames,
        output: RefCell::new(Box::new(output)),
    }))
}
