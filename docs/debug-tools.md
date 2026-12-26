# Plan: rebuilding parser graphs, and the debug tools

**Finished.** Moved from the repository root to `docs/` on 2026-12-23. "What's Implemented" in
CLAUDE.md is now [features.md](features.md).

Started and finished 2026-12-21. This came before `Indent` in [porting-7.3.0.md](porting-7.3.0.md). One gap is left open: the
`Rc`-wrapper identity problem, under "Our own bugs" in [porting-7.3.0.md](porting-7.3.0.md) and in the step 6 notes below.

Dart's debug tools (`trace`, `profile`, `progress`, `backtrack`, `diagnose`) all call
`transformParser(root, handler)`. That copies the grammar, and the handler wraps each copied node,
usually with `callCC`. We have no way to copy a grammar. Todd decided on 2026-12-21 to add one the
way dart does it: a `rebuild` method on every parser. We considered a hook in the `Rc` blanket impl
instead and turned it down, since a rebuild can later serve `replace` and `optimize` too.

Same rules as [porting-7.3.0.md](porting-7.3.0.md): one box is one commit, Todd writes the code from the hints, Claude
reviews it and writes the tests, and a box is done when its tests are in and `just ci` passes.

## The design

Each parser says only how to rebuild itself from rebuilt children. Everything else is done by
one concrete struct, `Rebuilder`, that is passed down: asking the handler what to do with each node,
remembering what was already rebuilt so shared nodes stay shared, and the settables. Later
transformations change `Rebuilder`, not the 40 parsers.

```rust
// on Parser<T>, in src/core/parser.rs
fn rebuild(self: Rc<Self>, r: &mut Rebuilder<'_>) -> Rc<dyn Parser<T>>;
```

- **`self: Rc<Self>`, not `&self`.** An `Rc<Self>` receiver can still be called on a
  `dyn Parser<T>`. A leaf returns `self`: leaves never change, so the old and new graphs can share
  them, and leaves don't need `Clone`.
- **Required, with no default.** A default can't turn `Rc<Self>` into `Rc<dyn Parser<T>>`, since
  that needs `Self: Sized`. It would also be wrong: a combinator that forgot to override it would
  silently drop its whole subtree from every transformation, the way `Skip` was silently treated
  as a choice by the analyzer.
- **`Rebuilder` is a struct, not a trait.** A struct's methods can be generic over the value type,
  which `transformed` needs. If `rebuild` took a generic handler instead, `Parser<T>` couldn't be
  used as `dyn` any more.
- **The handler sees the original node as an `Rc<dyn ParserNode>`**, so it can use `kind()` and
  `children()`. Its pointer is the identity `Analyzer` uses, so a tool can match nodes to lints.
- **Dart differences to document:** leaves come back as the same `Rc`, where dart's copy makes new
  ones. A replacement is used as it is, as in dart. Each `.borrow()` of a rule is its own node, as it
  is for the analyzer, so a rule can be wrapped once per place it is used.
- **What `transform` can't reach:** the parser `flat_map`'s function returns is built during each
  parse, so it isn't a child, and nothing inside it is rebuilt, replaced or, from step 4, hooked.
  The analyzer has the same blind spot. Dart has no `flatMap`.

## Steps

- [x] 1. Store `MapParser`'s function and `ContinuationParser`'s handler in an `Rc`
- [x] 2. `rebuild` on every parser, with `Rebuilder`, `transform` and `Transformed`
- [x] 3. `Parser<T>` requires `T: Debug`
- [x] 4. `Action::Hook`, `HookedParser` and `trace`
- [x] 5. `profile` and `progress`
- [x] 6. `backtrack` and `diagnose`
- [x] 7. Update CLAUDE.md and [porting-7.3.0.md](porting-7.3.0.md), and tick "debug tools" there

### Step 1: `Rc<F>` in `MapParser`, `Rc<H>` in `ContinuationParser`

A rebuilt `MapParser` needs a second copy of its function, and we can't clone a closure without
adding `F: Clone` to `map()`. These are the only two parsers that hold a function as a bare generic:
`FlatMapParser.f` is a `fn` pointer, and the `KeyedFn`s in `only_if`, `char_if`, `PredicateParser`
and the string repeaters are already `Rc`s.

- `src/parser/action/map.rs:11`: `pub f: Rc<F>`. Build it with `Rc::new(f)` in `ParserExt::map`
  (`src/parser/ext.rs`), and call it as `(self.f)(value)`, which still works through the `Rc`.
  `F` stays a type parameter, so the call is still inlined; this is not `Rc<dyn Fn>`.
- `src/parser/action/continuation.rs:30`: `pub handler: Rc<H>`, built in `ParserExt::call_cc`
  (`src/parser/ext.rs:317`).
- Look for any other place that builds these with a struct literal: `grep -rn 'MapParser {'` and
  `'ContinuationParser {'`. The `mapN` methods go through `map`, so they need nothing.
- The `#[derive(Clone)]` on both structs (`map.rs:8`, `continuation.rs:27`) adds `F: Clone` and
  `H: Clone` bounds, so it was never usable with closures. Replace it with a manual `Clone`
  (`Rc::clone` of each field, no bounds), as `SeqN` has, or delete it if nothing clones these.
- No new tests: this changes no behavior, so the existing ones are the check.

### Step 2: `rebuild`, `Rebuilder`, `transform`, `Transformed`

This is one commit because the method is required: nothing compiles until every parser has it. To
try the settable logic early, put `todo!()` in the combinators you haven't reached yet, but none may
be left at the end.

**The new file, `src/reflection/transform.rs`** (dart's `lib/src/reflection/transform.dart`).
Export `transform`, `Rebuilder`, `Action` and `Transformed` from `src/prelude.rs`, since anyone who
writes a custom parser needs `Rebuilder`.

```rust
pub enum Action {
    /// Rebuild the node.
    Keep,
    /// Use this parser in place of the node, as it is. Holds an `Rc<dyn Parser<U>>`; build it
    /// with `Action::replace`.
    Replace(Box<dyn Any>),
}

impl Action {
    pub fn replace<U: 'static>(parser: Rc<dyn Parser<U>>) -> Self;
}

pub struct Rebuilder<'a> {
    handler: &'a dyn Fn(&Rc<dyn ParserNode>) -> Action,
    /// Original node's address → its result, an `Rc<dyn Parser<U>>`.
    rebuilt: HashMap<*const (), Box<dyn Any>>,
    /// Original `RefCell`'s address → the new `SettableParser<U>`.
    settables: HashMap<*const (), Box<dyn Any>>,
}

impl Rebuilder<'_> {
    pub fn transformed<U: 'static>(&mut self, parser: &Rc<dyn Parser<U>>) -> Rc<dyn Parser<U>>;
    pub fn transformed_settable<U: 'static>(&mut self, cell: &Rc<RefCell<Rc<dyn Parser<U>>>>) -> SettableParser<U>;
}

pub struct Transformed<T> {
    root: Rc<dyn Parser<T>>,
    /// The new settables. The new graph refers to most of them only through `Weak`s.
    owners: Vec<Box<dyn Any>>,
}

pub fn transform<T: 'static>(
    root: &Rc<dyn Parser<T>>,
    handler: impl Fn(&Rc<dyn ParserNode>) -> Action,
) -> Transformed<T>;
```

**`transformed`** returns the new version of an original node, in this order:
1. The key is `Rc::as_ptr(parser) as *const ()`. If `rebuilt` has it, return
   `downcast_ref::<Rc<dyn Parser<U>>>()` of the entry, cloned. That's how a node shared by two
   parents stays one node.
2. Upcast with `let node: Rc<dyn ParserNode> = parser.clone();` and ask the handler. Copy the
   handler reference out first (`let handler = self.handler;`), because `self` is borrowed mutably.
3. `Keep` → `Rc::clone(parser).rebuild(self)`. `Replace(target)` → downcast `target` to
   `Rc<dyn Parser<U>>` and use it without rebuilding. If the downcast fails, panic with a message
   that says the replacement's value type doesn't match the node's: `Action::replace` takes care
   of the `Rc<dyn Parser<U>>` part, but not of `U`.
4. Store the result under the key, and return it.

The originals stay alive for the whole transform, since we hold the root, so their addresses can't
be reused. Only original nodes are keys.

**`transformed_settable`** gets or creates the new settable for a cell. The owner and all its
`.borrow()`s share the cell, so its address is their common identity:
1. If `settables` has the cell's address, return the stored `SettableParser<U>` cloned (a clone
   shares the new cell).
2. Otherwise make `SettableParser::<U>::undefined()` and store a clone **before** rebuilding the
   body. A cycle back to this rule then finds it in step 1, which is what ends the recursion.
3. Clone the body out (`let body = cell.borrow().clone();`), so no borrow is held while rebuilding,
   then `let body = self.transformed(&body);`.
4. Put it in with `*new.delegate.borrow_mut() = body;`, not with `set`. `set` takes
   `impl Parser<T>` and wraps it in another `Rc`, which would add a wrapper node over every rule
   body.

**`transform`** makes a `Rebuilder` with `handler: &handler`, calls `transformed(root)`, and returns
`Transformed { root, owners: r.settables.into_values().collect() }`.

**`Transformed<T>`** stands in for its root, as an `Rc` does: `parse_on`, `fast_parse_on`, `kind()`,
`shape()` and `identity()` all pass through to `root`, so the two are one node (since 2026-12-25;
before, `root` was its only child, and the analyzer panicked on a `Transformed` whose root was a
`Trim`). `rebuild` is `Rc::clone(&self.root).rebuild(r)`, not `r.transformed(&self.root)`, which would
ask the handler about the same node twice and hook the root twice. Write `Debug` by hand to print only `root`. Without `owners`, every
rule reached only through a `.borrow()` would be dropped as soon as `transform` returned, and the
first parse would panic with "SettableParser owner dropped", the same bug `ExpressionBuilder::build` had.

**The parsers.** Every combinator's child field is an `Rc<dyn Parser<_>>`, so each child goes
through `r.transformed(&self.field)`, and every other field is cloned:

| Kind | Parsers | `rebuild` |
|---|---|---|
| Leaves | `CharParser`, `PredicateCharParser` (`character.rs`), `StringParser`, `RegexParser`, `PredicateParser`, `CharacterRepeatingParser`, `EndOfInputParser`, `EpsilonParser`, `FailureParser`, `NewlineParser`, `PositionParser`, `SuccessParser`, `UndefinedParser` (`settable.rs:49`) | `self` |
| One child | `MapParser`, `ConstantParser`, `ContinuationParser`, `FlatMapParser`, `InputParser`, `OnlyIfParser`, `PickParser`, `ElementsAtParser`, `TokenParser`, `UnitParser`, `LabeledParser`, `AndParser`, `NotParser`, `OptionalParser`, `OptionalWithParser`, `PossessiveRepeatingParser` | `Rc::new(Self { delegate: r.transformed(&self.delegate), ..cloned fields })` |
| Several children | `TrimmingParser`, `SkipParser` (before, delegate, after), `LazyRepeatingParser`, `GreedyRepeatingParser` (delegate, limit), `SeparatedListRepeatingParser` (delegate, separator) | the same, once per child |
| `ChoiceParser` | | `choices: self.choices.iter().map(\|c\| r.transformed(c)).collect()`, `joiner: self.joiner` |
| `SeqN` | the `impl_seq!` macro, `sequence.rs:95` | `Rc::new($name { $($field: r.transformed(&self.$field)),+ })` |

`OnlyIfParser`'s fields are private, so its `rebuild` goes in `only_if.rs`, like everything else;
cloning a `KeyedFn` keeps its key, so the rebuilt parser still compares equal to the original.

The special cases:
- **`SettableParser`** (`settable.rs:159`): `Rc::new(r.transformed_settable(&self.delegate))`.
- **`SettableParserRef`** (`settable.rs:213`): upgrade the `Weak` (with the same
  "SettableParser owner dropped" `expect` as `parse_on`), then
  `Rc::new(r.transformed_settable(&cell).borrow())`.
  The ref has to be able to create the new owner itself: in a `#[grammar]` most rules are reached
  only through `.borrow()`s, because the owners are struct fields, not graph nodes.
- **The `Rc<P>` blanket impl** (`src/core/parser.rs:50`): `P::rebuild(Rc::clone(&self), r)`. `self`
  is an `Rc<Rc<P>>`; this rebuilds what the inner `Rc` points at. Its `children()` also skips past
  the wrapper, so `seq2(a.clone(), a.clone())`, whose two parts are separate wrappers around `a`,
  gives two rebuilt nodes, which is how the analyzer already counts it. Write the call with the
  path, `P::rebuild(..)`; with plain method syntax it's easy to call the blanket impl on itself.
- **`#[grammar]`** (`rust-petitparser-macros/src/grammar.rs:178`): `start` is an
  `Rc<SettableParser<T>>`, so
  `r.transformed(&(self.start.clone() as Rc<dyn Parser<#start_type>>))`. The coercion keeps the
  pointer, so `start` is still the node the analyzer sees. The rebuilt graph has
  no grammar struct, just its start rule, so accessors like `g.add_expr()` don't exist on it.
- **`ExpressionParser`** (`src/expression/build.rs:123`):
  `Rc::new(r.transformed_settable(&self.loopback.delegate))`.
  The placeholders are reached through `.borrow()`s, and `owners` keeps them alive.
- **`TabularDefinition`** (`tests/example-grammars/tabular.rs:44`): the template for a custom parser
  with several children; rebuild its four config parsers.

**Tests.** Port dart's six cases from `test/reflection/transform_test.dart` as unit tests in
`transform.rs`, which can use the crate-private `parsers_equal`. Our versions:
- `copy`: a settable set to `lowercase()`, transformed with `|_| Action::Keep`. The root is a new
  `Rc` (not `Rc::ptr_eq`) and `parsers_equal` to the original. Dart checks the child is a new
  object; ours is the same leaf, so assert `Rc::ptr_eq` and say why.
- `root`, `single`: replace the node that is `parsers_equal` to `lowercase()` with `uppercase()`.
  For `root` the output is the target itself.
- `double`: build the sequence as `Seq2 { p1: source.clone(), p2: source.clone() }` (its fields are
  public), not with `seq2`, which wraps each part in its own `Rc` and so has no shared child. The
  output's two children must be the same `Rc`. This is the test of `rebuilt`.
- `loop (existing)`: dart builds a strong cycle; build ours with `.borrow()`s, three settables in a
  ring. The output is `parsers_equal` to the input, and no node of either is in the other
  (`Analyzer::new(..).parsers`, compared by pointer).
- `loop (new)`: replace `lowercase()` with the ring's root; the output is that root, by `Rc::ptr_eq`.

And our own, in a new `tests/transform_tests.rs`:
- Copy an example grammar (expr or JSON), **drop the original**, and parse with the copy: the same
  results, and no "owner dropped" panic. This is the test of `owners`.
- The same for an `ExpressionBuilder` parser and for `TabularDefinition`.
- A replacement inside a grammar changes what it accepts, e.g. swap a rule's `digit()` for
  `letter()`.
- A replacement of the wrong value type panics with the message from `transformed`.
- Transforming a `Transformed` works and outlives both earlier graphs.

Also in this commit, CLAUDE.md: custom parsers must implement `rebuild` as well as `ParserNode`
(the "Storage model" section and the `TabularDefinition` note).

### Step 3: `Parser<T>` requires `T: Debug`

So that `trace` can print every value, as dart does. The hook wrapper is built in `transformed::<U>`,
which only knows what `U` is bound by, and "print it if it's `Debug`, otherwise something else" would
need specialization, which is unstable. Todd decided on 2026-12-21 to require `Debug` of every
parser's value type. `ParserExt` already requires it for every combinator, so in practice the only
values this rules out are a `.map(..)`'s final result, a custom parser's and a grammar's start rule.
Anyone whose value type isn't `Debug` can derive it, or wrap the value in a type that is.

- `src/core/parser.rs:8`: `pub trait Parser<T: Debug + 'static>`.
- **A bound on a trait's type parameter isn't implied** the way a supertrait is. Every generic item
  that names `Parser<T>` or `dyn Parser<T>` has to state `T: Debug` itself, so the compiler will list
  them. The ones without it today:
  - the `Rc<P>` blanket impl, `src/core/parser.rs:53`;
  - `UndefinedParser`, `SettableParser` and `SettableParserRef`, `src/parser/combinator/settable.rs:50`,
    `:121`, `:154`, `:164`, `:206`, `:222`;
  - `MapParser`, `src/parser/action/map.rs:32` and `:44-45`, both its input `T` and its output `U`;
  - `ContinuationParser`'s `ParserNode`, `src/parser/action/continuation.rs:53`;
  - `MatchesIterator`/`MatchesIterable`, `src/matcher/matches.rs:16` and `:51`;
  - `Action::replace`, `transformed`, `transformed_settable`, `transform`, `Transformed`'s two impls
    and the test helpers, `src/reflection/transform.rs`;
  - the test helpers in `src/reflection/equality.rs:47-51`, `tests/reflection_tests.rs:435` and
    `tests/linter_tests.rs`.
- **The user-facing change is `map`'s output.** `ParserExt::map` (`src/parser/ext.rs:54`) gets
  `U: Debug`, and so do `flat_map`'s `T2` (`:421`) and the `mapN` methods (`:491`). That's the
  only place a closure's return type is affected.
- `ParserExt`'s own `where T: Debug + 'static` (`ext.rs:35` and `:463`) stays: its supertrait
  `Parser<T>` has to be well formed there too. You could move it into `ParserExt<T: Debug + 'static>`;
  it means the same.
- The `#[grammar]` macro emits impls for the concrete start type, so it needs nothing, unless an
  example grammar's value type isn't `Debug`; then derive it.
- **Tests.** Nothing new to run, since the change is in the types. Claude adds a `compile_fail`
  doctest on `Parser` showing that `.map(|_| NotDebug)` is rejected, to record the rule.
- **Docs.** In CLAUDE.md, "Key Design Decisions" (the `Parser<T>` signature, and the
  `PhantomData`/`ParserExt` notes) and the release-notes list: a value type has to be `Debug`, like
  the `T: Clone` list says for `Clone`.

### Step 4: `Action::Hook`, `HookedParser`, `trace`

Dart's `trace` (`lib/src/debug/trace.dart`) wraps every node in a `callCC` that reports an event
before and after the node parses. Ours does the same with a third `Action`, which the later tools
reuse: `profile` and `progress` are other hooks.

**Where things go.** A new `src/debug.rs` with `pub(crate) mod hook; pub(crate) mod trace;`, and
`pub(crate) mod debug;` in `src/lib.rs`, laid out like `src/reflection`. Export `Hook`, `Outcome`,
`trace`, `trace_with` and `TraceEvent` from `src/prelude.rs`. Dart puts these in a separate
`debug.dart` library; we have only the prelude.

**`src/debug/hook.rs`:**

```rust
pub trait Hook {
    fn enter(&self, context: &Context);
    fn exit(&self, context: &Context, outcome: Outcome<'_>);
}

pub enum Outcome<'a> {
    Success { context: &'a Context, value: &'a dyn Debug },
    Failure(&'a Failure),
}

pub(crate) struct HookedParser<T> {
    pub(crate) delegate: Rc<dyn Parser<T>>,
    pub(crate) hook: Rc<dyn Hook>,
}
```

- **The hook doesn't get the node.** The handler makes one hook per node, so the hook captures its
  node when it's made, and `enter`/`exit` need only the context.
- **`Outcome` borrows**, from the `ParseResult` that `parse_on` is about to return:
  `match &result { Ok(s) => Outcome::Success { context: &s.context, value: &s.value }, Err(f) =>
  Outcome::Failure(f) }`. `&s.value` turns from `&T` into `&dyn Debug` by itself, which is what
  step 3 was for.
- **`HookedParser::parse_on`**: `enter`, then `delegate.parse_on`, then `exit`, then return the
  result. Don't override `fast_parse_on`: the default calls `parse_on`, so the hooks see the
  calls made by the fast path too, as dart's do (`ContinuationParser` has no `fastParseOn` either).
- **`rebuild`** keeps the hook: `Rc::new(HookedParser { delegate: r.transformed(&self.delegate),
  hook: self.hook.clone() })`. So a traced parser can be transformed again.
- **`children()`** is `vec![self.delegate.clone()]`. **`kind()`** is a new unit variant,
  `NodeKind::Hooked`, not the delegate's kind: a node of kind `Choice` with one child would
  confuse the analyzer. `NodeKind` is matched exhaustively inside the crate, so the compiler lists
  every match to add it to; put it next to `Labeled` each time, since both only pass through to
  their delegate (`always_succeeds.rs:76` and `skip_value_wrappers` in `linter_rules.rs:545` are
  two). A unit variant compares equal when the delegates do, so two hooked copies of equal parsers
  are still equal. The hooks are extra nodes, though, so the lints that look at a parent's child
  (`NestedChoice`, say) don't see through them; lint the original, not a traced copy.
- **`Debug`** by hand, since `dyn Hook` isn't `Debug`: `f.debug_tuple("Hooked").field(&self.delegate)`.

**`src/reflection/transform.rs`:**
- `Action::Hook(Rc<dyn Hook>)`: rebuild the node, as for `Keep`, then wrap it. In `transformed`,
  `Action::Hook(hook) => Rc::new(HookedParser { delegate: Rc::clone(parser).rebuild(self), hook })`.
  The memo in step 4 of `transformed` stores the wrapped parser, so a shared node gets one hook.

**`src/debug/trace.rs`:**

```rust
pub struct TraceEvent {
    /// The original node, the one the handler saw, so it can be matched against the original graph.
    pub node: Rc<dyn ParserNode>,
    /// Where the node was called.
    pub context: Context,
    /// `None` on entry. On exit, the result, with the value as its `{:?}` text.
    pub result: Option<ParseResult<String>>,
    pub level: usize,
}

pub fn trace<T: Debug + 'static>(root: &Rc<dyn Parser<T>>) -> Transformed<T>;
pub fn trace_with<T: Debug + 'static>(
    root: &Rc<dyn Parser<T>>,
    output: impl FnMut(&TraceEvent) + 'static,
    predicate: impl Fn(&Rc<dyn ParserNode>) -> bool,
) -> Transformed<T>;
```

- **Events are owned**, so a test can push them into a `Vec`, as dart's do. The value is formatted
  into a `String` when the event is made, because it can't be kept: it isn't `Clone`, and the
  parser returns it. Formatting every value is slow, but this is a debugging tool.
- **Shared state**, one per `trace` call, in an `Rc`: `struct TraceState { output:
  RefCell<Box<dyn FnMut(&TraceEvent)>>, level: Cell<usize> }`. Each node's hook is
  `TraceHook { node: Rc<dyn ParserNode>, state: Rc<TraceState> }`.
- **The level**: `enter` reports at `level`, then sets `level + 1`; `exit` sets it back to
  `level - 1` and reports at that. Hooks are called in nested pairs, so a counter is enough. Dart
  keeps a `parent` link in each event instead; we leave it out, since the level is all printing
  uses. Add `parent` later if a tool needs it.
- **`output` is `FnMut`**, so calling it needs `borrow_mut`. If `output` parses with the traced
  parser itself, that panics with "already borrowed"; say so in its doc comment. Keep `level` in a
  `Cell`, outside that `RefCell`, so nothing else is borrowed while `output` runs.
- **The handler** passed to `transform`: if `predicate(node)`, return
  `Action::Hook(Rc::new(TraceHook { node: node.clone(), state: state.clone() }))`, else `Keep`.
- **`trace(root)`** is `trace_with(root, |event| println!("{event}"), ..)`. Its predicate skips
  `Settable` and `SettableRef`: they only pass through, and every `.borrow()` of a rule is a node,
  so every rule would show up twice. Dart's grammars have no settables left after `resolve`.
  `trace_with`'s predicate sees every node.
- **`Display` for `TraceEvent`**, like dart's `toString`: two spaces per level, then the node's
  `{:?}` of `kind()` on entry, or the result on exit. Write the success yourself, as
  `Success[{position}={location}]: {value}`: `Success<String>`'s own `Display` would put quotes
  round the value's text. A `Failure` can print with its own `Display`. Use `kind()`, never the
  node's `Debug` (which prints its whole subtree) or `children()` (an original `SettableParserRef`
  panics if its owner has been dropped).

**Tests.** Claude ports `test/debug/trace_test.dart`'s three tests into a new
`tests/trace_tests.rs`, with `identifier = seq2(letter(), word().star())`:
- `success`: `"a"` gives the eight events in dart's order. Each event's node is checked by pointer
  against the original graph (the root, then `root.children()[0]` and so on), which is stronger
  than dart's `isShallowEqualTo`. The values are `'a'` and `[]`.
- `labeled`: the predicate `matches!(node.kind(), NodeKind::Labeled { .. })`, so only the two
  labeled parsers report, both at level 0.
- `failure`: `"1"` gives four events; both failures are at position 0 with `letter()`'s message.

Ours, beyond dart's: the `Display` output for the `success` case; a traced `#[grammar]` with no
settable events in `trace`'s default; tracing a traced parser.

### Step 5: `profile`, `progress`

Two more hooks, in `src/debug/profile.rs` and `src/debug/progress.rs` (dart's
`lib/src/debug/{profile,progress}.dart`). Add both to `src/debug.rs`, and export `profile`,
`profile_with`, `ProfileFrame`, `progress`, `progress_with` and `ProgressFrame` from the prelude.

**First, share `trace`'s default predicate.** All three tools skip settables by default, for the same
reason. Move the closure in `trace` (`trace.rs:138`) into a crate-private
`fn skips_settables(node: &Rc<dyn ParserNode>) -> bool` in `src/debug.rs`, and pass it by name.

**`progress`** is the small one: it reports each call as it starts, and ignores results.
- `#[derive(Clone)] pub struct ProgressFrame { pub node: Rc<dyn ParserNode>, pub context: Context }`,
  with `position()` returning `self.context.position()`.
- `Display`, like dart's `toString`: `"*"` repeated `position + 1` times, a space, then the node's
  `{:?}` of `kind()`. A line shorter than the one before means the parser went back: it's
  backtracking.
- The hook holds its node and an `Rc<RefCell<Output>>`, shared by all the hooks of one call.
  `enter` builds a frame and calls `output`; `exit` does nothing.
- `progress(root)` prints with `println!` and skips settables; `progress_with(root, output,
  predicate)` is like `trace_with`.

**`profile`** counts each node's calls and successes, and times them. It reports once a parse is
over, not as it goes.
- **Each node's hook is its frame**, a crate-private `FrameState` that lives in an `Rc` and
  implements `Hook`:

  ```rust
  struct FrameState {
      node: Rc<dyn ParserNode>,
      count: Cell<usize>,
      success_count: Cell<usize>,
      /// How many calls of this node are running, so a recursive one is timed once.
      nesting: Cell<usize>,
      started: Cell<Option<Instant>>,
      elapsed: Cell<Duration>,
  }
  ```

  `Rc<FrameState>` turns into the `Rc<dyn Hook>` that `Action::Hook` wants by itself.
- **`enter`**: add 1 to `count`; if `nesting` is 0, set `started` to `Some(Instant::now())`; then add
  1 to `nesting`. **`exit`**: add 1 to `success_count` on `Outcome::Success`; take 1 from `nesting`;
  if it's now 0, add `started.take()`'s `elapsed()` to `elapsed`. This is dart's `nesting` and
  `Stopwatch`, and it replaces the stack I suggested earlier: a recursive rule calls its own hook
  again before the first call exits, and only the outermost call should count towards the time, or
  the nested time is counted twice. `Instant` is `std::time::Instant`.
- **The handler** makes a frame for each node the predicate accepts, pushes an `Rc` of it onto a
  shared `RefCell<Vec<Rc<FrameState>>>`, and returns `Action::Hook(frame)`. The handler is called on
  a node before its children, so the frames come out root first, then depth first, which is the
  order dart's tests expect.
- **Reporting at the end.** Dart wraps the whole result in one more `callCC` that calls `output`
  on every frame after the parse returns. Do the same with one more hook around the root: a
  `ProfileReport` whose `enter` does nothing and whose `exit` calls `output` for each frame. To
  put it around the root, add a crate-private method in `transform.rs`,
  `impl<T: Debug + 'static> Transformed<T> { pub(crate) fn hooked(self, hook: Rc<dyn Hook>) -> Self }`,
  which wraps `root` in a `HookedParser` and keeps `owners`. It has to live in `transform.rs`
  because the fields are private there. The report hook is outside the graph, so a recursive root
  reports once per parse, not once per call.
- **What `output` gets**: `#[derive(Clone)] pub struct ProfileFrame { pub node: Rc<dyn ParserNode>,
  pub count: usize, pub success_count: usize, pub elapsed: Duration }`, a copy of the frame's numbers
  when the parse ended, so a test can keep it. Add `failure_count()`, `count - success_count`. Dart
  hands out the live frame instead. Counts keep adding up over every parse with the same parser, as
  dart's do.
- **`Display`**, like dart's: `count`, `success_count`, `failure_count()`,
  `elapsed.as_micros()` and the node's `{:?}` of `kind()`, separated by tabs.
- `profile(root)` prints each frame with `println!` and skips settables; `profile_with(root, output,
  predicate)`. `output` is `FnMut(&ProfileFrame)` in a `RefCell`, as in `trace`. The frames' list
  is a different `RefCell` from `output`'s, so both can be borrowed at once while reporting.

**Tests.** Claude ports dart's into new `tests/profile_tests.rs` and `tests/progress_tests.rs`,
checking nodes by pointer, as `trace_tests.rs` does:
- profile `success`: `identifier` on `"ab123"` gives four frames, root, letter, star and word,
  counting 1/1/0, 1/1/0, 1/1/0 and 5/4/1 (count/successes/failures).
- profile `labeled`: only the two labeled parsers, each 1/1/0, and their `Display` contains the label.
- profile `failure`: on `"1"`, root and letter are 1/0/1; star and word are still reported, as
  0/0/0, since their frames were made when the parser was.
- profile `recursive`: dart's `undefined` set to `choice!(seq!(char('('), rec.borrow(), char(')')).input(),
  char('a').input())`, on `"((a))"`. With settables skipped, the first frame is the choice, the
  rule's body, which every `.borrow()` shares: 3/3/0. Dart checks that `elapsed` has stopped once
  the parse is over; ours is a copy, so check instead that it is no more than the time the whole
  parse took, measured round it. Timing each nested call too would break that.
- progress `success`: eight frames, positions 0, 0, 1, 1, 2, 3, 4, 5, each line starting with one
  more `*` than its position.
- progress `labeled` and `failure`: as dart's.
- Ours: profiling the same parser twice doubles the counts; a profiled `#[grammar]` still parses
  after the original is dropped.

### Step 6: `backtrack`, `diagnose`

Both are new in 7.3.0 (`fa0d387`, `13205cd`), in dart's `lib/src/debug/{backtrack,diagnose}.dart`.
Both report around the whole parse, like `profile`, so both use `Transformed::hooked` for a report
hook whose `enter` **resets** the state and whose `exit` reports. Unlike `profile`'s, their numbers
are per parse, not added up. New files `src/debug/backtrack.rs` and `src/debug/diagnose.rs`; export
`backtrack`, `backtrack_with`, `BacktrackFrame`, `diagnose`, `diagnose_with` and `DiagnosticFrame`.
Both skip settables by default, with `skips_settables`.

**`backtrack`** finds nodes called more than once at the same position: work a reordered or
factored choice could save.
- **Each node's frame is its hook**, as in `profile`: a `FrameState` with `count: Cell<usize>` and
  `hits`, position → calls there (see the next point for its type). `enter` adds 1 to both;
  `exit` does nothing.
- **The worst position, and ties.** Dart's `finalize` picks the position with the most hits, and on
  a tie the one *first visited*, because a dart `Map` keeps insertion order. Todd decided on
  2026-12-21 to match it with `indexmap::IndexMap`, which does too: `hits` is
  `RefCell<IndexMap<usize, usize>>`, `*hits.entry(position).or_insert(0) += 1` in `enter`, and
  finishing walks `hits.iter()` in that order, taking a position only when it beats the best so far.
  `indexmap` is already in `Cargo.lock` (2.15.0, through a dev-dependency); `cargo add indexmap`
  makes it one of ours, under `[dependencies]`, since the library uses it.
- **The report hook**'s `enter` clears every frame; its `exit` makes a `BacktrackFrame` for each
  frame with `duplicate_count() > 0`, sorts them by `duplicate_count` then `max_hits`, both highest
  first (`sort_by(|a, b| b.duplicate_count().cmp(&a.duplicate_count()).then(b.max_hits.cmp(&a.max_hits)))`;
  `sort_by` keeps ties in the order the frames were made), and calls `output` on each.
- **What `output` gets**: `#[derive(Clone)] pub struct BacktrackFrame { pub node, pub count: usize,
  pub unique_positions: usize, pub max_hits: usize, pub worst_position: usize }`, with
  `duplicate_count()`, `count - unique_positions`. `Display` like dart's:
  `count`, `unique_positions`, `duplicate_count()`, `max_hits@worst_position`, kind, separated by tabs.

**`diagnose`** reports the failures that got farthest, with the stack of nodes that were running,
so a deep error isn't hidden behind a choice's own failure. Our choices default to `SELECT_FARTHEST`,
which hides less than dart's `selectLast`, but a `labeled` parent still replaces the message.
- **Shared state**, one per call, in an `Rc`:

  ```rust
  struct DiagnoseState {
      /// The running nodes, outermost first, each with the `sequence` when it started.
      active: RefCell<Vec<(Rc<dyn ParserNode>, usize)>>,
      max_position: Cell<Option<usize>>,   // dart's -1 is None
      failures: RefCell<Vec<DiagnosticFrame>>,
      sequence: Cell<usize>,
      output: RefCell<Output>,
  }
  ```

  Each node's hook holds its node and the state.
- **Why `active` holds the sequence.** Dart keeps `entrySequence` in a local across the
  `continuation` call. Ours is split into `enter` and `exit`, so it has to go somewhere in between;
  hooks are called in nested pairs, so the stack entry is that place. `enter` pushes
  `(node, sequence)`; `exit` reads it back and pops it at the end.
- **`exit`**, on `Outcome::Failure(failure)` (do nothing on success but pop):
  - farther than `max_position` (or none yet): set it, replace `failures` with one frame, add 1 to
    `sequence`;
  - at `max_position`, and `sequence` is still the one this call started with: push a frame, add 1.
    An outer node failing at the same place after an inner one was recorded is skipped this way, so
    only the innermost failures are kept, but siblings (`b`, then `c`, in `ab | ac`) both are.
  - The frame's stack is a copy of `active`'s nodes *before* popping, so it ends with this node.
- **The report hook**'s `enter` resets all four; its `exit` calls `output` on each failure, only
  if the whole parse failed.
- **What `output` gets**: `#[derive(Clone)] pub struct DiagnosticFrame { pub node, pub failure:
  Failure, pub stack: Vec<Rc<dyn ParserNode>> }`, with `position()` and `location()` from the
  failure. `Display`: `{location}: {message} ({kinds, joined with " > "})`.

**A gotcha the tests have to avoid, and the docs should say.** `seq3(.., atom.clone(), ..)` wraps
each `Rc` clone in a new `Rc` (CLAUDE.md's "structural deduplication gotcha"), and the handler sees
those wrappers, so each use of a shared parser gets its own hook and its own frame. Dart's tests
share `atom`, `top`, `hot` and `tie` between choices and expect one frame each. Share them through
the struct literal (`Seq3 { p1: .., p2: atom.clone(), p3: .. }`, as `transform`'s `double` test
does) or through a rule. A rule's body is one node however many `.borrow()`s reach it, and it's what
the default predicate reports. Making the wrapper share its inner node's identity would fix this for
everything, the analyzer included, but changes what the analyzer counts; it's a separate item.

**Tests.** Claude ports dart's into new `tests/backtrack_tests.rs` and `tests/diagnose_tests.rs`,
checking nodes by pointer:
- backtrack: `linear parse produces no frames`; `detects re-parsed shared subparser` (the first
  frame is the `word`, 6 calls at 3 positions, and the `atom` frame is `2\t1\t1\t2@1...`);
  `sorts by duplicateCount then maxHits with predicate` (top, hot, tie); `resets between parses`.
- diagnose: `success` (no frames); `deep failure hidden by outer choice` (two frames at position 3,
  the digit's and the `)`'s, with their stacks; ours fails with the farthest failure's position and
  the `root` label, not dart's `"a" expected`); `multiple failures at farthest position`;
  `labeled predicate` (line 2, column 1); `resets between parses`.

### Step 7: Docs

Move the "Debug tools" and "Big lever" notes in CLAUDE.md's "What's Next" into "What's
Implemented", and tick the item in [porting-7.3.0.md](porting-7.3.0.md). `optimize` stays out, as [porting-7.3.0.md](porting-7.3.0.md) says: measure
first.
