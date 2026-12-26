use std::any::{Any, TypeId};
use std::fmt::Debug;
use std::rc::Rc;

use crate::parser::{character::CharKind, repeater::separated::Trailing};

pub type PtrKey = *const ();

/// Value-type-erased view of a parser as a node in its grammar's graph, used for reflection / the
/// linter. It is a *required* supertrait of `Parser<T>` (every parser must describe its
/// [`shape`](ParserNode::shape) — no opt-out), and it is deliberately *not* generic over the value
/// type: a parser's children may each produce a different `T`, so a tree-walker needs a single
/// non-generic handle to recurse through. `Rc<dyn Parser<T>>` upcasts to
/// `Rc<dyn ParserNode>` (trait upcasting), so a combinator can put its delegate straight into a
/// [`NodeShape::Child`].
pub trait ParserNode: Debug {
    fn shape(&self) -> NodeShape;

    fn kind(&self) -> NodeKind<'_>;

    /// The parsers in this one's [`shape`](ParserNode::shape), from left to right. Don't override
    /// this: it always has to list the same parsers as the shape.
    fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        self.shape().children()
    }

    /// A parser that produces a value which a surrounding flatten (`.input()`) would discard.
    /// Derived from [`kind`](ParserNode::kind) — the one remaining semantic helper now that the
    /// raw type-flags are gone; all classification goes through `kind()` (a `matches!` on the
    /// returned [`NodeKind`]). UnitParser is left out, since returning () is like returning
    /// nothing.
    fn is_result_producing(&self) -> bool {
        matches!(
            self.kind(),
            NodeKind::Constant { .. }
                | NodeKind::Input { .. }
                | NodeKind::Map(_)
                | NodeKind::ElementsAt { .. }
                | NodeKind::Pick { .. }
                | NodeKind::Token
                | NodeKind::OnlyIf { .. }
        )
    }

    /// What tells one node of a graph from another: the analyzer, the path searches, `transform`
    /// and so the debug tools treat two parsers with the same identity as one node. By default it's
    /// the parser's address.
    ///
    /// An `Rc` passes everything through to the parser inside, so it has that parser's identity.
    /// That's why `seq2(p.clone(), p.clone())` shares `p`, though `seq2` wraps each argument in an
    /// `Rc` of its own. Override this only in a parser that passes both [`kind`](ParserNode::kind)
    /// and [`shape`](ParserNode::shape) through to another.
    fn identity(&self) -> PtrKey {
        (self as *const Self).cast()
    }
}

impl<P: ParserNode + ?Sized> ParserNode for Rc<P> {
    fn shape(&self) -> NodeShape {
        (**self).shape()
    }

    fn kind(&self) -> NodeKind<'_> {
        (**self).kind()
    }

    fn identity(&self) -> PtrKey {
        (**self).identity()
    }
}

/// Identifies a stored function for parser equality, since closures can't be compared.
///
/// A named function or a closure that captures nothing is zero-sized, so two of the same type are
/// the same function, and their keys are equal. Each closure expression has its own type. A
/// capturing closure has state we can't compare, so its key also holds its `Rc`'s address, and it
/// equals only itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FnKey {
    type_id: TypeId,
    /// `None` when the function is zero-sized.
    ptr: Option<*const ()>,
}

impl FnKey {
    /// The key of the function in `f`. Take it before `f` is coerced to `Rc<dyn Fn ..>`, while `F`
    /// is the concrete type: every `dyn Fn` of one signature has the same `TypeId`.
    pub fn of<F: 'static>(f: &Rc<F>) -> Self {
        let type_id = TypeId::of::<F>();
        let ptr = if size_of::<F>() == 0 {
            None
        } else {
            Some(Rc::as_ptr(f) as *const ())
        };
        Self { type_id, ptr }
    }
}

/// A stored function with its [`FnKey`]. Build one with `keyed_fn!`, which takes the key before
/// coercing to `dyn`.
pub struct KeyedFn<F: ?Sized> {
    pub f: Rc<F>,
    pub key: FnKey,
}

impl<F: ?Sized> Clone for KeyedFn<F> {
    fn clone(&self) -> Self {
        Self {
            f: Rc::clone(&self.f),
            key: self.key,
        }
    }
}

impl<F: ?Sized> Debug for KeyedFn<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyedFn")
            .field("f", &"<function>")
            .field("key", &self.key)
            .finish()
    }
}

/// Builds a [`KeyedFn`] from a closure, where the target `dyn Fn ..` type is known from context
/// (a field or a return type). A function can't do this generically: turning `Rc<F>` into
/// `Rc<dyn ..>` for a generic target needs the unstable `Unsize`.
macro_rules! keyed_fn {
    ($f:expr) => {{
        let rc = ::std::rc::Rc::new($f);
        $crate::core::node::KeyedFn {
            key: $crate::core::node::FnKey::of(&rc),
            f: rc,
        }
    }};
}
pub(crate) use keyed_fn;

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum NodeKind<'a> {
    And,
    Char {
        kind: &'a CharKind,
        message: Option<&'a str>,
    },
    CharacterRepeating {
        test: FnKey,
        message: Option<&'a str>,
        min: usize,
        max: Option<usize>,
    },
    Choice {
        joiner: PtrKey,
    },
    /// `is_unit` says whether the value is `()`, so that [`UnitConstant`] can suggest `unit()`.
    ///
    /// [`UnitConstant`]: crate::reflection::linter_rules::UnitConstant
    Constant {
        value: NeverEq,
        is_unit: bool,
    },
    Continuation(NeverEq),
    ElementsAt {
        indexes: &'a [i32],
    },
    EndOfInput {
        message: &'a str,
    },
    Epsilon(NeverEq),
    Failure {
        message: Option<&'a str>,
    },
    FlatMap {
        f: FnKey,
    },
    GreedyRepeating {
        min: usize,
        max: Option<usize>,
    },
    Hooked,
    Input {
        message: Option<&'a str>,
    },
    Labeled {
        label: &'a str,
    },
    LazyRepeating {
        min: usize,
        max: Option<usize>,
    },
    Map(NeverEq),
    Newline {
        message: Option<&'a str>,
    },
    Not {
        message: &'a str,
    },
    OnlyIf {
        predicate: FnKey,
        factory: Option<FnKey>,
        message: Option<&'a str>,
    },
    /// `opt()` has no `otherwise`, so two with equal delegates compare equal. `opt_with()` has a
    /// value that might not be comparable, so it never equals anything.
    Optional {
        otherwise: Option<NeverEq>,
    },
    Pick {
        index: i32,
    },
    Position,
    PossessiveRepeating {
        min: usize,
        max: Option<usize>,
    },
    PredicateChar {
        test: FnKey,
        message: Option<&'a str>,
    },
    Predicate {
        predicate: FnKey,
        length: usize,
        message: &'a str,
    },
    Regex {
        pattern: &'a str,
        message: &'a str,
    },
    SeparatedListRepeating {
        min: usize,
        max: Option<usize>,
        trailing: Trailing,
    },
    Seq,
    /// The owning `SettableParser` (strong `Rc`). Distinct from `SettableRef` so
    /// `UnresolvedSettable` flags an unresolved rule once (at the owner) and so an owner and a
    /// `.borrow()` of it don't compare structurally equal (which would false-flag `DuplicateParser`).
    Settable,
    /// A `SettableParserRef` (weak back-reference). See `Settable`.
    SettableRef,
    Skip,
    String {
        literal: &'a str,
        message: &'a str,
        ignore_case: bool,
    },
    Success(NeverEq),
    Token,
    Trim,
    Undefined {
        message: &'a str,
    },
    Unit,
    /// Catch-all for custom `ParserNode` implementors outside this crate's own parser set
    /// (e.g. `TabularDefinition`). The payload is the custom parser's own structural-equality
    /// hook: it lets a downstream parser opt into the linter's `DuplicateParser`/`RepeatedChoice`/
    /// etc. by defining how two of its kind compare. Use [`AlwaysDistinct`] to opt out (never
    /// equal). Only the parser's *own* identity (type + scalar props) needs comparing here — its
    /// children are compared separately by `structural_eq`'s recursion.
    Other(Rc<dyn CustomNodeKind>),
}

/// The structural-equality hook a custom (out-of-crate) parser supplies via
/// [`NodeKind::Other`]. Implement it, then return `NodeKind::Other(Rc::new(YourKind))` from
/// your parser's `ParserNode::kind()`.
///
/// Compare against `other` by downcasting it (trait-upcast to `&dyn Any`, then `downcast_ref`) —
/// for a parser whose identity is entirely its children, that's just a type check:
/// `(other as &dyn std::any::Any).downcast_ref::<YourKind>().is_some()`.
pub trait CustomNodeKind: Any + Debug {
    /// Whether `self` and `other` represent structurally-equal parsers (ignoring children, which
    /// are compared elsewhere). Should be symmetric — the implementor's responsibility.
    fn eq_custom(&self, other: &dyn CustomNodeKind) -> bool;
}

// Makes `Rc<dyn CustomNodeKind>: PartialEq`, so `NodeKind` keeps deriving `PartialEq`.
impl PartialEq for dyn CustomNodeKind {
    fn eq(&self, other: &Self) -> bool {
        self.eq_custom(other)
    }
}

/// A ready-made [`CustomNodeKind`] for custom parsers that don't want to participate in
/// structural equality: it never compares equal to anything (not even another `AlwaysDistinct`),
/// so the linter treats each such parser as unique.
#[derive(Debug)]
pub struct AlwaysDistinct;

impl CustomNodeKind for AlwaysDistinct {
    fn eq_custom(&self, _: &dyn CustomNodeKind) -> bool {
        false
    }
}

/// Marker used by opaque `NodeKind` variants (`Map`/`Constant`/`Epsilon`/…) whose payloads are
/// closures or type-erased values that can't be compared: it makes those variants compare unequal
/// under the derived `PartialEq` (conservative — never a false "equal").
#[derive(Clone, Debug)]
pub struct NeverEq;

impl PartialEq for NeverEq {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

#[derive(Clone, Debug)]
pub enum NodeShape {
    Leaf {
        nullable: bool,
    },
    Child(Rc<dyn ParserNode>),
    Seq(Vec<NodeShape>),
    Choice(Vec<NodeShape>),
    Repeat {
        body: Box<NodeShape>,
        separator: Option<(Box<NodeShape>, Trailing)>,
        min: usize,
        max: Option<usize>,
    },
    /// Succeeds if the body does, without consuming input.
    PositiveLookahead(Box<NodeShape>),
    /// Succeeds if the body fails, without consuming input.
    NegativeLookahead(Box<NodeShape>),
}

impl NodeShape {
    pub(crate) fn repeat(body_shape: NodeShape, min: usize, max: Option<usize>) -> Self {
        NodeShape::Repeat {
            body: Box::new(body_shape),
            separator: None,
            min,
            max,
        }
    }

    /// The parsers in this shape from left to right, a `Repeat`'s body before its separator.
    pub(crate) fn children(&self) -> Vec<Rc<dyn ParserNode>> {
        let mut children = Vec::new();
        self.collect_children(&mut children);
        children
    }

    fn collect_children(&self, children: &mut Vec<Rc<dyn ParserNode>>) {
        match self {
            NodeShape::Leaf { .. } => (),
            NodeShape::Child(child) => children.push(child.clone()),
            NodeShape::Seq(parts) | NodeShape::Choice(parts) => {
                for part in parts {
                    part.collect_children(children);
                }
            }
            NodeShape::Repeat {
                body, separator, ..
            } => {
                body.collect_children(children);
                if let Some((separator, _)) = separator {
                    separator.collect_children(children);
                }
            }
            NodeShape::PositiveLookahead(body) | NodeShape::NegativeLookahead(body) => {
                body.collect_children(children)
            }
        }
    }

    /// This shape with every separated `Repeat` written out, `d` separated by `s` as `d (s d)*`, so
    /// the analyzer sees only `Repeat`s without a separator.
    pub(crate) fn unrolled(self) -> Self {
        let all = |parts: Vec<Self>| parts.into_iter().map(Self::unrolled).collect();
        match self {
            NodeShape::Leaf { .. } | NodeShape::Child(_) => self,
            NodeShape::Seq(parts) => NodeShape::Seq(all(parts)),
            NodeShape::Choice(parts) => NodeShape::Choice(all(parts)),
            NodeShape::PositiveLookahead(body) => {
                NodeShape::PositiveLookahead(Box::new(body.unrolled()))
            }
            NodeShape::NegativeLookahead(body) => {
                NodeShape::NegativeLookahead(Box::new(body.unrolled()))
            }
            NodeShape::Repeat {
                body,
                separator: None,
                min,
                max,
            } => Self::repeat(body.unrolled(), min, max),
            NodeShape::Repeat {
                body,
                separator: Some((separator, trailing)),
                min,
                max,
            } => Self::unrolled_list(body.unrolled(), separator.unrolled(), trailing, min, max),
        }
    }

    /// `min` to `max` of `element`, separated by `separator`: `d (s d)*` and the trailing separator.
    fn unrolled_list(
        element: Self,
        separator: Self,
        trailing: Trailing,
        min: usize,
        max: Option<usize>,
    ) -> Self {
        // The first element is outside the repeat, so it has one fewer.
        let rest = Self::repeat(
            NodeShape::Seq(vec![separator.clone(), element.clone()]),
            min.saturating_sub(1),
            max.map(|max| max.saturating_sub(1)),
        );
        let mut parts = vec![element, rest];
        match trailing {
            Trailing::Disallowed => (),
            Trailing::Allowed => parts.push(Self::repeat(separator, 0, Some(1))),
            Trailing::Required => parts.push(separator),
        }
        let list = NodeShape::Seq(parts);
        if min == 0 {
            // The whole list is optional, and never there if it can't have even one element.
            Self::repeat(list, 0, Some(max.map_or(1, |max| max.min(1))))
        } else {
            list
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::{character::char, combinator::sequence::seq2, ext::ParserExt};

    #[derive(Debug)]
    struct TypeCheckKind; // identity is just "same type" (like a children-only custom parser)

    impl CustomNodeKind for TypeCheckKind {
        fn eq_custom(&self, other: &dyn CustomNodeKind) -> bool {
            (other as &dyn Any)
                .downcast_ref::<TypeCheckKind>()
                .is_some()
        }
    }

    #[derive(Debug)]
    struct OtherTypeCheckKind;

    impl CustomNodeKind for OtherTypeCheckKind {
        fn eq_custom(&self, other: &dyn CustomNodeKind) -> bool {
            (other as &dyn Any)
                .downcast_ref::<OtherTypeCheckKind>()
                .is_some()
        }
    }

    fn other(k: impl CustomNodeKind + 'static) -> NodeKind<'static> {
        NodeKind::Other(Rc::new(k))
    }

    #[test]
    fn type_check_kind_equals_same_type() {
        assert_eq!(other(TypeCheckKind), other(TypeCheckKind));
    }

    #[test]
    fn type_check_kind_differs_from_other_type() {
        assert_ne!(other(TypeCheckKind), other(OtherTypeCheckKind));
    }

    #[test]
    fn always_distinct_never_equal_even_to_itself() {
        assert_ne!(other(AlwaysDistinct), other(AlwaysDistinct));
    }

    #[test]
    fn other_never_equals_a_builtin_variant() {
        assert_ne!(other(TypeCheckKind), NodeKind::Token);
    }

    /// Writes `shape` as a pattern, with each child as the character it parses: `d` separated by `s`
    /// is `d{0..;s}`, or `d{0..;s?}` or `d{0..;s!}` if a trailing separator is allowed or required.
    fn pattern(shape: &NodeShape) -> String {
        let all = |parts: &[NodeShape]| parts.iter().map(pattern).collect::<Vec<_>>();
        match shape {
            NodeShape::Leaf { .. } => "leaf".to_string(),
            NodeShape::Child(child) => match child.kind() {
                NodeKind::Char {
                    kind: CharKind::Exact(c),
                    ..
                } => c.to_string(),
                kind => panic!("not a character: {kind:?}"),
            },
            NodeShape::Seq(parts) => format!("({})", all(parts).join(" ")),
            NodeShape::Choice(parts) => format!("({})", all(parts).join(" | ")),
            NodeShape::Repeat {
                body,
                separator,
                min,
                max,
            } => {
                let max = max.map_or(String::new(), |max| max.to_string());
                let separator = separator.as_ref().map_or(String::new(), |(s, trailing)| {
                    let mark = match trailing {
                        Trailing::Disallowed => "",
                        Trailing::Allowed => "?",
                        Trailing::Required => "!",
                    };
                    format!(";{}{mark}", pattern(s))
                });
                format!("{}{{{min}..{max}{separator}}}", pattern(body))
            }
            NodeShape::PositiveLookahead(body) => format!("&{}", pattern(body)),
            NodeShape::NegativeLookahead(body) => format!("!{}", pattern(body)),
        }
    }

    fn unrolled(parser: impl ParserNode) -> String {
        pattern(&parser.shape().unrolled())
    }

    fn list(min: usize, max: Option<usize>, trailing: Trailing) -> impl ParserNode {
        char('d').rep_with_sep(char('s'), min, max, trailing)
    }

    #[test]
    fn unrolled_separated_list_has_one_element_outside_the_repeat() {
        let shape = list(1, None, Trailing::Disallowed).shape();
        assert_eq!(pattern(&shape), "d{1..;s}");
        assert_eq!(pattern(&shape.unrolled()), "(d (s d){0..})");
        assert_eq!(
            unrolled(list(3, Some(5), Trailing::Disallowed)),
            "(d (s d){2..4})"
        );
        // Only one element, so the separator never runs.
        assert_eq!(
            unrolled(list(1, Some(1), Trailing::Disallowed)),
            "(d (s d){0..0})"
        );
    }

    #[test]
    fn unrolled_separated_list_ends_with_its_trailing_separator() {
        assert_eq!(
            unrolled(list(1, None, Trailing::Allowed)),
            "(d (s d){0..} s{0..1})"
        );
        assert_eq!(
            unrolled(list(1, None, Trailing::Required)),
            "(d (s d){0..} s)"
        );
    }

    #[test]
    fn unrolled_separated_list_is_optional_as_a_whole_when_min_is_0() {
        assert_eq!(
            unrolled(list(0, None, Trailing::Disallowed)),
            "(d (s d){0..}){0..1}"
        );
        // An empty list has no trailing separator, even a required one.
        assert_eq!(
            unrolled(list(0, None, Trailing::Required)),
            "(d (s d){0..} s){0..1}"
        );
        assert_eq!(
            unrolled(list(0, Some(4), Trailing::Disallowed)),
            "(d (s d){0..3}){0..1}"
        );
        // It can't have any elements at all.
        assert_eq!(
            unrolled(list(0, Some(0), Trailing::Disallowed)),
            "(d (s d){0..0}){0..0}"
        );
    }

    #[test]
    fn unrolled_reaches_lists_inside_other_shapes() {
        let list = || list(1, None, Trailing::Disallowed).shape();
        let list_pattern = "(d (s d){0..})";
        for (shape, expected) in [
            (NodeShape::Seq(vec![list(), list()]), "(L L)"),
            (NodeShape::Choice(vec![list(), list()]), "(L | L)"),
            (NodeShape::PositiveLookahead(Box::new(list())), "&L"),
            (NodeShape::NegativeLookahead(Box::new(list())), "!L"),
            (NodeShape::repeat(list(), 0, Some(2)), "L{0..2}"),
            (
                // A list of lists, whose separator is a list too.
                NodeShape::Repeat {
                    body: Box::new(list()),
                    separator: Some((Box::new(list()), Trailing::Disallowed)),
                    min: 1,
                    max: None,
                },
                "(L (L L){0..})",
            ),
        ] {
            assert_eq!(
                pattern(&shape.unrolled()),
                expected.replace('L', list_pattern)
            );
        }
    }

    #[test]
    fn unrolled_leaves_shapes_without_a_separated_list_alone() {
        for (shape, expected) in [
            (char('a').shape(), "leaf"),
            (char('a').star().shape(), "a{0..}"),
            (seq2(char('a'), char('b')).shape(), "(a b)"),
            (
                char('a').rep_lazy(char('b'), 2, Some(3)).shape(),
                "(a{2..3} &b)",
            ),
            (
                char('a').trim_with(char('b'), char('c')).shape(),
                "(b{0..} a c{0..})",
            ),
        ] {
            assert_eq!(pattern(&shape), expected);
            assert_eq!(pattern(&shape.unrolled()), expected);
        }
    }
}
