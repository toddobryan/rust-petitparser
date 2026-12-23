use std::any::{Any, TypeId};
use std::fmt::Debug;
use std::rc::Rc;

use crate::parser::{character::CharKind, repeater::separated::Trailing};

pub type PtrKey = *const ();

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
        $crate::core::kind::KeyedFn {
            key: $crate::core::kind::FnKey::of(&rc),
            f: rc,
        }
    }};
}
pub(crate) use keyed_fn;

#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum ParserKind<'a> {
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
    /// Catch-all for custom `HasChildren` implementors outside this crate's own parser set
    /// (e.g. `TabularDefinition`). The payload is the custom parser's own structural-equality
    /// hook: it lets a downstream parser opt into the linter's `DuplicateParser`/`RepeatedChoice`/
    /// etc. by defining how two of its kind compare. Use [`AlwaysDistinct`] to opt out (never
    /// equal). Only the parser's *own* identity (type + scalar props) needs comparing here — its
    /// children are compared separately by `structural_eq`'s recursion.
    Other(Rc<dyn CustomParserKind>),
}

/// The structural-equality hook a custom (out-of-crate) parser supplies via
/// [`ParserKind::Other`]. Implement it, then return `ParserKind::Other(Rc::new(YourKind))` from
/// your parser's `HasChildren::kind()`.
///
/// Compare against `other` by downcasting it (trait-upcast to `&dyn Any`, then `downcast_ref`) —
/// for a parser whose identity is entirely its children, that's just a type check:
/// `(other as &dyn std::any::Any).downcast_ref::<YourKind>().is_some()`.
pub trait CustomParserKind: Any + Debug {
    /// Whether `self` and `other` represent structurally-equal parsers (ignoring children, which
    /// are compared elsewhere). Should be symmetric — the implementor's responsibility.
    fn eq_custom(&self, other: &dyn CustomParserKind) -> bool;
}

// Makes `Rc<dyn CustomParserKind>: PartialEq`, so `ParserKind` keeps deriving `PartialEq`.
impl PartialEq for dyn CustomParserKind {
    fn eq(&self, other: &Self) -> bool {
        self.eq_custom(other)
    }
}

/// A ready-made [`CustomParserKind`] for custom parsers that don't want to participate in
/// structural equality: it never compares equal to anything (not even another `AlwaysDistinct`),
/// so the linter treats each such parser as unique.
#[derive(Debug)]
pub struct AlwaysDistinct;

impl CustomParserKind for AlwaysDistinct {
    fn eq_custom(&self, _: &dyn CustomParserKind) -> bool {
        false
    }
}

/// Marker used by opaque `ParserKind` variants (`Map`/`Constant`/`Epsilon`/…) whose payloads are
/// closures or type-erased values that can't be compared: it makes those variants compare unequal
/// under the derived `PartialEq` (conservative — never a false "equal").
#[derive(Clone, Debug)]
pub struct NeverEq;

impl PartialEq for NeverEq {
    fn eq(&self, _: &Self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct TypeCheckKind; // identity is just "same type" (like a children-only custom parser)

    impl CustomParserKind for TypeCheckKind {
        fn eq_custom(&self, other: &dyn CustomParserKind) -> bool {
            (other as &dyn Any)
                .downcast_ref::<TypeCheckKind>()
                .is_some()
        }
    }

    #[derive(Debug)]
    struct OtherTypeCheckKind;

    impl CustomParserKind for OtherTypeCheckKind {
        fn eq_custom(&self, other: &dyn CustomParserKind) -> bool {
            (other as &dyn Any)
                .downcast_ref::<OtherTypeCheckKind>()
                .is_some()
        }
    }

    fn other(k: impl CustomParserKind + 'static) -> ParserKind<'static> {
        ParserKind::Other(Rc::new(k))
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
        assert_ne!(other(TypeCheckKind), ParserKind::Token);
    }
}
