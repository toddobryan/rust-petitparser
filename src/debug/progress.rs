use std::cell::RefCell;
use std::fmt::{Debug, Display, Formatter};
use std::rc::Rc;

use crate::core::context::{Context, HasContext};
use crate::core::node::ParserNode;
use crate::core::parser::Parser;
use crate::debug::hook::{Hook, Outcome};
use crate::debug::skips_settables;
use crate::reflection::transform::{Action, Transformed, transform};

/// A node being called, during a parse with a parser made by [`progress`] or [`progress_with`].
#[derive(Clone)]
pub struct ProgressFrame {
    /// The original node, the one the handler saw, so it can be matched against the original graph.
    pub node: Rc<dyn ParserNode>,
    /// Where the node was called.
    pub context: Context,
}

impl ProgressFrame {
    /// Where the node was called.
    pub fn position(&self) -> usize {
        self.context.position()
    }
}

/// One `*` more than the position, then the node's kind, as dart's `ProgressFrame.toString` does.
impl Display for ProgressFrame {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        // `kind()`, not the node's `Debug`, which prints its whole subtree.
        write!(
            f,
            "{} {:?}",
            "*".repeat(self.position() + 1),
            self.node.kind()
        )
    }
}

/// Where the frames go: `progress_with`'s `output`.
type Output = Box<dyn FnMut(&ProgressFrame)>;

struct ProgressHook {
    node: Rc<dyn ParserNode>,
    /// Shared by all the hooks of one call of `progress_with`.
    output: Rc<RefCell<Output>>,
}

impl Hook for ProgressHook {
    fn enter(&self, context: &Context) {
        let frame = ProgressFrame {
            node: self.node.clone(),
            context: context.clone(),
        };
        (*self.output.borrow_mut())(&frame);
    }

    /// Progress is about where each call starts, so results are ignored.
    fn exit(&self, _context: &Context, _outcome: Outcome<'_>) {}
}

/// Returns a copy of `root` that prints a line for each node as it's called: one `*` more than
/// the position, then the node. A line shorter than the one before shows the parser going back,
/// backtracking; often choices can be reordered to avoid that. Settables aren't printed, as with
/// [`trace`](crate::prelude::trace).
///
/// ```
/// use rust_petitparser::prelude::*;
/// use std::rc::Rc;
///
/// let parser: Rc<dyn Parser<(char, Vec<char>)>> = Rc::new(seq2(letter(), word().star()));
/// let value = progress(&parser).parse("f123").unwrap().value;
/// assert_eq!(value, ('f', vec!['1', '2', '3']));
/// ```
///
/// prints
///
/// ```text
/// * Seq
/// * Char { kind: Letter, message: None }
/// ** PossessiveRepeating { min: 0, max: None }
/// ** Char { kind: Word, message: None }
/// *** Char { kind: Word, message: None }
/// **** Char { kind: Word, message: None }
/// ***** Char { kind: Word, message: None }
/// ```
pub fn progress<T: Debug + 'static>(root: &Rc<dyn Parser<T>>) -> Transformed<T> {
    progress_with(root, |frame| println!("{frame}"), skips_settables)
}

/// Like [`progress`], but each frame goes to `output`, and only the nodes `predicate` accepts are
/// reported. `predicate` sees every node, settables included.
///
/// `output` must not parse with the parser this returns: it is called while borrowed, so that
/// panics with "already borrowed".
pub fn progress_with<T: Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    output: impl FnMut(&ProgressFrame) + 'static,
    predicate: impl Fn(&Rc<dyn ParserNode>) -> bool,
) -> Transformed<T> {
    let output: Rc<RefCell<Output>> = Rc::new(RefCell::new(Box::new(output)));
    transform(root, move |node| {
        if predicate(node) {
            Action::Hook(Rc::new(ProgressHook {
                node: node.clone(),
                output: output.clone(),
            }))
        } else {
            Action::Keep
        }
    })
}
