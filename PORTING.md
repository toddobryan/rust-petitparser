# Plan

## Where we left off (2026-12-23)

All 1627 tests pass. The 7.3.0 port is finished; its checklist, the bugs we found in our own code
then, and what we left out ("Not in this plan") are in [docs/porting-7.3.0.md](docs/porting-7.3.0.md).

Every example from dart-petitparser-examples is now at `v7.3.0` ([docs/examples.md](docs/examples.md)):
json, math, tabular, uri, bibtex, smalltalk, pascal, Dart and, last, Prolog, whose terms now keep
Dart's `True`, `Value` and `Conjunction` apart; lisp, regexp, markdown and python were ported from
`v7.3.0` to begin with. The Prolog port is on `wip/prolog-7.3.0` until Todd approves it.

Next, Todd to choose: the `Shape` item below, which waited for the port to finish; the
`FnWithText`/`func!` rewrite ([docs/ideas.md](docs/ideas.md)); or failure-path performance
([docs/linter.md](docs/linter.md), "Deferred refactor 2").

Decisions for Todd:
- Dart's file test fetches the Dart grammar's own source from GitHub on every run, as the BibTeX
  test does, since this repository has no `.dart` files to parse. The alternative is a few sample
  files checked in under `tests/`.
- Our `only_if`'s default message quotes the value with `{:?}`, so a `String` comes out as
  `unexpected ""begin""` where Dart says `unexpected "begin"` (found in the Pascal port).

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
    `ParserKind` or its `Debug` string: `NeverEq`, `CharKind` and custom kinds don't hash
    consistently with `==`.
  - Skip `NeverEq` kinds (`Map`, `Constant`, `Epsilon`, `Success`, `Continuation`, `Optional` with
    `otherwise`): they equal only themselves, so they can't have a duplicate.
  - Within a bucket, compare each parser with one member of each class found so far.
  - Use `ptr()`/`identity()` for keys, never `Rc::as_ptr`. Build the classes in `analyzer.parsers`
    order, so the issues match the current rule's exactly; check that on every example grammar.
