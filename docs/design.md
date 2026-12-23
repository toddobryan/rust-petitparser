# Storage model: history

Moved out of CLAUDE.md on 2026-12-23, so it's read only when needed. Section names in quotes,
such as "What's Implemented", refer to where the text used to be: "What's Implemented" is
[features.md](features.md); "What's Next" is split into [examples.md](examples.md),
[linter.md](linter.md) and [ideas.md](ideas.md); "Storage model" and "Key Design Decisions"
are still in CLAUDE.md, and [design.md](design.md) keeps the storage model's history.

## The performance tradeoff

**The performance tradeoff (measured, deliberate).** Dynamic dispatch costs **~20% parse time on
backtracking-heavy *recognizer* grammars** (Dart: 73→86 ms / 290→352 ms / 578→694 ms at 40/160/320
units — scale-invariant, since the cost is one vtable hop + lost inlining *per `parse_on` call* and
call count scales with input), and **~0% on AST-building grammars** (Smalltalk: statistically flat).
Build (grammar construction) time is 2–3× (every layer heap-allocs an `Rc`) but in absolute µs,
amortized over all parses → irrelevant. Chosen knowingly: the win is dramatically simpler code,
smaller combinator types, faster compiles, and a near-free `HasChildren`. NOTE: the catastrophic
exponential backtracking some grammars exhibit (e.g. the Dart grammar on real-world input) is an
*orthogonal* no-memoization (non-packrat) property — `ref0`-style object sharing (our
`SettableParser`/`#[grammar]`) avoids combinatorial explosion at graph *construction*, not at
*evaluation*; the `Rc` change does not affect evaluation count at all. Bench harness:
`benches/parse_grammars.rs` (run `cargo bench`; uses criterion, a dev-dependency). The Dart figures
are for the first port's recognizer; since 2026-12-23 the bench runs the `v7.3.0` grammar, which
builds an AST and takes 40/160/320 ms, so don't compare across that change.


## The abandoned alternative

**Abandoned alternative (was branch `rc-everywhere`, commit `e3f3aaf`, since deleted).** The other
way to get `HasChildren` was to keep monomorphized generic storage and widen ~390 call sites with
`Clone + 'static` bounds (so `children()` could `Rc::new(self.delegate.clone())`). Zero runtime
cost but pervasive bound noise. Benchmarked the `Rc` approach against it, chose `Rc` for the
simpler code, and deleted both the `rc-everywhere` and `rc-storage` work branches once `rc-storage`
landed on `main` — this paragraph is the only remaining record of the alternative.
