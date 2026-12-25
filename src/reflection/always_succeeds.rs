//! Finds the parsers that never fail. Dart has no equivalent: its lints use `isNullable`, which is
//! also true for parsers that can match empty but can still fail, such as
//! `any().star_lazy(char(';'))`.

use std::{collections::HashSet, rc::Rc};

use crate::{
    core::{
        node::{NodeKind, PtrKey},
        parser::ParserNode,
    },
    parser::repeater::separated::Trailing,
    reflection::{
        analyzer::ptr,
        utilities::{limited_parts, trim_parts},
    },
};

/// Computes the parsers in `parsers` that always succeed. Starts with none and adds them until a
/// full pass finds no more, so a recursive rule is added only if it has a way out that can't fail.
pub(crate) fn compute_always_succeeds(parsers: &[Rc<dyn ParserNode>]) -> HashSet<PtrKey> {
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
fn succeeds_always(parser: &Rc<dyn ParserNode>, set_so_far: &HashSet<PtrKey>) -> bool {
    match parser.kind() {
        NodeKind::Epsilon(_)
        | NodeKind::Success(_)
        | NodeKind::Position
        | NodeKind::Optional { .. } => true,
        NodeKind::String { literal, .. } => literal.is_empty(),
        NodeKind::PossessiveRepeating { min, .. } | NodeKind::CharacterRepeating { min, .. } => {
            min == 0
        }
        NodeKind::SeparatedListRepeating { min, trailing, .. } => {
            min == 0 && trailing != Trailing::Required
        }
        NodeKind::LazyRepeating { min, .. } | NodeKind::GreedyRepeating { min, .. } => {
            min == 0 && {
                let [_, limit] = limited_parts(parser);
                set_so_far.contains(&ptr(&limit))
            }
        }
        NodeKind::Choice { .. } => parser
            .children()
            .iter()
            .any(|c| set_so_far.contains(&ptr(c))),
        NodeKind::Seq | NodeKind::Skip => parser
            .children()
            .iter()
            .all(|c| set_so_far.contains(&ptr(c))),
        NodeKind::Trim => {
            let [_, del, _] = trim_parts(parser);
            set_so_far.contains(&ptr(&del))
        }
        NodeKind::And
        | NodeKind::Settable
        | NodeKind::SettableRef
        | NodeKind::Map(_)
        | NodeKind::Constant { .. }
        | NodeKind::Input { .. }
        | NodeKind::Token
        | NodeKind::Hooked
        | NodeKind::Labeled { .. }
        | NodeKind::Pick { .. }
        | NodeKind::ElementsAt { .. }
        | NodeKind::Unit => {
            let children = parser.children();
            assert!(
                children.len() == 1,
                "This arm is only for parsers with single children."
            );
            set_so_far.contains(&ptr(&children[0]))
        }
        NodeKind::Char { .. }
        | NodeKind::Continuation(_)
        | NodeKind::EndOfInput { .. }
        | NodeKind::Failure { .. }
        | NodeKind::FlatMap { .. }
        | NodeKind::Newline { .. }
        | NodeKind::Not { .. }
        | NodeKind::OnlyIf { .. }
        | NodeKind::PredicateChar { .. }
        | NodeKind::Predicate { .. }
        | NodeKind::Regex { .. }
        | NodeKind::Undefined { .. }
        | NodeKind::Other(_) => false,
    }
}
