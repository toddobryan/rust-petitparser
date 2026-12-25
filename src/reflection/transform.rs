use std::fmt::Debug;
use std::{any::Any, cell::RefCell, collections::HashMap, rc::Rc};

use crate::core::node::{NodeKind, NodeShape};
use crate::debug::hook::{Hook, HookedParser};
use crate::{
    core::{context::Context, node::ParserNode, parser::Parser, result::ParseResult},
    parser::combinator::settable::SettableParser,
};

pub enum Action {
    /// Rebuild the node.
    Keep,
    /// Use this parser in place of the node, as it is. Holds an `Rc<dyn Parser<U>>`; build it
    /// with `Action::replace`.
    Replace(Box<dyn Any>),
    /// Rebuild the node, as for `Keep`, then wrap it so `hook` sees every call to it.
    Hook(Rc<dyn Hook>),
}

impl Action {
    pub fn replace<U: Debug + 'static>(parser: Rc<dyn Parser<U>>) -> Self {
        Action::Replace(Box::new(parser))
    }
}

pub struct Rebuilder<'a> {
    handler: &'a dyn Fn(&Rc<dyn ParserNode>) -> Action,
    /// Original node's address → its result, an `Rc<dyn Parser<U>>`.
    rebuilt: HashMap<*const (), Box<dyn Any>>,
    /// Original `RefCell`'s address → the new `SettableParser<U>`.
    settables: HashMap<*const (), Box<dyn Any>>,
}

impl Rebuilder<'_> {
    /// Returns the new version of `parser`, a node of the original graph. Parsers call this on each
    /// of their children from `rebuild`; `transform` calls it on the root.
    pub fn transformed<U: Debug + 'static>(
        &mut self,
        parser: &Rc<dyn Parser<U>>,
    ) -> Rc<dyn Parser<U>> {
        // 1. Already done? A node shared by two parents must become one new node, not two.
        let key = parser.identity();
        if let Some(done) = self.rebuilt.get(&key) {
            return done
                .downcast_ref::<Rc<dyn Parser<U>>>()
                .expect("only transformed::<U> stores under this key")
                .clone();
        }

        // 2. Ask the handler. It takes the type-erased view, so one handler serves every `U`.
        let node: Rc<dyn ParserNode> = parser.clone();
        let handler = self.handler; // a `&dyn Fn` is `Copy`; this ends the borrow of `self`
        let result = match handler(&node) {
            // 3a. Rebuild it. Its `rebuild` calls `self.transformed` on each of its children.
            Action::Keep => Rc::clone(parser).rebuild(self),
            // 3b. Use the replacement as it is.
            Action::Replace(target) => target
                .downcast_ref::<Rc<dyn Parser<U>>>()
                .unwrap_or_else(|| {
                    panic!(
                        "the replacement for {:?} produces a different value type",
                        node.kind()
                    )
                })
                .clone(),
            // 3c. Rebuild it, and wrap it in the hook.
            Action::Hook(hook) => Rc::new(HookedParser {
                delegate: Rc::clone(parser).rebuild(self),
                hook,
            }),
        };

        // 4. Remember it for the next parent that reaches the same node.
        self.rebuilt.insert(key, Box::new(result.clone()));
        result
    }

    pub fn transformed_settable<U: Debug + 'static>(
        &mut self,
        cell: &Rc<RefCell<Rc<dyn Parser<U>>>>,
    ) -> SettableParser<U> {
        let key = Rc::as_ptr(cell) as *const ();
        if let Some(parser) = self.settables.get(&key) {
            return parser
                .downcast_ref::<SettableParser<U>>()
                .expect("we only put SettableParsers in here")
                .clone();
        }

        let new_settable = SettableParser::<U>::undefined();
        self.settables.insert(key, Box::new(new_settable.clone()));

        let body = cell.borrow().clone();
        let body = self.transformed(&body);
        *new_settable.delegate.borrow_mut() = body;
        new_settable
    }
}

pub fn transform<T: Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    handler: impl Fn(&Rc<dyn ParserNode>) -> Action,
) -> Transformed<T> {
    let mut rebuilder = Rebuilder {
        handler: &handler,
        rebuilt: HashMap::new(),
        settables: HashMap::new(),
    };
    let new_root = rebuilder.transformed(root);
    Transformed {
        root: new_root,
        owners: rebuilder.settables.into_values().collect(),
    }
}

pub struct Transformed<T> {
    root: Rc<dyn Parser<T>>,
    /// The new settables. The new graph refers to most of them only through `Weak`s.
    #[allow(dead_code)]
    owners: Vec<Box<dyn Any>>,
}

impl<T: Debug + 'static> Transformed<T> {
    /// Wraps the root in `hook`, and keeps the settables. For a tool that reports around a whole
    /// parse, as `profile` does: the hook is outside the graph, so a recursive root still calls it
    /// once per parse.
    pub(crate) fn hooked(self, hook: Rc<dyn Hook>) -> Self {
        Transformed {
            root: Rc::new(HookedParser {
                delegate: self.root,
                hook,
            }),
            owners: self.owners,
        }
    }
}

// By hand, because `owners` holds `Box<dyn Any>`s, whose `Debug` prints only `Any { .. }`, and the
// settables in it are already reachable from `root`.
impl<T: 'static> Debug for Transformed<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Transformed")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

impl<T: 'static> ParserNode for Transformed<T> {
    fn shape(&self) -> NodeShape {
        NodeShape::Child(self.root.clone())
    }

    fn kind(&self) -> NodeKind<'_> {
        self.root.kind()
    }

    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        vec![self.root.clone()]
    }
}

impl<T: Debug + 'static> Parser<T> for Transformed<T> {
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        self.root.parse_on(context)
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.root.fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        r.transformed(&self.root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;
    use crate::reflection::equality::parsers_equal;
    use std::collections::HashSet;

    fn keep(_: &Rc<dyn ParserNode>) -> Action {
        Action::Keep
    }

    fn erased<T: 'static>(parser: &Rc<dyn Parser<T>>) -> Rc<dyn ParserNode> {
        parser.clone()
    }

    fn address<P: ?Sized>(parser: &Rc<P>) -> *const () {
        Rc::as_ptr(parser) as *const ()
    }

    /// The address of every node reachable from `root`.
    fn addresses(root: Rc<dyn ParserNode>) -> HashSet<*const ()> {
        Analyzer::new(root).parsers.iter().map(address).collect()
    }

    /// Upstream's 'copy'.
    #[test]
    fn copy() {
        let mut settable = SettableParser::undefined();
        settable.set(lowercase());
        let input: Rc<dyn Parser<char>> = Rc::new(settable);

        let output = transform(&input, keep);

        assert_ne!(address(&input), address(&output.root));
        assert!(matches!(output.root.kind(), NodeKind::Settable));
        assert!(parsers_equal(&erased(&input), &erased(&output.root)));
        // Upstream's copy has a new child too. Ours shares the leaf, which never changes.
        assert_eq!(
            address(&input.children()[0]),
            address(&output.root.children()[0])
        );
    }

    /// Upstream's 'loop (existing)': three rules in a ring. Upstream's ring is strong; ours closes
    /// through `.borrow()`s, as a grammar's does.
    #[test]
    fn loop_existing() {
        let mut inner = SettableParser::<()>::undefined();
        let mut middle = SettableParser::<()>::undefined();
        let mut outer = SettableParser::<()>::undefined();
        middle.set(inner.borrow());
        outer.set(middle.borrow());
        inner.set(outer.borrow());
        let input: Rc<dyn Parser<()>> = Rc::new(outer.clone());

        let output = transform(&input, keep);

        assert!(parsers_equal(&erased(&input), &erased(&output.root)));
        let inputs = addresses(erased(&input));
        let outputs = addresses(erased(&output.root));
        assert_eq!(inputs.len(), 4, "the owner and three refs");
        assert!(inputs.is_disjoint(&outputs));
        // Each `.borrow()` comes back as a `.borrow()`, so the copy has no strong cycle.
        assert!(linter(erased(&output.root), &[&StrongSettableCycle]).is_empty());

        // The copy keeps its own rules alive: walking it upgrades every `Weak` in it.
        drop((input, inner, middle, outer));
        assert_eq!(addresses(erased(&output.root)).len(), 4);
    }

    /// A handler that replaces every node structurally equal to `source` with `target`, as
    /// upstream's tests do with `isEqualTo`.
    fn replacing<U: Debug + 'static>(
        source: &Rc<dyn Parser<U>>,
        target: &Rc<dyn Parser<U>>,
    ) -> impl Fn(&Rc<dyn ParserNode>) -> Action {
        let source = erased(source);
        let target = target.clone();
        move |node| {
            if parsers_equal(node, &source) {
                Action::replace(target.clone())
            } else {
                Action::Keep
            }
        }
    }

    /// A settable whose body is `body` itself, not `body` wrapped in another `Rc` as `set` would.
    fn settable_of<U: Debug + 'static>(body: &Rc<dyn Parser<U>>) -> SettableParser<U> {
        let settable = SettableParser::undefined();
        *settable.delegate.borrow_mut() = body.clone();
        settable
    }

    /// Upstream's 'root'.
    #[test]
    fn root() {
        let source: Rc<dyn Parser<char>> = Rc::new(lowercase());
        let target: Rc<dyn Parser<char>> = Rc::new(uppercase());

        let output = transform(&source, replacing(&source, &target));

        assert_eq!(address(&output.root), address(&target));
        assert!(!parsers_equal(&erased(&source), &erased(&output.root)));
        assert!(parsers_equal(&erased(&source), &rc_erased(lowercase())));
    }

    /// Upstream's 'single'.
    #[test]
    fn single() {
        let source: Rc<dyn Parser<char>> = Rc::new(lowercase());
        let target: Rc<dyn Parser<char>> = Rc::new(uppercase());
        let input: Rc<dyn Parser<char>> = Rc::new(settable_of(&source));

        let output = transform(&input, replacing(&source, &target));

        assert_ne!(address(&input), address(&output.root));
        assert!(!parsers_equal(&erased(&input), &erased(&output.root)));
        assert_eq!(address(&input.children()[0]), address(&source));
        assert_eq!(address(&output.root.children()[0]), address(&target));
    }

    /// Upstream's 'double'. Built as a `Seq2` literal so that both parts are the same `Rc`;
    /// `seq2` would wrap each in its own.
    #[test]
    fn double() {
        let source: Rc<dyn Parser<char>> = Rc::new(lowercase());
        let target: Rc<dyn Parser<char>> = Rc::new(uppercase());
        let pair = |p: &Rc<dyn Parser<char>>| -> Rc<dyn Parser<(char, char)>> {
            Rc::new(Seq2 {
                p1: p.clone(),
                p2: p.clone(),
            })
        };
        let input = pair(&source);

        let output = transform(&input, replacing(&source, &target));

        assert_ne!(address(&input), address(&output.root));
        assert!(!parsers_equal(&erased(&input), &erased(&output.root)));
        assert!(parsers_equal(&erased(&input), &erased(&pair(&source))));
        assert!(parsers_equal(
            &erased(&output.root),
            &erased(&pair(&target))
        ));
        let children = output.root.children();
        assert_eq!(address(&children[0]), address(&children[1]));
    }

    /// Upstream's 'loop (new)': the replacement is a ring of rules, used as it is.
    #[test]
    fn loop_new() {
        let source: Rc<dyn Parser<char>> = Rc::new(lowercase());
        let mut inner = SettableParser::<char>::undefined();
        let mut middle = SettableParser::<char>::undefined();
        let mut outer = SettableParser::<char>::undefined();
        middle.set(inner.borrow());
        outer.set(middle.borrow());
        inner.set(outer.borrow());
        let ring: Rc<dyn Parser<char>> = Rc::new(outer.clone());

        let output = transform(&source, replacing(&source, &ring));

        assert_eq!(address(&output.root), address(&ring));
        assert!(!parsers_equal(&erased(&source), &erased(&output.root)));
    }

    /// Ours: `Action::replace` can't check that the replacement's value type matches the node's,
    /// so `transformed` does.
    #[test]
    #[should_panic(expected = "produces a different value type")]
    fn replacement_of_another_value_type_panics() {
        let input: Rc<dyn Parser<char>> = Rc::new(lowercase());
        let target: Rc<dyn Parser<String>> = Rc::new(string("a"));

        let _ = transform(&input, move |_| Action::replace(target.clone()));
    }

    fn rc_erased<T: Debug + 'static>(parser: impl Parser<T>) -> Rc<dyn ParserNode> {
        Rc::new(parser)
    }
}
