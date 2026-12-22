use crate::core::context::{Context, HasContext};
use crate::core::kind::ParserKind;
use crate::core::parser::{HasChildren, Parser};
use crate::core::result::ParseResult;
use crate::core::result::Success;
use crate::reflection::transform::Rebuilder;
use std::fmt::Debug;
use std::rc::Rc;

/// Generates `SeqN` and `seqN` for every arity in its input, each from the one before it.
///
/// The input is a starting accumulator, `[(P1, T1, p1)]`, then one `SeqN seqN (PN, TN, pN)` entry
/// per arity, naming only the part that arity adds: its parser type, value type and field. An
/// entry that has another after it also gets a `then()` that returns the next arity, so the last
/// one, `Seq12`, doesn't. `macro_rules!` can't add 1 to a number or build `Seq4` out of `Seq` and
/// `4`, which is why each name is written out once.
macro_rules! impl_seqs {
    // Another arity follows: generate this one with a `then()` that returns the next.
    (
        [$($acc:tt)*]
        $name:ident $func:ident $part:tt
        $next:ident $next_func:ident ($next_parser:ident, $next_value:ident, $next_field:ident)
        $($rest:tt)*
    ) => {
        impl_seq!($name, $func, $($acc)* $part);
        impl_then!($name, $next, ($next_value, $next_field), $($acc)* $part);
        impl_seqs!(
            [$($acc)* $part]
            $next $next_func ($next_parser, $next_value, $next_field)
            $($rest)*
        );
    };
    // The last arity, with no `then()`.
    ([$($acc:tt)*] $name:ident $func:ident $part:tt) => {
        impl_seq!($name, $func, $($acc)* $part);
    };
}

/// Generates `$name::then`, which adds one more part and returns `$next`.
macro_rules! impl_then {
    (
        $name:ident, $next:ident, ($next_value:ident, $next_field:ident),
        $(($parser:ident, $value:ident, $field:ident))+
    ) => {
        impl<$($value),+> $name<$($value),+>
        where
            $($value: Debug + 'static,)+
        {
            /// Returns a sequence of this one's parsers followed by `next`, so the result is one
            /// flat tuple rather than a pair whose first item is this sequence's tuple.
            ///
            /// This method only applies where the receiver's type is a `SeqN`. On a sequence
            /// behind `impl Parser`, or behind a `#[grammar]` rule, `then` is
            /// [`ParserExt::then`](crate::prelude::ParserExt::then), which nests.
            pub fn then<$next_value: Debug + 'static>(
                self,
                $next_field: impl Parser<$next_value>,
            ) -> $next<$($value,)+ $next_value> {
                $next {
                    $($field: self.$field,)+
                    $next_field: Rc::new($next_field),
                }
            }
        }
    };
}

macro_rules! impl_seq {
    ($name:ident, $func:ident, $(($parser:ident, $value:ident, $field:ident))+) => {
        #[derive(Debug)]
        pub struct $name<$($value),+> {
            $(pub $field: Rc<dyn Parser<$value>>, )+
        }

        // Manual `Clone` so the bound is just the cheap `Rc::clone` — `#[derive(Clone)]` would
        // spuriously require every value type to be `Clone`.
        impl <$($value),+> Clone for $name<$($value),+> {
            fn clone(&self) -> Self {
                $name { $($field: self.$field.clone(),)+ }
            }
        }

        impl <$($value),+> HasChildren for $name<$($value),+>
        where
            $($value: Debug + 'static,)+
        {
            fn children(&self) -> Vec<Rc<dyn HasChildren>> {
                vec![$(self.$field.clone()),+]
            }

            fn kind(&self) -> ParserKind<'_> {
                ParserKind::Seq
            }
        }

        impl <$($value),+> Parser<($($value,)+)> for $name<$($value),+>
        where
            $($value: Debug + 'static,)+
        {
            fn parse_on(&self, context: &Context) -> ParseResult<($($value,)+)> {
                let mut ctx = context.clone();

                $(let success = self.$field.parse_on(&ctx)?;
                let $field = success.value;
                ctx = success.context;)+

                Ok(Success { context: ctx, value: ($($field,)+) })
            }

            fn fast_parse_on(&self, context: &Context) -> Option<usize> {
                let mut position = context.position();

                $(position = self.$field.fast_parse_on(&context.with_position(position))?;)+

                Some(position)
            }

            fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<($($value,)+)>> {
                Rc::new($name { $($field: r.transformed(&self.$field),)+ })
            }
        }

        #[allow(clippy::too_many_arguments)]
        pub fn $func<$($parser),+, $($value),+>($($field: $parser,)+) -> $name<$($value),+>
        where
            $($value: Debug + 'static,)+
            $($parser: Parser<$value> + 'static,)+
        {
            $name { $($field: Rc::new($field),)+ }
        }
    };
}

impl_seqs!(
    [(P1, T1, p1)]
    Seq2  seq2  (P2, T2, p2)
    Seq3  seq3  (P3, T3, p3)
    Seq4  seq4  (P4, T4, p4)
    Seq5  seq5  (P5, T5, p5)
    Seq6  seq6  (P6, T6, p6)
    Seq7  seq7  (P7, T7, p7)
    Seq8  seq8  (P8, T8, p8)
    Seq9  seq9  (P9, T9, p9)
    Seq10 seq10 (P10, T10, p10)
    Seq11 seq11 (P11, T11, p11)
    Seq12 seq12 (P12, T12, p12)
);
