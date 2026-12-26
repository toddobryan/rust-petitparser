# The analyzer and the linter

Moved out of CLAUDE.md on 2026-12-23, so it's read only when needed. Section names in quotes,
such as "What's Implemented", refer to where the text used to be: "What's Implemented" is
[features.md](features.md); "What's Next" is split into [examples.md](examples.md),
[linter.md](linter.md) and [ideas.md](ideas.md); "Storage model" and "Key Design Decisions"
are still in CLAUDE.md, and [design.md](design.md) keeps the storage model's history.

  ### >>> THE IMMEDIATE NEXT STEP: finish the linter <<<
  The linter infrastructure is now fully landed. **Done so far:**
  - `src/reflection/analyzer.rs` — `Analyzer` struct with DFS graph walk (`parsers` Vec); it
    builds the first, cycle and follow sets in `new()` by calling free functions laid out like
    dart's `internal/` files: `first_set.rs` (fixed-point first sets), `cycle_set.rs` (cycle sets,
    found as strongly connected components with Tarjan's algorithm, so overlapping cycles share one
    set), `follow_set.rs` (follow
    sets, built from the first sets), `nullable.rs` (which parsers can succeed without consuming
    input, not a separate pass in dart), and `utilities.rs` (`is_sequence`, `is_repeating`, `add_all`).
    The sets and the nullable parsers are computed from each parser's `NodeShape`, which `new()`
    unrolls once, so none of them has a case for a particular kind of parser.
    Public API: `new(root)`, `parsers`, `is_nullable(&p)`, `always_succeeds(&p)`,
    `first_set(&p)`, `cycle_set(&p)`, `follow_set(&p)`, `is_followed_by_end(&p)`, `all_children(&p)`,
    `find_path`, `find_path_to`, `find_all_paths`, `find_all_paths_to`. The path searches are in
    `src/reflection/internal/path.rs`, as in dart's `internal/path.dart`: breadth-first for the two
    that return one path, depth-first for the two that return all. The depth-first two return a
    lazy iterator (`depth_first_search`, since 2026-12-22, dart's `sync*` generator), which finds each
    path only when asked and borrows neither the analyzer nor `source`, so their predicate is owned
    (`P: Fn(&ParserPath) -> bool`). `find_path`'s predicate sees the
    whole path, so it can't skip visited nodes and is exponential on a much-shared graph when
    nothing matches; `find_path_to` visits each node once, so prefer it for a known target.
    `always_succeeds` (`always_succeeds.rs`, not in dart) means "never fails", where `is_nullable`
    means "can match empty"; a lint that says a parser always succeeds needs the first. Like
    `first_set`/`is_nullable`, the follow set leaves out the sentinel and `is_followed_by_end`
    reports it, where dart keeps it in the set. Follow sets, and the first sets
    of a `NodeShape::Seq`, filter first-set members with dart's `isNullable` (every
    directly nullable leaf, not just the sentinel; `nullable_leaves` in `Analyzer::new`).
    They differ from dart's in that they respect a repeater's `min` and `max`: with `max: Some(1)` its
    delegate isn't followed by itself, with `max: Some(0)` it never runs, and a separated list has only
    as many separators as it can use, where dart always treats it as `d s d s d`. They also know
    about `Trailing::Allowed` and `Required`. And they know that `And` and `Not` consume nothing, where
    dart thinks each consumes what its delegate does: both are nullable, so `NullableRepeater` and
    `LeftRecursion` see through them. The delegate of an `And` has to come next, so `&y z` starts with
    `{y}`, as in dart; that of a `Not` can't, so `!y z` starts with `{z}`. Every `.borrow()` of a rule is its
    own graph node, so a rule's follow set lives on its body (what `set` stored, `children(&owner)[0]`); the
    follow-set tests in `reflection_tests.rs` query that, and label members by `kind()` in place
    of dart's `expectTerminals`. `PtrKey = *const ()` for Rc identity.
    Sentinel pattern: a private `Rc<dyn ParserNode>` wrapping `EpsilonParser<()>` is seeded into
    first_sets to mean "look past this parser to see what comes next"; NOT in `parsers`, but IS in `by_ptr`.
  - `src/reflection/linter.rs` — `LinterType` (Info/Warning/Error), `LinterIssue`, `LinterRule`
    trait, `linter(root, rules) -> Vec<LinterIssue>` walker.
  - `src/reflection/linter_rules.rs` — `NullableRepeater` and `UnresolvedSettable` rules;
    `ALL_LINTER_RULES` constant. Exported from `prelude.rs`.
  - `tests/linter_tests.rs` — 41 tests covering graph traversal, is_nullable, first_set,
    cycle_set, UnresolvedSettable, NullableRepeater, and ALL_LINTER_RULES smoke tests. All pass.
  - **Key bugs fixed during this work:**
    - `compute_first_sets` seeding: built `p_first_set` but forgot `first_sets.insert(ptr(&p),
      p_first_set)` — silently discarded every seeded first_set before the fix.
    - **Blanket `impl ParserNode for Rc<P>` only delegated `children()`** — all kind-query
      methods (`is_directly_nullable`, `is_sequence`, `is_choice`, `is_repeating`,
      `is_separated_repeating`, `is_settable`, `is_undefined`, etc.) fell through to the trait
      default returning `false`. Root cause: when `p: Rc<dyn ParserNode>` and you call
      `p.is_directly_nullable()`, Rust uses the static blanket impl (which doesn't override it)
      rather than the vtable. Fix: add `(**self).method()` delegation for every method in the
      blanket impl (`src/core/parser.rs`). This was the root cause of ALL is_nullable/linter-rule
      failures — once fixed, 39 of 41 tests passed immediately.
    - `SettableParser::is_undefined()` previously called `self.delegate.borrow().is_undefined()`
      on `Rc<dyn Parser<T>>` — same blanket-impl problem. Now fixed transitively by the blanket
      impl fix above (the borrow gives `Ref<Rc<dyn Parser<T>>>`, and calling `is_undefined()` on
      `Rc<dyn Parser<T>>` now correctly delegates through to the underlying type).
    - `cycle_set()` public method was missing. Added.
  - **Structural deduplication (fixed 2026-12-22):** `seq2(a.clone(), a.clone())` where
    `a: Rc<dyn Parser<T>>` used to give 3 nodes, since `seq2`/`choice!` wrap each argument in
    `Rc::new(arg)` and the analyzer told nodes apart by `Rc::as_ptr`. It now uses
    `ParserNode::identity()`, which an `Rc` forwards to its parser, so it's 2 nodes, as in dart
    (`parsers_rc_share_dedupes`). It also stopped `DuplicateParser` from reporting the two
    wrappers as duplicates.
  - **First-set semantics:** a leaf parser (including `EpsilonParser`) IS inserted into its own
    first_set as a "start parser" (just like a char parser). When epsilon is a child of a
    choice, its own ptr propagates as a non-sentinel entry in the parent's first_set. The
    nullable sentinel is separate. So `choice!(char('a'), epsilon())` has a first_set with 2
    non-sentinel entries (not 1 as might be expected). A sequence leaves such entries out, so
    `seq2(epsilon(), char('a'))` has only the `'a'`.

  **Rule status (13 rules in dart v7.0.2): PORT COMPLETE — 12 implemented, 1 deliberately skipped.**
  - **Done (12):** `NullableRepeater` ✓, `UnresolvedSettable` ✓, `LeftRecursion` ✓, `NestedChoice` ✓,
    `UnreachableChoice` ✓, `CharacterRepeater` ✓, `UnnecessaryFlatten` ✓ (ours: `UnnecessaryInput`),
    `UnoptimizedFlatten` ✓ (ours: `UnoptimizedInput`), `DuplicateParser` ✓, `RepeatedChoice` ✓,
    `OverlappingChoice` ✓, `UnusedResult` ✓. All in `src/reflection/linter_rules.rs`, each with a
    with-issue + without-issue test in `tests/linter_tests.rs`.
  - **From v7.3.0:** `ShadowedChoice` ✓, `UnmergedCharacterChoice` ✓, `NullableLimit` ✓,
    `NullableLookahead` ✓ and `UnreachableOptional` ✓. The last three keep dart's names but check
    `always_succeeds`, not `is_nullable`, so they don't report parsers that can fail.
    `ShadowedChoice` compares character classes with `CharKind::subsumes` instead of dart's range
    tables, and looks through parsers that only change the value (`skip_value_wrappers`). It compares a `Trim` only with another `Trim`
    that has an equal `before` trimmer; dart treats one as a sequence, so it reports choices that can
    still match.
  - **Equality core (landed):** property-carrying `#[non_exhaustive] enum NodeKind`
    (`src/core/node.rs`) returned by `ParserNode::kind()`, deriving `PartialEq` with a `NeverEq`
    marker *struct* (`impl PartialEq { fn eq → false }`) for opaque closure/value variants
    (`Map`/`Constant`/`Epsilon`/`Continuation`/`Success`/`Other`), and `FnKey`s for the
    variants that store a function (`OnlyIf`/`FlatMap`/`PredicateChar`/`Predicate`/`CharacterRepeating`; see
    `only_if` in "What's Implemented"). Build a `KeyedFn` with the crate-private `keyed_fn!`, which
    takes the key before coercing to `dyn`. `structural_eq` + `parsers_equal` (fresh-`seen` wrapper) +
    `is_parser_iterable_equal` in `src/reflection/equality.rs`, porting dart's `isEqualTo`. The
    cycle guard remembers `(left, right)` pointer *pairs* (upstream `97be055`/`34f2476`): an earlier
    left-only guard let a left node, once matched, equal any later right node of the same kind
    (tests in `equality.rs`'s `#[cfg(test)] mod`). `MapParser` (bare generic `f: F`) is the sole conservative-`false`
    case; `PredicateChar`/`Predicate`/`CharacterRepeating`/`only_if` compare `FnKey`s. A `char`
    string repeater (`char('a').plus_string()`) captures its `CharKind` in a closure, so two never
    compare equal, where dart compares the classes. `NodeKind::Other(Rc<dyn CustomNodeKind>)` is the catch-all for custom `ParserNode`
    implementors (`TabularDefinition`): the payload is a `CustomNodeKind` trait object (`Any +
    Debug`, with `impl PartialEq for dyn CustomNodeKind` delegating to `eq_custom`) that lets a
    downstream parser opt into the equality-based lints by defining how two of its kind compare —
    typically a type check (`(other as &dyn Any).downcast_ref::<MyKind>().is_some()`), since children
    are compared by `structural_eq`'s recursion. `AlwaysDistinct` is the ready-made opt-out (never
    equal). This is the *one* place `Any`/downcast lives — isolated to the external-parser extension
    point, keeping the built-in core downcast-free. Tested in `src/core/node.rs`'s `#[cfg(test)]
    mod`; `TabularDefinition` uses a real `TabularKind` (type check) as the in-repo example. The
    `impl ParserNode for Rc<P>` blanket delegates `kind()` through `(**self)`, and the `#[grammar]`
    macro emits `kind()` delegating to `self.start.kind()`.
  - **`UnusedResult` (landed):** finds the children a parser discards (`discarded_children`: the only
    child of `Input`, `Not` and `Constant`, the parts before and after in `Trim` and `Skip`), then uses
    `breadth_first_search_target` to look for a parser below them that `is_result_producing` (`kind()`
    is `Constant`, `Input`, `Map`, `ElementsAt`, `Pick`, `Token` or `OnlyIf`; `cast`/`castList` are
    absent, and all maps count). It leaves out the parser itself, so a recursive `.input()` isn't
    reported for its own result, and `.unit()`, which discards on purpose: grammars share rules such
    as Pascal's `identifier()`, so any rule that uses one and ends in `.unit()` would be reported.
    `Analyzer::all_children` and the `ParserPath`/`find_path` machinery (`src/reflection/path.rs`,
    `internal/path.rs`) are public API; the path searches avoid cycles by `ptr` identity.
  - **`UnnecessaryResolvable`: DELIBERATELY SKIPPED** (like `cast`/`castList`). It's just
    `is_settable()` (no equality needed), but it flags every `ResolvableParser` because dart expects
    you to strip them via `resolve(parser)` before parsing. **Our architecture makes every
    `#[grammar]` rule a `SettableParser` that is load-bearing at parse time** — we have no
    `resolve()` pass and the settables *are* the recursion mechanism, so a faithful port would flag
    every rule in every grammar as a warning. We consciously accepted the "must resolve every
    parser" inefficiency when we chose the all-`Settable` design, so this lint doesn't apply to us.
    Not implemented; no test.
  - **Complete variant list for `NodeKind` (38 variants):** every concrete `ParserNode` impl
    needs a `kind()`. `SeqN`→one `Sequence`, `ChoiceParser`→`Choice { joiner }`; the three repeaters
    (`Possessive`/`Greedy`/`Lazy`) stay distinct; `SettableParser`+`SettableParserRef`→one `Settable`
    (judgment call — merge unless you want owner vs weak-ref to compare unequal); `UndefinedParser`
    is its own `Undefined { message }`. Data variants: `Char { kind: CharKind, message }`,
    `CharRepeating { test: FnKey, message, min, max }`, `Choice { joiner: FailureJoiner }` (fn-ptr,
    not generic → no erasure), `ElementsAt { indexes: Vec<i32> }`, `End { message }`, `Failure { message }`,
    `Input { message }`, `Labeled { label }`, `Newline { message }`, `Not { message }`, `Pick { index: i32 }`,
    `Predicate { predicate: FnKey, length, message }`, `PredicateChar { test: FnKey, message }`,
    `Regex { pattern: String, message }` (via `regex.as_str()` — `Regex` isn't `PartialEq`),
    `{Possessive,Greedy,Lazy}Repeating { min, max }`, `SeparatedRepeating { min, max, trailing }`
    (`Trailing` derives `PartialEq`). `FnKey`: `OnlyIf { predicate,
    factory, message }` (its message compares by text), `FlatMap { f }` (since 2026-12-22). Opaque (`NeverEq` marker, always compare unequal): `Constant`, `Continuation`,
    `Epsilon`, `Map`, `Success`. `Optional { otherwise: Option<NeverEq> }` covers both
    `opt()` (`None`, so equal when the delegates are) and `opt_with()` (`Some`, never equal). Unit: `And`, `Position`, `Sequence`, `Skip`,
    `Settable`, `Token`, `Unit`. **NOTE `SkipParser` and `SeparatedListRepeatingParser` are easy to miss** —
    their `impl … ParserNode` wraps the where-clause so `for TypeName` is on the next line, which a
    `grep "ParserNode for"` skips right past.
  - **Deferred refactor 1 — make `NodeKind` borrow (`NodeKind<'_>`), not own.** Currently
    `kind(&self) -> NodeKind` clones every message `String` (and `CharKind`, `Vec<i32>`, …) into an
    owned variant. Change to `fn kind(&self) -> NodeKind<'_>` with data variants holding `&'a str` /
    `&'a CharKind` / `&'a [i32]` borrowed from `&self` (`message: self.message.as_deref()`), so `kind()`
    allocates nothing. Sound because a `NodeKind` is always compare-then-discard: `structural_eq`
    builds both kinds, compares while both parsers are alive (we hold the `Rc`s), and drops them — no
    kind is ever stored. Only cost is a lifetime param on the enum; `*const ()`/unit variants are
    unaffected. Parked mid-implementation (owned+cloning works for now); revisit for the alloc win.
  - **Deferred refactor 2 — `Option<Rc<str>>` for message storage. RE-EVALUATED: probably NOT
    worth it; do not do it as a blanket sweep without a profile first.** The original idea: every
    parser's `message: Option<String>`/`String` → `Option<Rc<str>>`/`Rc<str>` (`Rc<str>`, not
    `Rc<String>`/`Rc<Option<String>>` — single indirection; `Option<Rc<str>>` keeps `None` free),
    making message clones refcount bumps, with the "real prize" being the parse-time failure path.
    A close look (2026-07 session) found the premise mostly doesn't hold:
    - **The `kind()`-clone motivation is gone** — deferred refactor 1 (borrowing `NodeKind`)
      already made `kind()` allocation-free, so messages no longer get cloned there at all.
    - **The "don't duplicate heap data across shared parsers" motivation is already covered** by
      the whole-parser `Rc<dyn Parser<T>>` storage (see "Storage model"): a reused sub-parser is one
      `Rc` pointed at N times, so its message/`Vec` fields exist *once*. The parse hot path clones
      *zero* parsers (every `parse_on`/`fast_parse_on` is `&self`); construction `Rc`-wraps rather
      than deep-copies. So concrete leaf value-clones (the only thing that would duplicate a message
      `String`) are rare and never on the parse path. Field-level `Rc` is therefore *second-order* on
      top of the already-pulled first-order lever, and doesn't even dedup *separately constructed*
      parsers (`string("x")` in three rules still builds three `Rc<str>`s).
    - **For the failure path specifically, `Rc<str>` can *regress* the hot case.** The most frequent
      failures are char parsers, and `CharParser::message_for` builds a *dynamic, unique-per-failure*
      message via `format!` (the `message: None` default path — the common one; only a custom
      `message: Some(m)` returns a stored clone). Making `Failure.message: Rc<str>` forces that
      `format!` → `String` → `Rc<str>` (`Rc<str>: From<String>` copies into a fresh refcounted
      buffer — **two** allocs where today there's one). `Rc` only helps *static/stored* messages that
      are cloned per failure (predicate/string/failure parsers — colder than char failures).
    - **The real parse-time lever is lazy message construction, not `Rc<str>`.** Most failures are
      built then immediately discarded (a choice drops the first alternative's failure; a repetition
      drops its terminating failure), yet `message_for` runs eagerly *before* `context.failure`. The
      win is deferring message construction until read (e.g. `context.failure(impl FnOnce -> String)`
      or `Failure.message` as `{ Eager(Rc<str>) | Lazy(...) }`), so a discarded failure never runs
      its `format!`. That's a different, more targeted change.
    Bottom line: only pursue `Rc<str>` for non-perf reasons (structs shrink 24→16 bytes per message
    field), and only after a profile shows leaf value-cloning / construction as a real cost. If
    parse-time failure cost is the goal, do the laziness change instead. Measure first — the
    "bites in backtracking-heavy grammars" claim was never benchmarked.
  - **Deferred refactor 3 — collapse the ~18 `is_*` boolean flags into `kind()`. DONE.** All the
    raw `is_*`/`repeating_min`/`input_message` methods were removed from `ParserNode`, the `Rc<P>`
    blanket (now just `children()`+`kind()`), and ~36 per-type overrides; every classification is a
    `matches!(p.kind(), …)`. `is_result_producing` stays as the one derived helper (built on
    `kind()`). Non-1:1 mappings handled: `is_char` → `Char | PredicateChar`, `is_repeating` → all
    four repeater variants, `is_directly_nullable` → a value-dependent helper in `analyzer.rs`
    (`Position | Epsilon | Success | <repeaters with min: 0>`); `repeating_min` was dead and deleted.
    Also **un-merged `Settable`/`SettableRef`** (`SettableParserRef::kind()` → new `SettableRef`
    variant) so `UnresolvedSettable` (reformulated as "owner is `Settable` **and** child is
    `Undefined`") still fires once per unresolved rule, and an owner vs a `.borrow()` of it no longer
    compare structurally equal (fixed a latent `DuplicateParser` false-positive). The historical
    rationale for the refactor is preserved below for context.
    ORIGINAL NOTE (gated on refactor 1, now both done): Now that `kind()` encodes everything the
    `ParserNode` booleans do, the flags (`is_char`/`is_choice`/`is_sequence`/`is_input`/
    `is_repeating`/`is_map_parser`/…) are redundant: `p.is_char()` → `matches!(p.kind(),
    NodeKind::Char { .. })`, etc. **Win:** ~73 override sites across ~30 files removed, `kind()`
    becomes the single source of truth (a parser can't have `is_char()` disagree with `kind()`), the
    `impl ParserNode for Rc<P>` blanket shrinks from ~18 delegations to just `kind()`+`children()`,
    and custom parsers get *safer* (they return `Other`, so every `matches!` correctly yields
    `false` — they can't lie by overriding a flag). **Why gated on #1:** `is_directly_nullable`/
    `is_sequence` run inside the analyzer's fixpoint loops (`compute_first_sets` iterates to
    convergence, hitting them on every node each pass); replacing cheap bools with
    `matches!(p.kind(), …)` while `kind()` is *owned* builds+clones a whole `NodeKind` (message
    `String`s, `CharKind`, `Vec<i32>`) per check just to discard it — a per-check allocation in a hot
    loop. Borrowing `kind()` (refactor 1) makes `matches!` alloc-free, so the trade is only clean
    afterward. **Three non-1:1 mappings to reproduce carefully** (the rest are trivial swaps):
    (a) `is_repeating` covers *four* variants — `Possessive`/`Greedy`/`Lazy` **and
    `SeparatedListRepeating`** (all four override it; forgetting the separated one silently breaks
    `NullableRepeater` for separated repeaters); (b) `repeating_min` extracts the `min` field, so
    it's a `match … { Possessive{min,..} | … => Some(min), _ => None }`, not a `matches!`;
    (c) `is_directly_nullable` depends on field *values* (`min == 0` for repeaters, plus
    `Epsilon`/`Position`/…), so its replacement needs `min: 0` patterns — reproduce its exact
    per-type truth table. **One method resists:** `input_message()` returns a borrowed `&str` from
    `self`, which an owned `kind()` can't hand back — but its only caller does `.is_none()`, i.e.
    `matches!(kind, Input { message: None })`, so just don't try to recover the borrowing accessor
    from `kind()` (after refactor 1 a borrowing accessor works too). The 63 analyzer+linter tests
    cover semantic drift. `is_result_producing` (a default OR of several flags) becomes a `matches!`
    over several variants.

  The kind-flag approach (methods on `ParserNode`) is fully working. The 13 dart classes map to
  `ParserNode` method overrides: `is_repeating`/`is_separated_repeating`/`is_possessive_repeating`/
  `repeating_min`, `is_sequence`/`is_choice`/`is_settable`/`is_undefined`/`is_directly_nullable`,
  `is_char`/`is_string_predicate`/`is_input`/`is_newline`/`is_char_repeating`/`is_map_parser`/
  `is_constant_parser`/`is_token_parser`/`is_only_if` — all already defined on `ParserNode` with
  appropriate overrides in each parser type.

  Other reflection bits: `copy`/`transformParser` are **done** as `rebuild` and `transform` (see
  "What's Implemented"), and so is deep equality (the `NodeKind`/`structural_eq` core landed with
  the linter). Dart's `expectParserInvariants` test helper and `optimize`/`replace`/`resolve` are
  not ported. Regex char parsers are
  no longer in this deferred list — see "Ported dart's regex-backed `PatternParser`" above.

- **Linter messages print `kind()`, not a parser's `Debug` (fixed 2026-12-23).** Before that, on
  the Python example's grammar (2443 parsers), "Duplicate parser" took 3.7 s and "Unused result"
  3.8 s in a release build (5.8 s and 4.4 s in debug); every other rule took under 5 ms. Nearly
  all of it was writing the messages, not finding the issues: the messages print parsers with `{:?}`, and a parser's
  `Debug` prints its whole subtree. A `SettableParserRef` prints the rule it points to and stops
  only at a rule already on the path being printed, so a rule used in 50 places is printed 50
  times. One parser's `Debug` averages 29 MB on this grammar, the two rules' messages total 1.9 GB
  and 1.1 GB, and printing every parser once takes 196 s. Walking the graph is cheap:
  `children()` on every parser takes 0.4 ms. Dart's `Parser.toString()` is the class name plus the
  parser's own settings, never its children; `trace` already prints `kind()` for the same reason.
  `format_iterable` and every rule's message now print `kind()`, so the messages went from 1.9 GB
  to 28 KB, "Unused result" to 2 ms and "Duplicate parser" to 0.93 s (160 ms in release). Don't
  print a parser with `{:?}` in a message: on a big grammar it can be megabytes.
  - What's left of "Duplicate parser" is its comparisons, which are quadratic in dart as in ours:
    dart's takes 688 ms on its own Python grammar (1230 parsers, fewer because its `ref1` shares
    each token parser where ours builds one per call). The PORTING.md item on grouping them is
    the fix if it matters.
  - `Analyzer::new` takes 58 ms in release (651 ms in debug). Dart's takes 4 ms, but only because
    its first, follow and cycle sets are `late final` and get built inside the first rule that
    needs them; counting those, it's about 40 ms.
  - Dart's `linter` skips Info rules unless asked (`excludedTypes: {LinterType.info}` by default),
    so its Python linter test runs the same rules as ours does. Our `linter` has no such default
    and takes the rules explicitly.
