# Plan

## Where we left off (2026-12-23)

All 1496 tests pass on `main`. The 7.3.0 port is finished; its checklist, the bugs we found in our
own code then, and what we left out ("Not in this plan") are in
[docs/porting-7.3.0.md](docs/porting-7.3.0.md). The Python example from `v7.3.0` is done, and the
linter's messages print `kind()` now ([docs/linter.md](docs/linter.md)).

Updating the examples ported before Lisp to `v7.3.0` (Todd decided 2026-12-23): **json, math,
tabular and uri are done** ([docs/examples.md](docs/examples.md)). Next: bibtex (gained a
normalizer), smalltalk (tests rewritten), then Dart and Pascal, which now build ASTs. `git diff
--stat ca5b73a v7.3.0 -- lib test` in the examples clone lists what changed. Lisp, regexp,
markdown and python are already at `v7.3.0`.

Two small gaps with Dart that the JSON port found, for Todd to decide: `end()`'s default message
is `"Expected end of input"` where Dart's is `"end of input expected"` (25 tests expect ours), and
`failure()` produces only `()` where Dart's `failure<R>()` takes the value type.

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
