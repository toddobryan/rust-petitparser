# Parked and deferred ideas

Moved out of CLAUDE.md on 2026-12-23, so it's read only when needed. Section names in quotes,
such as "What's Implemented", refer to where the text used to be: "What's Implemented" is
[features.md](features.md); "What's Next" is split into [examples.md](examples.md),
[linter.md](linter.md) and [ideas.md](ideas.md); "Storage model" and "Key Design Decisions"
are still in CLAUDE.md, and [design.md](design.md) keeps the storage model's history.

  **Parked (prototyped, reverted): `FnWithText` — capture a mapping function's source text for
  `Debug` output.** The pain point: a `MapParser` (and any function-carrying parser) prints
  `f: "<mapping function>"`, so you can't tell which one you're looking at or what it does — and
  since we deliberately don't implement `Display` for parsers, `Debug` is the only view. Goal: let
  a parser print the actual code of its closure (e.g. `"|c| c.to_digit(10).unwrap() + 1"`) or a
  named function's name (`"add_one"`). Prototyped on `MapParser` only, confirmed working, then
  reverted to keep the linter work clean — captured here so it can be rebuilt.
  - **The appealing-but-impossible API: `p.map(func!(|x| ...))`.** The idea was a wrapper struct
    `FnWithText<F> { f: F, text: Option<&'static str> }` where `func!(closure)` fills `text` via
    `stringify!`, plus a bare closure coercing in through `impl Into<FnWithText<F>>` so both forms
    work. It fails on stable for two independent reasons: (1) you **cannot `impl Fn` on
    `FnWithText`** — that needs the unstable `fn_traits`/`unboxed_closures`, so the wrapper can't
    be a transparent drop-in callable (not actually needed, since combinators own their call site
    and just call `(self.f.f)(x)`); and (2) — the real killer — **`impl Into<FnWithText<F>>`
    breaks closure-parameter inference.** Routing the closure through an `Into` layer means the
    `where F: Fn(T) -> U` bound no longer flows back to pin the closure's parameter type when the
    literal is checked, so `.map(|x| ...)` fails with `E0282` (type annotations needed) on real
    call sites like `rep_sep`'s `.map(|sl| sl.elements)`. Not fixable by rearranging bounds — a
    closure literal needs its *expected type* to be directly `Fn`-shaped, and `impl Into<...>`
    isn't. Forcing `.map(|x: T| ...)` annotations everywhere is a non-starter.
  - **The form that works: a `map!` macro + a text-taking method.** Keep `.map(f)` exactly as-is
    (bare `f: F`, inference intact), add `map_with_text(f, text: Option<&'static str>)`, and a
    `map!(p, |x| ...)` macro expanding to `p.map_with_text(|x| ..., Some(stringify!(|x| ...)))` —
    the closure stays a *direct* argument to a method whose parameter is `F: Fn(T) -> U`, so
    inference works and `stringify!` runs on the same tokens. `MapParser` stores
    `f: FnWithText<F>`; `Debug` prints `self.f.text.unwrap_or("<function>")`. Verified output:
    plain `.map` → `f: "<function>"`; `map!` closure → `f: "|c| c.to_digit(10).unwrap() + 1"`
    (`stringify!` kept it nearly verbatim, not heavily re-spaced); `map!` named fn → `f: "add_one"`.
    Full suite + clippy stayed green. The tradeoff: the nice-print call site is `map!(p, f)`, not
    `p.map(func!(f))` — same info, one macro at the front instead of wrapping the argument.
  - **DECISION (2026-07): do it, design A (force `func!` everywhere), but DEFERRED — it's a large
    rewrite, so it's its own focused pass, not bundled with anything else.** The user wants it
    because it's the only way to *distinguish* the Debug output of different function-taking parsers
    (today they all print `<mapping function>`/`<function>`).
  - **The open inference question is now RESOLVED: forcing `func!` via a *direct* `FnWithText<F>`
    parameter DOES preserve closure inference** (verified with a minimal standalone repro:
    `w.map(func!(|x| x + 1))` compiled with `x` inferred from `T`, method signature
    `fn map<U, F: Fn(T) -> U>(self, fwt: FnWithText<F>)`). The earlier failure was specifically the
    `impl Into<FnWithText<F>>` *layer* — routing the closure through `Into` is what broke the
    `F: Fn(T) -> U` bound from flowing back to pin the closure param; a *direct* `FnWithText<F>`
    argument does not have that problem. So design A is feasible.
  - **The cost that decides scope, flagged when we resolved it: design A is a BREAKING public-API
    change.** With `.map` taking `FnWithText<F>` directly, a bare `.map(|x| ...)` no longer
    compiles — *every* caller (including downstream users) must write `.map(func!(|x| ...))`. Plus
    the internal sweep touches every `.map`/`.map2-12`/`.only_if`/`.only_if_with_factory`/`.flat_map`/
    `.call_cc` site, the `mapN`/`seq! =>` macro expansions, and all example grammars. The
    non-breaking alternative (design B: keep bare `.map`, add a `map!` macro + `map_with_text`
    method, opt-in per site — the `map!(p, f)` form already prototyped) was offered and passed over:
    the user chose A (uniform, every function-parser self-describes in Debug) and accepts the churn
    and the API break. **When picking this up:** it's one big mechanical sweep — change every bare
    `Fn` field (`MapParser.f`, `OnlyIfParser.predicate/factory`, `FlatMapParser`, `ContinuationParser`,
    …) to `FnWithText`, make each method take `FnWithText<F>` directly, update `(self.f)(x)` →
    `(self.f.f)(x)`, wrap every call site (and macro expansion) in `func!`, and fix the example
    grammars. No further inference risk to resolve — it's proven.
  - **Keep this off the equality path** (same trap as the `#[track_caller]` idea): `text` is not
    identity — two `map!(p, |x| x+1)` at different sites have identical text but are different
    closures, so text-equality would false-positive `RepeatedChoice`. `MapParser` equality stays
    conservative-`false` regardless; `FnWithText` is purely for printing. (An alternative discussed
    and passed over: `#[track_caller]` capturing `file:line:col` instead of text — no macro, no
    call-site changes, but gives a location rather than the code.)

  **Deferred: cycle-safe recursive `Debug` for `SettableParser`/`SettableParserRef`.** Surfaced
  while writing `LeftRecursion`'s message (which formats each `analyzer.cycle_set(parser)` member
  via `{:?}`): `SettableParserRef`'s `Debug` just does `format!("{:?}", self.delegate)` on a
  `Weak<...>`, and `std::rc::Weak`'s own `Debug` is hardcoded to always print the literal string
  `"(Weak)"` — it never upgrades, so this is no more informative than the placeholder it replaced.
  The safe-but-uninformative behavior is not an accident to just patch over: naively upgrading and
  recursing into the target risks genuine infinite recursion/stack overflow for a real self-
  reference (`s.set(s.borrow())`), where the target *is* the same `SettableParserRef` being
  printed — `Weak`'s refusal to look past itself is accidentally what keeps today's code safe.
  dart sidesteps this entirely because `Parser.toString()` is just `'$runtimeType'` (shallow, never
  recurses into children) — there's no equivalent "just print the class name" for a `dyn` trait
  object in Rust without hand-building one from `ParserNode`'s existing kind-flags
  (`is_settable`/`is_choice`/`is_sequence`/`is_char`/etc., all already non-recursive one-hop checks
  built for the linter). Two designs discussed, not yet built:
  - Minimal: a `kind_name(&Rc<dyn ParserNode>) -> &'static str` built from the kind flags, used by
    `SettableParserRef::fmt` after `.upgrade()` to print e.g. `"-> SettableParser"` instead of
    `"(Weak)"` — bounded depth 1 always (never calls `{:?}` on the target, just inspects its kind),
    so no recursion risk. Cheap, but still not a full "show me the structure" debug view.
  - Fuller: genuinely recursive `Debug` with cycle detection, so e.g. `dbg!(some_recursive_grammar)`
    prints the real nested structure and only stops with a back-reference marker
    (`"-> #2 (cycle)"`) when it's about to revisit a node already on the current print's path.
    Needs a `thread_local!` `Vec<*const ()>` "currently visiting" stack (reusing the `ptr()`/
    `PtrKey` pattern from `src/reflection/analyzer.rs:8-12` for the identity) — `Debug::fmt`'s
    fixed `(&self, &mut Formatter) -> Result` signature has no room to thread state as a parameter,
    so cross-call state needs either this or a dedicated non-`Debug` pretty-printer function taking
    an explicit `&mut HashSet<*const ()>` (the latter is arguably cleaner — no global mutable
    state — but means callers can no longer just reach for `{:?}`). Must use a `Drop` guard to pop
    the stack on every exit path (including `?`-propagated ones), not manual push/pop, or an early
    return leaves stale entries poisoning later prints in the same thread. For the numbering to be
    legible, both `SettableParser::fmt` and `SettableParserRef::fmt` need to tag their *own* output
    with their push-time stack position, not just detect repeats. Scope question: a cycle can only
    *correctly* close through `SettableParserRef` (the documented `.borrow()`-for-back-references
    rule), so guarding just that type covers every `#[grammar]`-generated grammar; guarding
    `SettableParser::fmt` too is defense-in-depth against someone violating that rule by hand (see
    the next entry — that violation is a real, distinct bug worth its own detector, not just safe
    `Debug` output).
  - Not blocking `LeftRecursion` itself: `Analyzer::cycle_set` already returns the flat,
    deduplicated cycle membership directly (no need to rediscover it by recursing through `Debug`),
    so the minimal `kind_name` option is enough to make that one rule's message useful; the fuller
    recursive design is a bigger, more generally-useful thing (ad hoc debugging of any recursive
    grammar) that doesn't need to gate finishing the remaining linter rules.

  **Deferred, Rust-specific — no dart equivalent, dart has no strong/weak distinction to get
  wrong: detect `s.set(s.clone())` used where `s.set(s.borrow())` was meant.** This is a real,
  easy-to-make mistake given the codebase's own "Rule: use `.clone()` for forward references; use
  `.borrow()` only for back-references" convention (Key Design Decisions) — get it backwards on a
  self/mutual reference and you've built a genuine strong `Rc` cycle: leaks memory forever (never
  reaches refcount 0) and, per the entry above, would stack-overflow on `Debug` print once/if that
  becomes recursive. **Investigated whether this is detectable with today's infrastructure — it is
  not, without a new signal.** The reason: `s.set(s.borrow())` (correct) and `s.set(s.clone())`
  (broken) produce *byte-for-byte identical* `ParserNode::children()` graphs. Traced both by hand:
  in the correct case, `SettableParserRef::children()` upgrades the `Weak` and returns the current
  `RefCell` content, which (post-`.set()`) is the `SettableParserRef` itself — a length-1 self-loop
  at that node's own `Rc::as_ptr`. In the broken case, `SettableParser::children()` reads the same
  `RefCell` (shared via the `.clone()`) and gets back the exact same shape: a length-1 self-loop at
  that node's own `Rc::as_ptr`. `Analyzer`'s whole graph-walk is built on `Rc::as_ptr` identity over
  `children()` — which erases whether an edge was a strong `Rc` or a `Weak` upgrade, so nothing
  built purely on `children()` (including `cycle_set`, which is further scoped to zero-width/
  nullable-prefix reachability for left-recursion specifically — a different, narrower question
  than "is there an unbroken strong cycle anywhere") can tell these two cases apart. To make it
  detectable: add a new `ParserNode::is_weak_reference(&self) -> bool { false }` default,
  overridden `true` only by `SettableParserRef` (the *only* type that can legitimately close a
  cycle — it exists exclusively via `.borrow()`, never by misuse). Then a new rule needs its own
  graph walk (can't reuse `cycle_set` as-is — that one deliberately stops at a sequence's first
  non-nullable child, which is wrong here: a strong `Rc` cycle leaks memory and crashes `Debug`
  print regardless of whether the recursive edge is reachable without consuming input, e.g.
  `s.set(seq2(char('a'), s.clone()).map(...))` parses fine — no `LeftRecursion` issue, the `'a'`
  breaks the infinite-parse-loop concern — but still leaks and still isn't `Debug`-safe) — walk
  *all* children unconditionally, and flag any path that revisits a node already on the current
  path without having crossed an `is_weak_reference() == true` node along that segment. Severity
  probably `Error` (it's an unconditional leak + latent crash, not a style nit). Name TBD (not one
  of the 13 dart rule names, since dart has no strong/weak split to misuse) — something like
  `UnbrokenSettableCycle` or `StrongSelfReference`.
  (`not_with_message`/`neg`/`neg_with_message`/`pattern`/`pattern_ci`/custom-delimiter
  `trim_with`/greedy repeaters/graceful `undefined()` failure/`opt_with`/`continuation`
  (`call_cc`)/`range`/`accept`/`accept_at`/`elements_at` (dart's `permute`, with a `permute`
  alias)/`pick`/`Token::join`/string repeaters (`star_string`/`plus_string`/`times_string`/
  `rep_string`)/`SeparatedList<T, Sep>` typed results with a `Trailing` flag (`rep_with_sep`/
  `star_with_sep`/`plus_with_sep`/`times_with_sep`)/`SeparatedList`'s own utility methods
  (`sequential`/`fold`/`rfold`/`Display`, dart's `sequential`/`foldLeft`/`foldRight`/`toString`,
  see "What's Implemented") are now implemented. `Token::join` is a notable example of why
  `T: Clone`/`Debug` bounds belong on the *method* that needs them, not the surrounding
  `impl<T> Token<T>` block — consuming the input iterator by value to build the result `Vec<T>`
  means `join` doesn't actually need `T: Clone` at all, and an earlier draft that collected into
  a `Vec<Token<T>>` and cloned out of it broke `Token::new` for every other caller by putting the
  bound on the whole block instead.)

  **Idea (2026-12-31, nothing tried): parse a text whose positions start at an offset.** Someone who
  puts several texts together (files, or a REPL's program and entries) can give each one its own range of
  positions, so that a position alone says which text it's in. Today every parse starts at 0, so
  they have to walk the finished tree and move every position in it. It's easy to miss one that's inside a
  value instead of a node's own span, such as the place of a bad escape in a string. With a
  `start_offset` here, `token.range()` would be right from the start.
  - **What's in the way:** `Context::position()` is both the position that's reported and the index
    into `buffer()`. `Context::new(input, position)` doesn't help: its `position` is an index too.
  - **Smaller version, probably the one to try:** `position()` stays the index, so parsers that people wrote
    themselves with `buffer()[position()]` still work. `Context` also carries `start_offset`, 0 by
    default, and only what's reported adds it: `Token`'s `start()`, `end()` and `range()`, the
    `position()` parser, and a failure's position. `Token::input()`, `length()`, `join` and the
    locations need the index, so check each use of `start()` and `end()` inside the crate.
  - **To decide:** what a failure offers, since its `context.position()` would still be the index;
    and whether lines and columns stay relative to the one text (probably, since that's what people
    want to read).
  - **Without any change:** put the texts in one string and use
    `parse_on(&Context::new(&all, start))`. The positions are then right, but only the last text ends where the
    input does, every parse copies all of them, and lines count from the first text.
