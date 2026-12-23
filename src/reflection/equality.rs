use std::{collections::HashSet, iter::zip, rc::Rc};

use crate::{
    core::{kind::PtrKey, parser::HasChildren},
    reflection::analyzer::ptr,
};

pub(crate) fn parsers_equal(p1: &Rc<dyn HasChildren>, p2: &Rc<dyn HasChildren>) -> bool {
    structurally_eq(p1.clone(), p2.clone(), &mut HashSet::new())
}

fn structurally_eq(
    p1: Rc<dyn HasChildren>,
    p2: Rc<dyn HasChildren>,
    seen: &mut HashSet<(PtrKey, PtrKey)>,
) -> bool {
    if ptr(&p1) == ptr(&p2) {
        return true;
    }
    if p1.kind() != p2.kind() {
        return false;
    }
    if !seen.insert((ptr(&p1), ptr(&p2))) {
        return true;
    }
    let (ac, bc) = (p1.children(), p2.children());
    ac.len() == bc.len() && zip(ac, bc).all(|(x, y)| structurally_eq(x, y, seen))
}

pub(crate) fn is_parser_iterable_equal(
    first: &[Rc<dyn HasChildren>],
    second: &[Rc<dyn HasChildren>],
) -> bool {
    first
        .iter()
        .all(|a| second.iter().any(|b| parsers_equal(a, b)))
        && second
            .iter()
            .all(|b| first.iter().any(|a| parsers_equal(a, b)))
}

#[cfg(test)]
mod tests {
    use std::fmt::Debug;

    use super::*;
    use crate::prelude::*;

    fn rc<T: Debug + 'static>(p: impl Parser<T>) -> Rc<dyn HasChildren> {
        Rc::new(p)
    }

    fn equal<T: Debug + 'static, U: Debug + 'static>(
        p1: impl Parser<T>,
        p2: impl Parser<U>,
    ) -> bool {
        parsers_equal(&rc(p1), &rc(p2))
    }

    // Ported from upstream 97be055 ('cyclic isEqualTo symmetry and accuracy'). Dart's
    // `char('a') & a1` is a list whose type contains itself; `.input()` gives the cycle a type
    // (`String`) and, unlike `.map()`, compares equal to another `.input()`.

    #[test]
    fn cyclic_differs_from_acyclic() {
        let mut a1 = SettableParser::<String>::undefined();
        a1.set(seq2(char('a'), a1.borrow()).input());
        let mut b1 = SettableParser::<String>::undefined();
        let mut b2 = SettableParser::<String>::undefined();
        b2.set(char('b').input());
        b1.set(seq2(char('a'), b2.borrow()).input());

        assert!(!equal(a1.clone(), b1.clone()));
        assert!(!equal(b1, a1));
    }

    #[test]
    fn self_reference_differs_from_chain() {
        let mut s1 = SettableParser::<String>::undefined();
        s1.set(s1.borrow());
        let mut s2 = SettableParser::<String>::undefined();
        s2.set(char('a').input());
        let mut s3 = SettableParser::<String>::undefined();
        s3.set(s2.borrow());

        assert!(!equal(s1.clone(), s3.clone()));
        assert!(!equal(s3, s1));
    }

    #[test]
    fn loops_of_different_length_are_equal() {
        let mut loop1 = SettableParser::<String>::undefined();
        loop1.set(loop1.borrow());
        let mut loop2a = SettableParser::<String>::undefined();
        let mut loop2b = SettableParser::<String>::undefined();
        loop2a.set(loop2b.borrow());
        loop2b.set(loop2a.borrow());

        assert!(equal(loop1.clone(), loop2a.clone()));
        assert!(equal(loop2a, loop1));
    }

    #[test]
    fn equal_recursions_are_equal() {
        let mut rec1 = SettableParser::<String>::undefined();
        rec1.set(seq2(char('a'), rec1.borrow()).input());
        let mut rec2 = SettableParser::<String>::undefined();
        rec2.set(seq2(char('a'), rec2.borrow()).input());

        assert!(equal(rec1.clone(), rec2.clone()));
        assert!(equal(rec2, rec1));
    }

    // Ported from upstream 40737ff ('isEqualTo checks message').

    #[test]
    fn newline_compares_message() {
        assert!(equal(
            newline_with_message("a".to_string()),
            newline_with_message("a".to_string())
        ));
        assert!(!equal(
            newline_with_message("a".to_string()),
            newline_with_message("b".to_string())
        ));
    }

    // Ported from upstream 40737ff ('equality and immutability'). Only the equality half: the
    // indexes `Vec` is moved into the parser, so the caller can't change it afterwards. Dart's
    // delegate is `digit().seq(letter())`; ours would need a `map` to make a `Vec`, and maps never
    // compare equal, so `any().star()` stands in.

    #[test]
    fn elements_at_compares_indexes() {
        let p = |indexes: Vec<i32>| any().star().elements_at(indexes);
        assert!(equal(p(vec![1, 0]), p(vec![1, 0])));
        assert!(!equal(p(vec![1, 0]), p(vec![0, 1])));
    }

    // Ported from upstream 114f3fb ('structural equality').

    #[test]
    fn only_if_compares_predicate_message_and_factory() {
        fn is_even(c: &char) -> bool {
            c.to_digit(10).unwrap().is_multiple_of(2)
        }
        fn is_odd(c: &char) -> bool {
            !is_even(c)
        }
        fn custom(context: &Context, _: Success<char>) -> ParseResult<char> {
            context.failure("custom".to_string())
        }
        let plain = || digit().only_if(is_even);
        let with_message = |m: &str| digit().only_if_with_message(is_even, m.to_string());
        let with_factory = || digit().only_if_with_factory(is_even, custom);

        assert!(equal(plain(), plain()));
        assert!(equal(with_message("even"), with_message("even")));
        assert!(equal(with_factory(), with_factory()));
        assert!(!equal(with_message("even"), with_message("other")));
        assert!(!equal(plain(), with_message("even")));
        assert!(!equal(with_message("even"), with_factory()));
        assert!(!equal(plain(), digit().only_if(is_odd)));
    }

    // A function that captures nothing is zero-sized, so two of the same type are the same
    // function. Each closure expression has its own type, wherever it is evaluated.
    #[test]
    fn only_if_compares_non_capturing_closures_by_type() {
        let even = || digit().only_if(|c: &char| c.to_digit(10).unwrap().is_multiple_of(2));
        assert!(equal(even(), even()));
        // The same body, written twice, is two closure types.
        assert!(!equal(
            digit().only_if(|c: &char| c.to_digit(10).unwrap().is_multiple_of(2)),
            digit().only_if(|c: &char| c.to_digit(10).unwrap().is_multiple_of(2))
        ));
    }

    // A capturing closure has state we can't compare, so it equals only itself: the same `Rc`,
    // which a clone of the parser shares. Dart compares closures by identity too, but a Dart
    // closure passed twice is still one closure, where each `only_if` here makes its own `Rc`.
    #[test]
    fn only_if_compares_capturing_closures_by_identity() {
        let below = |limit: u32| digit().only_if(move |c: &char| c.to_digit(10).unwrap() < limit);
        assert!(!equal(below(5), below(5)));
        let p = below(5);
        assert!(equal(p.clone(), p));
    }

    #[test]
    fn only_if_compares_capturing_factories_by_identity() {
        fn is_even(c: &char) -> bool {
            c.to_digit(10).unwrap().is_multiple_of(2)
        }
        let with_factory = |message: &'static str| {
            digit().only_if_with_factory(is_even, move |context: &Context, _: Success<char>| {
                context.failure(message)
            })
        };
        assert!(!equal(with_factory("odd"), with_factory("odd")));
        let p = with_factory("odd");
        assert!(equal(p.clone(), p));
    }

    // `flat_map` keys its function as `only_if` does. A named function needs `use<>` on its
    // `impl Parser`: without it, the type captures the argument's lifetime, and `flat_map` needs one
    // parser type for all of them.
    #[test]
    fn flat_map_compares_its_function() {
        fn letters(c: &char) -> impl Parser<Vec<char>> + use<> {
            letter().times(c.to_digit(10).unwrap() as usize)
        }
        fn digits(c: &char) -> impl Parser<Vec<char>> + use<> {
            digit().times(c.to_digit(10).unwrap() as usize)
        }
        let p = || digit().flat_map::<_, Vec<char>>(letters);
        assert!(equal(p(), p()));
        assert!(!equal(p(), digit().flat_map::<_, Vec<char>>(digits)));
        assert!(!equal(p(), letter().flat_map::<_, Vec<char>>(letters)));

        let times = |n: usize| digit().flat_map::<_, Vec<char>>(move |_| letter().times(n));
        assert!(!equal(times(2), times(2)));
        let q = times(2);
        assert!(equal(q.clone(), q));
    }

    #[test]
    fn sequence_parser_compares_its_parts() {
        let chars = |text: &str| {
            SequenceParser::new(
                text.chars()
                    .map(|c| Rc::new(char(c)) as Rc<dyn Parser<char>>)
                    .collect(),
            )
        };
        assert!(equal(chars("ab"), chars("ab")));
        assert!(equal(chars(""), chars("")));
        assert!(!equal(chars("ab"), chars("ba")));
        assert!(!equal(chars("ab"), chars("abc")));
        // Its kind is a `SeqN`'s, so equal parts make them equal, though one returns a `Vec` and
        // the other a tuple. Dart's are different classes, and unequal.
        assert!(equal(chars("ab"), seq2(char('a'), char('b'))));
    }

    #[test]
    fn opt_compares_its_delegate() {
        assert!(equal(char('a').opt(), char('a').opt()));
        assert!(!equal(char('a').opt(), char('b').opt()));
        assert!(!equal(char('a').opt(), char('a').opt_with('!')));
        // Dart compares the two values. Ours might not be comparable, so they never match.
        assert!(!equal(char('a').opt_with('!'), char('a').opt_with('!')));
    }

    #[test]
    fn unit_compares_its_delegate() {
        assert!(equal(char('a').unit(), char('a').unit()));
        assert!(!equal(char('a').unit(), char('b').unit()));
        // `constant` never matches, even with the same value.
        assert!(!equal(char('a').constant(()), char('a').constant(())));
        assert!(!equal(char('a').unit(), char('a').constant(())));
    }

    // Ported from upstream 34f2476 ('shared subparser DAG isEqualTo accuracy').

    #[test]
    fn shared_subparser() {
        let x = Rc::new(char('a').star());
        let y = Rc::new(char('a').star());
        let z = Rc::new(char('b').star());

        assert!(equal(
            seq2(x.clone(), x.clone()),
            seq2(y.clone(), y.clone())
        ));
        assert!(!equal(
            seq2(x.clone(), x.clone()),
            seq2(y.clone(), z.clone())
        ));
        assert!(!equal(seq2(y, z), seq2(x.clone(), x)));
    }

    // Dart's test above passes here even without the fix: `seq2` wraps each argument in its own
    // `Rc`, so the two `x`s are different nodes, and only the `char` below them is shared. That
    // `char` differs from `z`'s, so the comparison fails before `seen` is checked. Sharing one
    // level deeper reaches the bug.
    #[test]
    fn shared_subparser_two_levels_down() {
        let x = Rc::new(char('a').star().input());
        let y = Rc::new(char('a').star().input());
        let z = Rc::new(char('b').star().input());

        assert!(equal(
            seq2(x.clone(), x.clone()),
            seq2(y.clone(), y.clone())
        ));
        assert!(!equal(
            seq2(x.clone(), x.clone()),
            seq2(y.clone(), z.clone())
        ));
        assert!(!equal(seq2(y, z), seq2(x.clone(), x)));
    }

    // Ported from upstream 9e87047 ('isEqualTo with explicit seen set').
    #[test]
    fn sequences_compare_part_by_part() {
        let ab = || seq2(char('a'), char('b'));
        assert!(equal(ab(), ab()));
        assert!(!equal(ab(), seq2(char('a'), char('c'))));
        assert!(!equal(ab(), seq3(char('a'), char('b'), char('c'))));
    }

    // Ported from upstream 8e76007: `then` builds the same parser as `seqN`.
    #[test]
    fn then_equals_seq() {
        assert!(equal(char('a').then(char('b')), seq2(char('a'), char('b'))));
        assert!(equal(
            char('a').then(char('b')).then(char('c')),
            seq3(char('a'), char('b'), char('c'))
        ));
        assert!(equal(
            char('a')
                .then(char('b'))
                .then(char('c'))
                .then(char('d'))
                .then(char('e'))
                .then(char('f'))
                .then(char('g'))
                .then(char('h'))
                .then(char('i'))
                .then(char('j'))
                .then(char('k'))
                .then(char('l')),
            seq12(
                char('a'),
                char('b'),
                char('c'),
                char('d'),
                char('e'),
                char('f'),
                char('g'),
                char('h'),
                char('i'),
                char('j'),
                char('k'),
                char('l')
            )
        ));
    }

    // Ported from upstream bc2ebaf ('property inequality'): two parsers that differ only in one
    // property compare unequal.

    #[test]
    fn constant_compares_unequal_even_with_equal_values() {
        assert!(!equal(digit().constant(42), digit().constant(43)));
        // Dart compares the values with `==`, so two `constant(42)`s are equal there. Ours can't,
        // since `V` needn't be `PartialEq`.
        assert!(!equal(digit().constant(42), digit().constant(42)));
    }

    #[test]
    fn call_cc_compares_unequal_even_with_the_same_handler() {
        fn handler(continuation: Continuation<char>, context: &Context) -> ParseResult<char> {
            continuation.resume(context)
        }
        // Dart compares the handlers by identity, so this is equal there. Ours stores a generic
        // closure, which has no identity to compare.
        assert!(!equal(digit().call_cc(handler), digit().call_cc(handler)));
    }

    #[test]
    fn input_compares_its_message() {
        assert!(!equal(
            digit().input(),
            digit().input_with_message("num".to_string())
        ));
        assert!(equal(
            digit().input_with_message("a".to_string()),
            digit().input_with_message("a".to_string())
        ));
    }

    #[test]
    fn pick_compares_its_index() {
        let pick = |index| digit().plus().pick(index);
        assert!(!equal(pick(-1), pick(0)));
        assert!(equal(pick(-1), pick(-1)));
    }

    #[test]
    fn choice_compares_its_joiner() {
        assert!(!equal(
            choice!(char('1'), char('2')),
            choice!(char('1'), char('2')).with_joiner(SELECT_FIRST)
        ));
    }

    #[test]
    fn not_compares_its_message() {
        assert!(!equal(
            digit().not_with_message("a".to_string()),
            digit().not_with_message("b".to_string())
        ));
    }

    #[test]
    fn opt_with_compares_unequal() {
        assert!(!equal(char('a').opt_with('0'), char('a').opt_with('1')));
    }

    #[test]
    fn misc_parsers_compare_their_messages() {
        assert!(!equal(
            eof_with_message("a".to_string()),
            eof_with_message("b".to_string())
        ));
        assert!(!equal(
            failure_with_message::<()>("a".to_string()),
            failure_with_message::<()>("b".to_string())
        ));
        assert!(!equal(char('*').labeled("a"), char('*').labeled("b")));
    }

    #[test]
    fn failure_unit_is_failure_of_unit() {
        assert!(equal(failure::<()>(), failure_unit()));
        assert!(equal(
            failure_with_message::<char>("a".to_string()),
            failure_with_message::<char>("a".to_string())
        ));
    }

    #[test]
    fn regex_compares_its_pattern_and_message() {
        let with = |pattern: &str, message: &str| RegexParser {
            message: message.to_string(),
            ..regex(pattern)
        };
        assert!(!equal(with("a", "msg1"), with("a", "msg2")));
        assert!(!equal(with("a", "msg1"), with("b", "msg1")));
        assert!(equal(with("a", "msg1"), with("a", "msg1")));
    }

    #[test]
    fn string_compares_its_literal_and_message() {
        assert!(!equal(string("a"), string("b")));
        assert!(!equal(
            string("a").with_message("m1".to_string()),
            string("a").with_message("m2".to_string())
        ));
    }

    #[test]
    fn predicate_compares_its_length_and_message() {
        // One closure expression, so only the length or the message differs.
        let with = |length: usize, message: &str| PredicateParser::new(length, |_| true, message);
        assert!(!equal(with(3, "a"), with(4, "a")));
        assert!(!equal(with(3, "a"), with(3, "b")));
        assert!(equal(with(3, "a"), with(3, "a")));
    }

    // `char_if`, `PredicateParser` and the string repeaters key their functions as `only_if` does.
    #[test]
    fn char_if_compares_its_function_by_key() {
        let underscore = || char_if(|c| c == '_', "underscore");
        assert!(equal(underscore(), underscore()));
        assert!(!equal(
            char_if(|c| c == '_', "underscore"),
            char_if(|c| c == '_', "underscore")
        ));
        let is = |target: char| char_if(move |c| c == target, "target");
        assert!(!equal(is('_'), is('_')));
        let p = is('_');
        assert!(equal(p.clone(), p));
    }

    #[test]
    fn predicate_compares_capturing_functions_by_identity() {
        let longer = |n: usize| PredicateParser::new(2, move |s: &str| s.len() > n, "longer");
        assert!(!equal(longer(1), longer(1)));
        let p = longer(1);
        assert!(equal(p.clone(), p));
    }

    #[test]
    fn string_repeaters_compare_their_function_by_key() {
        // The repeater keeps `char_if`'s function and key.
        let underscores = || char_if(|c| c == '_', "underscore").plus_string();
        assert!(equal(underscores(), underscores()));
        // A `char` repeater's function captures the char class, so two never match. Dart compares
        // the classes and calls these equal.
        assert!(!equal(char('a').plus_string(), char('a').plus_string()));
    }

    #[test]
    fn repeaters_compare_their_bounds() {
        assert!(!equal(char('a').rep(2, Some(3)), char('a').rep(2, Some(4))));
        assert!(!equal(char('a').rep(1, Some(3)), char('a').rep(2, Some(3))));
        assert!(!equal(char('a').plus_string(), char('a').star_string()));
    }
}
