use std::cell::{Cell, RefCell};
use std::fmt::{Debug, Display, Formatter};
use std::rc::Rc;

use indexmap::IndexMap;

use crate::core::context::{Context, HasContext};
use crate::core::parser::{HasChildren, Parser};
use crate::debug::hook::{Hook, Outcome};
use crate::debug::skips_settables;
use crate::reflection::transform::{Action, Transformed, transform};

/// A node that a parse with a parser made by [`backtrack`] or [`backtrack_with`] called more than
/// once at the same position.
#[derive(Clone)]
pub struct BacktrackFrame {
    /// The original node, the one the handler saw, so it can be matched against the original graph.
    pub node: Rc<dyn HasChildren>,
    /// How many times the node was called.
    pub count: usize,
    /// How many different positions it was called at.
    pub unique_positions: usize,
    /// The most calls at any one position.
    pub max_hits: usize,
    /// The position with the most calls; on a tie, the one called at first.
    pub worst_position: usize,
}

impl BacktrackFrame {
    /// How many calls were at a position the node had already been called at.
    pub fn duplicate_count(&self) -> usize {
        self.count - self.unique_positions
    }
}

/// The calls, positions, repeated calls and `max_hits@worst_position`, then the node's kind,
/// separated by tabs, as dart's `BacktrackFrame.toString` does.
impl Display for BacktrackFrame {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        // `kind()`, not the node's `Debug`, which prints its whole subtree.
        write!(
            f,
            "{}\t{}\t{}\t{}@{}\t{:?}",
            self.count,
            self.unique_positions,
            self.duplicate_count(),
            self.max_hits,
            self.worst_position,
            self.node.kind()
        )
    }
}

/// A node's calls during one parse. It is also the node's hook.
struct FrameState {
    node: Rc<dyn HasChildren>,
    count: Cell<usize>,
    /// Position → calls there, in the order the positions were first called at, as a dart `Map`
    /// keeps them, so a tie for the worst position goes to the first.
    hits: RefCell<IndexMap<usize, usize>>,
}

impl FrameState {
    fn reset(&self) {
        self.count.set(0);
        self.hits.borrow_mut().clear();
    }

    fn frame(&self) -> BacktrackFrame {
        let hits = self.hits.borrow();
        let (mut max_hits, mut worst_position) = (0, 0);
        for (&position, &count) in hits.iter() {
            if count > max_hits {
                (max_hits, worst_position) = (count, position);
            }
        }
        BacktrackFrame {
            node: self.node.clone(),
            count: self.count.get(),
            unique_positions: hits.len(),
            max_hits,
            worst_position,
        }
    }
}

impl Hook for FrameState {
    fn enter(&self, context: &Context) {
        self.count.set(self.count.get() + 1);
        *self
            .hits
            .borrow_mut()
            .entry(context.position())
            .or_insert(0) += 1;
    }

    fn exit(&self, _context: &Context, _outcome: Outcome<'_>) {}
}

/// Where the frames go: `backtrack_with`'s `output`.
type Output = Box<dyn FnMut(&BacktrackFrame)>;

/// The hook around the whole parse, which starts every frame afresh and reports the ones called
/// more than once at a position.
struct BacktrackReport {
    /// In the order they were made: root first, then depth first.
    frames: Rc<RefCell<Vec<Rc<FrameState>>>>,
    output: RefCell<Output>,
}

impl Hook for BacktrackReport {
    fn enter(&self, _context: &Context) {
        for frame in self.frames.borrow().iter() {
            frame.reset();
        }
    }

    fn exit(&self, _context: &Context, _outcome: Outcome<'_>) {
        let mut repeated: Vec<BacktrackFrame> = self
            .frames
            .borrow()
            .iter()
            .map(|frame| frame.frame())
            .filter(|frame| frame.duplicate_count() > 0)
            .collect();
        // Most repeated calls first, then most calls at one position; `sort_by` is stable, so
        // ties stay in the order the frames were made.
        repeated.sort_by(|a, b| {
            b.duplicate_count()
                .cmp(&a.duplicate_count())
                .then(b.max_hits.cmp(&a.max_hits))
        });
        let mut output = self.output.borrow_mut();
        for frame in &repeated {
            (*output)(frame);
        }
    }
}

/// Returns a copy of `root` that finds the nodes each parse calls more than once at the same
/// position: work that reordering or factoring a choice could save. At the end of each parse it
/// prints a line for each such node, most repeated calls first: its calls, the positions it was
/// called at, the repeated calls, the most calls at one position and where, then the node.
/// Settables aren't printed, as with [`trace`](crate::prelude::trace).
///
/// ```
/// use rust_petitparser::prelude::*;
/// use std::rc::Rc;
///
/// let atom: Rc<dyn Parser<Vec<char>>> = Rc::new(word().plus());
/// let parser: Rc<dyn Parser<(char, Vec<char>, char)>> = Rc::new(choice!(
///     Seq3 { p1: Rc::new(char('a')), p2: atom.clone(), p3: Rc::new(char('!')) },
///     Seq3 { p1: Rc::new(char('a')), p2: atom.clone(), p3: Rc::new(char('?')) },
/// ));
/// assert!(backtrack(&parser).parse("a12?").is_ok());
/// ```
///
/// prints, with tabs between the fields:
///
/// ```text
/// 6   3   3   2@1   Char { kind: Word, message: None }
/// 2   1   1   2@1   PossessiveRepeating { min: 1, max: None }
/// ```
///
/// `atom` is shared through `Seq3`'s fields, not with `seq3(.., atom.clone(), ..)`: that would wrap
/// each clone in a new `Rc`, and each wrapper would be a node of its own, with its own frame.
pub fn backtrack<T: Debug + 'static>(root: &Rc<dyn Parser<T>>) -> Transformed<T> {
    backtrack_with(root, |frame| println!("{frame}"), skips_settables)
}

/// Like [`backtrack`], but at the end of each parse the frames go to `output`, and only the nodes
/// `predicate` accepts are counted. `predicate` sees every node, settables included.
///
/// `output` must not parse with the parser this returns: it is called while borrowed, so that
/// panics with "already borrowed".
pub fn backtrack_with<T: Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    output: impl FnMut(&BacktrackFrame) + 'static,
    predicate: impl Fn(&Rc<dyn HasChildren>) -> bool,
) -> Transformed<T> {
    let frames = Rc::new(RefCell::new(Vec::new()));
    let made = frames.clone();
    // The handler is called once for each original node, before its children.
    let counted = transform(root, move |node| {
        if predicate(node) {
            let frame = Rc::new(FrameState {
                node: node.clone(),
                count: Cell::new(0),
                hits: RefCell::new(IndexMap::new()),
            });
            made.borrow_mut().push(frame.clone());
            Action::Hook(frame)
        } else {
            Action::Keep
        }
    });
    counted.hooked(Rc::new(BacktrackReport {
        frames,
        output: RefCell::new(Box::new(output)),
    }))
}
