//! Finds the parsers that never fail. Dart has no equivalent: its lints use `isNullable`, which is
//! also true for parsers that can match empty but can still fail, such as
//! `any().star_lazy(char(';'))`.

use std::{collections::HashSet, rc::Rc};

use crate::{
    core::{
        kind::{ParserKind, PtrKey},
        parser::HasChildren,
    },
    parser::repeater::separated::Trailing,
    reflection::{
        analyzer::ptr,
        utilities::{limited_parts, trim_parts},
    },
};

/// Computes the parsers in `parsers` that always succeed. Starts with none and adds them until a
/// full pass finds no more, so a recursive rule is added only if it has a way out that can't fail.
pub(crate) fn compute_always_succeeds(parsers: &[Rc<dyn HasChildren>]) -> HashSet<PtrKey> {
    let mut always_succeeds: HashSet<PtrKey> = HashSet::new();
    loop {
        let mut changed: bool = false;
        for p in parsers {
            if !always_succeeds.contains(&ptr(p)) && succeeds_always(p, &always_succeeds) {
                changed = true;
                always_succeeds.insert(ptr(p));
            }
        }
        if !changed {
            break;
        }
    }
    always_succeeds
}

/// Whether `parser` always succeeds, given that everything in `set_so_far` does.
fn succeeds_always(parser: &Rc<dyn HasChildren>, set_so_far: &HashSet<PtrKey>) -> bool {
    match parser.kind() {
        ParserKind::Epsilon(_)
        | ParserKind::Success(_)
        | ParserKind::Position
        | ParserKind::Optional { .. } => true,
        ParserKind::String { literal, .. } => literal.is_empty(),
        ParserKind::PossessiveRepeating { min, .. }
        | ParserKind::CharacterRepeating { min, .. } => min == 0,
        ParserKind::SeparatedListRepeating { min, trailing, .. } => {
            min == 0 && trailing != Trailing::Required
        }
        ParserKind::LazyRepeating { min, .. } | ParserKind::GreedyRepeating { min, .. } => {
            min == 0 && {
                let [_, limit] = limited_parts(parser);
                set_so_far.contains(&ptr(&limit))
            }
        }
        ParserKind::Choice { .. } => parser
            .children()
            .iter()
            .any(|c| set_so_far.contains(&ptr(c))),
        ParserKind::Seq | ParserKind::Skip => parser
            .children()
            .iter()
            .all(|c| set_so_far.contains(&ptr(c))),
        ParserKind::Trim => {
            let [_, del, _] = trim_parts(parser);
            set_so_far.contains(&ptr(&del))
        }
        ParserKind::And
        | ParserKind::Settable
        | ParserKind::SettableRef
        | ParserKind::Map(_)
        | ParserKind::Constant { .. }
        | ParserKind::Input { .. }
        | ParserKind::Token
        | ParserKind::Hooked
        | ParserKind::Labeled { .. }
        | ParserKind::Pick { .. }
        | ParserKind::ElementsAt { .. }
        | ParserKind::Unit => {
            let children = parser.children();
            assert!(
                children.len() == 1,
                "This arm is only for parsers with single children."
            );
            set_so_far.contains(&ptr(&children[0]))
        }
        ParserKind::Char { .. }
        | ParserKind::Continuation(_)
        | ParserKind::EndOfInput { .. }
        | ParserKind::Failure { .. }
        | ParserKind::FlatMap { .. }
        | ParserKind::Newline { .. }
        | ParserKind::Not { .. }
        | ParserKind::OnlyIf { .. }
        | ParserKind::PredicateChar { .. }
        | ParserKind::Predicate { .. }
        | ParserKind::Regex { .. }
        | ParserKind::Undefined { .. }
        | ParserKind::Other(_) => false,
    }
}
