# rust-petitparser

A Rust port of PetitParser (originally Dart/Java).

## Reference Checkout
The dart-petitparser reference clone at `/home/toddobryan/code/dart/dart-petitparser` is pinned
to tag `v7.3.0` (detached HEAD at `3cc71f7`, moved from `v7.0.2` on 2026-12-19) — use this as the
ground truth for parity checks rather than `origin/main`. The port below finished on 2026-12-22,
except for streaming, which Todd dropped ([docs/porting-7.3.0.md](docs/porting-7.3.0.md), "Not in this plan"); read the older code
with `git show v7.0.2:<path>`.

When we adopted `v7.0.2`, we diffed it against our previous reference point (`807dece`, 7 commits
past `v7.0.1`): almost entirely doc-comment-only changes, except one new
combinator — `.constant(value)` (`lib/src/parser/action/constant.dart`) — which we already had
under the name `.to(value)`, with the identical shape (clone on the slow path, position-only skip
on the fast path); renamed ours to `.constant(value)` (`src/parser/action/constant.rs`,
`ConstantParser`) to match dart exactly. Surfaced one real naming collision while doing the
rename: Pascal's own grammar has a rule named `constant`, and since `PascalGrammar` implements
`Parser<T>` (so it picks up the blanket `ParserExt<T>` impl too), Rust's method resolution tries
the value-receiver trait method (`ParserExt::constant<V>(self, value: V)`) before the `&self`-
receiver inherent accessor the `#[grammar]` macro generates — same root cause, same fix, as the
pre-existing `type` → `pascal_type` rename (a Rust keyword collision, not a trait collision, but
the resolution mechanics that make renaming necessary are the same). Fixed by renaming the rule
to `pascal_constant` (now in `tests/example-grammars/pascal/parser.rs`), mirroring `pascal_type`.

The companion clone `/home/toddobryan/code/dart/dart-petitparser-examples` is on a local branch
`latest` at `2b96e69`, the `v7.3.0` tag (moved there from `ca5b73a` on 2026-12-22), which needs
`petitparser ^7.3.0` and Dart 3.14 (3.14.3 is installed here since 2026-12-16). Every example
is ported from `v7.3.0`; the ones first ported from `ca5b73a` were redone by 2026-12-23, and
[docs/examples.md](docs/examples.md) says what changed. Read the older code with
`git show ca5b73a:<path>`.


## Porting, plans and docs
[PORTING.md](PORTING.md) is the working plan: "Where we left off" says what comes next, and its open
boxes are the work in progress. Read it at the start of a session and tick items there. The rest
lives in `docs/`, to read only when a task needs it:

| When you're working on | Read |
|---|---|
| a feature that exists already, or why it's built the way it is | [docs/features.md](docs/features.md) |
| an example grammar (`tests/example-grammars/`), or porting a new one | [docs/examples.md](docs/examples.md) |
| the analyzer, the lints, `NodeKind` or equality | [docs/linter.md](docs/linter.md) |
| `transform`, `rebuild` or the debug tools | [docs/debug-tools.md](docs/debug-tools.md) |
| `FnWithText`/`func!`, settable `Debug`, strong settable cycles | [docs/ideas.md](docs/ideas.md) |
| the cost of `Rc<dyn Parser>` storage, or the design it replaced | [docs/design.md](docs/design.md) |
| an upstream 7.0.2 → 7.3.0 item, our own bugs found then, "Not in this plan" | [docs/porting-7.3.0.md](docs/porting-7.3.0.md) |

The 7.0.2 → 7.3.0 port (2026-12-16 to 2026-12-22) and the debug tools (2026-12-21) are finished;
their checklists are in `docs/` for reference. When you finish something, put its lasting notes in
the matching `docs/` file, not here: this file is loaded into every session, so keep it to what
every session needs.

## User Preferences
- Provide hints and structural guidance, not full code — let the user implement with guidance
- Give type signatures, key gotchas, and design rationale
- When suggesting a change to existing code, cite the file and line (`path/to/file.rs:NN` or
  `:NN-MM`), so Todd can jump to it from the editor
- Standing permission to edit anything under `.claude/` (settings, hooks, commands) without
  asking first; still confirm anything destructive
- Todd works from more than one computer, and Claude's memory stays on one machine. Keep
  decisions and project state in this file, PORTING.md and `docs/`. To hand off unfinished work, push it
  on a `wip/<topic>` branch and keep `main` green. "Where we left off" at the top of PORTING.md says
  what comes next; read it first and replace it at the end of a session
- Commit to `main` once Todd approves the change, but push only when Todd asks

## Workspace Layout
The repo root **is** the `rust-petitparser` library package, and it also owns a Cargo workspace
(root `Cargo.toml` has both `[package]` and `[workspace]`). The only other member:
- `rust-petitparser-macros/` — proc-macro crate exposing `#[grammar]` (see proc macro section),
  pulled in via `rust-petitparser-macros = { path = "rust-petitparser-macros" }`

The root package is an implicit workspace member, so `[workspace].members` lists only the macros
crate. Single `Cargo.lock` at the root.

`src/lib.rs` keeps `core`/`matcher`/`parser` as `pub(crate)`; the only public surface is
`pub mod prelude` plus a re-export of `grammar`. Downstream code (and the example grammars) does
`use rust_petitparser::prelude::*;` — the prelude re-exports the `Parser` trait, `ParserNode`,
`ParserExt`, `Context`/`Success`/`Failure`/`ParseResult`, `Token`, all parser constructors, the
`assert_success!`/`assert_failure!` macros, and `grammar`.

## Module Structure
```
src/
  prelude.rs    - public re-export surface (see Workspace Layout)
  indent.rs     - Indent: same and during, for indentation-based grammars (dart's lib/indent.dart)
  core/
    context.rs    - Context, Success, Failure, ParseResult
    location.rs   - TextLocation (1-based line and column), location_at
    node.rs       - ParserNode, the supertrait of Parser<T> (see "Storage model" section), NodeKind (what a
                    parser is, for the linter and equality), NodeShape (how it runs its children),
                    CustomNodeKind, FnKey, KeyedFn
    parser.rs     - Parser<T> trait
    result.rs     - ParseResult type alias
    token.rs      - Token<T>
    test_helpers.rs
  parser/
    character.rs  - CharParser, PredicateCharParser, any(), char(), letter(), digit(), one_of(), etc.
    combinator/
      choice.rs     - ChoiceParser<T> { choices: Vec<Rc<dyn Parser<T>>>, joiner } (built by choice!)
      sequence.rs   - Seq2-12 via impl_seqs! macro (generic over value types T1..Tn only), and
                      SequenceParser<T> (a runtime Vec of parsers, returns Vec<T>)
      settable.rs   - SettableParser<T> / SettableParserRef<T> for recursive grammars
      lookahead.rs  - AndParser<T>, NotParser<T>
      optional.rs   - OptionalParser<T> (opt), OptionalWithParser<T> (opt_with)
      skip.rs       - SkipParser<Aft, Bef, T> (open, content, close → content)
    action/
      map.rs      - MapParser<T, F> (delegate: Rc<dyn Parser<T>>)
      token.rs    - TokenParser<T>
      input.rs    - InputParser (flatten matched chars to String)
      only_if.rs  - OnlyIfParser (predicate gate on success value)
      flat_map.rs - FlatMapParser (monadic bind: value → next parser)
      constant.rs - ConstantParser<T,V> (.constant(value) — replace matched value with a clone, V: Clone)
      unit.rs     - UnitParser<T> (.unit() — discard the value, return ())
      trim.rs     - TrimmingParser<T,Bef,Aft> (trim/trim_with: repeat each trimmer zero or more times)
    repeater/
      possessive.rs  - PossessiveRepeatingParser<T> { min, max }
      separated.rs   - SeparatedRepeatingParser (rep_sep/star_sep/plus_sep)
      lazy.rs        - LazyRepeatingParser<T, L> { delegate, limit, min, max }
      greedy.rs      - GreedyRepeatingParser<T, L> { delegate, limit, min, max }
    predicate.rs  - PredicateParser (fixed-length predicate over the input)
    string.rs     - StringParser, string(&str), string_ignore_case(&str)
    regex.rs      - RegexParser, RegexMatch, regex(&str)
    ext.rs        - ParserExt<T> extension trait: map, flat_map, rep, times, star, plus, opt,
                    token, trim, input, input_with_message, only_if, only_if_with_message,
                    only_if_with_factory, all_matches, and, not, labeled, skip,
                    skip_left, skip_right, end, constant, unit, then,
                    rep_sep, star_sep, plus_sep,
                    rep_lazy, star_lazy, plus_lazy
    misc/
      newline.rs
      end.rs      - EndOfInputParser, eof(), eof_with_message()
      epsilon.rs  - EpsilonParser, epsilon(), epsilon_with(T)
      success.rs  - SuccessParser, success(T)
      failure.rs  - FailureParser, failure(), failure_with_message(String)
      label.rs    - LabeledParser, .labeled(label) via ParserExt
      position.rs - PositionParser, position()
  matcher/
    matches.rs    - MatchesIterator<T,P>, MatchesIterable<T,P> (IntoIterator)
  debug/
    hook.rs       - Hook trait, Outcome, HookedParser<T> (what Action::Hook wraps a node in)
    trace.rs      - trace, trace_with, TraceEvent (see docs/debug-tools.md)
    progress.rs   - progress, progress_with, ProgressFrame
    profile.rs    - profile, profile_with, ProfileFrame (counts and times each node; reports after each parse)
    backtrack.rs  - backtrack, backtrack_with, BacktrackFrame (nodes called more than once at a position)
    diagnose.rs   - diagnose, diagnose_with, DiagnosticFrame (the farthest failures, with their stacks)

rust-petitparser-macros/src/
  lib.rs        - #[grammar] proc-macro attribute

benches/
  parse_grammars.rs - criterion parse/build benchmarks over the Dart + Smalltalk grammars
```

## Storage model: `Rc<dyn Parser<T>>` everywhere + `ParserNode` (current design)
The combinator core was redesigned (landed on `main`, commits `363633f`/`6d73303`; an abandoned
alternative was evaluated and discarded, see below). Two intertwined changes:

**1. `Parser<T>` storage is `Rc<dyn Parser<T>>`, not a monomorphized generic.** Every combinator
that holds a sub-parser stores it as `Rc<dyn Parser<T>>` (dynamic dispatch) rather than a bare
generic `P: Parser<T>` (static dispatch). Consequences:
- The trait gained two supertraits: `pub trait Parser<T: Debug + 'static>: Debug + ParserNode + 'static`.
  The `'static` (on both `T` and `Self`) is what lets `ParserExt` methods do `Rc::new(self)` →
  `Rc<dyn Parser<T>>` *without* restating `Self: 'static` on every method — satisfying `Parser<T>`
  already implies it. `ParserNode` is the reflection hook (see below).
- Combinator structs dropped their parser-type generic: `MapParser<T, P, F>` → `MapParser<T, F>`,
  `ConstantParser<T, P, V>` → `ConstantParser<T, V>`, `LabeledParser<P, T>` → `LabeledParser<T>`,
  `SkipParser<A, Aft, B, Bef, P, T>` → `SkipParser<Aft, Bef, T>`, `PossessiveRepeatingParser<P>` →
  `<T>`, etc. The `Seq2-12` macro is generic over the value types (`Seq3<T1, T2, T3>`) and
  `ChoiceParser` over the single shared `T`; both got manual `Clone` impls (cheap `Rc::clone`,
  bound-free) instead of `#[derive(Clone)]` (which would spuriously require `T: Clone`). `FlatMapParser`
  keeps its `P2` generic — that parser is produced on the fly by the closure, not stored.
  `ContinuationParser`/`SettableParser`/`expression/*` already stored `Rc<dyn Parser>` and were
  unchanged. Leaf parsers (char/regex/predicate/position/success/epsilon/newline/eof/failure/
  `CharacterRepeatingParser`) hold no delegate and were unchanged structurally.
- `ParserExt` methods wrap `self` (and any passed-in delegate like `before`/`sep`/`limit`) in
  `Rc::new(..)`. `impl Trait` arguments already imply `'static` via the `Parser` supertrait, so no
  extra bounds were needed there.

The measured cost of this, and the alternative we abandoned, are in [docs/design.md](docs/design.md).

**2. `ParserNode` — required reflection supertrait (linter groundwork).**
`ParserNode` requires `kind()` (what the parser is) and `shape()` (how it runs its children), and it's
a *required* supertrait of `Parser<T>` (no opt-out). It is deliberately **not** generic over
the value type: a parser's children may each produce a different `T`, so a tree-walker needs one
non-generic `dyn` handle to recurse through — this trait *cannot* be folded into `Parser<T>` and
cannot be eliminated, only made mandatory (which is what gives universal linter support).
- `shape()` returns a `NodeShape`: `Leaf { nullable }`, `Child`, `Seq`, `Choice`, `Repeat` (with an
  optional separator), `PositiveLookahead` or `NegativeLookahead`. Each stored delegate goes in a
  `NodeShape::Child(self.delegate.clone())`,
  where `Rc<dyn Parser<Ti>>` is upcast to `Rc<dyn ParserNode>` by **trait upcasting** (stable Rust
  1.86+). **Never use `self.delegate.shape()`** for a delegate: it type-checks, but it describes what's
  inside the delegate and drops the delegate from the graph. Forward `shape()` only where the parser
  stands in for another, as `Rc`, `ExpressionParser` and `Transformed` do.
- `children()` is a provided method, the parsers in the shape from left to right, a `Repeat`'s body
  before its separator. Don't override it. The lints and `parsers_equal` rely on the positions
  (`SkipParser` → before/delegate/after; repeaters → delegate, then limit or separator).
- `SettableParser`/`SettableParserRef` are a `Child` of their current delegate; the `#[grammar]` macro
  emits a `shape()` for the generated grammar struct (a `Child` of the start rule — a linter walks
  transitively from there). Exported from the prelude.
- **A real linter walk must dedupe by `ParserNode::identity()`** — recursive grammars are cyclic
  via `SettableParserRef`, so naive recursion loops forever. `tests/parser_node_tests.rs` only
  deep-walks *acyclic* parsers for this reason. `identity()` is a parser's address, except that an
  `Rc` forwards it to the parser inside (since 2026-12-22), so the wrapper `seq2`/`choice!` put
  around each argument is the same node as what it wraps. Don't use `Rc::as_ptr` or `Rc::ptr_eq`
  for nodes: they tell a wrapper apart from its parser. Only a parser that passes both `kind()` and
  `shape()` through may override `identity()`.
- **Custom `Parser` authors must impl `ParserNode`** (the one obligation the supertrait imposes).
  The only hand-written custom parser in the examples, `TabularDefinition` (`tabular.rs`), has a
  manual impl whose shape nests its four config sub-parsers in `Repeat`s — the template to follow.
- **They must also impl `Parser::rebuild`** (since 2026-12-21, for `transform`; see
  [docs/debug-tools.md](docs/debug-tools.md)). It has no default: a leaf returns `self`, and anything with
  children returns a new instance built from `r.transformed(&child)` for each child.
  `TabularDefinition::rebuild` is the template.
- The analyzer (`src/reflection/`) computes its nullable parsers and its first, cycle and follow sets
  from `shape()` alone, and the linter rules in `linter_rules.rs` (`ALL_LINTER_RULES`) use those and
  `kind()`; see [docs/linter.md](docs/linter.md).

## Key Design Decisions
- `Parser<T>` is generic over `T` (not an associated type), and carries supertraits:
  `pub trait Parser<T: Debug + 'static>: Debug + ParserNode + 'static` (see "Storage model" above
  for the `'static`/`ParserNode` rationale, and "Every value type is `Debug`" below). A struct needs `PhantomData<T>` only when none of
  its fields use `T`, such as the result type of `FlatMapParser`; an `Rc<dyn Parser<T>>` field uses it.
- `ParserExt<T>: Parser<T> + Sized where T: Debug + 'static` extension trait provides method syntax.
  Blanket impl covers all parsers. Its `where` clause isn't redundant: a bound on a trait's type
  parameter isn't implied the way a supertrait is, so `ParserExt` has to state it for `Parser<T>`
  to be well formed, and so does every generic item that names `Parser<T>`.
- `accept(input: &str)`/`accept_at(input: &str, start)` take `&str` and build the `Rc<[char]>` buffer
  internally, matching both dart's actual signature and this crate's own `Parser::parse(&str)`
  convenience wrapper — these are one-shot leaf calls, never invoked elsewhere in the codebase with a
  pre-existing buffer, so there's no reuse to preserve. `all_matches` takes
  a `Context` instead, so it can search a buffer the caller already holds, from any position.
- Blanket `impl<T: 'static, P: Parser<T> + ?Sized> Parser<T> for Rc<P>` (in `core/parser.rs`) — lets `Rc<P>` and `Rc<dyn Parser<T>>` be used as parsers (delegates `parse_on`/`fast_parse_on`). Needed to share a sub-parser across multiple combinators via `Rc::new(..).clone()` (leaf parsers aren't generally `Clone`; combinators are now `Rc`-backed). `Rc<P>` is `Sized`, so it auto-gets `ParserExt` too. A parallel blanket `impl<P: ParserNode + ?Sized> ParserNode for Rc<P>` delegates `shape()`, `kind()` and `identity()`.
- `ChoiceParser::parse_on` keeps the failures so far in an `Option<Failure>` (avoids needing to separate "first" from "rest").
- `impl_seq!` macro uses `?` operator with sequential context threading. `impl_seqs!` calls it once
  per size, from a list that names only each size's new part, `Seq4 seq4 (P4, T4, p4)`, carrying
  the earlier parts along; `macro_rules!` can't compute `n + 1` or build `Seq4` from `4`. The
  next entry in the list is what each size's `then()` returns.
- `MatchesIterable` implements `IntoIterator` → `MatchesIterator`; supports `overlapping` flag.
- Repeaters guard against infinite loops by **panicking**, not breaking, when the delegate succeeds
  without consuming input, as dart asserts. Possessive (`star`/`plus`/`rep`), greedy and lazy
  repeaters and `trim_with`'s trimmers all use dart's exact wording, `"{:?} must always consume"`
  (the delegate's `Debug`), on both `parse_on` and `fast_parse_on`. So `p.star().star()`
  panics rather than stopping. **The separated repeaters (`star_sep`/`star_with_sep` etc.) use
  dart's own different wording, `"{:?} and {:?} must consume"`** (element, then separator), and
  panic only when an element *and* the separator before it both succeed without consuming;
  either one consuming is enough. Any new check should copy dart's wording for that parser.
- `PredicateParser.length` is in **chars** (`.chars().count()`), not bytes — required for Unicode/emoji correctness.
- **Unicode is the only mode; there is no ASCII option** (decided 2026-12-17). Input is UTF-8 and
  the buffer is `Rc<[char]>`, so ASCII needs nothing special: an ASCII grammar works on ASCII input
  as-is. The choice only matters in two places:
  - **Character classes** are Unicode (`letter`/`word`/`lowercase`/`uppercase`/`whitespace` use
    `is_alphabetic()` etc.), already a deliberate departure from dart's ASCII `letter()`/`word()`.
    **Exception: `digit()` stays ASCII** (`is_digit(radix)`), because grammars call
    `c.to_digit(10).unwrap()` on its matches, which would panic on e.g. Arabic-Indic `٣`.
  - **Case-insensitive matching folds Unicode case**, where dart folds ASCII only
    (`equalsIgnoreAsciiCase`). Compare one char at a time with a shared helper
    (`a == b || a.to_lowercase().eq(b.to_lowercase())`), never by lowercasing a whole string:
    `"İ"` lowercases to 2 chars, so string-level lowercasing changes lengths and breaks matching
    (the `string_ignore_case("İ")` bug). Accepted limitations: look-alikes match (Kelvin sign
    `K` U+212A matches `k`, Ohm sign `Ω` matches `ω`), and case pairs of different lengths don't
    (`"straße"` vs `"STRASSE"`; full case folding would need variable-length matches).
    **`pattern_ci` and `range_ci` ranges use a different rule** (`range_contains_ci`): a range can't be
    lowercased, so the *input* char alone is folded, to itself or its lowercase or uppercase when
    those are single chars, and each is checked against the range. So `char_ci(x)` and
    `pattern_ci("x")` can disagree: `char_ci('Σ')` rejects final sigma `ς` (`Σ` lowercases to `σ`)
    while `pattern_ci("Σ")` accepts it (`ς` uppercases to `Σ`); Kelvin `K` and titlecase `ǅ` go
    the other way. Accepted (decided 2026-12-18) and pinned by
    `char_ci_and_pattern_ci_disagree_on_final_sigma`; making `chars_eq_ignore_case` use the range
    rule would make `string_ignore_case` asymmetric instead. If a
    benchmark ever shows the lookup cost, add an ASCII fast path inside the helper
    (`eq_ignore_ascii_case` when both chars are ASCII), not an ASCII mode. Tests ported from dart
    are all ASCII and can't catch a regression to ASCII-only folding, so keep our own non-ASCII
    tests (e.g. `string_ignore_case_folds_non_ascii`).
- `AndParser` returns `Parser<T>` — preserves the matched value but resets position to original (lookahead).
- `NotParser` returns `Parser<Failure>` — inner failure becomes the success value. Default message:
  dart's `"success not expected"`.
- `SettableParser` uses `Rc<RefCell<Rc<dyn Parser<T>>>>` — the "owner" (strong Rc). No `Option`:
  `undefined()` seeds the slot with an `UndefinedParser<T>` sentinel (always fails with a
  configurable message, default `"undefined parser"`) instead of leaving it absent, mirroring
  dart's `undefined<R>() => failure<R>(message: message).settable()`. This means a forgotten
  `.set()` call surfaces as an ordinary parse failure (`assert_failure!`-testable, see
  `combinator_tests.rs`'s `settable_undefined_fails_gracefully_until_set`) instead of the
  `.expect("SettableParser delegate not set")` panic this used to have.
- `SettableParserRef` uses `Weak<RefCell<...>>` — the "embedded reference" that breaks Rc cycles.
  Still panics via `.expect("SettableParser owner dropped")` if the owning `SettableParser` itself
  was dropped — a different, more severe failure mode (use-after-free-shaped) than "forgot to
  call `.set()`", deliberately left as a panic since dart's GC-based design has no equivalent
  concept to compare against.
- Call `.borrow()` on `SettableParser` to get a `SettableParserRef` for embedding in sub-parsers.
- Rule: use `.clone()` for forward references (more complex → simpler); use `.borrow()` only for back-references (the one that creates the cycle). The strong chain from the returned root parser keeps all intermediate parsers alive.

## Every value type is `Debug` (flag in release notes)

`Parser<T>` requires `T: Debug` (decided 2026-12-21, docs/debug-tools.md step 3), so the debug tools can
print the value of every parse, as dart's `trace` does. Printing "if it's `Debug`, otherwise
something else" isn't possible in generic code without specialization, which is unstable, and
`ParserExt` already required `T: Debug` for every combinator. So the only values this ruled out were
a `.map(..)`'s final result, a custom parser's and a grammar's start rule. `map`, `mapN` and
`flat_map` state the bound on their output type, so a value that isn't `Debug` is rejected at the
closure that makes it (the `compile_fail` doctest on `Parser`), not later with "`MapParser<..>:
Parser<_>` is not satisfied". A type that can't derive `Debug` can be wrapped in one that implements
it by hand.

## Where `T: Clone` Is Required (flag in release notes)

**Rule of thumb:** a parser needs `T: Clone` exactly when it manufactures a value that
isn't derived from the input and has to be ready to hand that value out more than once
across separate `parse_on(&self, ...)` calls (re-parses, retries inside a repetition, reuse
of the same built grammar). Parsers that only move/transform a value already produced by a
delegate (`map`, `flat_map`, `seq*`, `choice*`, `star`/`plus`/`rep`, etc.) never need it —
there's nothing being reproduced, just passed through. This split is deliberate, not an
accident: we explicitly considered and rejected putting `Clone` on `Parser<T>` or
`ParserExt<T>` as a blanket bound (would lock out legitimate non-`Clone` value types — e.g.
an AST node wrapping a `Box<dyn Trait>` — from the entire library, including combinators
that never clone anything) in favor of keeping it scoped to the specific structs/methods
that actually need it. `Debug` is the one blanket bound on value types (on `Parser<T>` itself,
see above); `Clone` is left to individual structs.
Current/planned call sites (**this list is exactly what release notes/public docs should
call out as a gotcha** — a user defining a custom value type only discovers this the moment
they reach for one of these, so it's worth being upfront about it rather than letting people
hit the compiler error cold):
- `success(value: T)` — `SuccessParser<T: Clone + Debug>` (`src/parser/misc/success.rs`).
- `.constant(value)` — `ConstantParser<T, V> where V: Clone + Debug`
  (`src/parser/action/constant.rs`); note it's the *replacement* value type `V` that needs
  `Clone`, not the delegate's `T`.
- `.opt_with(value)` — `OptionalWithParser<T>` (`src/parser/combinator/optional.rs`), for the same
  reason as `success`. `.opt()` has its own struct, `OptionalParser<T>`, so it doesn't need `Clone`;
  dart uses one class for both, with `null` as the value.
- `build_optional`/`build_group`/`build_expression` (`src/expression/build.rs`) and so
  `ExpressionBuilder::build` — **transitively and unconditionally** need `T: Clone`, because `build()`'s
  pipeline always calls `build_optional` as its last step
  (mirroring dart's `_buildOptional(_buildLeft(...))`, which *also* always calls it)
  regardless of whether any individual group ever calls `.optional(...)`. This means anyone
  who calls `ExpressionBuilder::build()` to finish *any* grammar needs `T: Clone`, even if
  they never use `.optional()` — worth calling out explicitly since it's a non-obvious
  transitive consequence, not something visible from `ExpressionBuilder`'s own public API
  surface. Scope the bound to the build functions specifically (not the whole
  `impl<T: Debug + 'static> ExpressionGroup<T>` block) so the registration methods
  (`prefix`/`postfix`/`left`/`right`/`optional`) stay `Clone`-free.
- Dart's `Parser.copy()` is **not** related to this — it copies the parser *graph* (used by
  dart's reflection/`replace()`/`resolve()` machinery, e.g. how dart's
  `ExpressionBuilder.build()` patches `_loopback` references after the fact), not the parsed
  *value* type. We have no equivalent and don't need one — our `SettableParser`/`.borrow()`
  weak-ref trick achieves the same recursive-grammar result without any tree-walking/copying.

## Testing
- Run with `just test` (`just test prolog` filters): `cargo nextest run --workspace`, then
  `cargo test --doc --workspace`, because nextest skips doctests. `just ci` adds fmt, clippy and docs,
  and `.github/workflows/ci.yml` runs the same checks on pushes to `main` and on PRs.
- `just hooks`, once per clone, turns on the pre-commit formatting check in `.githooks/`.
- Uses `googletest` crate: `#[gtest]`, `assert_that!`, `eq`, `not`
- Tests split across multiple files: `character_tests.rs`, `combinator_tests.rs`, `repeater_tests.rs`,
  `action_tests.rs`, `matcher_tests.rs`, `misc_tests.rs`, `parser_node_tests.rs` (the `ParserNode`
  tree-walk tests — see "Storage model"), `transform_tests.rs`, `trace_tests.rs`, `progress_tests.rs`, `profile_tests.rs`, `backtrack_tests.rs` and
  `diagnose_tests.rs` (the debug tools), `indent_tests.rs`
- Each test file defines `assert_success!(parser, input, value, pos)` and `assert_failure!(parser, input, message, pos)`
  macros that check both `parse_on` and `fast_parse_on`
- Example grammars: `tests/example-grammars/main.rs` (entry point) +
  `json.rs` + `expr.rs` + `bibtex/` + `pascal/` + `dart/` + `smalltalk/{ast,mod}.rs`
  (written with the `#[grammar]` proc macro — each has genuinely recursive rules) + `tabular.rs` +
  `uri.rs` (hand-written — no recursion, so no macro/`SettableParser` needed) + `math.rs` (uses
  `ExpressionBuilder`, no `#[grammar]` needed since it has no recursive rules of its own) +
  `prolog/` and `lisp/` (interpreters: a `#[grammar]` parser, an evaluator and their tests) +
  `regexp/` (a regular expression parser and NFA engine) + `markdown/` (a grammar that builds an
  AST, an HTML renderer and a highlighter) + `python/` (a grammar that builds an AST, with
  indentation-based suites)
- 1651 tests passing (2026-12-25) — includes `bibtex::parser_tests::scg_bib_size_and_round_trip`, which makes a real network
  call (fetches ~9600-entry `scg.bib` from GitHub) on every test run, by deliberate choice
  (~3s, judged worth it for the coverage; not `#[ignore]`d), and
  `dart::parser_tests::parses_the_dart_grammar_source`, which fetches the Dart grammar's eight
  source files at `v7.3.0` (~2s). Both need `ureq` (dev-dependency).


## What's Next
PORTING.md's "Where we left off" is the authority. Every `dart-petitparser-examples` grammar is
ported at `v7.3.0` (2026-12-23). Larger candidates: the
`FnWithText`/`func!` rewrite ([docs/ideas.md](docs/ideas.md)), and failure-path performance (lazy
messages, benchmark first; [docs/linter.md](docs/linter.md), "Deferred refactor 2").

## `#[grammar]` Proc Macro (implemented)

### Usage
```rust
#[grammar]
mod expr_grammar {
    pub fn start() -> impl Parser<f64> { add_expr().end() }
    fn atom() -> impl Parser<f64> { ... }           // internal, no accessor
    fn mul_expr() -> impl Parser<f64> { ... }       // internal, no accessor
    pub fn add_expr() -> impl Parser<f64> { ... }   // exposed for testing
}

let g = ExprGrammar::new();
g.parse_on(&ctx);             // Parser<f64> impl delegates to start
g.add_expr().parse_on(&ctx);  // pub accessor → SettableParserRef<f64>
```

### What the macro generates
- Struct named after module in PascalCase (`expr_grammar` → `ExprGrammar`)
- All rules stored as `SettableParser<T>` fields (strong Rcs — keep parsers alive)
- `new()` method: declares all `SettableParser::undefined()`, calls `.set()` on each
- Inter-rule calls in bodies (e.g. `atom()`) rewritten to `atom.borrow()` (Weak ref)
- Public accessor methods for `pub fn` rules → return `SettableParserRef<T>`
- `Parser<T>` impl delegates to `self.start`
- `start()` return type determines the grammar's output type `T`

### Crate structure
- New crate: `rust-petitparser-macros` with `proc-macro = true`
- Dependencies: `syn` (features = ["full"]), `quote`, `proc-macro2`, `heck`
- Re-export `grammar` from main crate's `lib.rs`

### Key implementation steps
1. `parse_macro_input!(item as ItemMod)` — parse the module
2. `module.ident.to_string().to_upper_camel_case()` (heck) — struct name
3. Collect `Item::Fn` items; split on `Visibility::Public` vs `Visibility::Inherited`
4. Extract `T` from `-> impl Parser<T>`: drill through `ReturnType::Type → Type::ImplTrait → TraitBound → PathArguments::AngleBracketed`
5. `VisitMut` on each function body: replace zero-arg calls to known rule names with `rule_name.borrow()`
   - In `visit_expr_mut`: match `Expr::Call` with empty args + `Expr::Path` func → known name → `*expr = parse_quote!(#ident.borrow()); return;`
6. `quote!` to emit struct, `new()`, accessors, `Parser<T>` impl

### Testing during development
- `cargo install cargo-expand` then `cargo expand --test example-grammars` to see generated code

### Gotchas
- **No left-recursion handling.** Like dart-petitparser, the macro builds a PEG-style recursive
  descent grammar with no packrat/left-recursion support. A rule that re-enters itself without
  consuming input first (e.g. `array → json_value → array`) recurses forever → stack overflow.
  Make recursive rules consume a leading token before recursing — e.g. wrap a repetition with
  `.skip(open, close)` around the *whole* `value (sep value)*`, NOT around the separator. The
  original JSON stack overflow was exactly this: `.skip(...)` had been attached to the separator,
  so `array` started by parsing `json_value()` directly. A larger `RUST_MIN_STACK` won't help —
  the recursion is infinite, not merely deep.
