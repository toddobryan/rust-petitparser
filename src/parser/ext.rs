use crate::core::context::Context;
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

    fn map<U, F: Fn(T) -> U + 'static>(self, f: F) -> MapParser<T, F> {
        MapParser {
            delegate: Rc::new(self),
            f,
            from_type: PhantomData,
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
            delegate_type: PhantomData,
            limit_type: PhantomData,
        }
    }

    fn rep_greedy(
        self,
        limit: impl Parser<()>,
        min: usize,
        max: Option<usize>,
    ) -> impl Parser<Vec<T>> {
        GreedyRepeatingParser {
            delegate: Rc::new(self),
            limit: Rc::new(limit),
            min,
            max,
            delegate_type: PhantomData,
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
            delegate_type: PhantomData,
            separator_type: PhantomData,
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
            delegate_type: PhantomData,
            limit_type: PhantomData,
        }
    }

    fn star_greedy(self, limit: impl Parser<()>) -> impl Parser<Vec<T>> {
        GreedyRepeatingParser {
            delegate: Rc::new(self),
            limit: Rc::new(limit),
            min: 0,
            max: None,
            delegate_type: PhantomData,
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
            delegate_type: PhantomData,
            limit_type: PhantomData,
        }
    }

    fn plus_greedy(self, limit: impl Parser<()>) -> impl Parser<Vec<T>> {
        GreedyRepeatingParser {
            delegate: Rc::new(self),
            limit: Rc::new(limit),
            min: 1,
            max: None,
            delegate_type: PhantomData,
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

    fn and(self) -> impl Parser<T> {
        AndParser {
            delegate: Rc::new(self),
            delegate_type: PhantomData,
        }
    }

    fn not(self) -> impl Parser<Failure> {
        self.not_with_message("success not expected".to_string())
    }

    fn not_with_message(self, message: String) -> impl Parser<Failure> {
        NotParser {
            delegate: Rc::new(self),
            delegate_type: PhantomData,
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
            handler,
            result_type: PhantomData,
        }
    }

    /// dart-petitparser calls this `.flatten()`; see [`flatten`](ParserExt::flatten) for an
    /// alias under that name.
    fn input(self) -> impl Parser<String> {
        InputParser {
            delegate: Rc::new(self),
            message: None,
            delegate_type: PhantomData,
        }
    }

    /// dart-petitparser calls this `.flatten(message: ...)`; see
    /// [`flatten_with_message`](ParserExt::flatten_with_message) for an alias under that name.
    fn input_with_message(self, message: String) -> impl Parser<String> {
        InputParser {
            delegate: Rc::new(self),
            message: Some(message),
            delegate_type: PhantomData,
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

    fn only_if(self, pred: fn(&T) -> bool) -> OnlyIfParser<T> {
        OnlyIfParser {
            delegate: Rc::new(self),
            predicate: pred,
            factory: None,
            message: None,
            delegate_type: PhantomData,
        }
    }

    fn only_if_with_message(self, pred: fn(&T) -> bool, message: String) -> OnlyIfParser<T> {
        OnlyIfParser {
            delegate: Rc::new(self),
            predicate: pred,
            factory: None,
            message: Some(message),
            delegate_type: PhantomData,
        }
    }

    fn only_if_with_factory(
        self,
        pred: fn(&T) -> bool,
        factory: fn(&Context, Success<T>) -> ParseResult<T>,
    ) -> OnlyIfParser<T> {
        OnlyIfParser {
            delegate: Rc::new(self),
            predicate: pred,
            factory: Some(factory),
            message: None,
            delegate_type: PhantomData,
        }
    }

    fn labeled(self, label: impl Into<String>) -> LabeledParser<T> {
        LabeledParser {
            delegate: Rc::new(self),
            label: label.into(),
            delegate_type: PhantomData,
        }
    }

    fn skip<A, Aft, B, Bef>(self, before: B, after: A) -> SkipParser<Aft, Bef, T>
    where
        A: Parser<Aft>,
        B: Parser<Bef>,
        Aft: 'static,
        Bef: 'static,
    {
        SkipParser {
            delegate: Rc::new(self),
            before: Rc::new(before),
            after: Rc::new(after),
            delegate_type: PhantomData,
            before_type: PhantomData,
            after_type: PhantomData,
        }
    }

    fn skip_left<B, Bef>(self, before: B) -> SkipParser<(), Bef, T>
    where
        B: Parser<Bef>,
        Bef: 'static,
    {
        self.skip(before, epsilon())
    }

    fn skip_right<A, Aft>(self, after: A) -> SkipParser<Aft, (), T>
    where
        A: Parser<Aft>,
        Aft: 'static,
    {
        self.skip(epsilon(), after)
    }

    fn end(self) -> impl Parser<T> {
        self.skip_right(eof())
    }

    fn flat_map<P2, T2>(self, f: fn(&T) -> P2) -> FlatMapParser<P2, T, T2> {
        FlatMapParser {
            delegate: Rc::new(self),
            f,
            delegate_type: PhantomData,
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
            delegate_type: PhantomData,
            iterator_type: PhantomData,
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
            delegate_type: PhantomData,
            iterator_type: PhantomData,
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
    ($trait_name:ident, $method:ident, $(($value:ident, $field:ident)),+ $(,)?) => {
        pub trait $trait_name<$($value),+>: Parser<($($value,)+)> + Sized
        where
            $($value: Debug + 'static,)+
        {
            fn $method<U: 'static>(self, f: impl Fn($($value),+) -> U + 'static) -> impl Parser<U> {
                self.map(move |($($field,)+)| f($($field),+))
            }
        }

        impl<$($value),+, P: Parser<($($value,)+)>> $trait_name<$($value),+> for P
        where
            $($value: Debug + 'static,)+
        {}
    };
}

impl_map_tuple!(MapTuple2, map2, (T1, t1), (T2, t2));

impl_map_tuple!(MapTuple3, map3, (T1, t1), (T2, t2), (T3, t3));

impl_map_tuple!(MapTuple4, map4, (T1, t1), (T2, t2), (T3, t3), (T4, t4));

impl_map_tuple!(
    MapTuple5,
    map5,
    (T1, t1),
    (T2, t2),
    (T3, t3),
    (T4, t4),
    (T5, t5)
);

impl_map_tuple!(
    MapTuple6,
    map6,
    (T1, t1),
    (T2, t2),
    (T3, t3),
    (T4, t4),
    (T5, t5),
    (T6, t6)
);

impl_map_tuple!(
    MapTuple7,
    map7,
    (T1, t1),
    (T2, t2),
    (T3, t3),
    (T4, t4),
    (T5, t5),
    (T6, t6),
    (T7, t7)
);

impl_map_tuple!(
    MapTuple8,
    map8,
    (T1, t1),
    (T2, t2),
    (T3, t3),
    (T4, t4),
    (T5, t5),
    (T6, t6),
    (T7, t7),
    (T8, t8)
);

impl_map_tuple!(
    MapTuple9,
    map9,
    (T1, t1),
    (T2, t2),
    (T3, t3),
    (T4, t4),
    (T5, t5),
    (T6, t6),
    (T7, t7),
    (T8, t8),
    (T9, t9)
);
