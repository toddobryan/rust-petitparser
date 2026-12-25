# What's implemented, and how it got that way

Moved out of CLAUDE.md on 2026-12-23, so it's read only when needed. Section names in quotes,
such as "What's Implemented", refer to where the text used to be: "What's Implemented" is
[features.md](features.md); "What's Next" is split into [examples.md](examples.md),
[linter.md](linter.md) and [ideas.md](ideas.md); "Storage model" and "Key Design Decisions"
are still in CLAUDE.md, and [design.md](design.md) keeps the storage model's history.

- Character parsers: `any`, `char`, `char_ci`, `letter`, `digit`, `digit_with_radix`, `one_of`, `one_of_ci`,
  `none_of`, `none_of_ci`, `lowercase`, `uppercase`, `whitespace`, `word`, `predicate`, `range(start, end)`,
  `range_ci(start, end)` (both validate `start <= end` at construction time — same as dart's `RangeCharPredicate` constructor —
  not at match time, both for parity and so the invalid-range case is a plain panic-on-construction
  test rather than needing an actual parse attempt to trigger). `any_of`/`any_of_ci`
  exist too, as deliberate thin aliases for `one_of`/`one_of_ci` (`src/parser/character.rs`) — dart's actual
  name has always been `anyOf`/`noneOf` (never `oneOf`), but the project keeps `one_of` as the primary name
  since "any of" reads as "one-or-more", which isn't what this parser does (it matches exactly one
  character from the set). The alias exists purely so programmers coming from dart can find the function
  under the name they already know.
- `pattern(&str)`, `pattern_ci(&str)` — char-class primitive (e.g. `pattern("a-zA-Z0-9_-")`, `^` negates).
  `CharKind::{Pattern,PatternCi,NegatedPattern,NegatedPatternCi}` each hold `Vec<RangeInclusive<char>>`
  (negation is a separate variant, not a bool field — mirrors the existing `OneOf`/`NoneOf` split).
  Parsed by a flat 3-char sliding-window scan (no combinator bootstrapping like dart's). `Ci` variants
  store the ranges as originally parsed and fold case at match time (`OneOfCi`-style), rather than
  doubling the ranges up front the way dart does. No `unicode:` flag (dart's only exists to work
  around UTF-16 surrogate pairs; Rust's `char` is already a full Unicode scalar value). Default
  description is derived from the stored ranges (`ranges_to_string`), not the original pattern text —
  reuses `char`'s built-in `Debug` escaping instead of porting dart's `toReadableString`.
- `Seq2`–`Seq12`. The numbers are needed, since each part has its own type and the result is a tuple.
  12 is the most there can be: the standard library implements `Debug` for tuples of up to 12, and
  `ParserExt` (and so `mapN`) needs `T: Debug`. Raised from 9 on 2026-12-20.
- `.then(p)` (upstream `8e76007`): `ParserExt::then` makes a `Seq2`, and `Seq2` to `Seq11` each
  have an inherent `then` that returns the next size up, so `a.then(b).then(c)` is a `Seq3` with
  a flat tuple. The inherent method wins over the trait's. It only flattens when the receiver's
  type is a `SeqN`: on `Seq12`, behind `impl Parser`, or on a `#[grammar]` rule it nests.
- `SequenceParser<T>` (`sequence.rs`, dart's `toSequenceParser()`, 2026-12-22):
  `SequenceParser::new(Vec<Rc<dyn Parser<T>>>)` runs the parts in order and returns a `Vec<T>`, for
  sequences built from data (a rule body read from a grammar file), as `ChoiceParser::new` is for
  alternatives. Any length, including 0, which succeeds with `vec![]`. Its `kind()` is
  `NodeKind::Seq`, the `SeqN`s' variant, so the analyzer and lints treat it as a sequence with no
  changes (`Seq` is only matched by `is_sequence` and `always_succeeds`). The cost: it compares equal
  to a `SeqN` over equal parts, which only `DuplicateParser` (Info) can see; dart's are different
  classes. An empty one is a terminal to the analyzer, in its own first set, as in dart. We skip
  dart's untyped `.seq()` and `&`; `.then` replaces them.
- `ChoiceParser<T>`, normally built with `choice!(a, b, c)`, for 2 or more alternatives. If they all
  fail, the default joiner, `SELECT_FARTHEST`, picks the failure that got farthest;
  `choice!(..).with_joiner(SELECT_FIRST)` picks another way (also `SELECT_LAST`, dart's
  `selectLast` and its default, and `SELECT_FARTHEST_JOINED`). `ChoiceParser::new` takes a `Vec` of
  `Rc<dyn Parser<T>>`, for alternatives collected at runtime. It can't take the bare parsers, because
  they have different types. The `Vec` can have any length (2026-12-23; dart asserts it isn't
  empty): an empty choice fails with `"no choices"`, consuming nothing, and is a terminal to the
  analyzer, in its own first set but neither nullable nor always succeeding. It replaced `Choice2` to `Choice11` (2026-12-20), which dated from when
  parsers were stored by concrete type and had no `fast_parse_on`. The change made the Dart grammar
  27% faster and Smalltalk 8% faster, and took about 2 µs more to build Dart.
- `map`, `flat_map`, `rep`, `times`, `star`, `plus`, `opt`, `token`, `trim`, `trim_with(before, after)`,
  `input`, `all_matches`. `trim_with` is `trim()`'s generalization to caller-supplied delimiter
  parsers (dart's `.trim(left, right)`), built as its own `TrimmingParser<T, Bef, Aft>`
  (`src/parser/action/trim.rs`, `NodeKind::Trim`), a port of dart's `TrimmingParser`. Each
  trimmer is repeated until it fails, zero or more times, and runs only through `fast_parse_on`
  (its values are never built, even on the slow path); a trimmer that succeeds without consuming
  panics with "must always consume", as dart asserts. So pass a bare trimmer (`char('*')`,
  `spacer`), never a `.star()` one. `trim()` is `trim_with(whitespace(), whitespace())`. This
  replaced a `seq!(before, self, after)` that applied each trimmer exactly once (issue #1), which
  the example grammars had worked around by passing `.star()` trimmers. The analyzer
  sees `Trim` as a sequence with optional trimmers, from its `shape()` for first and cycle sets and
  from `follow_steps` (`src/reflection/utilities.rs`, from upstream `a57b1ad`) for follow sets.
  Don't add it to `is_sequence`, which would make the trimmers required.
- `only_if`, `only_if_with_message`, `only_if_with_factory`. The predicate and factory are any
  `'static` closure, as with dart's `where`, stored as a `KeyedFn` (`src/core/node.rs`): an
  `Rc<dyn Fn ..>` plus an `FnKey`, taken while the closure's concrete type is still known (before
  coercing to `dyn`, or every closure would have the same `TypeId`). `FnKey` is the closure's
  `TypeId`, plus the `Rc`'s address when the type isn't zero-sized. A named function or a closure
  that captures nothing is zero-sized, so two of the same type are the same function and compare
  equal; each closure expression has its own type. A capturing closure has state we can't compare,
  so it equals only itself. Each `only_if` call wraps its closure in a new `Rc`, so passing the same
  capturing closure twice gives unequal parsers, where dart's would be equal; only a clone of the
  parser shares the `Rc`. That's the safe direction for the lints (a missed duplicate, never a false
  one). If a grammar ever needs it, add an `only_if_shared(Rc<F>)`: one trait for both `F: Fn` and
  `Rc<F>` fails coherence, and an `impl Into<..>` parameter breaks closure inference.
- `flat_map(f)` stores `f` as a `KeyedFn` too (since 2026-12-22; it was a `fn` pointer), so it can
  capture, and `NodeKind::FlatMap { f }` compares its `FnKey`. A named function that returns
  `impl Parser<..>` from its `&T` needs `+ use<>`: in Edition 2024 the type would otherwise capture
  the argument's lifetime, and `f` has to return one parser type for every lifetime.
- `and()`, `not()` lookaheads
- `rep_sep`, `star_sep`, `plus_sep` (separated repeaters)
- `rep_lazy`, `star_lazy`, `plus_lazy` (lazy repeaters with limit parser)
- `rep_greedy`, `star_greedy`, `plus_greedy` (greedy repeaters: consume as much as possible, then
  backtrack one element at a time until `limit` succeeds; as with the lazy ones, its value can have any
  type). `GreedyRepeatingParser` (`src/parser/repeater/greedy.rs`). Ported from
  dart's `GreedyRepeatingParser`, which `LimitedRepeatingParser`s into a min-loop (hard-fails via `?`
  if it can't even reach `min` — correct, since there's no valid backtrack point below `min`) then a
  max-loop that grows `elements`/`contexts` (or `count`/`positions` in `fast_parse_on`) in lockstep,
  followed by a pop-one-and-retry search against `limit` once growth stops. Two bugs fixed during
  test-porting (both in the original, not introduced while porting): (1) `parse_on`'s max-loop used
  `self.delegate.parse_on(&current)?`, which propagated the delegate's *normal* termination failure
  as the overall result instead of breaking out of the greedy-growth loop and falling through to the
  backtrack search — this made every greedy parser fail outright the moment the input ran out of
  matching characters (i.e. almost always). Fixed to `match ... { Ok(_) => ..., Err(_) => break }`.
  (2) `fast_parse_on`'s max-loop called `self.fast_parse_on(...)` (itself, recursively) instead of
  `self.delegate.fast_parse_on(...)` — would have silently swallowed multiple elements per loop
  iteration instead of one. Both confirmed fixed by hand-tracing the dart test matrix position-by-
  position before writing `repeater_tests.rs`'s `star_greedy`/`plus_greedy`/`repeat_greedy` tests,
  then verifying all assertions passed on the first run.
- `skip(open, close)` — wraps parser between delimiters, returns inner value
- `skip_left(before)`, `skip_right(after)`, `end()` — variants of skip
- `constant(value)` — replaces the matched value with a clone of `value` (`V: Clone + Debug`)
- `unit()` — discards the matched value and returns `()`. Not in dart
- `labeled(label)` — replaces failure message
- `string(&str)`, `string_ignore_case(&str)` via `StringParser` (`src/parser/string.rs`, dart's
  `c926f64` "real string parsers"): stores the literal and its chars, compares char by char
  (case-insensitive folds per char via `chars_eq_ignore_case`, so `string_ignore_case("İ")` matches
  itself), and returns the literal (case-sensitive) or the matched input (case-insensitive). Its
  `NodeKind::String { literal, message, ignore_case }` makes equal strings structurally equal, so
  `DuplicateParser` and `UnnecessaryInput` see them.
- `eof()`, `eof_with_message()` via `EndOfInputParser`
- Default failure messages are dart's, word for word (since 2026-12-23, when `eof()`'s
  `"Expected end of input"` and `string()`'s `Expected string: "abc"` became `"end of input
  expected"` and `"abc" expected`), except for quoting. The exceptions are deliberate: the
  character parsers' ``expected X, but found `c` `` and `expected X, but reached end of input`,
  and `Indent`'s "expected indentation". Copy dart's wording for any new default.
- **Messages quote in backticks, not dart's double quotes** (decided 2026-12-23), the way Rust
  quotes code: `` `abc` expected``, ``expected `a`, but found `b` ``, ``any of `ab` ``,
  ``regex `\d+` to match``, and `only_if`'s ``unexpected `"abc"` ``, which shows the value's
  `Debug`, so a string keeps its quotes (dart's `unexpected "${value}"` uses `toString`; our
  `"{:?}"` used to give `unexpected ""abc""`). `quoted` and `quoted_char` (`src/core/quote.rs`)
  do it, escaping control characters only, so a newline reads `\n` and a backslash, quote or
  non-ASCII letter is written as it is. Use them for any new message that quotes something.
  Range descriptions such as `[a-z]` aren't quoted, and print their chars raw.
- `epsilon()`, `epsilon_with(T)`, `success(T)`, `failure()`, `failure_with_message(String)`,
  `failure_unit()`. `FailureParser<T>` fails as a parser of any `T`, as dart's `failure<R>()` does
  (since 2026-12-23; it was `()` only). `T` comes from where it's used, such as the other
  alternatives of a `choice!`. Rust has no default type parameters on functions, so where nothing
  fixes it, as in a test, use `failure_unit()`, which is `failure::<()>()`, or
  `failure_with_message::<()>(..)`. Not a non-generic struct implementing `Parser<T>` for every
  `T`: that would make `failure().map(..)` and every other `ParserExt` call ambiguous.
- `position()` — returns current position as `usize` without consuming
- `SettableParser<T>` / `SettableParserRef<T>` for recursive grammars (cycle-free).
  `SettableParser::undefined()` / `undefined_with_message(String)` — gracefully fails
  (`"undefined parser"` by default) instead of panicking if used before `.set()` (see Key
  Design Decisions for the sentinel-parser mechanism).
- `location()` on `Context`, `Success` and `Failure`, and `start_location()`/`end_location()` on
  `Token`, all returning a `TextLocation` that displays as `line:column`. These replaced
  `line_and_column_of`, `position_string`, `to_position_string`, `Token::line` and `Token::column`.
  Dart keeps `toPositionString` and only deprecates the rest. Dart's `locationAt` can also resume from an earlier location; nothing
  there uses it, so we left it out.
- `Indent` (`src/indent.rs`, upstream `30c1f12`/`71cb183`, 2026-12-22): `same()` matches the
  current indentation, and `during(p)` runs `p` one level deeper, restoring the level after it
  whether `p` succeeds or fails. Built from combinators as dart's is (`only_if` closures sharing an
  `Rc<RefCell<..>>` of the stack and current indentation, `and`, a `SELECT_FIRST` choice and
  `skip`), so the analyzer and lints see ordinary parsers; `only_if` has no fast path, so the
  state updates under `fast_parse_on` too. Dart's deprecated `increase`/`decrease` aren't public.
  Differences: `Indent<T = char>` is generic over the step's value, with `new()` (space or tab),
  `with_char_parser(CharParser, message)` (reads runs with `star_string`/`plus_string`, which the
  `CharacterRepeater` lint wants) and `with_parser(any parser, message)` (`.star().input_with_message`);
  the default message is "expected indentation", where dart's is "indented expected"; `same()` and
  the state readers `current()`/`stack()` are methods; it isn't `Clone`, since a clone would share
  the state. `FailureParser` is only a `Parser<()>`, so `during`'s rollback alternative maps it to
  the delegate's type with an `unreachable!`. Dart's indent tests expect an empty linter, which in
  dart ignores info rules: they also give `DuplicateParser` and `UnusedResult` here, so
  `indent_tests.rs` filters out `LinterType::Info`.
- `ExpressionBuilder<T>` / `ExpressionGroup<T>` (`src/expression/`, exported via prelude) —
  precedence-climbing grammar builder ported from dart-petitparser's `lib/expression.dart`:
  the builder's `primitive()`, `wrapper()`, `group()` and `build()`, and the group's `prefix()`,
  `postfix()`, `left()`, `right()` and `optional()`. `wrapper()` moved from the group to the builder
  (upstream `0bad1ef`); all wrappers are tried first in one choice with the primitives. We deleted
  `ExpressionGroup::wrapper`, where upstream deprecates it. A prefix group looser than an infix
  group can also follow its operator (upstream `0bad1ef`): with `^` above negation, `-2^2` is
  `-(2^2)` and `2^-2^3` is `2^(-(2^3))`. Each such infix group gets an optional tail,
  `operator placeholder`, where the placeholder is a `SettableParser` set to the looser groups'
  "strict" prefixes (`prefix.plus()`). The tail refers to it with `.borrow()`, since it's in a
  cycle, so `build` returns an `ExpressionParser` that owns `loopback` and the placeholders and
  passes every call to `loopback`. Upstream also copies the graph (`_rewire`) to remove every
  settable and to keep repeated `build()` calls apart; we don't, as our `build` consumes the builder
  and our settables are how recursion works. Tested by `tests/expression_tests.rs` (78 tests, ported
  from dart's `test/expression_test.dart` and, since 2026-12-20, `test/expression/builder_test.dart`
  at `v7.3.0`). See "What's Next" for the bugs found while porting (group()
  losing registrations, build() leaking a dangling weak ref, build_right's repetition shape,
  choice_of's failure-joiner) and "Where `T: Clone` Is Required" for the transitive `Clone`
  bound on `build()`. `ExpressionBuilder` deliberately isn't `Clone` (a `compile_fail` doctest
  checks this): a clone would share `loopback`, so building it would change the parser already built
  from the original. To build several similar parsers, write a function that returns a new builder.
- JSON example grammar (full, with recursive `SettableParser`)
- Arithmetic expression grammar (`tests/example-grammars/expr.rs`)
  - Integer arithmetic: `+`, `-`, `*`, `/` with correct precedence and left-associativity
  - Parenthesized subexpressions via recursive `SettableParser`
  - `fold_ops` pattern: `fn(&(f64, Vec<(char, f64)>)) -> f64` with left fold
  - Note: `SkipParser` does NOT need `T: Clone` — removed that bound
- `#[grammar]` proc macro (`rust-petitparser-macros`) — replaces manual SettableParser
  boilerplate; drives both the expr and JSON example grammars
- `star_string()`/`plus_string()`/`times_string(n)`/`rep_string(min, max)` — character
  repeaters that flatten directly to `String` (dart's `starString`/`plusString`/`timesString`/
  `repeatString`, `lib/src/parser/repeater/character.dart`). Two-tier design, mirroring how dart
  special-cases `SingleCharacterParser`/`PredicateCharacterParser` via `is`-checks for a fast
  path while falling back to a generic `flatten(repeat(...))` otherwise:
  - **Fast path**: `CharacterRepeatingParser` (`src/parser/repeater/character.rs`) — holds
    `test: Rc<dyn Fn(char) -> bool>` (not `CharKind`, so the one struct can serve both
    `CharParser` and `PredicateCharParser` — `CharParser`'s override wraps `kind.matches` in a
    closure, `PredicateCharParser`'s passes `self.test` straight through) plus `description:
    String` + `message: Option<String>` and its own `message_for`, computed at failure time from
    whatever character (or lack thereof) is at the position the scan actually stopped at —
    structurally identical to `CharParser`'s/`PredicateCharParser`'s own `message_for`, and a
    deliberate departure from dart's flat, unframed `"X expected"` messages here, same as
    everywhere else in this port. Needs a manual `Debug` impl (closure field isn't `Debug`),
    modeled on `PredicateCharParser`'s existing one.
  - **Generic fallback**: `CharacterRepeatingParserExt: Parser<char> + Sized` trait
    (`src/parser/ext.rs`), blanket-implemented for every `Parser<char>`, with `rep_string`
    defaulting to `self.rep(min, max).input()`. Exported via `prelude.rs`.
  - **The dispatch mechanism**: `CharParser`/`PredicateCharParser` each get plain *inherent*
    methods of the same four names (in their own `impl CharParser { ... }`/`impl
    PredicateCharParser { ... }` blocks) that construct `CharacterRepeatingParser` directly —
    *not* a trait impl. Inherent methods win over trait methods at the same receiver kind (both
    take `self` by value here), so `char('a').star_string()` resolves to the fast path while
    `char('a').map(|c| c).star_string()` (anything without its own inherent override) falls
    through to the trait default. This is the zero-runtime-cost alternative to dart's `self is
    SingleCharacterParser` runtime check — no `Any`/`downcast_ref` needed.
  - **Bug found while wiring this up**: fixing an `impl CharacterRepeatingParserExt for CharParser
    { }` collision (conflicted with the blanket impl below — that block needed to be deleted
    entirely in favor of inherent methods, not fixed in place) also deleted the blanket impl
    itself (`impl<P: Parser<char>> CharacterRepeatingParserExt for P {}`) by mistake. Symptom was
    *not* an error at the deletion site — the crate kept building cleanly, since nothing called
    `star_string`/etc. yet. It only surfaced once a test tried to exercise the fallback path on a
    type with no inherent override (`char('a').map(|c| c).plus_string()`), with a misleading
    `E0599: method not found` pointing at `MapParser`. Chased as a `MapParser`/`Rc<dyn
    Parser<char>>`-specific trait-resolution puzzle for a while (built minimal repros to compare
    `ParserExt<T>`'s working blanket impl against this one) before noticing the blanket impl
    itself was simply gone from `ext.rs`. Lesson: when a generic/blanket-impl-backed method
    suddenly "isn't found" for an unrelated type, check that the blanket impl itself still exists
    before assuming a deeper trait-resolution issue.
  - Tested in `tests/repeater_tests.rs`'s `string` group (ported from dart's
    `parser_repeater_test.dart`'s `string` group) — `star_string_test`, `plus_string_test`,
    `times_string_test`, `rep_string_test`, `rep_string_unbounded_test` (100k-char stress test,
    matching the existing `rep` unbounded stress test's precedent), `any_plus_string_test`, and
    `plus_string_fallback_test` (exercises the generic path via `.map()`, replacing dart's
    `.settable()` — simpler here since we don't need a real recursive-grammar setup just to get a
    non-`CharParser` `Parser<char>`). Dropped from the port: the `isA<RepeatingCharacterParser>()`
    checks (no reflection/type-introspection available to assert "the fast path was taken"); `any
    (unicode)` (no `unicode:` flag concept in this port); `repeat erroneous` (dart asserts `min >=
    0`/`max >= min`, but no repeater in this codebase validates that invariant, so adding it here
    alone would be new scope, not a port).
- `SeparatedList<T, Sep>` (`src/parser/repeater/separated.rs`, exported via prelude) — `rep_sep`/
  `star_sep`/`plus_sep`/`times_sep` deliberately diverge from dart here: dart's actual
  `starSeparated`/`plusSeparated`/`timesSeparated`/`repeatSeparated` always return a
  `SeparatedList<R, S>` (elements *and* separators kept distinct); ours instead return a
  flattened `Vec<T>` (separators discarded) for the common "I don't care about separators" case
  (CSV values, function-call arguments), with a *separate* `rep_with_sep`/`star_with_sep`/
  `plus_with_sep`/`times_with_sep` family added for when separators matter (e.g. operands
  separated by distinct operators). The flattened family is a thin composition over the rich
  one — `rep_sep(sep, min, max, trailing)` is exactly
  `rep_with_sep(sep, min, max, trailing).map(|sl| sl.elements)` — so the interleaving loop exists
  exactly once; `.map()`'s `fast_parse_on` already skips the closure entirely (see the
  `fast_parse_on` side-effect-gap fix below), so the flattened family costs nothing extra on the
  fast path.
  - **`Trailing` enum** (`Disallowed`/`Allowed`/`Required`) — a deliberate, user-requested
    extension beyond dart, which has no trailing-separator concept at all (its current
    `SeparatedRepeatingParser.parseOn` always discards a dangling separator and rewinds, same as
    our `Disallowed`). Added because real grammars commonly allow (Rust argument lists) or even
    require a separator after every element including the last. Chosen as a 3-variant enum
    instead of a `bool` specifically to avoid boolean blindness at call sites
    (`star_sep(sep, Trailing::Allowed)` reads at the call site; `star_sep(sep, true)` doesn't).
  - **Where trailing is actually resolved — two places, not one.** The first instinct (mine,
    initially wrong) was "leave the existing min/max loops completely untouched and tack on one
    extra step at the very end that tries to consume one more bare separator." That tack-on step
    *is* necessary and present (`SeparatedListRepeatingParser::parse_on`'s final `match
    self.trailing` block) — it's what covers `min == max` (the max-loop body never executes at
    all when `times_sep`-style fixed counts are already satisfied by the min-loop) and "no
    separator found at all" (the max-loop's own separator-level `break`). But it is *not* where
    the common case gets resolved: when a separator succeeds and the *following* element then
    fails — which is the literal definition of "found a trailing separator" — the max loop's
    existing logic takes an early `return` (discard the separator, rewind to before it,
    `Disallowed`-style) before the function ever reaches the tack-on step. A pair of tests
    written specifically to exercise this (`"a,b,c,"` with `Trailing::Allowed`/`Required`) caught
    it immediately: both came back with the separator discarded exactly as if `Disallowed` had
    been passed. Fixed by giving that early-return branch its own three-way fork — `Disallowed`
    pops the separator and rewinds to `previous` (unchanged), `Allowed`/`Required` keep it and
    return at `current` (which already reflects the separator having been consumed) instead of
    popping/rewinding. `fast_parse_on`'s mirror needed the identical fork (`previous` vs.
    `current`, position-only). Lesson for next time a "loops stay the same, add one step at the
    end" design is proposed for an interleaved repeat/separator structure: identify *every* early-
    return inside the loop first — each one is a chance for new state to be resolved on a path
    that never reaches the tack-on.
  - **Empty-match + `Required` is not a contradiction.** A second real bug, caught by its own
    dedicated regression test: the trailing-probe step originally ran unconditionally, so
    `star_with_sep(sep, Trailing::Required)` on empty input hard-failed just because no separator
    was found — even though zero elements vacuously satisfies "every element is followed by a
    required separator" (the same way `star()` always succeeds on empty input). Fixed by guarding
    both the early-return branch's and the tack-on's `Allowed | Required` arms with
    `!elements.is_empty()` (`parse_on`)/`count > 0` (`fast_parse_on`) — already present
    one level up in the same loops as the pattern to follow.
  - Tested in `tests/repeater_tests.rs`: `times_sep_matches_exact_count`/`_fails_when_too_few`/
    `_ignores_extra_elements` plus the `with_sep` group (`star_with_sep_test`/`plus_with_sep_test`/
    `times_with_sep_test`/`rep_with_sep_test`, ported from dart's `parser_repeater_test.dart`'s
    `separated` group with `Trailing::Disallowed`, messages translated to this project's "expected
    X, but found/reached Y" convention) plus a dedicated `Trailing` matrix for both the flattened
    and rich families (`sep_trailing_*`/`with_sep_trailing_*`) covering `Allowed` consuming the
    trailing separator, `Disallowed` stopping before it, `Required` failing without one,
    `Required` succeeding vacuously on an empty match, and the `min == max` edge case for both
    `Allowed` and `Required`.
  - **`SeparatedList`'s own utility methods: done** — `sequential()`, `fold()`/`rfold()` (named to
    match `Iterator::fold`/`DoubleEndedIterator::rfold`'s own convention rather than dart's
    `foldLeft`/`foldRight`), and `Display`. Bounds are scoped to the method that actually needs
    them, not the whole `impl<T, Sep> SeparatedList<T, Sep>` block — `sequential()` only ever
    borrows (`&self.elements[i]`/`&self.separators[i]`), and `fold`/`rfold` consume `self` and
    move `T`/`Sep` by value into the callback (mirroring `Token::join`'s `Clone`-avoidance
    reasoning), so neither needs any bound at all; only `Display` needs `T: Display, Sep:
    Display`. `sequential()` returns `impl Iterator<Item = Interleaved<&T, &Sep>>` — a small new
    public enum (`Element(T)`/`Separator(S)`) standing in for dart's untyped `Iterable<dynamic>`,
    since Rust has no union type for "R or S" — built eagerly into a `Vec` then `.into_iter()`'d
    rather than as a true lazy generator (`std::iter::from_fn` with hand-tracked index/flag state
    is the closest stable-Rust analogue to dart's `sync*`/`yield`, since generators aren't stable;
    not worth the complexity here since a finished parse's `SeparatedList` is never unbounded).
    `fold`/`rfold` panic on an empty list (`"Can't call fold/rfold on an empty SeparatedList"`),
    matching dart's `throwsStateError`, and *deliberately* still require exactly one fewer
    separator than element (reject a trailing separator) even though the struct itself now allows
    `separators.len() == elements.len()` via `Trailing::Allowed`/`Required` — a trailing separator
    is data fed into the fold callback with no right-hand operand to combine with (e.g. `2 + 3 *`
    parsed with a trailing `*`), almost certainly a mistake worth surfacing rather than silently
    dropping, unlike a trailing comma in a parsed CSV/argument list which carries no value at all.
    Two real bugs found and fixed while implementing this, both in the same assert:
    `self.elements.len() - 1 == self.separators.len()` had the comparison backwards (asserts
    elements has *one fewer* than separators, the opposite of the intended relationship — failed
    on the ordinary 3-element/2-separator case) and underflowed outright on the smallest non-empty
    case (single element, zero separators: `0usize - 1` panics with "attempt to subtract with
    overflow" before the comparison ever runs). Fixed to `self.elements.len() - 1 ==
    self.separators.len()` — the subtraction is underflow-safe here specifically because it only
    executes after the preceding `!self.elements.is_empty()` assert already guarantees
    `elements.len() >= 1`. A third bug
    surfaced only once the `toString`/`Display` test was being ported: the original `Display`
    impl formatted each `Interleaved<&T, &Sep>` item via `{:?}` (`Debug`) on the whole enum,
    producing `SeparatedList(Element("1"), Separator("+"), Element("2"))` instead of dart's clean
    `SeparatedList(1, +, 2)` — fixed by requiring `T: Display, Sep: Display` instead of `Debug`
    and pattern-matching to format just the inner value with `{}` before joining.
  - Tested in `tests/repeater_tests.rs`'s `separated_list_*` group, ported from dart's
    `parser_repeater_test.dart`'s `separated list` group (`elements`/`separators`/`sequential`/
    `fold`/`rfold`/`display`, using `fold`/`rfold` for dart's `foldLeft`/`foldRight` and `display`
    for dart's `toString`). Not ported: dart's exact `toString` assertions, which bake the generic
    type arguments into the string via `$runtimeType` (e.g. `"SeparatedList<String,
    String>(...)"`) — no clean Rust equivalent, so the ported test checks our actual
    `"SeparatedList(...)"` format (sans type arguments) instead of dart's substring-only check.
- **`map2`..`map12`** (`src/parser/ext.rs`, `impl_map_tuple!` macro, called once per size by
  `impl_maps!` from one list, as `impl_seqs!` calls `impl_seq!`) — lets a `seqN(...)` result's tuple be mapped with an N-ary
  closure (`seq3(a, b, c).map3(|x, y, z| ...)`) instead of having to destructure a tuple pattern
  inside a single-argument `.map(|(x, y, z)| ...)`. Each is a trait (`MapTuple2`..`MapTuple12`)
  blanket-implemented over *any* `Parser<(T1, ..., Tn)>`, not just literal `SeqN` results, so it
  also works after e.g. `seq3(...).trim()`. Each method just delegates to the existing `.map()`:
  `self.map(move |(t1, ..., tn)| f(t1, ..., tn))`. Two gotchas hit while writing the macro itself:
  (1) the first draft used one metavariable (`$value`) for both the type parameter name (`T1`)
  and the closure's pattern-binding name, since macro substitution is purely textual — this
  compiled, but every generated method's tuple-destructuring closure ended up with parameters
  literally named `T1`/`T2`/etc., tripping `non_snake_case` warnings across every call site. Fixed
  by splitting into two metavariables per slot (`$value` for the type, `$field` for the lowercase
  binding), exactly mirroring `impl_seq!`'s own `($parser, $value, $field)` triples. (2) the
  blanket impl needs to restate the `where $value: Debug` bound that appears on the trait
  declaration — calling `.map()` internally requires `ParserExt<T>: ... where T: Debug`, and
  tuples are `Debug` automatically once every element is, but only if that bound is repeated on
  the `impl` block too, matching `ParserExt`'s own existing blanket impl
  (`impl<T, P: Parser<T>> ParserExt<T> for P where T: Debug {}`) rather than just the trait line.
  Existing `.map(|(...)| ...)` call sites across the codebase were swept and converted to the
  matching `mapN` where the receiver was a genuine `Parser<(...)>` (every `seqN(...)` result, plus
  a couple of `seq2(...).trim()`/nested-`seq2`-of-`seq2` cases) — deliberately *not* converted:
  several spots in `tests/example-grammars/uri.rs` that look identical syntactically
  (`.map(|(a, b)| ...)`) but are actually `Option::map`/`Option::and_then` on an already-`.opt()`'d
  value, which `mapN`'s blanket impl (scoped to `Parser<(...)>`) doesn't cover.
- **`seq!` variadic macro** (`rust-petitparser-macros/src/seq.rs`, function-like `#[proc_macro]`,
  re-exported via `prelude.rs` alongside `grammar`) — `seq!(a, b, c)` expands to `seq3(a, b, c)`,
  picking the right `seqN` by *counting* the comma-separated expressions in the macro's input,
  rather than `macro_rules!` having to declare one match arm per arity (the approach used for
  `impl_seq!`/`impl_map_tuple!`, which generate code at the *definition* site where the arity is
  always known up front — `seq!`'s arity is only known at each *call* site, which is what makes
  this a genuinely different problem needing real parsing, not just textual substitution).
  Implementation: parses the input as `syn::punctuated::Punctuated<Expr, Token![,]>` (the type
  syn itself uses for comma-separated lists — notably, this is *not* `syn::ExprCall`, which
  parses a complete call expression `name(args)` including a callee name; `seq!`'s input has no
  callee, just a bare list), counts elements via `.len()`, builds the target function name with
  `quote::format_ident!("seq{}", n)`, and validates `n` is in `2..=12` — emitting a real
  `syn::Error::to_compile_error()` for out-of-range counts instead of relying on `macro_rules!`'s
  comparatively cryptic "no rules expected this token" failure (one concrete win of going
  proc-macro for this over the `macro_rules!` design originally sketched).
  One real bug during implementation: the first draft built the call via
  `quote! { #function_name(#(input.iter().join(", "))) }`, attempting to manually join the parsed
  expressions into the argument list. This is wrong on two levels — `#(...)` in `quote!` is
  *repetition* syntax and requires a trailing `*` (optionally with a separator before it, e.g.
  `,*`) to be recognized as such at all; without one, `quote!` doesn't error, it just falls back
  to splicing the literal, unevaluated tokens inside the parens (including the literal punctuation
  characters in `.join(", ")`) verbatim into the output, with a stray `#` token ahead of them.
  Confirmed via `cargo expand`, which rendered the result as `let p = (/*ERROR*/);`, and via the
  underlying rustc error (`` expected one of `!` or `[`, found `(` ``) — the exact signature of a bare
  `#` token ending up in expanded code (valid Rust only allows a standalone `#` to start
  `#[...]`/`#![...]` attributes). The fix needs neither `#(...)*` repetition nor `.join()` at all:
  `Punctuated<Expr, Comma>` already implements `ToTokens` with the punctuation correctly placed
  between elements (that's the type's whole purpose), so plain `#input` interpolates `a, b, c`
  directly — `quote! { #function_name(#input) }`.
  **Testing the out-of-range arity error without a new dependency:** the obvious approach for
  testing a macro's compile-error path is `trybuild` (compile a fixture file, assert it fails),
  but that's a new dev-dependency for one test. Used a lighter, dependency-free pattern instead:
  each module's real logic (`seq_impl`/`choice_impl`, see `choice!` below) takes and returns
  `proc_macro2::TokenStream`, not `proc_macro::TokenStream` — the `proc_macro::TokenStream`
  boundary conversion (`.into()` each way) happens only in `lib.rs`'s `#[proc_macro] pub fn
  seq`/`choice` entry points, which just call straight through
  (`seq_impl(input.into()).into()`). `proc_macro2::TokenStream` (unlike `proc_macro::TokenStream`)
  can be constructed and inspected in an ordinary `#[test]`, outside any actual macro-expansion
  context — `proc_macro2` exists specifically to make `syn`/`quote`-based code testable this way,
  which is also why `syn` and `quote` are built on it rather than `proc_macro` directly. This let
  the arity-boundary tests (`rust-petitparser-macros/src/seq.rs`'s `#[cfg(test)] mod tests` —
  `rejects_too_few_parsers`, `rejects_too_many_parsers`, plus `accepts_two_parsers`/
  `accepts_twelve_parsers` checking the generated tokens' `.to_string()` directly) live as plain
  unit tests in the macro crate itself, with the happy-path arities (2 through 12) and failure
  propagation covered by ordinary integration tests using real `seq!(...)` invocations
  (`tests/seq_macro_tests.rs`).
  **Trailing-closure fusion (implemented):** `seq!(a, b, c, |x, y, z| ...)` now fuses into
  `seq3(a, b, c).map3(|x, y, z| ...)` in one expansion, rather than requiring a separate
  `.mapN(...)` call afterward — the originally-discussed design, now built. Implementation:
  collect the parsed `Punctuated<Expr, Comma>` into a `Vec<Expr>`, then `.pop()` the last element
  and pattern-match it against `Expr::Closure(c)` — if it matches, `c` (a `syn::ExprClosure`) is
  the fused closure and the remaining `Vec` is the parser list; if not, push the popped value
  back onto the `Vec` unchanged and treat the whole thing as a plain (non-fused) call, same as
  before. The arity used for `seqN`/`mapN` is computed from the parser-only count (closure already
  removed), so a 3-parser-plus-closure call still picks `seq3`/`map3`, not `seq4`/`map4`. The
  empty-vs-non-empty optional suffix (`.mapN(closure)` or nothing) is built as its own
  `TokenStream2` fragment first (`quote! { .#map_name(#closure) }` or plain `quote! {}` for the
  empty case) and spliced in via `#map` — `quote!{}` is the literal "empty token stream" value,
  letting the conditional logic live outside the final `quote!` block rather than needing
  `quote!`'s repetition syntax to express an if/else. Also switched the parser-list interpolation
  from the earlier `#input` trick (which only worked because `input` was still a `Punctuated`,
  with its own comma-joining `ToTokens` impl) to `#(#exprs),*` real repetition syntax, since
  popping the closure off requires converting to a plain `Vec<Expr>` first, which has no such
  impl. **Deliberately not implemented:** validating that the closure's parameter count
  (`ExprClosure.inputs.len()`) matches the parser count before emitting — a mismatch is just left
  to surface as an ordinary Rust type error from the generated `.mapN(closure)` call (confirmed:
  `seq!(char('a'), char('b'), char('c'), |a, b| ...)` — 3 parsers, 2-param closure — produces a
  clean `E0593: closure is expected to take 3 arguments, but it takes 2 arguments` pointing
  straight at the closure). Writing a custom check here would just duplicate validation the type
  system already does correctly; the macro's own arity check (parser count in `2..=12`) is the
  only validation that's actually the macro's own responsibility, since nothing downstream of the
  macro checks *that*. Tested with the same split as everything else here: unit tests in
  `seq.rs` (`fuses_trailing_closure_into_map_call`, `fuses_trailing_closure_at_min_arity` (2),
  `fuses_trailing_closure_at_max_arity` (12), `rejects_too_few_parsers_with_trailing_closure` —
  confirming the closure itself doesn't count toward the parser-arity floor) and integration
  tests using real `seq!(...)` invocations in `tests/seq_macro_tests.rs`
  (`seq_macro_fuses_trailing_closure`, `seq_macro_fuses_trailing_closure_at_min_arity`,
  `seq_macro_fused_closure_failure_still_propagates`).
  **Swept existing `seqN(...).mapN(closure)` chains to the fused form** where one already existed
  — `src/parser/ext.rs` (`trim_with`), `src/expression/group.rs` (`wrapper`, which was still on
  plain `.map(move |(l, t, r)| ...)` with tuple destructuring — looks like it was missed by the
  earlier `mapN` sweep, picked up here while fusing it directly), `tests/example-grammars/
  tabular.rs`, `tests/example-grammars/uri.rs` (`credentials`), `tests/combinator_tests.rs`
  (×3), `tests/misc_tests.rs` (×4, the `position()` tests). Deliberately did **not** sweep bare
  `seqN(...)` calls with no `.mapN(...)` attached — `seq!` only pays for itself when it's
  collapsing two calls into one; converting a standalone `seq3(a, b, c)` to `seq!(a, b, c)` with
  nothing to fuse is a pure stylistic wash (same length, loses the "this is obviously a plain
  function call" property) with no offsetting benefit. Also deliberately left the numbered choice
  functions' call sites alone everywhere — `choice!` has no fusion counterpart (see "What's Next"), so there
  was no genuine candidate to convert, anywhere in the codebase. **Excluded at the time from the
  sweep: all four `#[grammar]`-based example grammars** (`pascal.rs`/`bibtex.rs`/`json.rs`/
  `math.rs`) — `seq!`/`choice!` didn't work inside a `#[grammar]` module at all yet (see the
  "Fixed: `seq!`/`choice!` now work inside `#[grammar]` modules" entry above for the eventual fix;
  `json.rs`'s `member()` rule was converted first as the real-world validation of that fix, and
  the rest of the sweep across all four grammars (plus `smalltalk/mod.rs`) is now done too — see
  the `=>` migration entry above).
- **`choice!` variadic macro** (`rust-petitparser-macros/src/choice.rs`, function-like
  `#[proc_macro]`, re-exported via `prelude.rs` alongside `seq`/`grammar`) — same shape as `seq!`
  above, except that it takes any number of parsers from 2 up: `choice!(a, b)` expands to
  `ChoiceParser::new(vec![Rc::new(a), Rc::new(b)])`, with full paths for `vec!` and `Rc`.
  `ChoiceParser` itself must be in scope, as the prelude makes it. Wrapping each parser in the macro is
  what lets them have different types. Tested in `rust-petitparser-macros/src/choice.rs`'s
  `#[cfg(test)] mod tests` and `tests/choice_macro_tests.rs`.
  Type-unification gotcha worth flagging to users: Rust requires every alternative passed to
  `choice!` to produce the same `T`, unlike dart's dynamically-typed `toChoiceParser()`.
  We hit this twice during the example-grammar ports, pre-dating `choice!` itself —
  `bibtex.rs`'s `field_string_within_braces` (three alternatives erased to `Parser<()>` via
  `.unit()` since only the consumed span mattered, recovered later via
  `.input_with_message(...)`) and `pascal.rs`'s whole grammar (typed `Parser<()>` everywhere from
  the start, since it's a pure recognizer with no AST, so the 11-way `statement()` choice never
  even hit a type mismatch). Neither case needed actual heterogeneous *values* preserved; if a
  future caller does, the fix is a small sum-type enum with each arm `.map()`-ed into the
  matching variant, not anything `choice!` itself needs to solve.
- **`choice_unit!`** (next to `choice!`, not in dart) — `choice_unit!(a, b)` is
  `choice!((a).unit(), (b).unit())`, for alternatives of any types. `seq!` needs no such form,
  since `seq!(..).unit()` discards the tuple once, at the end. We rejected `choice!(.. => _)`: in
  `seq!`, `=>` maps the whole result, and this would apply to each alternative.
- **Fixed: `seq!`/`choice!` now work inside `#[grammar]` modules.** Root cause (see prior "What's
  Next" entry, now resolved): `ParserCallRewriter`'s `visit_expr_mut` override only matched
  `Expr::Call` nodes; a `seq!(...)`/`choice!(...)` invocation is an opaque `Expr::Macro`/
  `Stmt::Macro` at that point in expansion (macro arguments are raw, unparsed
  `proc_macro2::TokenStream`, not `syn::Expr` nodes), so `VisitMut`'s default traversal had
  nothing typed to recurse into and the rule-call rewrite silently never happened. The actual fix
  turned out to be more general than "handle `Expr::Macro`": `syn`'s generated `VisitMut` trait
  ships a dedicated, deliberately-empty-by-default hook —
  `fn visit_token_stream_mut(&mut self, i: &mut proc_macro2::TokenStream) {}` — that
  `visit_macro_mut`'s default implementation calls unconditionally, and *every* macro-position
  variant's default (`visit_expr_macro_mut`, `visit_stmt_macro_mut`, `visit_item_macro_mut`,
  `visit_pat_macro_mut`, etc. — expression position, statement position, item position, pattern
  position, ...) routes through `visit_macro_mut` to get there. Overriding this **one** method
  handles every macro invocation anywhere in a rule body uniformly, rather than needing a
  separate override per AST position. Implementation
  (`ParserCallRewriter::visit_token_stream_mut`, `rust-petitparser-macros/src/grammar.rs`):
  parse the incoming tokens as `Punctuated<Expr, Token![,]>` (mirroring `seq!`/`choice!`'s own
  input-parsing shape); on success, recursively call `self.visit_expr_mut(&mut each)` on every
  parsed expression (re-entering the existing rewrite logic, so a rule call nested inside a
  trailing closure's body, or inside a macro nested inside another macro's arguments, still gets
  rewritten — confirmed by a dedicated test); on failure (the macro's tokens aren't a
  comma-separated expression list — `println!`'s format-string-plus-args, `matches!`, etc.),
  leave the tokens untouched rather than erroring, so unrelated macros are unaffected. A
  deliberately generic design, not scoped to literally `seq`/`choice` by name, since the same
  "rule calls go opaque inside macro tokens" problem applies to *any* macro a rule body might
  invoke (the original bug-hunt used `println!` as the minimal repro, precisely to confirm it
  wasn't `seq!`/`choice!`-specific).
  Required first converting `grammar_impl` from `proc_macro::TokenStream` to
  `proc_macro2::TokenStream` (mirroring `seq_impl`/`choice_impl`'s existing pattern, with
  `lib.rs`'s `pub fn grammar` entry point doing the `.into()` conversion both ways) — this is
  what makes `grammar_impl` callable from an ordinary `#[test]` (and steppable in a real
  debugger), rather than needing a full `cargo expand` cycle per iteration. Tested in
  `rust-petitparser-macros/src/grammar.rs`'s `#[cfg(test)] mod tests`: a `println!`-wrapped rule
  call (proving genericity), `seq!(...)` as a `.mapN(...)`-chain receiver (genuine `Expr::Macro`
  position, not just statement position), `seq!(...)` with trailing-closure fusion *and* a rule
  call nested inside the closure body (proving the recursion goes all the way down), and
  `choice!(...)`. Validated end-to-end against real macro expansion by converting `json.rs`'s
  `member()` rule from `seq3(...).map3(...)` to `seq!(...)` with fused trailing closure — compiles
  and the JSON test suite still passes unchanged.
- **`seq!` migrated from implicit trailing-closure detection to an explicit `=>` separator** —
  `seq!(parsers... => map_target)`, inspired by `quote_spanned!`'s `span => tokens` convention.
  `=>` **replaces** the old trailing-comma-closure sugar entirely (one mechanism, no silent-
  misdetection risk). Motivation: the old fusion check (`Some(Expr::Closure(c)) => fuse`) was
  purely syntactic and couldn't tell "named function used as the map callback" apart from "a
  parser value referenced by a bare variable" — both are just `Expr::Path` at the syntax level,
  and proc-macros only see syntax, never types. This bit for real: `tests/example-grammars/
  smalltalk/mod.rs`'s `unary_expression()`/`binary_expression()`/`cascade_expression()` originally
  passed `build_message`/`build_cascade` (plain functions, not closure literals) as the trailing
  `seq!` argument, which silently fell through to "just another parser" instead of fusing into
  `.mapN(...)` — surfaced as a `Seq3<...>: Parser<...>` not satisfied error, fixed at the time by
  eta-expanding into literal closures. The `=>` design fixes the underlying ambiguity properly:
  once the separator itself signals "what follows is the map target," there's no need to even
  check whether it's `Expr::Closure` — anything after `=>` goes straight into `.mapN(...)`, since
  `.mapN` already accepts any `Fn`-shaped expression (so the eta-expanded closures could be
  unwound back to plain `build_message`/`build_cascade` again, though that wasn't done since it's
  a cosmetic wash either way).
  - **Shared parse shape, not duplicated**: `rust-petitparser-macros/src/seq_input.rs`'s
    `SeqInput` (`parsers: Punctuated<Expr, Token![,]>`, `target: Option<Expr>`, plus `Parse`/
    `ToTokens` impls) is used by both `seq_impl` (build `seqN(...).mapN(target)`) and
    `#[grammar]`'s `ParserCallRewriter`. The rewriter needed updating too: its
    `visit_token_stream_mut` only tried a plain `Punctuated<Expr, Token![,]>` parse, which now
    *fails* outright on any `=>`-form `seq!` call (the arrow isn't a valid continuation token for
    a comma list) — silently skipping rule-call rewriting inside it. Fixed by falling back to
    `SeqInput` when the plain comma-list parse fails, recursing into rule calls on both the
    parser list and the target.
  - **Real bug caught by testing, not anticipated up front**: `SeqInput::parse` didn't tolerate a
    trailing comma *after* the target (`=> |x, y| { ... },`, common for diff-friendly multi-line
    closures) — left unconsumed input behind for the top-level `parse2` call to reject. Two real
    call sites (`sequence()`, `method()` in `smalltalk/mod.rs`) had exactly this shape. Fixed by
    having `SeqInput::parse` optionally consume one trailing comma after the target.
  - **Migration script** (one-off, not checked into the repo — lived in the scratch directory):
    a `syn`-based tool that finds every old-style fused `seq!(...)` call and swaps just the single
    comma token immediately before the closure for `=>`, leaving every other character untouched.
    Deliberately *not* a full `syn::parse_file` → `prettyplease::unparse` round trip — `syn` drops
    ordinary (non-doc) comments entirely when parsing, since they're stripped before tokenization
    and never enter the AST at all, and this codebase's files are heavily commented. A whole-file
    reparse-and-reprint would have silently deleted every `//` comment. The single-token swap
    avoids this since it never reconstructs anything; it slices the original source text once,
    using `proc-macro2`'s `span-locations` feature to map each token's `LineColumn` back to a byte
    offset. Converted every old-style call across the repo: `src/expression/group.rs`,
    `src/parser/ext.rs`, `smalltalk/mod.rs` (35 sites), `tabular.rs`, `misc_tests.rs`, `uri.rs`,
    `seq_macro_tests.rs`, `combinator_tests.rs`, `bibtex.rs`, `json.rs`.
  - Also fixed along the way, while improving `#[grammar]`'s own diagnostics: `grammar_impl`'s
    `set_calls`/`undefined_decls`/`field_decls` switched from `quote!` to `quote_spanned!(f.sig.
    ident.span() => ...)`, so a type error in a rule's body now points at that rule's own location
    in the source instead of at the `#[grammar]` attribute line (`quote!`'s literal scaffolding
    tokens default to `Span::call_site()`, which during attribute-macro expansion resolves to the
    attribute's own line — even though the interpolated rule-body statements inside already
    carried correct original spans). This had a real side effect: rustc suppresses several lints
    (`dead_code`, `unused_braces` among them) for code it recognizes as macro-generated, and that
    recognition is span-based — attaching a "real" source span un-suppresses them. Two lints came
    back as a result, both fixed: `dead_code` on the generated struct's fields (genuinely true —
    private, non-`start` rule fields are written once via `Self { field_name, ... }` but never
    read back through `self.field`, since inter-rule references resolve through `new()`'s local
    variables instead; fixed via `#[allow(dead_code)]` on the generated struct), and
    `unused_braces` on `set_calls`'s `{ #(#stmts)* }` block (redundant whenever a rule body is a
    single expression, but the braces are still structurally required for multi-statement bodies;
    fixed via `#[allow(unused_braces)]` on the generated `fn new()`).
  - Full workspace (build/test/clippy/fmt) green as of this writing.
- **`Context` gained a `text: Rc<String>` field, threaded everywhere alongside `buffer:
  Rc<[char]>`** (`src/core/context.rs`) — groundwork for porting dart's regex-backed
  `PatternParser` next (see "What's Next"): the `regex` crate operates on UTF-8 byte offsets
  over a `&str`/`String`, and rebuilding that from `buffer: Rc<[char]>` on every match attempt
  would be an O(n) tax on the hot path, so `text` is built once and cloned (cheap `Rc` bump)
  everywhere a `Context` already gets cloned. Added `Context::new(input: &str, position: usize)
  -> Self` as the one place that actually builds both fields from scratch — used pervasively by
  tests as a replacement for ad hoc buffer-building helpers.
  - **`Context`'s fields are private** (2026-12-19). Read them with `HasContext`'s `text()`,
    `buffer()` and `position()`; the first two return `&Rc<..>`, so reading a character doesn't
    clone an `Rc`. `Context::new` always panics on a position past the end (counted in chars; the
    end itself is valid). `with_position`, `success_with_position` and `failure_with_position` only
    `debug_assert!` it, since they run on the hot path. So a position that can pass the end must be
    a plain `usize`, as in `MatchesIterator::start`, and not a `Context`.
  - **`fast_parse_on`'s signature changed from `(buffer: Rc<[char]>, position: usize) ->
    Option<usize>` to `(context: &Context) -> Option<usize>`** — once `Context` had a second
    field, the old loose-parameter signature would have needed a third parameter bolted on (and
    would again for any future field); taking `&Context` directly means new fields are available
    to every override for free. Touched all ~21 files that override it, plus the `Rc<P>` blanket
    impl (`core/parser.rs`) and `#[grammar]`'s generated `impl Parser<T>` block
    (`rust-petitparser-macros/src/grammar.rs`) — the latter was the one place a stale hand-written
    `quote!` template could have silently kept the old signature, but it had already been kept in
    sync. Confirmed by the user mid-refactor to be a real ergonomics win (not just mechanical
    churn) — see [[feedback_context_unification]] in project memory.
  - **`Token<T>` switched from `{ value, buffer: Rc<[char]>, start: usize, end: usize }` to
    `{ value, context: Context, end: usize }`** (`src/core/token.rs`) — `context.position()`
    subsumes the old `start` field (a new `Token::start()` accessor reads it back),
    `context.buffer()`/`context.text()` ride along for free instead of `Token` needing its own
    separate `text` field. `end: usize` stays a sibling field since `Context` only models one
    position, not a range.
  - **`all_matches` now takes a full `Context` directly** (not `buffer: Rc<[char]>, start:
    usize`). By contrast, `accept`/`accept_at` deliberately **kept** taking `&str` (plus
    `start: usize` for `accept_at`) and build a fresh `Context` internally — they're public,
    one-shot leaf entry points (mirroring `parse(&str)` and dart's own API), so exposing the
    internal `Context` type on their public signature would have been a regression, not a
    parallel improvement.
  - One real test bug found while fixing up call sites for the new signatures:
    `tests/action_tests.rs`'s `token_test` built its expected `Token` from `success.context` (the
    *end* context, position 3) instead of the starting context — `TokenParser`'s actual
    implementation correctly uses the start context for `Token.context` with `end` held
    separately, so the test's own expected value was wrong, not the implementation.
  - `regex = "1.12.4"` was added to `Cargo.toml` in anticipation of the `PatternParser` port (see
    below) and is now actually used by `src/parser/regex.rs`.
- **Ported dart's regex-backed `PatternParser`** (`lib/src/parser/predicate/pattern.dart`) as
  `src/parser/regex.rs` — scoped to `regex::Regex` specifically rather than dart's fully generic
  `Pattern` (String or RegExp); a literal-string pattern is better served by this codebase's
  existing `string()`. `regex(pattern: &str) -> RegexParser` is the bare constructor (named
  `regex`, not `pattern`, since `pattern()` was already taken by the char-class primitive);
  `RegexParser { regex: Regex, message: String }`'s fields are public, so a pre-compiled
  `regex::Regex` can also be passed directly (mirrors dart's "pass a compiled pattern instance"
  constructor, avoiding per-parse recompilation). Result type `RegexMatch { text: String, start:
  usize, end: usize, groups: Vec<Option<String>> }` mirrors dart's `Match` (`isPatternMatch` in
  dart's test matchers: `.group(0)`/`.start`/`.end`/`.group(1+i)` for captures) — `start`/`end`
  are **char-indexed** (not byte-indexed), matching this codebase's existing convention. `groups`
  is `Vec<Option<String>>`, not `Vec<String>`, because a capture group can either not participate
  in a match at all (`None`, e.g. `(x)?` against input with no `x`) or participate but match the
  empty string (`Some(String::new())`, e.g. `(x*)`) — these are observably different and dart's
  nullable `match.group(i)` makes the same distinction; both cases get dedicated tests
  (`regex_non_participating_optional_group_is_none`/`regex_optional_group_matching_empty_string_is_some_empty`
  in `tests/character_tests.rs`). The `ignoreCase`/`unicode` flags dart's `RegExp` constructor
  exposes aren't handled specially by `RegexParser` itself — same as dart, where they live on the
  `RegExp`/`Pattern` object passed in, not on `PatternParser` — and Rust's `char` being a full
  Unicode scalar value already sidesteps the UTF-16-surrogate-pair concern dart's `unicode:` flag
  exists for.
  - **Anchoring**: `regex`'s `find_at`/`captures_at` find the next match *at or after* a byte
    offset, not *exactly at* it (unlike dart's `Pattern.matchAsPrefix`, which is truly anchored).
    Both `parse_on` and `fast_parse_on` check `match.start() == byte_pos` after the call; a match
    starting later is a parse failure even though `find_at` "found something."
  - **Byte/char offset translation, and a real bug caught only by a dedicated Unicode test**: the
    `regex` crate operates on UTF-8 byte offsets; this codebase indexes by char throughout. A
    `byte_pos(context)` helper (`context.text().char_indices().nth(context.position()).map(|(b,
    _)| b).unwrap_or(context.text().len())`) converts the incoming char position to the byte offset
    `find_at`/`captures_at` need — the `.unwrap_or(text.len())` matters because `char_indices()`
    has no entry for "one past the last char," which is otherwise a legitimate position to search
    from (e.g. a pattern that can match empty). The first draft used this same `byte_pos` value
    directly as `RegexMatch.start`/`.end` and as the resulting `Context`'s new position — silently
    correct for pure-ASCII input (where byte and char offsets coincide) but wrong for anything
    else: parsing `"日12"` (3 chars) starting at char position 1 produced `RegexMatch { start: 3,
    end: 5 }` and a resulting position of 5 — past the end of a 3-char buffer, which would panic
    on the next parse step. None of dart's own `PatternParser` tests catch this class of bug at
    all (dart strings have no byte/char distinction to get wrong), so it needed a dedicated,
    port-specific regression test with a non-ASCII prefix
    (`regex_start_and_end_are_char_indexed_not_byte_indexed`/
    `regex_fast_parse_on_position_is_char_indexed_not_byte_indexed` in `tests/character_tests.rs`)
    to catch at all. Fixed by keeping `byte_pos` scoped to indexing into `context.text()`/calling
    `find_at`/`captures_at`, while `RegexMatch.start`/the new `Context` position are computed from
    `context.position()` (the original char position) and the matched text's `.chars().count()`,
    never from `byte_pos` directly. Only the overall match's start/end positions need this
    translation — capture-group *text* itself (`m.as_str().to_string()`) needs none.
  - **`groups` excludes the full match (group 0)**, via `captures.iter().skip(1)` — the `regex`
    crate's `Captures::iter()` includes group 0 first, but dart's `groups` (per `isPatternMatch`'s
    `List.generate(match.groupCount, (g) => match.group(1 + g))`) deliberately excludes it, and
    `RegexMatch.text` already covers the same information. An early draft kept group 0 in and
    compensated for the mismatch in the test helper instead (prepending the expected full-match
    text into the expected `groups` vector) — passed against the draft implementation, but wasn't
    actually dart parity. Fixed by skipping group 0 in the real implementation and simplifying the
    test helper back down once the real fix landed.
  - **`fast_parse_on` uses `find_at`, not `captures_at`** — `parse_on` needs `captures_at` to
    extract capture-group text, but `fast_parse_on` only needs the overall match's bounds, so the
    cheaper `find_at` (no capture-group span bookkeeping) avoids paying for work the fast path
    doesn't use, the same "fast path skips slow-path-only work" principle already established for
    `Map`/`Constant`/`Token` (see the `fast_parse_on` side-effect-gap fix elsewhere in this doc).
  - Tested in `tests/character_tests.rs`'s `regex` section: `regex_test`/`regex_groups` port
    dart's `parser_predicate_test.dart` 'regexp'/'regexp groups' groups verbatim (dart's 'string'
    sub-test, a literal-string `Pattern`, isn't ported — out of scope per the `string()` note
    above); plus the `None`-vs-`Some("")` group tests, the two Unicode position-correctness
    regression tests, and `regex_bare_constructor_builds_default_message` (the `regex(&str)`
    constructor itself wasn't exercised by the dart-ported tests, which all construct
    `RegexParser` directly with a custom message).

- **`transform` and the debug tools** (2026-12-21; the plan, design notes and dart differences are
  in [debug-tools.md](debug-tools.md)). Every parser has a required `Parser::rebuild(self: Rc<Self>,
  r: &mut Rebuilder) -> Rc<dyn Parser<T>>`: leaves return `self`, combinators return a new instance
  built from `r.transformed(&child)` for each child. `transform(root, handler)`
  (`src/reflection/transform.rs`, dart's `transformParser`) copies a graph bottom-up; the handler
  sees each original node once, as an `Rc<dyn ParserNode>`, and answers `Action::Keep`,
  `Action::Replace(..)` or `Action::Hook(Rc<dyn Hook>)`. Shared nodes stay shared (a memo keyed by
  the original's address), cycles end at settables (`transformed_settable` makes the new settable
  before rebuilding its body), and the result, a `Transformed<T>`, keeps the new settables alive in
  `owners`, since the new graph reaches most of them only through `Weak`s. `Parser<T>` requires
  `T: Debug` so that a hook can print any value (see "Every value type is `Debug`").
  The five tools (`src/debug/`), each with a `_with(root, output, predicate)` form and a default
  that prints and skips settables: `trace` (each call and its result, indented), `progress` (a `*`
  bar per call, showing backtracking), `profile` (calls, successes, failures and time per node,
  after each parse), `backtrack` (nodes called more than once at a position, per parse) and
  `diagnose` (the farthest failures with their stacks, when a parse fails). A `HookedParser` is an
  extra node of kind `Hooked`, so lint the original, not a traced copy.
  `seq3(.., p.clone(), ..)` and `choice!(.., p.clone(), ..)` wrap each clone of an
  `Rc<dyn Parser<T>>` in a new `Rc`, but a wrapper has its parser's identity (2026-12-22), so `p`
  is one node to the analyzer, `transform` copies and hooks it once, and `backtrack` sees it called
  again. The analyzer keeps the first `Rc` it meets for each node, which may be a wrapper, so
  compare its results with `identity()`, not `Rc::ptr_eq`.


## Test parity with dart and small decisions

- Port remaining dart-petitparser tests toward parity (scope A = features we already have).
  Done so far: character/predicate gap-fills, `string_ignore_case`, `context_tests.rs`;
  `lazy > repeat` block in `repeater_tests.rs` (remaining `repeat_lazy` cases, unbounded
  `repeat_lazy`, and the `star_lazy`/`plus_lazy` non-consuming-delegate panic tests, with a
  shared `panic_message` helper); newline + `position()` tests (`misc_tests.rs` — writing the
  bare-`\r` case here surfaced and fixed a real `NewlineParser::parse_on` panic: it indexed
  `buffer[position + 1]` to check for `\r\n` without first checking that index was in bounds,
  so a trailing `\r` with nothing after it crashed instead of matching as a lone `\r`); combinator
  choice failure-joiner matrix (select-first/select-last/farthest/farthest-joined, positions
  hand-verified against dart's matrix — message *text* follows our own "expected X, but
  found/reached Y" convention, not dart's "X expected" suffix style), `seq3` per-position
  failures, `settable` passthrough, `skip` none/before-only/after-only, `.neg()`
  (`combinator_tests.rs`); richer `map`/`.input()` (nested composition)/`trim_with`
  (custom-delimiter)/a full `Token` accessor matrix (value/buffer/start/end/length/line/column/
  input across mixed `\n`/`\r`/`\r\n` line endings) (`action_tests.rs`); possessive
  `rep` unbounded (100k-element stress test) and the full `greedy > star/plus/repeat/repeat
  unbounded/infinite loop` group (`repeater_tests.rs`) — this is what surfaced the two
  `GreedyRepeatingParser` bugs described above; representative sequence subset beyond `seq3`
  (extended `seq4_test` with all 4 failure positions, added what is now `seq12_test` to confirm the pattern
  holds at the macro-generated max arity too) (`combinator_tests.rs`).
  **Scope A is now fully ported** — nothing left in the "remaining portable-now" bucket.

- **Fixed: `fast_parse_on` side-effect gap.** `fast_parse_on`'s contract is "compute the resulting
  position only, no value needed" — `InputParser` already honored this. `MapParser`,
  `ConstantParser`, and `TokenParser` did not override it at all, falling back to the default blanket impl (which
  calls `parse_on` and discards the position) — meaning their closures/cloning/`Token`-building
  *did* run on the fast path, contrary to what "position-only" implies. Checked dart's actual
  source (`lib/src/parser/action/{map,where,token}.dart`) before fixing, to confirm which ones
  are *supposed* to skip: dart's `MapParser.fastParseOn` delegates straight through when
  `!hasSideEffects` (its default), and `TokenParser.fastParseOn` always delegates straight
  through — confirming both were genuine gaps here, not deliberate design. Fixed by adding
  `fast_parse_on` overrides to `map.rs`/`constant.rs`/`token.rs` that delegate directly to
  `self.delegate.fast_parse_on(...)`, skipping the closure/clone/`Token::new` entirely. Verified
  with closure-call-counting tests (`action_tests.rs`: `map_fast_parse_on_skips_the_mapping_
  function`, `constant_fast_parse_on_skips_cloning_the_replacement_value`,
  `token_fast_parse_on_skips_building_the_token_and_inner_side_effects` — the last one chains
  `digit().map(...).token()` to prove the skip composes through both layers).
  **`OnlyIfParser` deliberately left unchanged** — confirmed dart's `WhereParser`
  (= our `only_if`) *also* doesn't override `fastParseOn`, because it can't: the predicate's
  result determines success/failure, so the value must be computed to know the outcome.
  `FlatMapParser` has no dart equivalent. Its second parser is *chosen by* the first value, so its
  `fast_parse_on` (since 2026-12-22) still builds the first value with `parse_on`, but finds only
  the second parser's position (`flat_map_fast_parse_on_skips_the_second_value`).
- **Deliberately NOT ported:** dart's `cast` / `castList` parsers. Rust has no easy runtime
  cast, and the idiomatic equivalent is for callers to `impl From<T>` and use `.map(Into::into)`
  / `.into()`. Don't add these even for test parity.
- **Trailing-closure fusion for `choice!`** — `seq!` got this (see "What's Implemented"); `choice!`
  deliberately didn't, and still hasn't. A choice already produces a single `T` (not a tuple), so
  there's no destructuring-tuple-in-a-closure problem for it to solve the way `seq!` had — if
  `choice!` ever gets a fused form, the motivating case would have to be something else entirely,
  not a port of `seq!`'s reasoning.
