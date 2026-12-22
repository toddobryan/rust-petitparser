use std::cell::{Cell, RefCell};
use std::fmt::{Debug, Display, Formatter};
use std::rc::Rc;

use crate::core::context::{Context, HasContext};
use crate::core::kind::ParserKind;
use crate::core::parser::{HasChildren, Parser};
use crate::core::result::{ParseResult, Success};
use crate::debug::hook::{Hook, Outcome};
use crate::reflection::transform::{Action, Transformed, transform};

/// A node being entered, or returning its result, during a parse with a parser made by [`trace`]
/// or [`trace_with`].
#[derive(Clone)]
pub struct TraceEvent {
    /// The original node, the one the handler saw, so it can be matched against the original graph.
    pub node: Rc<dyn HasChildren>,
    /// Where the node was called.
    pub context: Context,
    /// `None` on entry. On exit, the result, with the value as its `{:?}` text.
    pub result: Option<ParseResult<String>>,
    /// How many traced nodes are still running around this one; 0 for the outermost.
    pub level: usize,
}

/// Two spaces per level, then the node's kind on entry, or its result on exit, as dart's
/// `TraceEvent.toString` does.
impl Display for TraceEvent {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", "  ".repeat(self.level))?;
        match &self.result {
            // `kind()`, not the node's `Debug`, which prints its whole subtree.
            None => write!(f, "{:?}", self.node.kind()),
            // Not `Success`'s own `Display`, which would put the value's text in quotes again.
            Some(Ok(success)) => write!(
                f,
                "Success[{}={}]: {}",
                success.position(),
                success.location(),
                success.value
            ),
            Some(Err(failure)) => write!(f, "{failure}"),
        }
    }
}

/// Where the events go: `trace_with`'s `output`.
type Output = Box<dyn FnMut(&TraceEvent)>;

/// What every node's hook shares, one per call of `trace_with`.
struct TraceState {
    output: RefCell<Output>,
    /// Outside `output`'s `RefCell`, so nothing else is borrowed while `output` runs.
    level: Cell<usize>,
}

impl TraceState {
    fn emit(&self, event: TraceEvent) {
        (*self.output.borrow_mut())(&event);
    }
}

struct TraceHook {
    node: Rc<dyn HasChildren>,
    state: Rc<TraceState>,
}

impl TraceHook {
    fn event(
        &self,
        context: &Context,
        result: Option<ParseResult<String>>,
        level: usize,
    ) -> TraceEvent {
        TraceEvent {
            node: self.node.clone(),
            context: context.clone(),
            result,
            level,
        }
    }
}

// Hooks are called in nested pairs, so a counter is enough for the level. Dart keeps a `parent`
// link in each event instead.
impl Hook for TraceHook {
    fn enter(&self, context: &Context) {
        let level = self.state.level.get();
        self.state.emit(self.event(context, None, level));
        self.state.level.set(level + 1);
    }

    fn exit(&self, context: &Context, outcome: Outcome<'_>) {
        let level = self.state.level.get() - 1;
        self.state.level.set(level);
        let result = match outcome {
            Outcome::Success { context, value } => Ok(Success {
                context: context.clone(),
                value: format!("{value:?}"),
            }),
            Outcome::Failure(failure) => Err(failure.clone()),
        };
        self.state.emit(self.event(context, Some(result), level));
    }
}

/// Returns a copy of `root` that prints each node as it's entered, and its result as it returns,
/// indented by how deeply the calls are nested. Settables aren't printed: they only pass through
/// to their body, and each `.borrow()` of a rule is a node, so every rule would show up twice.
///
/// ```
/// use rust_petitparser::prelude::*;
/// use std::rc::Rc;
///
/// let parser: Rc<dyn Parser<(char, Vec<char>)>> = Rc::new(seq2(letter(), word().star()));
/// let value = trace(&parser).parse("f1").unwrap().value;
/// assert_eq!(value, ('f', vec!['1']));
/// ```
///
/// prints
///
/// ```text
/// Seq
///   Char { kind: Letter, message: None }
///   Success[1=1:2]: 'f'
///   PossessiveRepeating { min: 0, max: None }
///     Char { kind: Word, message: None }
///     Success[2=1:3]: '1'
///     Char { kind: Word, message: None }
///     Failure[2=1:3]: expected word character (letter, digit, or '_'), but reached end of input
///   Success[2=1:3]: ['1']
/// Success[2=1:3]: ('f', ['1'])
/// ```
pub fn trace<T: Debug + 'static>(root: &Rc<dyn Parser<T>>) -> Transformed<T> {
    trace_with(
        root,
        |event| println!("{event}"),
        |node| !matches!(node.kind(), ParserKind::Settable | ParserKind::SettableRef),
    )
}

/// Like [`trace`], but each event goes to `output`, and only the nodes `predicate` accepts are
/// traced. `predicate` sees every node, settables included.
///
/// `output` must not parse with the parser this returns: it is called while borrowed, so that
/// panics with "already borrowed".
pub fn trace_with<T: Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    output: impl FnMut(&TraceEvent) + 'static,
    predicate: impl Fn(&Rc<dyn HasChildren>) -> bool,
) -> Transformed<T> {
    let state = Rc::new(TraceState {
        output: RefCell::new(Box::new(output)),
        level: Cell::new(0),
    });
    transform(root, move |node| {
        if predicate(node) {
            Action::Hook(Rc::new(TraceHook {
                node: node.clone(),
                state: state.clone(),
            }))
        } else {
            Action::Keep
        }
    })
}
