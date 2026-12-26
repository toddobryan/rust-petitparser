# Plan

## Where we left off (2026-12-26)

All 1653 tests pass. The 7.3.0 port is finished; its checklist, the bugs we found in our own code
then, and what we left out ("Not in this plan") are in [docs/porting-7.3.0.md](docs/porting-7.3.0.md).

Every example from dart-petitparser-examples is now at `v7.3.0` ([docs/examples.md](docs/examples.md)):
json, math, tabular, uri, bibtex, smalltalk, pascal, Dart and, last, Prolog, whose terms now keep
Dart's `True`, `Value` and `Conjunction` apart; lisp, regexp, markdown and python were ported from
`v7.3.0` to begin with.

Default messages now quote in backticks, not Dart's double quotes (Todd decided 2026-12-23), which
also fixed `only_if`'s doubled quotes ([docs/features.md](docs/features.md)).

The `NodeShape` item below is finished (2026-12-25): each parser describes how it runs its children,
and the analyzer computes everything but `always_succeeds` from that. `HasChildren` is now
`ParserNode`, `ParserKind` is `NodeKind`, and both are in `src/core/node.rs`.

Next: "Before publishing 0.1.0", below. What `#[grammar]` should do with attributes, doc comments and
parameters is decided but not started; its box has the hints. Todd put it off for now (2026-12-26),
and the other boxes there don't depend on it.

Decisions for Todd:
- Whether the `FnWithText`/`func!` rewrite ([docs/ideas.md](docs/ideas.md)) goes in 0.1.0. It breaks
  every `.map(|x| ..)` a user has written, so it's before publishing or a breaking release later.
- Dart's file test fetches the Dart grammar's own source from GitHub on every run, as the BibTeX
  test does, since this repository has no `.dart` files to parse. The alternative is a few sample
  files checked in under `tests/`.

The JSON port found two small gaps with Dart, both fixed: `end()`'s and `string()`'s messages are
Dart's now, and `failure()` takes its value type from where it's used, as Dart's `failure<R>()`
does ([docs/features.md](docs/features.md)).

Replace this section at the end of each session.

## How we work

- One box is one Rust commit, unless the item says otherwise. Tick the box in the same commit.
- Todd writes the code from hints and Claude reviews it, unless Todd hands the writing over.
- An item is done when its tests are in and `just ci` passes.
- Read upstream with `git show <sha>` or `git show v7.3.0:<path>`; don't move the clones' HEADs.
  Read upstream files in parts (`grep`, line ranges) unless porting them line by line.
- Lasting notes go in the matching `docs/` file (CLAUDE.md has the index), not in this file.

## Open items

- [x] Let each parser describe how it runs its children, in place of `sequence_steps` and
  `follow_steps`
  - `children()` is a flat list, so the analyzer has to know from outside how each kind of parser
    runs its children. A kind nobody added a case for is silently treated as a choice, as happened
    with `Skip`, and a custom parser can't describe itself. There are two functions because a flat
    list of steps can't say "repeat": a separated list is `d (s d)*`, which one shortens and the
    other unrolls.
  - Sketch: a `NodeShape` enum of `Child`, `Seq`, `Choice` and `Repeat { body, min, max }`, returned by
    each parser. `Trim` would be `Seq[Repeat(before), delegate, Repeat(after)]`. Nullability, first
    sets, follow sets and cycle children would all be computed from it, with no special cases for
    `max: Some(1)` or `Trailing`.
  - Dart still has both functions in 7.3.0. If this works well here, propose it upstream.
  - **Hints (2026-12-24).** In `src/core/node.rs`, beside `NodeKind`, and exported from the prelude:
    `Leaf { nullable: bool }`, `Child(Rc<dyn ParserNode>)`, `Seq(Vec<NodeShape>)`,
    `Choice(Vec<NodeShape>)`, `PositiveLookahead(Box<NodeShape>)`,
    `NegativeLookahead(Box<NodeShape>)` and
    `Repeat { body: Box<NodeShape>, separator: Option<(Box<NodeShape>, Trailing)>, min, max }`.
  - `fn shape(&self) -> NodeShape` on `ParserNode` has no default, so a parser can't forget it. That's
    why it goes in before 0.1.0: adding a required method later breaks every custom parser.
  - `children()` becomes a provided method that lists the shape's parsers left to right, `body` before
    `separator`. That gives today's lists exactly, so the lints and `parsers_equal`, which use
    positions, don't change. It's why `Repeat` holds the separator: written as `d (s d)*`, a
    separated list names both parsers twice, and removing duplicates would make `seq3(p, p, q)`
    and `seq3(p, q, q)` compare equal.
  - `NodeShape::unrolled` rewrites a `Repeat` with a separator as `d (s d)*` and its trailing separator.
    The analyzer calls it once per parser, before the passes, so they never see a separator.
  - `always_succeeds` stays on `kind()`: a shape can't say that a parser may fail after its children
    succeed, as `OnlyIf`, `FlatMap` and `Trailing::Required` do.
  - One commit each:
    - [x] Add `NodeShape` and `shape()` to every parser and the `#[grammar]` macro. An assertion in
      `Analyzer::new` checked that it listed the same parsers as the handwritten `children()`.
    - [x] Make `children()` a provided method, and delete the handwritten ones and the assertion
    - [x] Compute first sets from it, and delete `is_directly_nullable` and `nullable_terminals`. An
      assertion in `Analyzer::new` checked them against the old ones. They differ only for a
      separated list whose element is nullable but which needs a separator, which isn't nullable.
    - [x] Compute cycle children from it, and delete `sequence_steps`. Checked against the old
      version the same way. They differ only for a repeat with a `max` of 0, which never runs its
      body.
    - [x] Compute follow sets from it, and delete `follow_steps` and `SequenceStep`. Checked against
      the old version the same way. They differ only for a repeat with a `max` of 0, and for a
      separated list with a `max` of 1, or of 2 if its element is nullable: the old version treated
      every separated list as `d s d s d`.
    - [x] Make `And` a `PositiveLookahead` and `Not` a `NegativeLookahead`. `char('a').and().star()`
      panics when it matches, and `rule = !x rule` recurses forever, and no lint reported either one,
      because the analyzer thought a lookahead consumes what its delegate does.
    - [x] Find the nullable parsers separately (`nullable.rs`), so that the sentinel in a first set
      means only "look past this". `&y` is nullable, but `&y z` starts with `{y}`, not `{y, z}`.
    - [x] Fix `Transformed` (`src/reflection/transform.rs`): its `kind()` was the root's but its only
      child was the root, so `Analyzer::new` panicked on the result of transforming a `Trim`. It
      passes `shape()` and `identity()` through to the root too now.

- [ ] Before publishing 0.1.0 (checked 2026-12-24 from a separate crate)
  - [x] License: MIT (Todd decided 2026-12-25), as upstream is, so a port has to keep Lukas
    Renggli's copyright notice. There's a `LICENSE` here and one in `rust-petitparser-macros/`, since
    each crate is packaged from its own folder.
  - [ ] Manifests: `description`, `license`, `repository` and `rust-version` (at least 1.88, for
    let-chains) in both; a `version` beside `path` on the macros dependency, without which
    `cargo package` fails; and an `include` list, to leave out `.idea`, `.claude` and `docs/`
  - [x] Macro paths: `#[grammar]`, `choice!` and `seq!` emit bare names, so they only compile where
    the prelude is glob-imported. Emit `::rust_petitparser::prelude::..`, call trait methods as
    `Trait::method(..)`, and add `extern crate self as rust_petitparser;` to `src/lib.rs`, which
    uses `seq!` itself.
  - [x] `#[grammar]` silently drops anything in the module that isn't a `fn`, such as a `use` or a
    `const`; make it a spanned error
  - [ ] `#[grammar]` also drops these without saying so:
    - attributes and doc comments on a rule or on the module, so a `///` on a `pub fn` rule never
      reaches the method users see, and a `#[cfg(..)]` on a rule is ignored
    - a rule's parameters, so using one gives "cannot find value"

    And it panics on `mod foo;` and on a missing `start`, where a spanned error would be clearer.

    Decided 2026-12-26: support what has an obvious meaning and make everything else a spanned error,
    since accepting something later breaks nobody, but changing what's silently ignored could. All
    of it is in `rust-petitparser-macros/src/grammar.rs`. One commit each:
    - [ ] Doc comments, and `#[deprecated]` on a `pub` rule
      - A `pub` rule's docs go on its accessor, a private rule's on its struct field, and the
        module's on the struct, above `#[derive(Debug)]`. `#[deprecated]` goes on the accessor.
      - `fn doc_attrs(attrs: &[syn::Attribute]) -> Vec<syn::Attribute>` keeps those whose path is
        `doc`, and sets `style` to `AttrStyle::Outer`: a `//!` is in the same `attrs` list, and
        `#![doc = ..]` isn't allowed on a struct.
      - Put "does this rule get an accessor?" in an `is_public(f)`, used both by the accessors and to
        choose where the docs go.
      - Not on the `.set(..)` statement, where a doc comment triggers `unused_doc_comments`.
      - Give the generated `new()` a doc comment too, since its user can't.
      - Clippy may now find problems in the example grammars' 109 rule doc comments; fix them there.
    - [ ] Lint attributes, and an error for every other attribute
      - `allow`, `expect`, `warn` and `deny` go on a rule's `.set(..)` statement, where its body ends
        up, and nowhere else, or `expect` would report that it was unfulfilled. On the module, they
        go on the `impl` block that has `new()`.
      - `#[cfg(..)]` on a rule is an error for now: it would have to go on all five things a rule
        generates. On the whole module it already works, because the compiler handles it first.
    - [ ] Errors for parameters and in place of the two panics, and accessors for `pub(crate)` rules
      - A rule is stored once, as a field, so one with parameters has nowhere to live. Message: "a
        rule can't take parameters; move this function outside the module, and pass it any rules it
        needs". The same goes for generics, `where`, `async`, `const`, `unsafe` and `extern`.
      - Dart allows parameters, through `ref1(rule, arg)`. We could add that later.
      - A `pub(crate) fn` rule gets no accessor today, because only plain `pub` is matched.
  - [ ] `assert_success!` and `assert_failure!` need the caller to have `googletest`; use `assert_eq!`
    and `$crate::prelude::Context`
  - [ ] Docs: the README, crate docs (with the `Debug` and `Clone` rules from CLAUDE.md), `ParserExt`
    and `character.rs`. About 360 public items have none; the rest can wait.
  - The macros crate has to be published first.

- [x] Print `kind()`, not the parser's `Debug`, in the linter's messages
  - `format_iterable` (`src/reflection/formatting.rs`) and the `{:?}` in the rules' messages
    (`src/reflection/linter_rules.rs`) print whole subtrees: 1.9 GB of messages from "Duplicate
    parser" on the Python grammar (docs/linter.md). Dart prints each parser's `toString()`, its
    class name and settings. Check the timings again afterwards.

- [ ] Make "Duplicate parser" group parsers before comparing them
  - Low priority: with the messages fixed, it takes 0.93 s on the Python grammar (160 ms in
    release; dart's takes 688 ms on its 1230 parsers). It compares every parser with every other,
    as dart's does.
  - Group once per linter run, not once per `run` call: a lazily built field on `Analyzer`, such as
    `duplicate_classes: OnceCell<HashMap<PtrKey, usize>>` (each class's first member → its size),
    so `run` becomes a lookup.
  - Bucket by a key that equal parsers always share: the kind's `discriminant` and child count,
    for the parser and its children, plus `&str` fields such as `literal` and `label`. Don't hash
    `NodeKind` or its `Debug` string: `NeverEq`, `CharKind` and custom kinds don't hash
    consistently with `==`.
  - Skip `NeverEq` kinds (`Map`, `Constant`, `Epsilon`, `Success`, `Continuation`, `Optional` with
    `otherwise`): they equal only themselves, so they can't have a duplicate.
  - Within a bucket, compare each parser with one member of each class found so far.
  - Use `ptr()`/`identity()` for keys, never `Rc::as_ptr`. Build the classes in `analyzer.parsers`
    order, so the issues match the current rule's exactly; check that on every example grammar.
