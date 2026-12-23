# Plan

## Where we left off (2026-12-23)

All 1438 tests pass on `main`. The 7.3.0 port is finished; its checklist, the bugs we found in our
own code then, and what we left out ("Not in this plan") are in
[docs/porting-7.3.0.md](docs/porting-7.3.0.md). The Python example from `v7.3.0` is done, as
`tests/example-grammars/python/` ([docs/examples.md](docs/examples.md)). Its linter test showed
that two Info lint rules take seconds on a grammar of 2400 parsers; that's noted, not fixed, in
[docs/linter.md](docs/linter.md).

**Next: update the examples ported before Lisp to `v7.3.0`.** `git diff --stat ca5b73a v7.3.0 --
lib test` in the examples clone shows 128 files changed. The Dart and Pascal grammars now build
ASTs, bibtex gained a normalizer, and the json, math, smalltalk, tabular and uri tests were
rewritten (Todd decided 2026-12-23). Lisp, regexp, markdown and python are already at `v7.3.0`.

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
