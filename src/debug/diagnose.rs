use std::cell::{Cell, RefCell};
use std::fmt::{Debug, Display, Formatter};
use std::rc::Rc;

use crate::core::context::{Context, HasContext};
use crate::core::location::TextLocation;
use crate::core::node::ParserNode;
use crate::core::parser::Parser;
use crate::core::result::Failure;
use crate::debug::hook::{Hook, Outcome};
use crate::debug::skips_settables;
use crate::reflection::transform::{Action, Transformed, transform};

/// A failure that got as far as any in a failed parse with a parser made by [`diagnose`] or
/// [`diagnose_with`].
#[derive(Clone)]
pub struct DiagnosticFrame {
    /// The innermost traced node that failed there: the original node, the one the handler saw,
    /// so it can be matched against the original graph.
    pub node: Rc<dyn ParserNode>,
    /// Its failure.
    pub failure: Failure,
    /// The traced nodes that were running, outermost first, ending with `node`.
    pub stack: Vec<Rc<dyn ParserNode>>,
}

impl DiagnosticFrame {
    /// Where the failure is, counted in chars from the start of the input.
    pub fn position(&self) -> usize {
        self.failure.position()
    }

    /// Where the failure is, as a line and a column.
    pub fn location(&self) -> TextLocation {
        self.failure.location()
    }
}

/// `line:column: message (outermost > .. > node)`, as dart's `DiagnosticFrame.toString` does, with
/// each node shown by its kind.
impl Display for DiagnosticFrame {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        // `kind()`, not the nodes' `Debug`, which prints each one's whole subtree.
        let stack: Vec<String> = self
            .stack
            .iter()
            .map(|node| format!("{:?}", node.kind()))
            .collect();
        write!(
            f,
            "{}: {} ({})",
            self.location(),
            self.failure.message,
            stack.join(" > ")
        )
    }
}

/// Where the frames go: `diagnose_with`'s `output`.
type Output = Box<dyn FnMut(&DiagnosticFrame)>;

/// What every node's hook shares, one per call of `diagnose_with`.
struct DiagnoseState {
    /// The running nodes, outermost first, each with the `sequence` when it started. Dart keeps
    /// that in a local across the call; ours is split into `enter` and `exit`, and hooks are
    /// called in nested pairs, so the stack is where it waits.
    active: RefCell<Vec<(Rc<dyn ParserNode>, usize)>>,
    /// The farthest failure so far; dart's -1 is `None`.
    max_position: Cell<Option<usize>>,
    failures: RefCell<Vec<DiagnosticFrame>>,
    /// Changes each time a failure is recorded, so an outer node failing at the same place after
    /// an inner one was recorded can tell, and isn't recorded too.
    sequence: Cell<usize>,
    output: RefCell<Output>,
}

impl DiagnoseState {
    fn reset(&self) {
        self.active.borrow_mut().clear();
        self.max_position.set(None);
        self.failures.borrow_mut().clear();
        self.sequence.set(0);
    }

    fn record(&self, node: &Rc<dyn ParserNode>, failure: &Failure) {
        let stack = self
            .active
            .borrow()
            .iter()
            .map(|(node, _)| node.clone())
            .collect();
        self.failures.borrow_mut().push(DiagnosticFrame {
            node: node.clone(),
            failure: failure.clone(),
            stack,
        });
        self.sequence.set(self.sequence.get() + 1);
    }
}

struct DiagnoseHook {
    node: Rc<dyn ParserNode>,
    state: Rc<DiagnoseState>,
}

impl Hook for DiagnoseHook {
    fn enter(&self, _context: &Context) {
        let sequence = self.state.sequence.get();
        self.state
            .active
            .borrow_mut()
            .push((self.node.clone(), sequence));
    }

    fn exit(&self, _context: &Context, outcome: Outcome<'_>) {
        let state = &self.state;
        let started_at = state
            .active
            .borrow()
            .last()
            .expect("pushed by this call's enter")
            .1;
        if let Outcome::Failure(failure) = outcome {
            let position = failure.position();
            match state.max_position.get() {
                // Not as far as the farthest so far.
                Some(max) if position < max => {}
                Some(max) if position == max => {
                    // Only if no failure was recorded since this call started, so only the
                    // innermost failures are kept, but siblings' are all kept.
                    if state.sequence.get() == started_at {
                        state.record(&self.node, failure);
                    }
                }
                // Farther than any failure so far: start again from this one.
                _ => {
                    state.max_position.set(Some(position));
                    state.failures.borrow_mut().clear();
                    state.record(&self.node, failure);
                }
            }
        }
        // After recording, so the stack ends with this node.
        state.active.borrow_mut().pop();
    }
}

/// The hook around the whole parse, which starts afresh and reports the failures if it failed.
struct DiagnoseReport {
    state: Rc<DiagnoseState>,
}

impl Hook for DiagnoseReport {
    fn enter(&self, _context: &Context) {
        self.state.reset();
    }

    fn exit(&self, _context: &Context, outcome: Outcome<'_>) {
        if let Outcome::Failure(_) = outcome {
            let mut output = self.state.output.borrow_mut();
            for frame in self.state.failures.borrow().iter() {
                (*output)(frame);
            }
        }
    }
}

/// Returns a copy of `root` that, when a parse fails, prints the failures that got farthest, each
/// with the nodes that were running, outermost first. A choice or a label around a deep failure
/// can report a different one; this shows where the parse really got stuck. Settables aren't
/// shown, as with [`trace`](crate::prelude::trace).
///
/// ```
/// use rust_petitparser::prelude::*;
/// use std::rc::Rc;
///
/// let parser: Rc<dyn Parser<String>> = Rc::new(
///     choice!(seq!(char('('), digit().plus_string(), char(')')).input(), char('a').input())
///         .labeled("value"),
/// );
/// let failure = diagnose(&parser).parse("(12x)").unwrap_err();
/// assert_eq!(failure.message, "value");
/// ```
///
/// prints the failure the label hid (the joiner is shown as its address, left out here):
///
/// ```text
/// 1:4: expected `)`, but found `x` (Labeled { label: "value" } > Choice { joiner: .. } > Input { message: None } > Seq > Char { kind: Exact(')'), message: None })
/// ```
pub fn diagnose<T: Debug + 'static>(root: &Rc<dyn Parser<T>>) -> Transformed<T> {
    diagnose_with(root, |frame| println!("{frame}"), skips_settables)
}

/// Like [`diagnose`], but when a parse fails the frames go to `output`, and only the nodes
/// `predicate` accepts are recorded or appear in the stacks. `predicate` sees every node,
/// settables included.
///
/// `output` must not parse with the parser this returns: it is called while borrowed, so that
/// panics with "already borrowed".
pub fn diagnose_with<T: Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    output: impl FnMut(&DiagnosticFrame) + 'static,
    predicate: impl Fn(&Rc<dyn ParserNode>) -> bool,
) -> Transformed<T> {
    let state = Rc::new(DiagnoseState {
        active: RefCell::new(Vec::new()),
        max_position: Cell::new(None),
        failures: RefCell::new(Vec::new()),
        sequence: Cell::new(0),
        output: RefCell::new(Box::new(output)),
    });
    let hooks = state.clone();
    let diagnosed = transform(root, move |node| {
        if predicate(node) {
            Action::Hook(Rc::new(DiagnoseHook {
                node: node.clone(),
                state: hooks.clone(),
            }))
        } else {
            Action::Keep
        }
    });
    diagnosed.hooked(Rc::new(DiagnoseReport { state }))
}
