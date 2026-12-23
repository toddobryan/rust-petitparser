use std::collections::HashSet;
use std::rc::Rc;

use crate::{
    core::{kind::ParserKind, parser::HasChildren},
    parser::character::{CharKind, chars_eq_ignore_case},
    reflection::{
        analyzer::{Analyzer, ptr},
        equality::{is_parser_iterable_equal, parsers_equal},
        formatting::format_iterable,
        internal::path::breadth_first_search_target,
        linter::{LinterIssue, LinterRule, LinterType},
        utilities::{is_repeating, is_sequence, limited_parts, trim_parts},
    },
};

pub const ALL_LINTER_RULES: &[&dyn LinterRule] = &[
    &CharacterRepeater,
    &DuplicateParser,
    &LeftRecursion,
    &NestedChoice,
    &NullableLimit,
    &NullableLookahead,
    &NullableRepeater,
    &OverlappingChoice,
    &RepeatedChoice,
    &ShadowedChoice,
    &StrongSettableCycle,
    &UnitConstant,
    &UnmergedCharacterChoice,
    &UnnecessaryInput,
    &UnoptimizedInput,
    &UnreachableChoice,
    &UnreachableOptional,
    &UnresolvedSettable,
    &UnusedResult,
];

pub struct CharacterRepeater;

impl LinterRule for CharacterRepeater {
    fn severity(&self) -> LinterType {
        LinterType::Warning
    }

    fn title(&self) -> &str {
        "Character repeater"
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Input { .. }) {
            let repeating = parser.children()[0].clone();
            if matches!(repeating.kind(), ParserKind::PossessiveRepeating { .. }) {
                let character = repeating.children()[0].clone();
                if matches!(
                    character.kind(),
                    ParserKind::Char { .. } | ParserKind::PredicateChar { .. }
                ) {
                    issues.push(LinterIssue {
                        title: self.title().to_string(),
                        severity: self.severity(),
                        description: format!(
                            "A flattened repeater {:?} that delegates to a character \
                                parser {:?} can be much more efficiently implemented \
                                using `star_string`, `plus_string`, `times_string`, or \
                                `repeat_string` that directly returns the underlying String \
                                instead of an intermediate Vector.",
                            repeating.kind(),
                            character.kind(),
                        ),
                        parser: parser.clone(),
                    });
                }
            }
        }
    }
}

pub struct DuplicateParser;

impl LinterRule for DuplicateParser {
    fn severity(&self) -> LinterType {
        LinterType::Info
    }

    fn title(&self) -> &str {
        "Duplicate parser"
    }

    fn run(
        &self,
        analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        let duplicates: Vec<&Rc<dyn HasChildren>> = analyzer
            .parsers
            .iter()
            .filter(|p2| parsers_equal(parser, p2))
            .collect();
        if duplicates.len() > 1 && ptr(duplicates[0]) == ptr(parser) {
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                description: format!(
                    "{} instances of the parser {:?} exist in this \
                        grammar. If possible, reuse the same parser instances to reduce \
                        memory footprint and increase performance.",
                    duplicates.len(),
                    parser.kind()
                ),
                parser: parser.clone(),
            });
        }
    }
}

pub struct LeftRecursion;

impl LinterRule for LeftRecursion {
    fn severity(&self) -> LinterType {
        LinterType::Error
    }

    fn title(&self) -> &str {
        "Left recursion"
    }

    fn run(
        &self,
        analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if !analyzer.cycle_set(parser).is_empty() {
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                parser: parser.clone(),
                description: format!(
                    "The parser directly or indirectly refers to itself without \
                              consuming input:\n{}\nThis causes an infinite loop when parsing.",
                    format_iterable(analyzer.cycle_set(parser), Some(1))
                ),
            });
        }
    }
}

pub struct NestedChoice;

impl LinterRule for NestedChoice {
    fn severity(&self) -> LinterType {
        LinterType::Info
    }

    fn title(&self) -> &str {
        "Nested choice"
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Choice { .. }) {
            for (i, child) in parser.children().iter().enumerate() {
                if matches!(child.kind(), ParserKind::Choice { .. }) {
                    issues.push(LinterIssue {
                        title: self.title().to_string(),
                        severity: self.severity(),
                        description: format!(
                            "The choice at index {} is another choice {:?} that adds \
                                unnecessary overhead that can be avoided by flattening it into \
                                the parent",
                            i,
                            child.kind(),
                        ),
                        parser: parser.clone(),
                    });
                }
            }
        }
    }
}

/// Flags a lazy or greedy repeater whose limit always succeeds, so the limit never limits anything.
///
/// The name is dart's, but a nullable limit that can fail, such as `any().star_lazy(char(';'))`, is
/// fine. This checks [`Analyzer::always_succeeds`] instead.
pub struct NullableLimit;

impl LinterRule for NullableLimit {
    fn severity(&self) -> LinterType {
        LinterType::Warning
    }

    fn title(&self) -> &str {
        "Nullable limit"
    }

    fn run(
        &self,
        analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        let effect = match parser.kind() {
            ParserKind::LazyRepeating { min, .. } => format!(
                "A lazy repeater stops as soon as its limit matches, so this one always stops \
                 after {min} element(s)."
            ),
            ParserKind::GreedyRepeating { .. } => {
                "A greedy repeater backtracks until its limit matches, so this one never \
                 backtracks and can be replaced by a repeater without a limit."
                    .to_string()
            }
            _ => return,
        };
        let [_, limit] = limited_parts(parser);
        if analyzer.always_succeeds(&limit) {
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                description: format!("The limit {:?} always succeeds. {effect}", limit.kind()),
                parser: parser.clone(),
            });
        }
    }
}

/// Flags `and()` and `not()` on a parser that always succeeds, so the lookahead decides nothing.
///
/// The name is dart's, but a lookahead for a nullable parser that can fail, such as
/// `any().star_lazy(char(';')).and()`, is fine. This checks [`Analyzer::always_succeeds`] instead.
pub struct NullableLookahead;

impl LinterRule for NullableLookahead {
    fn severity(&self) -> LinterType {
        LinterType::Warning
    }

    fn title(&self) -> &str {
        "Nullable lookahead"
    }

    fn run(
        &self,
        analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        let effect = match parser.kind() {
            ParserKind::And => "a positive lookahead for it always succeeds too",
            ParserKind::Not { .. } => "a negative lookahead for it always fails",
            _ => return,
        };
        let delegate = &parser.children()[0];
        if analyzer.always_succeeds(delegate) {
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                description: format!(
                    "The parser {:?} always succeeds, so {effect}.",
                    delegate.kind()
                ),
                parser: parser.clone(),
            });
        }
    }
}

pub struct NullableRepeater;

impl LinterRule for NullableRepeater {
    fn severity(&self) -> LinterType {
        LinterType::Error
    }

    fn title(&self) -> &str {
        "Nullable repeater"
    }

    fn run(
        &self,
        analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if is_repeating(parser)
            && parser
                .children()
                .first()
                .is_some_and(|p| analyzer.is_nullable(p))
        {
            if matches!(parser.kind(), ParserKind::SeparatedListRepeating { .. })
                && let Some(sep) = parser.children().get(1)
                && !analyzer.is_nullable(sep)
            {
                return;
            }

            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                parser: parser.clone(),
                description: "A repeater that delegates to a nullable parser causes an infinite \
                              loop when parsing."
                    .to_string(),
            });
        } else if matches!(parser.kind(), ParserKind::Trim) {
            let [before, _, after] = trim_parts(parser);
            if analyzer.is_nullable(&before) || analyzer.is_nullable(&after) {
                issues.push(LinterIssue {
                    title: self.title().to_string(),
                    severity: self.severity(),
                    parser: parser.clone(),
                    description: "A trimming parser repeats its trimmers until they fail, so a \
                                  nullable trimmer panics with \"must always consume\" when \
                                  parsing."
                        .to_string(),
                });
            }
        }
    }
}

pub struct OverlappingChoice;

impl LinterRule for OverlappingChoice {
    fn severity(&self) -> LinterType {
        LinterType::Info
    }

    fn title(&self) -> &str {
        "Overlapping choice"
    }

    fn run(
        &self,
        analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Choice { .. }) {
            let children = parser.children();
            for (i, child_i) in children.iter().enumerate() {
                let first_i = analyzer.first_set(child_i);
                for (j, child_j) in children.iter().enumerate().skip(i + 1) {
                    let first_j = analyzer.first_set(child_j);
                    if is_parser_iterable_equal(&first_i, &first_j) {
                        issues.push(LinterIssue {
                            title: self.title().to_string(),
                            severity: self.severity(),
                            description: format!(
                                "The choices at index {i} and {j} have overlapping first-sets, \
                                    which can be an indication of an inefficient grammar:\n
                                    {}\n
                                    If possible, try extracting common prefixes from choices.",
                                format_iterable(&first_i, None)
                            ),
                            parser: parser.clone(),
                        });
                    }
                }
            }
        }
    }
}

pub struct RepeatedChoice;

impl LinterRule for RepeatedChoice {
    fn severity(&self) -> LinterType {
        LinterType::Warning
    }

    fn title(&self) -> &str {
        "Repeated choice"
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Choice { .. }) {
            let children = parser.children();
            for i in 0..children.len() {
                for j in (i + 1)..children.len() {
                    if parsers_equal(&children[i], &children[j]) {
                        issues.push(LinterIssue {
                            title: self.title().to_string(),
                            severity: self.severity(),
                            description: format!(
                                "The choices at indexes {} and {} are identical:\n \
                            {}: {:?}\n \
                            {}: {:?}\n\
                            The second choice can never succeed and can therefore be \
                            removed.",
                                i,
                                j,
                                i,
                                children[i].kind(),
                                j,
                                children[j].kind()
                            ),
                            parser: parser.clone(),
                        });
                    }
                }
            }
        }
    }
}

/// Flags an alternative that can never match, because an earlier one always matches first: `<`
/// before `<=`, or `any()` before `digit()`. [`UnreachableChoice`] reports alternatives after one that
/// always succeeds and [`RepeatedChoice`] reports equal ones, so this rule skips both.
///
/// Unlike dart, this looks through parsers that only change the value.
/// Our alternatives must share one type, so most of them end in `map` or `constant`.
pub struct ShadowedChoice;

impl LinterRule for ShadowedChoice {
    fn severity(&self) -> LinterType {
        LinterType::Warning
    }

    fn title(&self) -> &str {
        "Shadowed choice"
    }

    fn run(
        &self,
        analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Choice { .. }) {
            let children = parser.children();
            for (i, first) in children.iter().enumerate() {
                if analyzer.always_succeeds(first) {
                    continue;
                }
                for (j, second) in children.iter().enumerate().skip(i + 1) {
                    // Compare the originals. Two mapped parsers are never equal, so RepeatedChoice
                    // misses them and they are reported here.
                    if !parsers_equal(first, second)
                        && is_shadowed(&skip_value_wrappers(first), &skip_value_wrappers(second))
                    {
                        issues.push(LinterIssue {
                            title: self.title().to_string(),
                            severity: self.severity(),
                            description: format!(
                                "The choice at index {i} shadows the one at index {j}, so the \
                                 later choice can never match:\n \
                                 {i}: {first:?}\n \
                                 {j}: {second:?}\n\
                                 Reorder them so the more specific choice comes first.",
                                first = first.kind(),
                                second = second.kind(),
                            ),
                            parser: parser.clone(),
                        });
                    }
                }
            }
        }
    }
}

/// Whether `first` succeeds everywhere `second` would. May miss cases, but never reports a false one.
fn is_shadowed(first: &Rc<dyn HasChildren>, second: &Rc<dyn HasChildren>) -> bool {
    match (first.kind(), second.kind()) {
        (
            ParserKind::String {
                literal: prefix,
                ignore_case: first_ignores_case,
                ..
            },
            ParserKind::String {
                literal,
                ignore_case: second_ignores_case,
                ..
            },
        ) => {
            if first_ignores_case {
                starts_with_ignore_case(literal, prefix)
            } else {
                !second_ignores_case && literal.starts_with(prefix)
            }
        }
        (
            ParserKind::Char { kind, .. },
            ParserKind::String {
                literal,
                ignore_case,
                ..
            },
        ) => literal.chars().next().is_some_and(|c| {
            kind.subsumes(&if ignore_case {
                CharKind::ExactCi(c)
            } else {
                CharKind::Exact(c)
            })
        }),
        (ParserKind::Char { kind: first, .. }, ParserKind::Char { kind: second, .. }) => {
            first.subsumes(second)
        }
        (ParserKind::Trim, ParserKind::Trim) => {
            let [bef1, del1, _] = trim_parts(first);
            let [bef2, del2, _] = trim_parts(second);
            let del1 = skip_value_wrappers(&del1);
            let del2 = skip_value_wrappers(&del2);
            parsers_equal(&bef1, &bef2)
                && (parsers_equal(&del1, &del2) || is_shadowed(&del1, &del2))
        }
        // Dart includes `Trim` here, but `char('a').trim()` matches " a" where `char('a')` fails.
        _ if is_sequence(second) => second
            .children()
            .first()
            .is_some_and(|start| parsers_equal(first, &skip_value_wrappers(start))),
        _ => false,
    }
}

fn starts_with_ignore_case(literal: &str, prefix: &str) -> bool {
    let mut chars = literal.chars();
    prefix
        .chars()
        .all(|p| chars.next().is_some_and(|c| chars_eq_ignore_case(p, c)))
}

/// Looks through parsers that match exactly the input their delegate does, and only change the value
/// or the failure message.
fn skip_value_wrappers(parser: &Rc<dyn HasChildren>) -> Rc<dyn HasChildren> {
    let mut parser = parser.clone();
    while matches!(
        parser.kind(),
        ParserKind::Map(_)
            | ParserKind::Constant { .. }
            | ParserKind::Input { .. }
            | ParserKind::Token
            | ParserKind::Hooked
            | ParserKind::Labeled { .. }
            | ParserKind::Unit
    ) {
        let delegate = parser.children()[0].clone();
        parser = delegate;
    }
    parser
}

/// **Not a dart rule.** Flags `.constant(())`, which should be `.unit()`. Two `.unit()`s over equal
/// parsers compare equal, so the rules that look for duplicates can see them, and [`UnusedResult`]
/// doesn't count one as a result.
///
/// This can't see `.map(|_| ())`, since a [`ParserKind`] doesn't say what a closure returns.
pub struct UnitConstant;

impl LinterRule for UnitConstant {
    fn severity(&self) -> LinterType {
        LinterType::Info
    }

    fn title(&self) -> &str {
        "Unit constant"
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Constant { is_unit: true, .. }) {
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                description: "`.constant(())` only discards the value, so it can be replaced by \
                              `.unit()`."
                    .to_string(),
                parser: parser.clone(),
            });
        }
    }
}

/// Flags character parsers next to each other in a choice, such as `letter()` and `char('_')`, which
/// could be a single parser. `char_if` parsers don't count, since we can't see what they match.
pub struct UnmergedCharacterChoice;

impl LinterRule for UnmergedCharacterChoice {
    fn severity(&self) -> LinterType {
        LinterType::Info
    }

    fn title(&self) -> &str {
        "Unmerged character choice"
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Choice { .. }) {
            let is_char = |p: &Rc<dyn HasChildren>| matches!(p.kind(), ParserKind::Char { .. });
            let children = parser.children();
            let mut start = 0;
            for run in children.chunk_by(|a, b| is_char(a) && is_char(b)) {
                // Only characters are grouped, so any run of two or more is all characters.
                if run.len() >= 2 {
                    issues.push(LinterIssue {
                        title: self.title().to_string(),
                        severity: self.severity(),
                        description: format!(
                            "The adjacent character choices from index {start} to {} can be \
                             combined into a single character parser, such as `pattern` or \
                             `char_if`.",
                            start + run.len() - 1
                        ),
                        parser: parser.clone(),
                    });
                }
                start += run.len();
            }
        }
    }
}

/// Our name for Dart's UnnecessaryFlatten
pub struct UnnecessaryInput;

impl LinterRule for UnnecessaryInput {
    fn title(&self) -> &str {
        "Unnecessary input"
    }

    fn severity(&self) -> LinterType {
        LinterType::Warning
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Input { .. })
            && matches!(parser.kind(), ParserKind::Input { message: None })
            && let Some(delegate) = parser.children().first()
            && (matches!(
                delegate.kind(),
                ParserKind::Char { .. } | ParserKind::PredicateChar { .. }
            ) || matches!(delegate.kind(), ParserKind::Input { .. })
                || matches!(delegate.kind(), ParserKind::Newline { .. })
                || matches!(delegate.kind(), ParserKind::Predicate { .. })
                || matches!(delegate.kind(), ParserKind::String { .. })
                || matches!(delegate.kind(), ParserKind::CharacterRepeating { .. }))
        {
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                description: format!(
                    "A flatten parser delegating to a parser ({:?}) that is \
                        returning the accepted input string adds unnecessary overhead and \
                        can be removed.",
                    delegate.kind(),
                ),
                parser: parser.clone(),
            });
        }
    }
}

pub struct UnoptimizedInput;

impl LinterRule for UnoptimizedInput {
    fn severity(&self) -> LinterType {
        LinterType::Info
    }

    fn title(&self) -> &str {
        "Unoptimized input"
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Input { .. })
            && matches!(parser.kind(), ParserKind::Input { message: None })
        {
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                description: "A flatten parser without an error message is unable to switch \
                            to the fast parsing mode. This can lead to inefficient parsers \
                            and can usually be easily fixed by providing an error message \
                            that should be used in case the delegate fails to parse."
                    .to_string(),
                parser: parser.clone(),
            });
        }
    }
}

pub struct UnreachableChoice;

impl LinterRule for UnreachableChoice {
    fn severity(&self) -> LinterType {
        LinterType::Warning
    }

    fn title(&self) -> &str {
        "Unreachable choice"
    }

    fn run(
        &self,
        analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Choice { .. }) {
            let length = parser.children().len();
            for (i, child) in parser.children().iter().enumerate() {
                if i < length - 1 && analyzer.always_succeeds(child) {
                    issues.push(LinterIssue {
                        title: self.title().to_string(),
                        severity: self.severity(),
                        description: format!(
                            "The choice at index {} always succeeds:\n \
                                {}: {:?}\n\
                                thus the choices after that can never be reached and can be \
                                removed:\n\
                                {}",
                            i,
                            i,
                            child.kind(),
                            format_iterable(&parser.children()[i + 1..], Some(i + 1))
                        ),
                        parser: parser.clone(),
                    });
                }
            }
        }
    }
}

/// Flags `opt()` and `opt_with()` on a parser that always succeeds, so nothing is optional.
///
/// Dart reports any nullable parser here, but `any().star_lazy(char(';')).opt()` does something: it
/// succeeds where there is no `;`. This checks [`Analyzer::always_succeeds`] instead.
pub struct UnreachableOptional;

impl LinterRule for UnreachableOptional {
    fn severity(&self) -> LinterType {
        LinterType::Warning
    }

    fn title(&self) -> &str {
        "Unreachable optional"
    }

    fn run(
        &self,
        analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if matches!(parser.kind(), ParserKind::Optional { .. }) {
            let delegate = &parser.children()[0];
            if analyzer.always_succeeds(delegate) {
                issues.push(LinterIssue {
                    title: self.title().to_string(),
                    severity: self.severity(),
                    description: format!(
                        "The parser {delegate:?} always succeeds, so making it optional has no \
                         effect: `opt()` never gives `None`, and `opt_with()` never uses its \
                         value.",
                        delegate = delegate.kind(),
                    ),
                    parser: parser.clone(),
                });
            }
        }
    }
}

pub struct UnresolvedSettable;

impl LinterRule for UnresolvedSettable {
    fn severity(&self) -> LinterType {
        LinterType::Error
    }

    fn title(&self) -> &str {
        "Unresolved settable"
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        // An unresolved settable is the owning `SettableParser` (kind `Settable`, *not* the
        // `SettableRef` weak back-references) still delegating to the `undefined()` sentinel — i.e.
        // its sole child has kind `Undefined`. Checking the owner's kind (not `SettableRef`) is
        // what keeps this firing once per unresolved rule rather than once per reference to it.
        if matches!(parser.kind(), ParserKind::Settable)
            && parser
                .children()
                .first()
                .is_some_and(|child| matches!(child.kind(), ParserKind::Undefined { .. }))
        {
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                parser: parser.clone(),
                description: "This settable parser was created with `undefined()` and never \
                              had `.set()` called on it. This is typically a bug in a \
                              recursive grammar definition."
                    .to_string(),
            });
        }
    }
}

/// Flags a parser that discards what some of its children produce, when one of them, or a parser
/// further down, goes to the trouble of producing a result: `digit().map(f).star().input()`.
///
/// `unit()` discards its delegate's result too, but says so, and is not reported.
pub struct UnusedResult;

impl LinterRule for UnusedResult {
    fn severity(&self) -> LinterType {
        LinterType::Info
    }

    fn title(&self) -> &str {
        "Unused result"
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        // A recursive parser can reach itself, but its own result isn't the one being discarded.
        let path = discarded_children(parser).iter().find_map(|child| {
            breadth_first_search_target(child, |p| ptr(p) != ptr(parser) && p.is_result_producing())
        });
        if let Some(path) = path {
            let mut parsers = vec![parser.clone()];
            parsers.extend(path.parsers);
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                description: format!(
                    "The first parser below discards the result of the second, yet the last one \
                     explicitly produces a result, which is then ignored:\n\
                     {}\n\
                     This might point to an inefficient grammar or a possible bug.",
                    format_iterable(&parsers, Some(1))
                ),
                parser: parser.clone(),
            });
        }
    }
}

/// The children whose results `parser` never uses, except for `unit()`, which discards on purpose.
fn discarded_children(parser: &Rc<dyn HasChildren>) -> Vec<Rc<dyn HasChildren>> {
    let mut children = parser.children();
    match parser.kind() {
        ParserKind::Input { .. } | ParserKind::Not { .. } | ParserKind::Constant { .. } => children,
        ParserKind::Trim | ParserKind::Skip => {
            children.remove(1); // [before, delegate, after]
            children
        }
        _ => Vec::new(),
    }
}

/// **Not a dart rule** — Rust-specific, since dart has no strong/weak-reference distinction to get
/// wrong. Flags a `SettableParser` that was tied into a recursive grammar with `s.set(s.clone())`
/// (a strong `Rc` clone) where `s.set(s.borrow())` (a weak `SettableParserRef`) was meant. The
/// former builds a genuine strong `Rc` cycle: it leaks memory (the refcount never reaches 0) and
/// would stack-overflow a naive recursive `Debug` print.
///
/// Detection: a correct recursive cycle always closes through a `SettableParserRef` (kind
/// `SettableRef`, a `Weak` upgrade); a broken one closes through only strong `children()` edges. So
/// we ask, per node: is it reachable from itself using only strong edges — i.e. cutting the walk at
/// every `SettableRef` (its outgoing edge is the weak one that legitimately breaks a cycle)? If so,
/// it sits on an unbroken strong cycle.
pub struct StrongSettableCycle;

impl LinterRule for StrongSettableCycle {
    fn severity(&self) -> LinterType {
        LinterType::Error
    }

    fn title(&self) -> &str {
        "Strong settable cycle"
    }

    fn run(
        &self,
        _analyzer: &Analyzer,
        parser: &Rc<dyn HasChildren>,
        issues: &mut Vec<LinterIssue>,
    ) {
        if on_strong_cycle(parser) {
            issues.push(LinterIssue {
                title: self.title().to_string(),
                severity: self.severity(),
                parser: parser.clone(),
                description: "This parser is part of an unbroken strong Rc cycle — most likely a \
                              settable wired with `s.set(s.clone())` where `s.set(s.borrow())` was \
                              meant. A strong cycle leaks memory (its refcount never reaches zero); \
                              use `.borrow()` for the back-reference that closes the cycle."
                    .to_string(),
            });
        }
    }
}

/// Whether `start` is reachable from itself using only strong `children()` edges — cutting the
/// walk at every `SettableRef` node, whose one outgoing edge is the `Weak` upgrade that
/// legitimately breaks a recursive cycle. A `SettableRef` can never anchor a strong cycle, so it's
/// never itself flagged.
fn on_strong_cycle(start: &Rc<dyn HasChildren>) -> bool {
    if matches!(start.kind(), ParserKind::SettableRef) {
        return false;
    }
    let start_ptr = ptr(start);
    let mut visited: HashSet<*const ()> = HashSet::new();
    let mut stack: Vec<Rc<dyn HasChildren>> = start.children();
    while let Some(node) = stack.pop() {
        if ptr(&node) == start_ptr {
            return true; // returned to `start` without crossing a weak (SettableRef) edge
        }
        if !visited.insert(ptr(&node)) {
            continue;
        }
        // A SettableRef's outgoing edge is the weak one — don't follow it (it can't be part of a
        // *strong* cycle).
        if !matches!(node.kind(), ParserKind::SettableRef) {
            stack.extend(node.children());
        }
    }
    false
}
