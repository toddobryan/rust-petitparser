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
    if Rc::ptr_eq(&p1, &p2) {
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
    use super::*;
    use crate::prelude::*;

    fn rc<T: 'static>(p: impl Parser<T>) -> Rc<dyn HasChildren> {
        Rc::new(p)
    }

    fn equal<T: 'static, U: 'static>(p1: impl Parser<T>, p2: impl Parser<U>) -> bool {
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
}
