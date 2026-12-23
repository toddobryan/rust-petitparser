use crate::core::context::{Context, HasContext};
use crate::core::kind::{ParserKind, PtrKey};
use crate::core::result::ParseResult;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

/// A parser whose successful parses produce a `T`.
///
/// `T` has to implement `Debug`, so the debug tools can print the value of any parse. A type that
/// can't derive `Debug` can be wrapped in one that implements it by hand. A value that isn't
/// `Debug` is rejected where it's made, here by `map`:
///
/// ```compile_fail
/// use rust_petitparser::prelude::*;
///
/// struct Opaque;
///
/// let parser = char('a').map(|_| Opaque);
/// ```
pub trait Parser<T: Debug + 'static>: Debug + HasChildren + 'static {
    fn parse_on(&self, context: &Context) -> ParseResult<T>;

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        self.parse_on(context).ok().map(|s| s.context.position())
    }

    fn parse(&self, input: &str) -> ParseResult<T> {
        self.parse_on(&Context::new(input, 0))
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>>;
}

/// Value-type-erased view of a parser's immediate sub-parsers, used for reflection / the
/// linter. It is a *required* supertrait of `Parser<T>` (every parser must report its
/// children — no opt-out), and it is deliberately *not* generic over the value type: a
/// parser's children may each produce a different `T`, so a tree-walker needs a single
/// non-generic handle to recurse through. `Rc<dyn Parser<T>>` upcasts to
/// `Rc<dyn HasChildren>` (trait upcasting), which is what makes combinator `children()`
/// impls one-liners under the `Rc`-storage design.
pub trait HasChildren: Debug {
    fn kind(&self) -> ParserKind<'_>;

    fn children(&self) -> Vec<Rc<dyn HasChildren>>;

    /// A parser that produces a value which a surrounding flatten (`.input()`) would discard.
    /// Derived from [`kind`](HasChildren::kind) — the one remaining semantic helper now that the
    /// raw type-flags are gone; all classification goes through `kind()` (a `matches!` on the
    /// returned [`ParserKind`]). UnitParser is left out, since returning () is like returning
    /// nothing.
    fn is_result_producing(&self) -> bool {
        matches!(
            self.kind(),
            ParserKind::Constant { .. }
                | ParserKind::Input { .. }
                | ParserKind::Map(_)
                | ParserKind::ElementsAt { .. }
                | ParserKind::Pick { .. }
                | ParserKind::Token
                | ParserKind::OnlyIf { .. }
        )
    }

    /// What tells one node of a graph from another: the analyzer, the path searches, `transform`
    /// and so the debug tools treat two parsers with the same identity as one node. By default it's
    /// the parser's address.
    ///
    /// An `Rc` passes everything through to the parser inside, so it has that parser's identity.
    /// That's why `seq2(p.clone(), p.clone())` shares `p`, though `seq2` wraps each argument in an
    /// `Rc` of its own. Override this only in a parser that passes both [`kind`](HasChildren::kind)
    /// and [`children`](HasChildren::children) through to another.
    fn identity(&self) -> PtrKey {
        (self as *const Self).cast()
    }
}

impl<T: Debug + 'static, P: Parser<T> + ?Sized> Parser<T> for Rc<P> {
    fn parse_on(&self, context: &Context) -> ParseResult<T> {
        (**self).parse_on(context)
    }

    fn fast_parse_on(&self, context: &Context) -> Option<usize> {
        (**self).fast_parse_on(context)
    }

    fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>> {
        P::rebuild(Rc::clone(&self), r)
    }
}

impl<P: HasChildren + ?Sized> HasChildren for Rc<P> {
    fn children(&self) -> Vec<Rc<dyn HasChildren>> {
        (**self).children()
    }

    fn kind(&self) -> ParserKind<'_> {
        (**self).kind()
    }

    fn identity(&self) -> PtrKey {
        (**self).identity()
    }
}
