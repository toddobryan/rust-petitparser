use crate::core::context::Context;
use crate::core::kind::keyed_fn;
use crate::core::parser::Parser;
use crate::core::result::{Failure, ParseResult, Success};
use crate::matcher::matches::MatchesIterable;
use crate::parser::action::constant::ConstantParser;
use crate::parser::action::continuation::{Continuation, ContinuationParser};
use crate::parser::action::elements_at::ElementsAtParser;
use crate::parser::action::flat_map::FlatMapParser;
use crate::parser::action::input::InputParser;
use crate::parser::action::map::MapParser;
use crate::parser::action::only_if::OnlyIfParser;
use crate::parser::action::pick::PickParser;
use crate::parser::action::token::TokenParser;
use crate::parser::action::trim::TrimmingParser;
use crate::parser::action::unit::UnitParser;
use crate::parser::character::whitespace;
use crate::parser::combinator::lookahead::{AndParser, NotParser};
use crate::parser::combinator::optional::{OptionalParser, OptionalWithParser};
use crate::parser::combinator::sequence::{Seq2, seq2};
use crate::parser::combinator::skip::SkipParser;
use crate::parser::misc::end::eof;
use crate::parser::misc::epsilon::epsilon;
use crate::parser::misc::label::LabeledParser;
use crate::parser::repeater::greedy::GreedyRepeatingParser;
use crate::parser::repeater::lazy::LazyRepeatingParser;
use crate::parser::repeater::possessive::PossessiveRepeatingParser;
use crate::parser::repeater::separated::{SeparatedList, SeparatedListRepeatingParser, Trailing};
use crate::prelude::any;
use std::fmt::Debug;
use std::marker::PhantomData;
use std::rc::Rc;

pub trait ParserExt<T>: Parser<T> + Sized
where
    T: Debug + 'static,
{
    fn all_matches(self, context: Context, overlapping: bool) -> MatchesIterable<T, Self> {
        MatchesIterable {
            parser: self,
            context,
            overlapping,
            parser_type: PhantomData,
        }
    }

    fn accept_at(&self, input: &str, start: usize) -> bool {
        self.fast_parse_on(&Context::new(input, start)).is_some()
    }

    fn accept(&self, input: &str) -> bool {
        self.accept_at(input, 0_usize)
    }

    fn map<U: Debug + 'static, F: Fn(T) -> U + 'static>(self, f: F) -> MapParser<T, F> {
        MapParser {
            delegate: Rc::new(self),
            f: Rc::new(f),
        }
    }

    fn constant<V>(self, value: V) -> ConstantParser<T, V> {
        ConstantParser {
            delegate: Rc::new(self),
            value,
        }
    }

    /// Discards the value and returns `()`, for when only the match matters.
    ///
    /// The alternatives of a choice must share one type, and this is a simple way to give them one.
    /// `choice_unit!(letter(), digit().plus())` calls it on each alternative.
    fn unit(self) -> UnitParser<T> {
        UnitParser {
            delegate: Rc::new(self),
        }
    }

    fn rep(self, min: usize, max: Option<usize>) -> PossessiveRepeatingParser<T> {
        PossessiveRepeatingParser {
            delegate: Rc::new(self),
            min,
            max,
        }
    }

    fn rep_lazy<S: Debug + 'static>(
        self,
        limit: impl Parser<S>,
        min: usize,
        max: Option<usize>,
    ) -> impl Parser<Vec<T>> {
        LazyRepeatingParser {
            delegate: Rc::new(self),
            limit: Rc::new(limit),
            min,
            max,
        }
    }

    fn rep_greedy<L: Debug + 'static>(
        self,
        limit: impl Parser<L>,
        min: usize,
        max: Option<usize>,
    ) -> impl Parser<Vec<T>> {
        GreedyRepeatingParser {
            delegate: Rc::new(self),
            limit: Rc::new(limit),
            min,
            max,
        }
    }

    fn rep_sep<S: Debug + 'static>(
        self,
        sep: impl Parser<S>,
        min: usize,
        max: Option<usize>,
        trailing: Trailing,
    ) -> impl Parser<Vec<T>> {
        self.rep_with_sep(sep, min, max, trailing)
            .map(|sl| sl.elements)
    }

    fn rep_with_sep<S: Debug + 'static>(
        self,
        sep: impl Parser<S>,
        min: usize,
        max: Option<usize>,
        trailing: Trailing,
    ) -> impl Parser<SeparatedList<T, S>> {
        SeparatedListRepeatingParser {
            delegate: Rc::new(self),
            separator: Rc::new(sep),
            min,
            max,
            trailing,
        }
    }

    fn times(self, num: usize) -> PossessiveRepeatingParser<T> {
        self.rep(num, Some(num))
    }

    fn times_sep<S: Debug + 'static>(
        self,
        count: usize,
        sep: impl Parser<S>,
        trailing: Trailing,
    ) -> impl Parser<Vec<T>> {
        self.times_with_sep(count, sep, trailing)
            .map(|sl| sl.elements)
    }

    fn times_with_sep<S: Debug + 'static>(
        self,
        count: usize,
        sep: impl Parser<S>,
        trailing: Trailing,
    ) -> impl Parser<SeparatedList<T, S>> {
        self.rep_with_sep(sep, count, Some(count), trailing)
    }

    fn star(self) -> impl Parser<Vec<T>> {
        self.rep(0, None)
    }

    fn star_sep<S: Debug + 'static>(
        self,
        sep: impl Parser<S>,
        trailing: Trailing,
    ) -> impl Parser<Vec<T>> {
        self.rep_sep(sep, 0, None, trailing)
    }

    fn star_with_sep<S: Debug + 'static>(
        self,
        sep: impl Parser<S>,
        trailing: Trailing,
    ) -> impl Parser<SeparatedList<T, S>> {
        self.rep_with_sep(sep, 0, None, trailing)
    }

    fn star_lazy<L: Debug + 'static>(self, limit: impl Parser<L>) -> impl Parser<Vec<T>> {
        LazyRepeatingParser {
            delegate: Rc::new(self),
            limit: Rc::new(limit),
            min: 0,
            max: None,
        }
    }

    fn star_greedy<L: Debug + 'static>(self, limit: impl Parser<L>) -> impl Parser<Vec<T>> {
        GreedyRepeatingParser {
            delegate: Rc::new(self),
            limit: Rc::new(limit),
            min: 0,
            max: None,
        }
    }

    fn plus(self) -> impl Parser<Vec<T>> {
        self.rep(1, None)
    }

    fn plus_sep<S: Debug + 'static>(
        self,
        sep: impl Parser<S>,
        trailing: Trailing,
    ) -> impl Parser<Vec<T>> {
        self.rep_sep(sep, 1, None, trailing)
    }

    fn plus_with_sep<S: Debug + 'static>(
        self,
        sep: impl Parser<S>,
        trailing: Trailing,
    ) -> impl Parser<SeparatedList<T, S>> {
        self.rep_with_sep(sep, 1, None, trailing)
    }

    fn plus_lazy<S: Debug + 'static>(self, limit: impl Parser<S>) -> impl Parser<Vec<T>> {
        LazyRepeatingParser {
            delegate: Rc::new(self),
            limit: Rc::new(limit),
            min: 1,
            max: None,
        }
    }

    fn plus_greedy<L: Debug + 'static>(self, limit: impl Parser<L>) -> impl Parser<Vec<T>> {
        GreedyRepeatingParser {
            delegate: Rc::new(self),
            limit: Rc::new(limit),
            min: 1,
            max: None,
        }
    }

    fn opt(self) -> impl Parser<Option<T>> {
        OptionalParser {
            delegate: Rc::new(self),
        }
    }

    fn opt_with(self, value: T) -> impl Parser<T>
    where
        T: Clone + 'static,
    {
        OptionalWithParser {
            delegate: Rc::new(self),
            otherwise: value,
        }
    }

    fn token(self) -> TokenParser<T> {
        TokenParser {
            parser: Rc::new(self),
        }
    }

    fn trim(self) -> impl Parser<T> {
        self.trim_with(whitespace(), whitespace())
    }

    fn trim_with<A, Aft, B, Bef>(self, before: B, after: A) -> impl Parser<T>
    where
        A: Parser<Aft>,
        B: Parser<Bef>,
        Aft: Debug + 'static,
        Bef: Debug + 'static,
    {
        TrimmingParser {
            delegate: Rc::new(self),
            before: Rc::new(before),
            after: Rc::new(after),
        }
    }

    /// Matches this parser and then `next`, and returns both values as a pair. The same as
    /// `seq2(self, next)`.
    ///
    /// Calling `then` again on the result adds to the same tuple instead of nesting:
    /// `letter().then(digit()).then(letter())` is a `Seq3` and returns `(char, char, char)`. That
    /// works because each `SeqN` has its own `then`, up to `Seq11`. On anything whose type isn't a
    /// `SeqN`, such as a `Seq12`, a sequence behind `impl Parser`, or a `#[grammar]` rule, `then`
    /// is this method, so the result nests: `((a, b), c)`.
    fn then<Next: Debug + 'static, N: Parser<Next>>(self, next: N) -> Seq2<T, Next> {
        seq2(self, next)
    }

    fn and(self) -> impl Parser<T> {
        AndParser {
            delegate: Rc::new(self),
        }
    }

    fn not(self) -> impl Parser<Failure> {
        self.not_with_message("success not expected".to_string())
    }

    fn not_with_message(self, message: String) -> impl Parser<Failure> {
        NotParser {
            delegate: Rc::new(self),
            message,
        }
    }

    fn neg(self) -> impl Parser<char> {
        self.neg_with_message("input not expected".to_string())
    }

    fn neg_with_message(self, message: String) -> impl Parser<char> {
        any().skip_left(self.not_with_message(message))
    }

    fn call_cc<T2, H>(self, handler: H) -> ContinuationParser<T, T2, H>
    where
        Self: Sized + 'static,
        T: 'static,
        H: Fn(Continuation<T>, &Context) -> ParseResult<T2>,
    {
        ContinuationParser {
            delegate: Rc::new(self),
            handler: Rc::new(handler),
            result_type: PhantomData,
        }
    }

    /// dart-petitparser calls this `.flatten()`; see [`flatten`](ParserExt::flatten) for an
    /// alias under that name.
    fn input(self) -> impl Parser<String> {
        InputParser {
            delegate: Rc::new(self),
            message: None,
        }
    }

    /// dart-petitparser calls this `.flatten(message: ...)`; see
    /// [`flatten_with_message`](ParserExt::flatten_with_message) for an alias under that name.
    fn input_with_message(self, message: String) -> impl Parser<String> {
        InputParser {
            delegate: Rc::new(self),
            message: Some(message),
        }
    }

    /// Alias for [`input`](ParserExt::input), matching dart-petitparser's name for programmers
    /// coming from there.
    fn flatten(self) -> impl Parser<String> {
        self.input()
    }

    /// Alias for [`input_with_message`](ParserExt::input_with_message), matching
    /// dart-petitparser's name for programmers coming from there.
    fn flatten_with_message(self, message: String) -> impl Parser<String> {
        self.input_with_message(message)
    }

    fn only_if(self, pred: impl Fn(&T) -> bool + 'static) -> OnlyIfParser<T> {
        OnlyIfParser::new(self, pred, None)
    }

    fn only_if_with_message(
        self,
        pred: impl Fn(&T) -> bool + 'static,
        message: String,
    ) -> OnlyIfParser<T> {
        OnlyIfParser::new(self, pred, Some(message))
    }

    fn only_if_with_factory(
        self,
        pred: impl Fn(&T) -> bool + 'static,
        factory: impl Fn(&Context, Success<T>) -> ParseResult<T> + 'static,
    ) -> OnlyIfParser<T> {
        OnlyIfParser::new(self, pred, None).with_factory(factory)
    }

    fn labeled(self, label: impl Into<String>) -> LabeledParser<T> {
        LabeledParser {
            delegate: Rc::new(self),
            label: label.into(),
        }
    }

    fn skip<A, Aft, B, Bef>(self, before: B, after: A) -> SkipParser<Aft, Bef, T>
    where
        A: Parser<Aft>,
        B: Parser<Bef>,
        Aft: Debug + 'static,
        Bef: Debug + 'static,
    {
        SkipParser {
            delegate: Rc::new(self),
            before: Rc::new(before),
            after: Rc::new(after),
        }
    }

    fn skip_left<B, Bef>(self, before: B) -> SkipParser<(), Bef, T>
    where
        B: Parser<Bef>,
        Bef: Debug + 'static,
    {
        self.skip(before, epsilon())
    }

    fn skip_right<A, Aft>(self, after: A) -> SkipParser<Aft, (), T>
    where
        A: Parser<Aft>,
        Aft: Debug + 'static,
    {
        self.skip(epsilon(), after)
    }

    fn end(self) -> impl Parser<T> {
        self.skip_right(eof())
    }

    /// Parses with this parser, then with the parser `f` makes from its value, and returns the
    /// second parser's value. `f` can capture, as with [`only_if`](Self::only_if), and two
    /// `flat_map`s compare equal only when they have the same function and it captures nothing.
    ///
    /// A named function that returns `impl Parser<..>` needs `+ use<>` on that type: in Edition
    /// 2024 it would otherwise capture the argument's lifetime, and `f` has to return one parser
    /// type for every lifetime.
    ///
    /// ```
    /// use rust_petitparser::prelude::*;
    ///
    /// fn letters(n: &char) -> impl Parser<Vec<char>> + use<> {
    ///     letter().times(n.to_digit(10).unwrap() as usize)
    /// }
    /// let p = digit().flat_map::<_, Vec<char>>(letters);
    /// assert_eq!(p.parse("2ab").unwrap().value, vec!['a', 'b']);
    /// ```
    fn flat_map<P2, T2: Debug + 'static>(
        self,
        f: impl Fn(&T) -> P2 + 'static,
    ) -> FlatMapParser<P2, T, T2> {
        FlatMapParser {
            delegate: Rc::new(self),
            f: keyed_fn!(f),
            result_type: PhantomData,
        }
    }

    fn pick<E>(self, index: i32) -> PickParser<T, E>
    where
        T: IntoIterator<Item = E>,
        E: Clone + Debug,
    {
        PickParser {
            delegate: Rc::new(self),
            index,
            item_type: PhantomData,
        }
    }

    fn elements_at<E>(self, indexes: Vec<i32>) -> ElementsAtParser<T, E>
    where
        T: IntoIterator<Item = E>,
        E: Clone + Debug,
    {
        ElementsAtParser {
            delegate: Rc::new(self),
            indexes,
            item_type: PhantomData,
        }
    }

    /// alias for elements_at to match Dart usage
    fn permute<E>(self, indexes: Vec<i32>) -> ElementsAtParser<T, E>
    where
        T: IntoIterator<Item = E>,
        E: Clone + Debug,
    {
        self.elements_at(indexes)
    }
}

impl<T, P: Parser<T>> ParserExt<T> for P where T: Debug + 'static {}

pub trait CharacterRepeatingParserExt: Parser<char> + Sized {
    fn rep_string(self, min: usize, max: Option<usize>) -> impl Parser<String> {
        self.rep(min, max).input()
    }

    fn star_string(self) -> impl Parser<String> {
        self.rep_string(0, None)
    }

    fn plus_string(self) -> impl Parser<String> {
        self.rep_string(1, None)
    }

    fn times_string(self, count: usize) -> impl Parser<String> {
        self.rep_string(count, Some(count))
    }
}

impl<P: Parser<char>> CharacterRepeatingParserExt for P {}

macro_rules! impl_map_tuple {
    ($trait_name:ident $method:ident $(($value:ident, $field:ident))+) => {
        pub trait $trait_name<$($value),+>: Parser<($($value,)+)> + Sized
        where
            $($value: Debug + 'static,)+
        {
            fn $method<U: Debug + 'static>(self, f: impl Fn($($value),+) -> U + 'static) -> impl Parser<U> {
                self.map(move |($($field,)+)| f($($field),+))
            }
        }

        impl<$($value),+, P: Parser<($($value,)+)>> $trait_name<$($value),+> for P
        where
            $($value: Debug + 'static,)+
        {}
    };
}

macro_rules! impl_maps {
    (
        [$($acc:tt)*]
    ) => {};
    (
        [$($acc:tt)*]
        $trait_name:ident $method:ident $part:tt
        $($rest:tt)*
    ) => {
        impl_map_tuple!($trait_name $method $($acc)* $part);
        impl_maps!([$($acc)* $part] $($rest)*);
    };
}

impl_maps!(
    [(T1, t1)]
    MapTuple2 map2 (T2, t2)
    MapTuple3 map3 (T3, t3)
    MapTuple4 map4 (T4, t4)
    MapTuple5 map5 (T5, t5)
    MapTuple6 map6 (T6, t6)
    MapTuple7 map7 (T7, t7)
    MapTuple8 map8 (T8, t8)
    MapTuple9 map9 (T9, t9)
    MapTuple10 map10 (T10, t10)
    MapTuple11 map11 (T11, t11)
    MapTuple12 map12 (T12, t12)
);
