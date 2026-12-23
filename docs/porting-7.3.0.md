# Porting plan: Prolog and dart-petitparser 7.3.0

**Archive.** This was PORTING.md until 2026-12-23, when the port was finished; the current plan is
[PORTING.md](../PORTING.md). Its "Where we left off" is as it stood then, and the one open box,
the `Shape` idea, moved to PORTING.md. Mentions of "CLAUDE.md, What's Implemented" now mean
[features.md](features.md).

Started 2026-12-16. Prolog comes first, because it adds tests before the core changes. Then the
upstream fixes and features go in, in upstream order unless an item says otherwise.

## Where we left off (2026-12-23)

All 1288 tests pass on `main`, which has the Lisp interpreter, the regexp engine and the Markdown
parser, renderer and highlighter from the examples at `v7.3.0` (CLAUDE.md, "lisp", "regexp" and
"markdown"). Python is next, then updating the earlier examples to `v7.3.0` (Todd decided
2026-12-23). Lisp environments now live in a `Heap`, so a
function bound where it was made is no longer an `Rc` cycle (CLAUDE.md, "lisp").
"Expressions" is merged, and the missing v7.3.0 tests are ported.
Todd decided the three new upstream features (see "New upstream features"); `.then` is done, and
`only_if`, `char_if`, `PredicateParser` and the string repeaters compare functions by `FnKey`.
`Failure` implements `Error`.
The debug tools are done ([debug-tools.md](debug-tools.md)): every parser has `rebuild`,
`transform` copies a grammar, `Parser<T>` requires `T: Debug`, and `trace`, `progress`, `profile`,
`backtrack` and `diagnose` report through `Action::Hook`.
An `Rc` now has its parser's identity (`HasChildren::identity`), so a parser shared through
`seq3(.., p.clone(), ..)` is one node, `find_all_paths` is a lazy iterator, and `flat_map` takes
closures. `Indent` and the list sequence (`SequenceParser`) are done.
**The 7.3.0 port is finished**: Todd dropped streaming (see "Not in this plan"). `ChoiceParser::new`
takes any number of alternatives (2026-12-23). The open box under "Ideas for after the port" is
the `Shape` idea. Other candidates, from CLAUDE.md's "What's Next": the `FnWithText`/`func!` rewrite, and failure-path performance (benchmark first).
Every example ported before Lisp follows the examples at `ca5b73a`, and `v7.3.0` reworked most of
them (`git diff --stat ca5b73a v7.3.0 -- lib test` in the examples clone: 128 files, 26,000 lines
added). The Dart and Pascal grammars now build ASTs, bibtex gained a normalizer, and the json,
math, smalltalk, tabular and uri tests were rewritten. Todd decided to update them after python.

Replace this section at the end of each session.

## How we work

- One box is one Rust commit, unless the item says otherwise. Tick the box in the same commit.
- Todd writes the code from hints; Claude reviews it.
- An item is done when its tests are in and `just ci` passes.
- **Reproduced** means the bug was triggered in our code on 2026-12-16. Start those items with a
  failing test.
- Read an upstream commit with `git show <sha>` in `~/code/dart/dart-petitparser`. That clone is
  at `v7.3.0` (since 2026-12-19); read the older code with `git show v7.0.2:<path>`.

## Step 1: Prolog

The source is `dart-petitparser-examples` at `ca5b73a`, which has 19 tests. All are
translated; the 8 evaluator tests are in `evaluator_tests.rs`. (Replaced on 2026-12-23 by the
`v7.3.0` port, [examples.md](examples.md).)

### Types and grammar

- [x] Types: `Variable`, `Node`, `Term`, `Rule`, `Bindings`
  - `Variable` has an `id` and a `name`. Equality uses the name; bindings use the id.
- [x] `Display` for terms, rules and the database
- [x] Grammar in `parser.rs`; delete `grammar.rs`
  - Use `any()` with `star_lazy` for `/* */` comments, as 7.3.0 does. The pinned version rejects
    `/* c */ foo.`
- [x] Variable numbering, once per rule
  - The same name shares an id within a rule, each `_` gets a new id, and ids are never reused.
  - The `numbering_*` tests check the ids directly, since printed output can't show them.
- [x] Number the goal once per query, in the public `Database::query` only
- [x] `database` tests (5) and `term` tests (4), not counting the linter tests
- [x] Linter tests (2)
  - `database_linter` was `#[ignore]`d, because the optional `:-` part triggered a false
    `NullableRepeater` report. The `SkipParser` fix under "Our own bugs" turned it on.

### Evaluator

- [x] `match_node` and `substitute`
- [x] `merge_bindings`
- [x] `query` for the database, rules and terms, including `true` and `,`
- [x] Forrester family tests (7)
- [x] Einstein puzzle test (1)

## Step 2: Port 7.0.2 to 7.3.0

About 25 of the 104 upstream commits matter to us. They are grouped where one Rust commit covers
several.

### Parsers

- [x] `c926f64` Real string parsers
  - Reproduced: a custom message is lost on short input, `string_ignore_case("İ")` can't match itself,
    and equal `string()`s are never linted as duplicates.
- [x] `208ec79`, `16a6121` Regression tests for character ranges
  - Tests only. We don't merge ranges, so neither bug exists here.
  - Dart's Cyrillic case (`pattern_ci("а-в")` accepting `А`) is `pattern_ci_range_non_ascii`. It
    failed until "Fold Unicode case" below, which turned it on.

### Equality, repeaters and analysis

- [x] `97be055`, `34f2476` Compare parsers by remembering pairs
  - Reproduced: two different parsers are reported as equal.
- [x] `40737ff` Non-consuming separated repeaters, and `newline` equality
  - Reproduced: the repeater loops forever when neither the element nor the separator consumes input.
    `newline` parsers with different messages compare equal.
- [x] `853519b` `range_ci`
  - `range_ci` folds the input char with `range_contains_ci`, like `pattern_ci`. Dart expands the
    range instead.
  - Tests only for the rest: our `none_of("")` already accepts everything, and dart's new
    ASCII-only `string(ignoreCase:)` loop isn't ported, since we fold Unicode. Its `'ä'`/`'Ä'` test
    is the opposite of ours; its ASCII boundary and empty-string tests are in.
- [x] `a57b1ad` Linter and path fixes
  - Reproduced: `NestedChoice` skips the last alternative (fixed), and separated repeaters cause false
    `LeftRecursion` reports (fixed). Also makes `find_path` breadth-first.
  - Several commits, in the order below. The last one ticks this item.
  - [x] Prerequisite: split first and cycle sets into `first_set.rs`/`cycle_set.rs` like dart, and
    seed the cycle-set stack with the starting parser.
  - [x] Prerequisite: port dart v7.0.2's follow sets (`follow_set.rs`, `follow_set`,
    `is_followed_by_end`), which we had never ported, so `a57b1ad` has something to change. One
    divergence: a repeater with `max: Some(1)` isn't followed by its own delegate, because our
    `opt()` was `rep(0, Some(1))` at the time, where dart's `optional()` isn't a repeater at all.
  - [x] `sequence_steps` for first and cycle sets, nullable terminals left out of a sequence's first
    set, and `string("")` nullable. Also fixes a false `LeftRecursion` for recursion in a right
    trimmer.
  - [x] `follow_steps` for follow sets, with dart's trimming and separated-repeater tests. Two
    divergences: `Trailing::Allowed` and `Required` add a final separator step, since dart has no
    trailing separators; and a repeater with `max: Some(1)` lists each child once, so its delegate
    isn't followed by itself but is still followed by the limit.
  - [x] Breadth-first `find_path`, plus `find_path_to`, `find_all_paths_to` and the deep-diamond test
  - [x] Linter: `NestedChoice`'s last alternative, and `UnusedResult` on the breadth-first search
- [x] `59edf43` Start-position checks and cycle sets
  - Reproduced: `.input()` panics when the start is past the end (fixed).
  - Several commits. The last one ticks this item.
  - [x] Start-position checks: `Context::new` panics if the position is past the end, counted in
    chars, and `parse` and `accept_at` go through it. `accept_at` used to return `false` there.
  - [x] Lazy and greedy repeaters in `sequence_steps`: the delegate is optional when `min == 0`, and
    the limit is always optional.
  - [x] Cycle sets with Tarjan's algorithm. The old search gave incomplete sets when cycles
    overlap, and could miss a left-recursive rule that leads to one it had already finished.
  - [x] Port dart's multi-char case-mapping tests (`ß`, `İ`) for `one_of_ci`, `char_ci` and
    `none_of_ci`. They passed without changes, since we fold one char at a time.
- [x] `114f3fb` `only_if` equality, builder reuse and `UnusedResult`
  - Reproduced: `only_if` ignores its message when compared, and building a cloned
    `ExpressionBuilder` breaks the first parser.
  - `ExpressionBuilder` is no longer `Clone`, which makes that bug impossible. Dart copies the
    parsers in each `build()` instead, and we can't copy parsers. To build several similar parsers,
    write a function that returns a new builder.
  - `NullableRepeater` also reports a `trim_with` whose trimmer can match empty, and `UnusedResult`
    no longer reports a recursive `.input()` for discarding its own result.
  - Not ported: the `optimize` changes, since we have no `optimize`.

### Performance

- [x] `0e2638e` Fewer allocations in repeaters
  - Test only. Dart now waits for the first match before creating its lists. Our repeaters start with
    an empty `Vec`, which allocates nothing until the first `push`, so there was nothing to gain.

### Locations and lints

- [x] `95bdf84`, `0c8dfc5`, `200747c` Locations on `Context` and `Token`, plus `Token::map`
  - `95bdf84` makes line and column lookup faster, and `0c8dfc5` moves the same loop into
    `locationAt`, so write it once.
  - Two commits. The last one ticks this item.
  - [x] `location()` on `Context`, `Success` and `Failure`, and `start_location()` and
    `end_location()` on `Token`. We deleted the old functions where dart deprecates them, and left
    out resuming a scan from an earlier location, which nothing in dart uses.
  - [x] `Token::map`, and debug checks in `Token::new`. Not ported: the `hashCode` change, since
    our `Token` has no `Hash`.
- [x] `5c98d74`, `2f6a94c` `ShadowedChoice` and `UnmergedCharacterChoice` lints
  - Not ported: `5c98d74`'s range tables, which are mostly ASCII. `CharKind::subsumes` checks every
    char instead and stops at the first that disagrees. A full scan takes about 3 ms in a release
    build and 15 ms in debug, or up to 280 ms in debug for a case-insensitive pattern.
  - `ShadowedChoice` looks through `map`, `constant`, `input`, `token` and `labeled`. Our
    alternatives must share one type, so most of them end in one of these.
  - It leaves out `Trim`, which dart includes: `char('a').trim()` matches `" a"` where `char('a')`
    fails, so the second alternative can still match.
  - [x] Report two `Trim`s with equal `before` trimmers when the first one's delegate shadows the
    second's, such as trimmed `<` before trimmed `<=` in `expression()` in `pascal.rs`. Dart doesn't
    have this. It can't report a false one: both delegates start at the same place, and `after`
    trimmers never fail.
- [x] `dc35c4a` `NullableLimit`, `NullableLookahead` and `UnreachableOptional` lints, and a wider
  `UnusedResult`
  - Leave out `ConsumingAfterEndOfInput`; upstream removed it in `10501c2`.
  - Four commits, in the order below. The last one ticks this item.
  - [x] `Analyzer::always_succeeds`, and use it in `UnreachableChoice`
    - Dart's lints say "never fails" but check `isNullable`, which only means "can match empty".
      Reproduced: `any().star_lazy(char(';'))`, the same with `star_greedy`, `star().only_if(..)` and
      `star_sep(.., Trailing::Required)` are all nullable, and all can fail. `UnreachableChoice`
      falsely reports the choice after one.
    - Compute it in `Analyzer::new` by looping until nothing changes, like the first sets. `Not`,
      `OnlyIf`, `FlatMap`, `Continuation`, `Other` and any kind without a rule count as able to fail.
    - `NullableRepeater` keeps `is_nullable`, since matching empty is what makes a repeater panic.
  - [x] `NullableLimit`, `NullableLookahead` and `UnreachableOptional`, using `always_succeeds`
    - `NullableLimit` needs its own message for each repeater. A lazy one stops after exactly `min`
      elements; a greedy one never backtracks, so it acts like `rep`. Dart's message only fits lazy
      with `min` 0.
    - Besides dart's tests, check that `any().star_lazy(char(';'))` isn't reported by any of them.
  - [x] `.unit()`, which discards the value and returns `()`, with its own struct and
    `ParserKind::Unit`
    - Replaces `.constant(())`, which the example grammars used 336 times. `Unit` isn't a result, so
      `UnusedResult` won't report it. Otherwise every token trimmed with Pascal's `spacer()` would be.
    - Two `.unit()`s over equal parsers compare equal, so `DuplicateParser` may report more.
    - Replace `.constant(())` in the example grammars in the same commit. Leave it in tests that are
      about `constant`.
    - Like Pascal's `constant`, a public grammar rule named `unit` would collide with this method.
  - [x] `UnusedResult` for `Trim` and `Skip` (the parts before and after), `Not` and `Constant`
    - Not for `Unit`, which discards on purpose. Grammars share rules, so every Pascal rule that uses
      `identifier()` and ends in `.unit()` would be reported.

### Expressions

- [x] `0bad1ef`, `3f1f8ab`, `e7c4113` Prefix operators after infix ones
  - Moved after the lints, out of upstream order (2026-12-19). Nothing in between depends on it.
  - The largest item, likely several commits. Reproduced: `2^-2` stops after the `2` when minus is in a
    lower-precedence group. Also moves `wrapper` to `ExpressionBuilder`.
  - Work on branch `wip/expressions`. Upstream's code is in `lib/src/expression/internal/build.dart`,
    and its tests in `test/expression/builder_test.dart`, at `v7.3.0`.

  Plan (2026-12-20), three commits:

  1. Done: **Move `wrapper` to `ExpressionBuilder`.** `ExpressionBuilder::wrapper(left, right, callback)`
     adds `seq!(left, loopback.borrow(), right => ..)` to a new `wrappers` list. `build` starts from
     `choice_of([wrappers.., primitives..])`, so wrappers come first, as upstream. Every group's
     `build_wrapper` step goes away, and so does `ExpressionGroup`'s `loopback`, which only wrappers
     used. Delete `ExpressionGroup::wrapper` (decided 2026-12-20), where upstream deprecates it: a
     group can't reach the builder to forward to it, and only `math.rs` and `expression_tests.rs`
     call it. Moving the per-group wrappers into one base choice changes their order, but none of our
     tests depends on it.
  2. Done: **Lower-precedence prefixes after infix operators** (the rest of `0bad1ef`, plus `e7c4113`).
     `ExpressionGroup`'s fields are now plural and `pub(crate)`, as upstream's (`prefixes`,
     `postfixes`, `rights`, `lefts`), and `ExpressionGroup::build` returns a `BuiltGroup` with the
     parser and the strict prefix, as upstream's record. The infix terms are parsed with
     `plus_with_sep`, our `plusSeparated`, and folded with `SeparatedList::fold`.
     Groups are added from tightest to loosest, so a "lower" prefix group is a later one.
     - Pass 1, last group to first: every infix group (with `right` or `left` operators) that has a
       prefix group after it gets a placeholder `SettableParser<T>`. Neighbouring infix groups with
       no prefix group between them share one.
     - Pass 2, first group to last: build each group as now, with two additions. An infix group with
       a placeholder gets an optional tail, `seq2(operator, placeholder.borrow()).opt()`, after its
       `op`-separated terms. A prefix group after any group with a placeholder also builds a strict
       prefix parser, `seq2(prefix.plus(), inner) => fold_prefix`.
     - Pass 3, last group to first: set each placeholder to `choice_of` the strict prefixes of the
       groups after it, loosest first.
     - The placeholders are in a cycle: a tail reaches a strict prefix, whose `inner` reaches the
       tail again. So the tail embeds `.borrow()`, and something outside the cycle must own the
       placeholders, or they are dropped when `build` returns, as `loopback` once was. Decided
       (2026-12-20): `build` returns an `ExpressionParser<T>` that holds `loopback` and the placeholders and delegates
       `Parser` and `HasChildren` to `loopback`. Callers still see `impl Parser<T>`.
     - Build the operator choice once and share it between the terms and the tail. Write the folds
       once each as named functions, with the tail as an `Option`, which is `e7c4113`.
  3. Done: **Move the build code into `src/expression/build.rs`**, a private module like upstream's
     `internal/build.dart` (`3f1f8ab`), so `group.rs` only registers operators. `build_expression`
     is upstream's `buildExpression` and `build_group` its `_buildGroup`; `ExpressionParser` moved
     there too. `UnaryOp` and `BinaryOp` stay in `group.rs`, which makes them.

  Not ported: upstream's `_rewire`. It copies the graph so that no `SettableParser` is left and
  repeated `build()` calls don't share anything. We have no `copy()`, our `build` consumes the
  builder, and our settables are how recursion works, as with `UnnecessaryResolvable`. So the
  `builder` tests about repeated builds and about having no `SettableParser` don't apply.

  Tests: start commit 2 with the reproduced bug (`2^-2`, `-2^2` and `2^-2^3`, with negation after
  `^`), then port `builder_test.dart`'s "priority", "stratification with intermediate tiers",
  "backward compatibility" and "optional" cases, and the "builder" cases that apply.

### Finish

- [x] `0b798c8`, `9e87047`, `bc2ebaf`, `319fdd9` Port any tests we're missing
  - Ported: the line-ending location boundaries (`context_tests.rs`), equality by property and
    the explicit-seen-set sequence cases (unit tests in `equality.rs`), parsers started at position
    2 (`matcher_tests.rs`), `ParserPath`'s index check (`reflection_tests.rs`), and
    `OverlappingChoice` with one first set a subset of another (`linter_tests.rs`).
  - Ours differs: a `constant` with an equal value, or a `call_cc` with the same handler, is never
    equal, since both are `NeverEq`. Dart compares them with `==`.
  - Not ported: the `Indent` tests (we have no `Indent`), the `SeparatedList` constructor
    assertion (we have no public constructor), the UTF-16 surrogate and `unicode:` cases, and
    locations at negative positions or past the end, where `Context::new` panics.
- [x] Move the Dart clone to `v7.3.0` and update CLAUDE.md

## Our own bugs

These are not upstream bugs. The open ones come first; the rest were reproduced, and are fixed.

- [x] Make `find_all_paths` lazy, as dart's `depthFirstSearch` (a `sync*` generator) is
  - `depth_first_search` in `src/reflection/internal/path.rs` collects every path into a `Vec`
    before returning, and there can be exponentially many. Return an `Iterator` that finds the
    next path only when asked. Todd raised it on 2026-12-21.
  - Done on 2026-12-22, by Claude at Todd's request, as the hints below say: `depth_first_search`
    in `internal/path.rs` returns an iterator, a private `DepthFirstSearch`. `find_all_paths` and `find_all_paths_to` return
    `impl Iterator<Item = ParserPath>`. Tested by `find_all_paths_is_lazy` in
    `reflection_tests.rs`, which takes two of the deep diamond's 2^25 paths and counts the
    predicate's calls.
  - **Hints (2026-12-22).** Rust has no stable generators, so turn the recursion
    (`src/reflection/internal/path.rs:11-28`) into a struct that holds its stack, and implement
    `Iterator<Item = ParserPath>` for it:
    - `path: ParserPath`, the path so far, exactly as the recursive version pushes and pops it;
    - `frames: Vec<(Vec<Rc<dyn HasChildren>>, usize)>`, one per node on `path` whose children
      are being tried: that node's `children()`, called once and kept, and the index of the next
      child to try. This is what the recursion keeps in its local `children` and loop variable;
    - `fresh: bool`, whether `path`'s last node has yet to be checked against the predicate;
    - `predicate: P`, owned.
  - `next` loops. If `fresh`: clear it and check the predicate. On a match, clone `path` to return,
    and pop the matched node first, since a match isn't searched below (the recursion returns
    without looking at its children). Otherwise push a frame for it. Then take the next child from
    the last frame: if there's none left, pop the frame and its node from `path`; if the child is
    already on `path`, skip it; else push it with its index and set `fresh`. When `frames` is
    empty, return `None`.
  - Gotcha: never pop the source off `path`. `ParserPath` can't be empty (`ParserPath::new`
    asserts it). The source is the only node with no frame below it, which is a way to tell.
  - Signatures (`analyzer.rs:138-168`): return `impl Iterator<Item = ParserPath> + use<P>` from
    `find_all_paths`, and `+ use<>` from `find_all_paths_to`. Edition 2024 makes a returned
    `impl Trait` capture every lifetime in scope, so without `use<..>` the iterator would keep
    `self` and `source` borrowed. It doesn't need them: it clones `source` into `path`.
  - So the predicate has to be owned: take `predicate: P` with `P: Fn(&ParserPath) -> bool`, not
    `&impl Fn`. Existing calls that pass `&closure` still compile, since `&F` is `Fn` when `F` is.
    `find_all_paths_to` builds its closure locally, so it has to `move` a copy of the target's
    `ptr` into it, not borrow `target`.
  - Tests: the four existing `find_all_paths` tests (`reflection_tests.rs:136-245`) need a
    `.collect::<Vec<_>>()`. Claude will add one that takes only the first path from the deep
    diamond, with a predicate that counts its calls, to show the rest isn't searched.

- [x] Give an `Rc` wrapper its inner parser's identity
  - `seq3(.., p.clone(), ..)` and `choice!(.., p.clone(), ..)` wrap each clone of an
    `Rc<dyn Parser<T>>` in a new `Rc`, and every tool that tells nodes apart by address sees each
    wrapper as a node of its own: the analyzer (`parsers_raw_rc_share_does_not_dedupe` in
    `linter_tests.rs` documents it), `transform`, and so the debug tools, where `backtrack` misses a
    shared parser being called again (`sharing_through_seq3_splits_the_frames` in
    `backtrack_tests.rs`). Dart has no wrappers: a shared parser is one object.
  - Found on 2026-12-21 while porting `backtrack`. Fixed on 2026-12-22 as the hints below say: the
    analyzer now sees `seq2(a.clone(), a.clone())` as 2 nodes, `backtrack` reports a parser shared
    through `seq3`, and `DuplicateParser` no longer reports the wrappers of one parser. Tested by
    `an_rc_has_its_parsers_identity` (`has_children_tests.rs`),
    `wrappers_of_one_parser_become_one_node` (`transform_tests.rs`),
    `analyzer_takes_the_callers_rc_for_a_wrapped_parser` (`reflection_tests.rs`),
    `duplicate_parser_ignores_a_shared_rc` (`linter_tests.rs`) and
    `sharing_through_seq3_shares_the_frame` (`backtrack_tests.rs`).
  - **Hints (2026-12-22).** Add a provided method to `HasChildren` (`src/core/parser.rs:42`):
    `fn identity(&self) -> PtrKey`, the address of `self` as a thin pointer. `Self` is `?Sized`
    in a trait, so cast with `(self as *const Self).cast()` (or `as *const ()`): dropping a fat
    pointer's metadata is always allowed. `PtrKey` is in `crate::core::kind`.
  - The `Rc<P>` blanket impl (`parser.rs:80-88`) overrides it with `(**self).identity()`. **This
    override is the whole fix, and the easy one to forget**: without it every `Rc` falls back to
    the default, which is the `Rc`'s own address, and nothing changes. It's the same trap as the
    old `is_*` flags (CLAUDE.md, "Blanket `impl HasChildren for Rc<P>` only delegated
    `children()`"). It recurses, so `Rc<Rc<Rc<P>>>` reaches `P` too.
  - Only `Rc<P>` forwards. A parser is transparent, and may forward, only if it passes *both*
    `kind()` and `children()` through. `Transformed` and the `#[grammar]` struct list their root
    as a child, so they're nodes of their own. `ExpressionParser` (`src/expression/build.rs:118`)
    is transparent, but it's only ever a root, so leave it on the default.
  - Then use it everywhere a node is told apart by address:
    - `ptr` in `src/reflection/analyzer.rs:21-23` becomes `p.identity()`. That covers the
      analyzer, the four set computations, `ParserPath`, the path searches and the lints, which
      all go through `ptr`.
    - The `Rc::ptr_eq(&p1, &p2)` shortcut in `structurally_eq` (`src/reflection/equality.rs:17`)
      becomes `ptr(&p1) == ptr(&p2)`, so it agrees with the `seen` guard below it.
    - `transform`'s memo key, `Rc::as_ptr(parser)` at `src/reflection/transform.rs:47`. Leave
      `transformed_settable`'s key (`:87`) alone: it's the `RefCell`'s address, not a node's.
    - Leave alone: the settables' `Debug` cycle guards (`settable.rs:111`, `:190`, also
      `RefCell` addresses) and `FnKey` (`kind.rs:30`, a closure's address).
  - What changes for a caller: the analyzer keeps the first `Rc` it meets for each identity, which
    may be a wrapper and not the `Rc` the caller holds. So `Rc::ptr_eq(&analyzer_result, &mine)`
    can now be false for the same node; compare `identity()` instead. In return, `first_set`,
    `follow_set` and the path searches now accept the caller's own `Rc`, where before they only
    knew the wrappers.
  - Tests: `parsers_raw_rc_share_does_not_dedupe` (`linter_tests.rs:69`) now sees 2 nodes, so
    rename it and rewrite its comment; `sharing_through_seq3_splits_the_frames`
    (`backtrack_tests.rs:185`) now gets a `Labeled` frame, so invert it. Claude will add tests for
    the wrapper and the inner parser having one identity, for `transform` making one node of two
    wrappers, and for `first_set` taking the caller's `Rc`. Any other test that fails will be an
    `Rc::ptr_eq` on an analyzer result; switch it to `identity()`.
  - Docs: the `Seq3 { .. }` literals in `backtrack`'s doc example (`src/debug/backtrack.rs:152`)
    can go back to `seq3(..)`, and CLAUDE.md's known-gap note and "Structural deduplication
    gotcha" go away.

- [x] Give `Seq`, `And` and `Not` their own `fast_parse_on`, as dart does
  - They used the default, which calls `parse_on`, so everything below them built its value, even under
    `.input_with_message(..)`. `Choice` got one with the `ChoiceParser` rewrite below.
  - `cargo bench` showed no clear change: the Dart and Smalltalk grammars stayed within 2%, and
    Smalltalk varied that much between runs.

- [x] Treat `SkipParser` as a sequence in the analyzer
  - `expr.skip('(', ')')` in a recursive rule was falsely reported as `LeftRecursion`, and
    `p.skip_left(q).opt()` as `NullableRepeater`. `is_sequence` in `utilities.rs` now covers `Seq`
    and `Skip`, for both first sets and cycle children.
  - `Trim` is not a plain sequence, since its trimmers are optional. `sequence_steps` (`a57b1ad`)
    handles it, and separated repeaters too.
- [x] Fold Unicode case in `char_ci` and `pattern_ci`
  - `char_ci`, `one_of_ci`, `none_of_ci` and `string_ignore_case` share `chars_eq_ignore_case`.
    `pattern_ci` folds the input char with `range_contains_ci`, skipping case mappings longer than
    one char. The two rules disagree on a few chars such as final sigma; that is accepted and
    written up under "Unicode is the only mode" in CLAUDE.md.
- [x] Give `opt()` and `opt_with()` their own parser type, like dart's `OptionalParser`
  - Both were built as `rep(0, Some(1)).map(..)`. `UnusedResult` reported that hidden `map` for any
    `.opt()` inside an `.input()`, two equal `opt()`s never compared equal, and `star().opt()`
    panicked with "must always consume" when the `star()` matched empty.
  - There are two structs, `OptionalParser` and `OptionalWithParser`, so that `opt()` doesn't need
    `T: Clone`.

## Our own additions

Not in dart. Todd agreed to these on 2026-12-20, after `.unit()` (under `dc35c4a`).

- [x] `UnitConstant`, a lint that says to replace `.constant(())` with `.unit()`
  - `ParserKind::Constant` has an `is_unit` flag for it. `.map(|_| ())` isn't reported, since the
    kind doesn't say what a closure returns.
- [x] `choice_unit!(a, b, c)`, which means `choice!(a.unit(), b.unit(), c.unit())`
  - The alternatives of a choice must share one type, so 143 of the grammars' 336 `.unit()`s are on
    alternatives. `seq!(..).unit()` is short enough, so `seq!` gets nothing new.
  - Not `choice!(.. => _)`: in `seq!`, `=>` maps the whole result, and this would apply to each
    alternative.
  - Use it in the example grammars, and remove the `.unit()` calls inside sequences whose result is
    discarded anyway, such as `.unit().opt().unit()`.
- [x] Let greedy repeaters take a limit of any type, as lazy ones do. It had to be `Parser<()>`.
- [x] One `ChoiceParser<T>` that holds a `Vec`, in place of `Choice2` to `Choice11`
  - `choice!` and `choice_unit!` then take any number of parsers. Dart's `assignment_operator()` and
    `non_labelled_statement()` no longer need nested choices, which our own `NestedChoice` lint reports.
  - `choice!(..).with_joiner(..)` sets the failure joiner. `ChoiceParser::new` uses `SELECT_FARTHEST`.
    `SELECT_SECOND` is now `SELECT_LAST`, dart's name, since with more than two choices it keeps the
    last failure.
  - A type error in one alternative points at that alternative, not at the whole macro.
  - It has a `fast_parse_on`, which the numbered ones didn't.
  - `choice_of` in the expressions code builds one with `SELECT_LAST` from a `Vec`, not nested pairs,
    and returns a single parser as it is.
  - Benchmarks, before the Dart grammar was flattened: parsing Dart took 27% less time, and Smalltalk 8%
    less. Building the grammars took 2-3% more, which is at most 2 µs.
- [x] Raise `seq!`, `seqN` and `mapN` to 12, the most that the standard library's `Debug` for tuples
  allows
  - The Dart grammar's `class_definition()` no longer splits its 10-part native-class sequence in two.
- Dropped on 2026-12-20: `LongSequence`, a lint for a `map` over a sequence of more than 7 parsers.
  We expect grammar authors to split a long sequence into rules themselves when a closure would
  have too many arguments.

## New upstream features

Todd decided these on 2026-12-21: port `.then`, then `Indent`, then the synchronous part of
streaming. One commit each. The debug tools come before `Indent` (see the next item). On 2026-12-22
Todd dropped streaming (see "Not in this plan").

- [x] The debug tools (`747eccd`, `569376b`, `13205cd`, `fa0d387`), with a `rebuild` method on every
  parser to copy a grammar, as dart's `transformParser` does
  - Todd decided on 2026-12-21 to build them this way, not with a hook in the `Rc` blanket impl.
    The steps, with hints, are in [debug-tools.md](debug-tools.md); tick this box with its last step.

- [x] `.then` (`8e76007`): builds typed sequences by chaining, alongside `seq!`
  - `ParserExt::then(self, other)` returns a `Seq2`. `Seq2` to `Seq11` each get an inherent `then`
    that returns the next size up, generated in `impl_seq!`. The inherent method wins over the
    trait's, as with `star_string`.
  - It only flattens when the receiver's type is a `SeqN`. A sequence behind `impl Parser`, a
    `#[grammar]` rule's `SettableParserRef`, or a `Seq12` nests: `((a, b), c)`. Dart has the same
    limit, but our rules are all `SettableParserRef`s, so say so in the doc comment.
  - Tests: upstream's "`then()` equals `seqN`" cases in `test/generated/sequence_test.dart`.
- [x] Widen `only_if` to closures, compared by `FnKey` (ours, needed by `Indent`)
  - `only_if` takes a `fn(&T) -> bool`, so `Indent`'s predicates can't capture its state, where
    dart's `where` takes any closure. Store `Rc<dyn Fn(&T) -> bool>` for the predicate and the
    factory, and take `impl Fn(&T) -> bool + 'static`.
  - Equality: an `FnKey` recorded while the concrete type `F` is still known holds `F`'s `TypeId`,
    plus the `Rc`'s address when `F` is not zero-sized. A named function or a closure that captures
    nothing is zero-sized, so any two of the same type are the same function and compare equal; a
    capturing closure compares by `Rc` identity. Function addresses, which we compare today, aren't
    reliable in Rust.
  - `PredicateChar`, `Predicate` and `CharacterRepeating` use `FnKey` too, in a second commit.
    The choice joiner stays a plain `fn` pointer.
  - Tests: the same non-capturing closure from a helper called twice is equal, two identical
    closure expressions aren't, and a capturing closure equals only a clone of its parser, since
    each `only_if` call wraps its closure in a new `Rc`.
- [x] `Indent` (`30c1f12`, `71cb183`): parses indentation-based syntax
  - Port `same` and `during` only. `increase` and `decrease` are deprecated upstream, so leave
    them and their tests out.
  - The stack and current indentation change during a parse, but `parse_on` takes `&self`, so
    `Indent` holds an `Rc<RefCell<..>>` that its `only_if` closures share. `only_if` has no fast
    path, so the state still updates under `fast_parse_on`.
  - Document that one `Indent` can't serve two parses at once, and that a parse that panics
    leaves its state dirty, as in dart.
  - Tests: `test/indent/indent_test.dart` (24), minus the deprecated ones.
  - Done on 2026-12-22 by Claude, at Todd's request, in `src/indent.rs`; CLAUDE.md lists the
    differences from dart. `tests/indent_tests.rs` has dart's 22 tests, which all passed with dart's
    positions, plus `with_parser_takes_any_step` and `traced_during_restores_indentation`.
## Gaps found on 2026-12-21

Dart has these, but the plan didn't list them. Todd agreed to them on 2026-12-21.

- [x] A sequence over a `Vec` of parsers with one value type, as dart's `toSequenceParser()`
  - `SequenceParser<T>` holds a `Vec<Rc<dyn Parser<T>>>` and returns a `Vec<T>`, so the parts can be
    collected at runtime, as `ChoiceParser::new` does for alternatives. It needs a `fast_parse_on`
    and a `kind()` that the analyzer treats as a sequence (`is_sequence`, `sequence_steps`).
  - Skip dart's untyped `.seq()` and `&`: they build `List<dynamic>`, and `.then` replaces them.
  - Tests: `test/parser/combinator/sequence_test.dart`, minus the untyped `.seq()` and `&` cases.
  - Why (decided 2026-12-22): dart itself only uses it for the untyped `.seq()`, but it's the one
    clean way to build a sequence from data, such as a rule body read from a grammar file, where
    every part produces one common type. Folding `seq2(..).map2(..)` over a `Vec` also works, but it
    nests N deep and puts a `map` at every level, so the equality lints can't see through it.
  - **Hints (2026-12-22).** Put it in `src/parser/combinator/sequence.rs`, after the `SeqN`
    macros, so the prelude's `sequence::*` already exports it. `ChoiceParser`
    (`src/parser/combinator/choice.rs:12-98`) is the template: a private
    `parsers: Vec<Rc<dyn Parser<T>>>`, a `pub fn new(parsers)`, the bound-free `Clone`, `children()`
    as `ChoiceParser`'s, and `rebuild` mapping `r.transformed` over the `Vec`.
  - `kind()` returns `ParserKind::Seq`, the variant the `SeqN`s return. That's all the analyzer
    needs: `Seq` is matched only by `is_sequence` (`src/reflection/utilities.rs:177-179`, which
    `sequence_steps`, `follow_steps` and the cycle sets use) and `always_succeeds.rs:61`, and both
    treat it as "every child, in order". No new variant, no analyzer changes.
    - The cost: a `SequenceParser` and a `SeqN` over equal children compare equal, though one
      returns a `Vec` and the other a tuple. Only `DuplicateParser` (Info) can see it, since the
      choice lints compare alternatives of one value type. Dart's are different classes, so
      they're unequal there. Accept it and say so in the doc comment.
  - `parse_on` is `impl_seq!`'s (`sequence.rs:97-105`) as a loop: thread the context, `?` each
    failure, push each value into a `Vec::with_capacity(self.parsers.len())`. `fast_parse_on` is
    `impl_seq!`'s (`:107-113`) as a loop too, calling `context.with_position(position)` for each
    part.
  - Unlike `ChoiceParser::new`, don't assert a minimum. dart allows any length, and from data an
    empty sequence is meaningful (an empty rule body): it succeeds with `vec![]` and consumes
    nothing. One part is fine too. Check that the analyzer agrees an empty one is nullable and
    always succeeds; `always_succeeds`' `.all()` is vacuously true, and the first set should get
    the sentinel because no step is required.
  - Tests (Claude): dart's 'converter', plus 'two' and 'three' with `SequenceParser` in place of
    `.seq()` (same positions); empty and one-part sequences; one built from data (a `Vec` of
    `char` parsers from a string); the analyzer seeing it as a sequence (first set is the first
    part's, nullable only when every part is); `transform` rebuilding it; the `SeqN` equality.
  - Done on 2026-12-22 by Claude, at Todd's request, as the hints say. The analyzer needed no
    changes. Tests: `sequence_parser_*` in `combinator_tests.rs` (5) and `reflection_tests.rs` (3,
    including `LeftRecursion` through one), `replacing_a_part_of_a_sequence_parser` in
    `transform_tests.rs` and `sequence_parser_compares_its_parts` in `equality.rs`.
- [x] `impl std::error::Error for Failure`, our counterpart of dart's `ParserException`
  - `Failure` already had `Display` (`src/core/result.rs`), so a failed parse can now go through
    `?` into a `Box<dyn Error>`. Tested by `failure_is_an_error` in `context_tests.rs`.

## Ideas for after the port

- [x] Let `flat_map` take closures, as `only_if` does
  - `FlatMapParser.f` is a `fn(&T) -> P2`, so it can't capture anything. Todd raised it on
    2026-12-21 while writing `rebuild`. It would store a `KeyedFn` (so `rebuild` clones an `Rc`),
    and `ParserKind::FlatMap` could then compare its `FnKey` instead of being `NeverEq`.
  - Done on 2026-12-22 as the hints below say, with the optional `fast_parse_on`. Found while
    testing: a named function returning `impl Parser<..>` needs `+ use<>`, or its type captures the
    argument's lifetime (`flat_map`'s doc comment says so). Tested by
    `flat_map_takes_capturing_closures` and `flat_map_fast_parse_on_skips_the_second_value`
    (`action_tests.rs`), `flat_map_compares_its_function` (`equality.rs`) and
    `copied_flat_map_keeps_its_closure` (`transform_tests.rs`).
  - **Hints (2026-12-22).** Copy `only_if` (`src/parser/action/only_if.rs:34-53`):
    - The field (`src/parser/action/flat_map.rs:15`) becomes `f: KeyedFn<dyn Fn(&T) -> P2>`. Keep
      `P2` generic: erasing it to `Rc<dyn Parser<T2>>` would cost an allocation on every parse.
    - `ParserExt::flat_map` (`src/parser/ext.rs:421-430`) takes
      `f: impl Fn(&T) -> P2 + 'static` and stores `keyed_fn!(f)`. The closure stays a direct
      argument with an `Fn` bound, so its parameter type is still inferred (this is what broke
      `FnWithText`'s `impl Into` version).
    - `rebuild` (`flat_map.rs:41-47`) clones the `KeyedFn`, and `parse_on` calls `(self.f.f)(..)`.
    - `#[derive(Clone)]` will now ask for `P2: Clone`, `T: Clone` and `T2: Clone`. Nothing clones
      a `FlatMapParser`, so drop the derive, or write the bound-free `Clone` `ChoiceParser` has.
    - Drop the `Clone` bounds on `T` and `T2`, in the `Parser` impl (`flat_map.rs:29-33`) and in
      `flat_map`. Nothing is cloned: the closure borrows the value, and the second parser's
      value is moved out. CLAUDE.md already lists `flat_map` as needing no `Clone`.
    - `ParserKind::FlatMap(NeverEq)` (`src/core/kind.rs:110`) becomes `FlatMap { f: FnKey }`,
      like `OnlyIf`. Fix the match in `always_succeeds.rs:92`.
  - Optional: a `fast_parse_on`. It still needs the delegate's value, so it's `parse_on` on the
    delegate, then `fast_parse_on` on the parser the closure returns. That skips building the
    second value.
  - Tests: Claude will add a capturing `flat_map` (the case a `fn` pointer couldn't do), equality
    tests (one named function used twice is equal, two capturing closures aren't, a clone equals
    its original), and a `rebuild` through `transform`.

- [x] Let `ChoiceParser::new` take any number of alternatives, as `SequenceParser::new` does
  - Done 2026-12-23: an empty choice fails with `"no choices"` at the position it starts, and is a
    terminal to the analyzer that's neither nullable nor always succeeding. `choice!` still needs two.
  - Raised by Todd on 2026-12-22, for the same reason as `SequenceParser`: a choice built from data
    (a rule read from a grammar file) can have one alternative, or none. Today `new` panics below
    two (`src/parser/combinator/choice.rs:22-25`); dart asserts only that it isn't empty
    (`choice.dart:103`).
  - One alternative already works once the assert goes: the joiner is never called, and the
    failure is that alternative's.
  - None needs a decision. `parse_on` would reach the `expect` at `choice.rs:80`, so it needs a
    failure of its own (something like `failure()`'s, at the current position). To the analyzer
    an empty choice has no children, so it's a terminal in its own first set, as an empty
    `SequenceParser` is, though it never succeeds; `always_succeeds` must say `false`. Or keep
    dart's rule and reject only an empty `Vec`.
  - Leave `choice!` and `choice_unit!` at two or more: in code, one alternative is just the parser.
  - Tests: `choice_parser_rejects_a_single_choice` and `choice_parser_rejects_an_empty_vec`
    (`tests/combinator_tests.rs:534-544`) change to match.

- [ ] Let each parser describe how it runs its children, in place of `sequence_steps` and
  `follow_steps`
  - `children()` is a flat list, so the analyzer has to know from outside how each kind of parser
    runs its children. A kind nobody added a case for is silently treated as a choice, as happened
    with `Skip`, and a custom parser can't describe itself. There are two functions because a flat
    list of steps can't say "repeat": a separated list is `d (s d)*`, which one shortens and the
    other unrolls.
  - Sketch: a `Shape` enum of `Child`, `Seq`, `Choice` and `Repeat { body, min, max }`, returned by
    each parser. `Trim` would be `Seq[Repeat(before), delegate, Repeat(after)]`. Nullability, first
    sets, follow sets and cycle children would all be computed from it, with no special cases for
    `max: Some(1)` or `Trailing`.
  - Wait until the port is done: dart still has both functions in 7.3.0, and matching it keeps the
    remaining analyzer commits easy to port. If it works well here, propose it upstream.

## Not in this plan

- **`optimize` (`7920c02`).** The debug tools' `rebuild` (see "New upstream features") would make it
  possible, but measure first: most of its rules only help grammars the lints already complain
  about. Removing settable parsers, as dart's `optimize` does, would leak memory in recursive rules.
- **Dart only:** the range optimizer (`6fe2a0d`, `e96a596`), `ref` and `resolve` (`3d793e2`, `999730f`,
  `5487660`), and class modifiers (`5453720`, `f848cd0`).
- **Dart only:** `toPattern()` (`lib/src/matcher/pattern.dart`), which makes a parser a Dart `Pattern`.
  Rust's `std::str::pattern::Pattern` is unstable, and `all_matches` already covers the use.
- **Streaming (`8c807d8` through `4c70d2f`).** Dropped by Todd on 2026-12-22: little value, and
  parsing in chunks can give a different result than parsing the same string, since upstream
  returns a match that succeeds at the end of a chunk right away (`letter().plus()` on `"fo"` then
  `"o"` gives `"fo"` and `"o"`). The plan was `parseIterable` as an `Iterator` of results with no
  gaps between them (unlike `all_matches`, which skips gaps), and `ParseDecoderSink` as a struct
  with `push(&str) -> Vec<T>` and `finish()`, skipping the `Stream`/`Converter` glue. Tests would
  come from `test/stream/` (53).
- **Nothing to port:** the docs, CI and test-layout commits.
