# The example grammars

Moved out of CLAUDE.md on 2026-12-23, so it's read only when needed. Section names in quotes,
such as "What's Implemented", refer to where the text used to be: "What's Implemented" is
[features.md](features.md); "What's Next" is split into [examples.md](examples.md),
[linter.md](linter.md) and [ideas.md](ideas.md); "Storage model" and "Key Design Decisions"
are still in CLAUDE.md, and [design.md](design.md) keeps the storage model's history.

- **Porting `dart-petitparser-examples`** (`/home/toddobryan/code/dart/dart-petitparser-examples`)
  into this repo, as a separate initiative from the test-parity porting below. `json.rs` was our own
  grammar until it was ported from `v7.3.0` (see "json, math, tabular, uri" below), and
  `expr.rs` is still our own. Done so far: **tabular**
  (CSV/TSV) — fully portable with zero new core features since it has no recursive rules (no
  `#[grammar]`/`SettableParser` needed, just plain methods on a `TabularDefinition` struct holding
  `Rc<dyn Parser<String>>` config fields). This also surfaced that `newline()` existed in
  `src/parser/misc/newline.rs` but was never re-exported from `prelude.rs` — fixed.
  `pattern()`/`pattern_ci()` are now implemented (see What's Implemented), which unblocked **bibtex**
  (first as `tests/example-grammars/bibtex.rs`, from `ca5b73a`; replaced by the `v7.3.0` port
  in `bibtex/`, below. The notes here are about the first port — uses `#[grammar]` since `field_string_within_braces`
  recurses for nested `{...}` groups; field name "type" → `kind` since `type` is a Rust keyword;
  `field_string_within_{quotes,braces}` choice arms are typed `Parser<()>` since the surrounding
  `.input_with_message(...)` only cares about consumed span, not value — sidesteps dart's looser
  typing there, which mixes `String` and tuple values in the same `toChoiceParser()` list).
  Dart's bibtex test suite also has a live-network `scg.bib` group (fetches a real ~9600-entry
  file from GitHub, checks size + round-trips every entry) — ported as
  `bibtex::scg_bib_size_and_round_trip` (now `bibtex::parser_tests::..`). Initially `#[ignore]`d, then deliberately un-ignored
  (runs under plain `cargo test`, ~3s) — fast enough that the coverage was judged worth always
  running rather than opting in. Needed adding `ureq` as a dev-dependency (blocking HTTP client,
  matches this project having no async anywhere). `#[ignore]` composes fine with `#[gtest]` if
  this needs to be revisited (e.g. if CI loses network access) — the macro re-emits all of a
  function's existing attributes onto the generated test item, so just stack `#[ignore]`
  above/below `#[gtest]` as normal.
  Next candidates, roughly by size/feature-gap:
  - **uri** done (`tests/example-grammars/uri.rs`) — no recursion, plain top-level functions
    (`uri()`/`authority()`/`query()`), no struct/config needed (unlike `tabular`'s csv/tsv
    variants). Dart's `Map<Symbol, dynamic>` result became concrete `UriParts`/`Authority` structs.
    Dart re-parses the matched authority/query substrings independently (`lib_authority.authority
    .parse(...)`) rather than embedding those sub-grammars in the main parse tree — mirrored that
    directly (`parse_authority`/`parse_query` helpers called from `uri()`'s `.map()`), so no
    recursion or cross-rule sharing was needed there either. Ported all 8 field-checking dart tests
    plus the full 36-URL "url-regex" smoke-test list as one parameterized test.
  - **pascal** — ported again from `v7.3.0` (2026-12-23), as `tests/example-grammars/pascal/`:
    `ast.rs`, `parser.rs` (Dart's `PascalParserDefinition`, which now builds the AST), and one
    test file per Dart test file, all of both. (The first port, from `ca5b73a`, recognised the
    language only.)
    - **AST**: a struct per node with Dart's field names in snake case, and the enums `TypeNode`,
      `StatementNode` and `ExpressionNode` for Dart's sealed classes, plus `SubroutineNode` for
      `BlockNode.subroutines`, which Dart types as `List<PascalNode>`. A literal's `Object?` is
      `LiteralValue` (`Nil`, `Bool`, `Int`, `Float`, `Str`); a number is an `Int` when its text
      is one, as Dart's `num.parse` gives an `int`. A statement's label is a field of each
      statement struct, read from any of them with `StatementNode::label`.
    - **Visitor**: Dart's `PascalNode` base class is `PascalNode<'a>`, an enum of references with
      a variant per node, so `children` can return a `Vec<PascalNode>` without cloning; derived
      `PartialEq` compares what the references point at, which is what Dart's `deepEquals` checks.
      `PascalVisitor<R, C>` has a method per node taking `&mut self` (so a visitor can collect)
      and the context as `Option<&C>`. Each node has `accept` and `children`, and so does
      `PascalNode`. The `nodes!` macro writes the enum, the trait and each `accept`; `children!`
      gathers a node's children from fields that hold a node, an `Option` of one or a `Vec`.
    - **Grammar**: rules in Dart's order; `type` is `pascal_type` (a Rust keyword) and `constant`
      is `pascal_constant` (`ParserExt::constant` would be found first). Dart's `token(String)` is
      a function outside the module given `spacer`. Dart collects the words passed to `token`
      into `_keywords`; here they're the list `KEYWORDS`, and `token` panics on a word missing
      from it. Dart's records are small types (`Accessor` for a variable's `[..]`, `.field` and
      `^`). An integer that doesn't fit 64 bits panics, as Dart's `int.parse` throws.
    - **Dart's quirks, checked against Dart itself and pinned by tests:** `simple_expression`
      joins its optionally signed terms with `+` and keeps each sign as a unary node, so `a - b`
      is `a + (-b)`, `1 + 2` is `1 + (+2)`, and `a b` is `a + b`; `or` binds tighter than the
      signs. Keyword tokens match in any case, but `identifier` rejects only the lowercase
      keywords, so `BEGIN` is a name: `begin END.` fails (`END` is read as a call), and so does
      `x := 1 END` (read as `1 + END`).
    - Unchanged from the first port: `trim_with` repeats each trimmer, as Dart's `trim` does, so
      `token` passes the bare `spacer` (a `.star()` would panic with "must always consume"). The
      relational operators are now in Dart's new order, `<=` and `<>` before `<`, which fixes the
      old one's `<` shadowing `<=`.
    - `comparestrings` keeps Dart's adjacent string literals as written: two lines join without a
      newline (`t: string;begin`), which Pascal accepts.
  - **`ExpressionBuilder`/`ExpressionGroup` core feature: done** (`src/expression/{builder,group}.rs`,
    exported via prelude). dart-petitparser's `ExpressionBuilder` (`primitive`/`group`/`wrapper`/
    `prefix`/`postfix`/`left`/`right`/`optional` precedence-climbing API) — a real new abstraction,
    not a one-off translation. Tested via `tests/expression_tests.rs` (49 tests, ported from dart's
    own core-feature test `test/expression_test.dart` — *not* `dart-petitparser-examples`' simpler
    `math_test.dart` — since dart's own test has zero dedicated `ExpressionGroup` unit tests and
    instead exercises every feature, including two wrappers on one group, postfix, and the
    `optional()` assert-failure case, entirely through the public `ExpressionBuilder` API).
    `dart-petitparser-examples`' actual **math.dart example: done**
    (`tests/example-grammars/math.rs`) — confirmed small once the builder/group machinery
    existed: AST (`Expr::{Value,Variable,Application}`), `common.dart`'s constant/function
    tables, and the `ExpressionBuilder<Expr>` wiring, plus all 11 portable `math_test.dart`
    groups (skipped `linter` then; added with the `v7.3.0` update below). Notable adaptations:
    - `Application`'s third field is a plain `fn(&[f64]) -> f64` rather than dart's
      `Function`/`Function.apply(function, args)` dynamic dispatch — Rust has no runtime-variadic
      apply, and `create_binding`'s switch on `arguments.length` only ever produces 1- or 2-arg
      applications anyway, so a slice-taking function pointer covers every case dart's `functions1`/
      `functions2` maps do, without needing separate 1-arg/2-arg closure types.
    - Added an actual `Display for Expr` (`Value{v}`/`Variable{name}`/`Application{name}`,
      mirroring dart's three `toString()` overrides) instead of leaving `Application`'s `name`
      field unused — dart's test calls `ast.toString()` after every `verify()` (a trivial
      "doesn't throw" check, since dart's `toString()` can't return null); ported as
      `result.value.to_string().is_empty()` being false inside the shared `verify_with` helper,
      which both exercises `Display` on every case and gives the otherwise clippy-flagged-dead
      `name` field a real reason to exist.
    - Dart's `verify(input, result, {variables = const {}})` named/defaulted parameter became two
      functions instead of one — `verify(input, expected)` (the common no-variables case) and
      `verify_with(input, expected, &HashMap<String, f64>)` — since Rust has no default arguments.
    - Dart's `expect(() => verify('x', double.nan, variables: {}), throwsArgumentError)` (evaluating
      an unbound variable throws) is its own `#[should_panic(expected = "Unknown variable: x")]`
      test (`variable_unknown_panics`) rather than folded into `variable()`'s other (non-panicking)
      assertions — `#[should_panic]` applies to the whole test function, so a mixed-outcome test
      can't be expressed in one `#[gtest]` fn the way dart's single `test('variable', ...)` block
      can mix a normal call and an `expect(() => ..., throwsArgumentError)` closure.
    - One clippy false-positive: `verify("3.141", 3.141)` (a literal decimal-parsing test, ported
      verbatim from dart) trips `clippy::approx_constant` purely because `3.141` is lexically close
      to `PI` — scoped `#[allow(clippy::approx_constant)]` on `number()` rather than changing the
      test value, since the literal is intentionally arbitrary, not a botched constant.
    Several real bugs surfaced while writing `expression_tests.rs`'s ~1000
    lines, found by checking every position/message against the real `dart` SDK (`dart test
    test/expression_test.dart` and ad hoc scratch scripts) rather than hand-deriving them:
    1. **`ExpressionBuilder::group()` silently discarded every registered operator.** It returned
       an owned `ExpressionGroup<T>` cloned into `self.groups` *before* the caller had a chance to
       call `.prefix()`/`.left()`/etc. on it — so every mutation landed on a throwaway snapshot,
       and `build()` always folded over empty, no-op groups. Caught with a probe test
       (`.left('+', ...)` registered, then `"1+2"` parsed as `1.0` instead of `3.0` — the `+` was
       never recognized at all). Fixed by returning `&mut ExpressionGroup<T>` borrowed from
       `self.groups.last_mut()` instead. Rode along: `ExpressionBuilder::build` changed from
       `&mut self` to consuming `self` by value, since that's what let `group()`'s fix work
       cleanly and also removed the `.clone()`s `build()` previously needed just to move `self
       .groups`/`self.primitives` out from behind a `&mut self` borrow.
    2. **`ExpressionBuilder::build()` returned the wrong value, leaking a dangling weak reference.**
       After `self.loopback.set(parser)`, it returned `parser` directly instead of `self.loopback`.
       Since `build(self)` consumes the whole builder — including `self.loopback`, the *only*
       strong `Rc` keeping the shared `RefCell` alive — returning anything other than `loopback`
       itself meant that `Rc` got dropped the instant `build()` returned. Every `SettableParserRef`
       embedded in the tree (e.g. inside a `wrapper()`'s recursive sub-parser) instantly became
       dangling, surfacing as `.expect("SettableParser owner dropped")` panics the moment anything
       actually recursed (e.g. parsing `"(1 + 2)"` — non-recursive inputs like `"1+2+3"` never hit
       it, which is why a quick sanity check across a few inputs, not just one, mattered). Fixed by
       returning `self.loopback` itself (which already delegates to `parser` after `.set()`) —
       behaviorally identical, but now the caller holds the strong owner for exactly as long as
       they use the returned parser. Not the same class of bug as the `T: Clone` story elsewhere in
       this doc — that one is about *value* reproduction; this one is about *parser object*
       lifetime, a cost specific to choosing `Rc`/`Weak` over dart's GC.
    3. **`choice_of`'s default failure-joiner didn't match dart's.** Checked dart's source directly:
       `ChoiceParser`'s default `failureJoiner` is `selectLast` (always the failure of whichever
       alternative was tried *last*, regardless of how far any other alternative actually got) —
       confirmed by tracing why dart reports `'('` as failing with `'number expected'` at position
       0 (not the seemingly-more-obvious position 1, where the paren-wrapper's own recursive
       attempt actually bottoms out) and verifying against the real dart SDK. Our `choice!`
       defaults to `SELECT_FARTHEST` instead — a deliberate, pre-existing, unrelated choice for the
       rest of the library, not something to change globally. Fixed narrowly: the internal
       `choice_of` (used only by `ExpressionBuilder`/`ExpressionGroup` to build dart's
       `buildChoice`-equivalent) sets the joiner to `SELECT_LAST`, which always keeps the later
       failure and so matches `selectLast`.
    4. **`build_right`'s repetition shape didn't match `build_left`'s (or dart's).** `build_left`
       correctly parses "term, then zero-or-more `(op, term)` pairs" (`seq2(inner, seq2(op,
       inner).star())`), mirroring dart's `inner.plusSeparated(sep)`. `build_right` instead parsed
       "zero-or-more `(term, op)` pairs, then one mandatory final term"
       (`seq2(seq2(inner, op).star(), inner)`) — equivalent for fully-valid input, but with a
       different backtracking boundary: a *greedy* `.star()` of `(term, op)` pairs has nothing to
       give back to the mandatory trailing term once it's consumed everything, so a trailing
       dangling operator (`"1 ^ 2 ^"`) or an exact-multiple-of-pairs input (`"ab"` against
       `epsilon_with(())`-based right-recursion) caused a hard failure instead of gracefully
       succeeding with whatever had already matched (dart backtracks the *whole* failed `(sep,
       inner)` unit, never committing the dangling separator at all). Fixed by restructuring
       `build_right` to the same "term, then `(op, term)*`" shape as `build_left`, with the fold
       itself reversed (pop terms/ops from the end in lockstep) instead of the repetition shape.
       Caught by two test failures (`pow_error`'s `"1 ^ 2 ^"` case and `builder_epsilon_right`),
       both of which disappeared once the shape was fixed — no other tests regressed.
  - **prolog** — ported again from `v7.3.0` (2026-12-23); the first port, from `ca5b73a`, is
    [porting-7.3.0.md](porting-7.3.0.md), step 1. `tests/example-grammars/prolog/` mirrors
    upstream's two files: `evaluator.rs` (the database, rules and nodes, which were `ast.rs`) and
    `parser.rs` (`prolog_parser_definition` → `PrologParserDefinition`), with `tests.rs` for
    `prolog_test.dart`.
    - **Dart's term classes are a private kind.** Dart's `Term` has the subclasses `True`, `Value`
      and `Conjunction`, which answer a query and substitute differently. The first port told
      them apart by name (`"true"`, `","`), so a body written `foo :- true.` answered `foo`; in
      Dart it doesn't, since the parser makes a plain `Term` named `true` and only a fact's body
      is `True` (`a_written_true_is_an_ordinary_goal`, checked against Dart). Now `Term` has a
      private `Kind`, made by `Term::new`, `Term::truth`, `Term::value` and `Term::conjunction`,
      with `name()` and `arguments()` to read it.
    - **Equality and hashing**: terms are equal when they're the same kind with the same name and
      arguments, and `Hash` agrees. Dart's equality depends on which side asks (a `Term` named `a`
      with no arguments equals the `Value` `a`, not the other way round), which `PartialEq`
      can't be. No query result depends on it. Variables are equal by name, as in Dart.
    - **Variables**: Dart tells them apart by object identity, its parser keeping a scope that
      gives the variables of one name in a rule, or in one `termParser` parse, the same object.
      Here `Variable::new` gives each variable a new id, and after a rule or a query is read, those
      of one name but `_` take the first one's id (`share_variables`). So hand-built variables of
      one name are distinct, as Dart's are. Dart's map callbacks with `hasSideEffects: true`
      aren't needed.
    - `Database::parse` and `Term::parse` return a `Result` where Dart's throw, and use a
      thread-local definition each, as Dart's `rulesParser` and `termParser` are globals. A
      query returns a `Vec` where Dart's returns a lazy `Iterable`. Dart's `token(string)` message
      has no quotes (`) expected`).
    - Not ported: "rules map and lists are unmodifiable" (ours are private, with no way to change
      them), "token helper rejects invalid parser type" (our `token` is typed), and
      `test/bin/prolog_test.dart` (the command line; see the decision at the end of this list).
  - **lisp** — done (`tests/example-grammars/lisp/`, from `v7.3.0`, 2026-12-22; all of
    `test/lisp_test.dart` and the two `evalInteractive` tests from `test/bin/lisp_test.dart`).
    Dart's `dynamic` values became a `Value` enum (`Null`, which is also the empty list, `Bool`,
    `Number`, `String`, `Name`, `Cons`, `Quote`, `Function`). `Number` is dart's `num`: `Int(i64)`
    or `Float(f64)`, ints wrap on overflow, `/` always gives a double, `%` is Euclidean, and
    `1 == 1.0`. Names are interned in a thread-local set, so equal names are the same `Rc`, as
    dart's `identical` test checks. A `Cons` holds `RefCell`s, for `car!` and `cdr!`. Evaluation
    returns `Result<Value, LispError>`, with one variant per thing dart throws (`Parse`,
    `Argument`, `State`, `Type` for dart's `TypeError`s and `NoSuchMethodError`s, and
    `DivisionByZero`). Natives are plain `fn`s, except `print`, a closure over its `Printer`.
    `NativeEnvironment`/`StandardEnvironment` are the functions `native_environment(_with)` and
    `standard_environment`. Dart's `ref2(bracket, ..)` became three rules (`parens`, `brackets`,
    `braces`) calling a free `bracket` function, so `atom_choice` and `list` share them as dart's
    cached `ref2`s do, and the rule `string` is `string_value`, since it would hide the prelude's
    `string()`. Environments live in a `Heap` (a `RefCell<Vec<Frame>>`) and an `Environment<'h>`
    is a `Copy` handle, the heap and an `EnvId` index, so make a `Heap` first and pass it to
    `native_environment(_with)`. A lambda keeps only its environment's `EnvId` and gets the heap
    from the environment it's called in. Holding environments by `Rc` made every function bound in
    the environment it was made in an `Rc` cycle (2026-12-23); now dropping the heap frees them all
    (`dropping_the_heap_frees_functions`), but nothing is freed before that, so each call adds a
    frame for the heap's lifetime. A list made circular with `car!`/`cdr!` still leaks. Not ported: the command line around
    `evalInteractive` (no binary; see the decision at the end of this list) and the `hashCode`
    check (`Value` isn't `Hash`). The linter test passes with only "Duplicate parser" left out, as
    in dart.
  - **dart** (the grammar, not this project) — ported again from `v7.3.0` (2026-12-23), where it
    became a Dart 3 grammar that builds an AST. Upstream split it into `ast.dart`, `grammar.dart`
    and six mixins (`lexical`, `types`, `patterns`, `expressions`, `statements`, `declarations`).
    Ours is `tests/example-grammars/dart/`: `ast.rs`, `parser.rs` (one `#[grammar]`,
    `dart_grammar_definition` → `DartGrammarDefinition`, with the rules in Dart's order, file by
    file, and `parse_dart`), `ast_tests.rs` and `parser_tests.rs` (the six grammar test files,
    `linter_test.dart` and `file_test.dart`). The first port, from `ca5b73a`, recognised the
    older grammar and returned `()` from every rule.
    - **AST**: a struct per node with Dart's field names in snake case (`type` is `r#type`), and
      an enum for each sealed base class (`DeclarationNode`, `DirectiveNode`, `StatementNode`,
      `PatternNode`, `ExpressionNode`, `CollectionElementNode`, ...), from the `node_enum!` macro
      that also gives `From` and `Display`. `ParameterNode`'s shared fields are accessors on the
      enum (`parameter_field!`), as are `FunctionBodyNode::is_async` and `TypeNode::is_nullable`.
      `Display` is Dart's `toString`.
    - **Grammar**: `type` → `dart_type` (a Rust keyword) is the only rename. Dart's rules that
      take arguments (`token`, `keyword`, `_optionalTypeListClause`) are functions outside the
      module, given the rules they use; Dart's records are small structs or type
      aliases in `parser.rs`. Where Dart pads a `seqN` with `epsilon()` or nests one to stay
      within 8 parts, ours lists the parts flat. The expression grammar is an `ExpressionBuilder`
      built inside the `expression_builder_parser` rule; its callbacks get references, so they
      clone their operands, which is quadratic on long postfix chains.
    - **Dart's quirks, checked against Dart itself:** a function or method declaration drops its
      `async`/`async*`/`sync*` modifier, and so does `function_expression`, so `is_async` is
      always false; adjacent simple strings join into one with `is_raw: false`; a plain `'abc'`
      comes through `interpolated_string` with its escapes unprocessed.
    - The file test can't parse this repository's Dart files, as Dart's does, since there are
      none: it fetches the Dart grammar's own eight source files at `v7.3.0` from GitHub on every
      run, as the BibTeX test fetches `scg.bib`. Not ported: "token helper rejects invalid token
      input", which checks that Dart's untyped `token(123)` throws. Dart's `3.14` in the AST test
      is `2.75`, since clippy takes it for pi.
    - All 152 `.dart` files of the examples repository at `v7.3.0` parse, as in Dart. The benchmark
      (`benches/parse_grammars.rs`) parses its input about twice as fast as the first port did
      (40/160/320 ms at 40/160/320 units), though it now builds an AST; its `catch (a b, c d)`
      became `catch (a, b)`, which Dart 3 requires.
    - **The `.unit()` convention**, from the first port and still the rule everywhere: use
      `.unit()` in place of `.map(|_| ())` or `.constant(())`. Only `.unit()` compares equal to
      another one over an equal delegate, and only it isn't a result to `UnusedResult`. The
      `UnitConstant` lint (not in dart) reports `.constant(())`. A choice whose alternatives
      aren't all `()` is `choice_unit!`, not `.unit()` on each.
  - **smalltalk** — done (`tests/example-grammars/smalltalk/{ast,mod}.rs`, ~60 rules via
    `#[grammar]`, 37 test functions covering all 150 `verify(...)` cases from dart's
    `test/smalltalk_test.dart` plus the `start`/full-method smoke test). Unlike the first Dart port, this
    grammar *does* build a real AST (smalltalk_test.dart's matchers inspect `.value`/`.name`/
    `.receiver`/`.selector`/`.selectorType`/`.arguments`/etc.), so the value-erasure trick doesn't
    apply here.
    - **One grammar, not two.** dart keeps `SmalltalkGrammarDefinition` (pure recognizer) and
      `SmalltalkParserDefinition extends ...` (AST-building override) as separate classes, then
      `verify()` runs both per case. Since the AST-building `.map()` never changes success/failure
      (only the returned value), a second, value-erased ~50-rule copy of the same grammar would
      carry no test signal beyond what the AST-building version's success already implies — built
      one grammar producing real AST values directly, and folded dart's "grammar" sub-test (just
      checks parsing doesn't throw) into the "parser" sub-test's success check.
    - **AST design**: a single recursive `Node` enum (`Literal`/`Variable`/`Assignment`/
      `Message`/`Cascade`/`Array`/`Block`/`Return`) plus separate `Method`/`Pragma`/`Sequence`/
      `Literal` types (`tests/example-grammars/smalltalk/ast.rs`) — a deliberate simplification of
      dart's class-per-node-type hierarchy (`ValueNode`/`MessageNode`/`CascadeNode`/etc., all
      `extends`/`with` mixins). Token bookkeeping (dart's `IsSurrounded.beforeToken/afterToken`,
      `BlockNode.separators`, `CascadeNode.semicolons`, `HasStatements.periods`) and the
      `Visitor`/`NodeCollector` machinery are both dropped — confirmed first that
      `smalltalk_test.dart`'s matchers never inspect any of that (only the logical shape), and
      that `NodeCollector.allNodes(ast)`'s one use (a non-empty check) is trivially true for any
      parsed AST, so neither carries any test signal here. dart's `selectorType` is a getter
      derived from the selector string and argument count at read time; ported as a constructor-
      time computation (`selector_type_of`) instead of a separately-threaded flag.
    - **Dynamic-list flattening sidestepped entirely.** dart's `buildUnary`/`buildBinary`/
      `buildKeyword`/`addTo<T>` exist because petitparser's untyped combinators return raw nested
      `List<dynamic>`s that have to be walked and filtered by runtime type at AST-construction
      time. Our statically-typed `seqN`/`mapN` combinators already produce exact tuples — every
      "message part" rule (`unary_message`/`binary_message`/`keyword_message`) returns a plain
      `(String, Vec<Node>)` tuple directly, and `build_message`/`build_cascade`/`build_assignment`
      (mirroring dart's `buildMessage`/`buildCascade`/`buildAssignment`) fold those tuples with no
      flattening step at all.
    - **`token(source, message)`'s dynamic dispatch became two statically-typed helpers.** dart's
      single `token()` checks at runtime whether its argument is a `String` or a `Parser`
      (`ArgumentError` otherwise — not ported, unreachable under static typing). Split into
      `token_str` (literal punctuation/keywords, always erased to `()`, same shape as the first
      Dart port's helper of the same name) and `token_parser` (value-preserving generalization
      that port never needed, since it erased everything to `()` but smalltalk's AST needs real
      values out of identifier/selector/number/string tokens).
    - **Numbers computed directly, not string-built-then-reparsed.** dart's `buildNumber` parses a
      *string* assembled from the matched span (`numberToken().value`) back through
      `num.parse`/`int.parse`. Ported as direct `f64` computation while parsing instead (radix
      integers via `i64::from_str_radix`, decimals via `"{int}.{frac}".parse()`) — same result, no
      round trip. The one exception is a float with an exponent: `m * 10f64.powf(e)` rounds twice
      (`1.5q-1` came out 0.15000000000000002), so `float()` formats `"{m}e{e}"` and parses that
      once, as dart does.
    - **Updated to `v7.3.0` (2026-12-23).** Two grammar changes: an exponent's `-` is optional now
      (`seq2(char('-').optional(), decimalInteger)`, so `2.5e3` parses; before, only negative
      exponents were reachable), and `scaledMantissa` tries `mantissa` before `decimalInteger`, so
      `1.5s2` parses instead of stopping after `1`. New tests: NumberLiteral13-18, the linter
      (non-Info rules, which is what dart's `linter` runs by default; dart's "parser linter" lints
      the same grammar again, so one test covers both), and dart's "negative syntax edge-cases"
      group, each checking both parse paths. The rewritten dart tests use `checks` matchers
      (`smalltalk_checks.dart`) that still look only at the logical shape, so the simplified AST
      stands. Not ported: the `token(123)` test, which throws on a non-string, non-parser argument
      that static typing rules out.
    - **`binary()` uses `one_of(...)`, not `pattern(...)`.** dart's binary-selector-character rule
      is `anyOf(r'!%&*+,-/<=>?@\|~')` — an exact character *set* (`anyOf`, our `one_of`), not a
      range-based char class. Using `pattern(...)` here instead would have been a real bug: that
      literal char sequence contains `,-/` and `@\|`, which a range-aware `pattern()` parser could
      misread as range syntax (comma-to-slash); `one_of`'s exact-set semantics sidestep that
      entirely. Caught during design, before writing the rule, by checking dart's actual
      `anyOf`-vs-`pattern`-equivalent call rather than assuming.
    - **`statements()`'s leading/double/trailing-period handling, verified against the real dart
      SDK before porting.** dart's `statements()` = `(expressionReturn|expression)
      .starSeparated(periodToken.plus()).skip(after: periodToken.star())` handles double periods
      (`"1 . . 2"` → two statements, via the separator itself being `periodToken.plus()`, which
      greedily eats consecutive periods as one separator) and trailing periods (`"1 . 2 . 3 ."` →
      three statements) but conspicuously has no leading-period handling of its own — that's
      actually `sequence()`'s job (`temporaries().seq(periodToken().star()).seq(statements())`,
      with the middle `.star()` eating any leading periods before `statements()` ever runs); all
      of dart's `Statements*`/`Sequence*` test cases go through `grammar.sequence`, never bare
      `grammar.statements`, which is what makes this division of labor not show up as a gap.
      Resolved by writing a small scratch dart program against the real SDK
      (`dart run bin/_scratch_check.dart`, using `resolve(production()).end()` — raw `ref0(...)`
      output has no `.end()` until resolved) to confirm `". 1"`/`".1"`/`"1 . . 2"`/`"1 . 2 . 3 ."`
      all actually succeed before committing to a design, rather than guessing from the source
      alone. Ported as `choice!(expression_return(), expression()).star_sep(period_token().plus(),
      Trailing::Allowed)` for `statements()` — our existing `Trailing::Allowed` (a deliberate
      extension beyond dart, see `SeparatedList` above) turns out to exactly reproduce dart's
      "trailing `periodToken.star()`" behavior for free, since allowing *one* occurrence of a
      separator that is itself `.plus()`-greedy is equivalent to allowing *zero-or-more* trailing
      periods.
    - **One real bug, caught immediately by a dedicated test, not deduced in advance:**
      `comment()` was first written as `seq3(char('"'), char('"').not().star(), char('"'))` —
      `.not()` is zero-width (a lookahead that doesn't consume), so `.star()` over it never
      advances position and panics on the "delegate succeeded without consuming" infinite-loop
      guard. The fix is `.neg()` (`any().skip_left(self.not_with_message(...))` — consumes one
      character *while* checking it isn't a quote), which is what dart's `char('"').neg().star()`
      actually uses; `.not()` and `.neg()` look similar but are not interchangeable, and this
      grammar is the first place in the codebase that needed `.neg()` for repetition rather than a
      one-off guard.
    - **`seq!` macro didn't work inside `#[grammar]` rule bodies that call other rules — fixed
      since.** Tried `seq!(period_token().star(), pragmas(), ..., |closure|)` inside
      `method_sequence()`; failed with `E0618` (`period_token`/`pragmas`/etc. resolved to their
      `SettableParser<T>` *fields*, not function calls) because the `#[grammar]` macro's
      `VisitMut` rule-name rewriter only walks parsed `Expr` nodes (`Expr::Call`, recursing into
      its arguments) — a `seq!(...)` invocation is an opaque `Expr::Macro` at that point in
      expansion, so the rewriter never saw the zero-arg rule calls inside its token stream to
      rewrite them to `.borrow()`. Worked around at the time by using the explicit
      `seq8(...).map8(...)` form instead, which *is* plain nested `Expr::Call`s the rewriter
      walks normally. The underlying limitation is now fixed (see "Fixed: `seq!`/`choice!` now
      work inside `#[grammar]` modules" in "What's Implemented"), and `method_sequence()` has
      since been converted to `seq!(...)` with the `=>` arrow form, along with the rest of the
      `pascal.rs`/`bibtex.rs`/`math.rs` sweep.
  - **regexp** — done (`tests/example-grammars/regexp/`, from `v7.3.0`, 2026-12-22; all of
    `test/regexp_test.dart`, with dart's 92-pattern NFA table converted by script). The parser is
    a `#[grammar]` whose `start` uses `ExpressionBuilder`, as dart's does, and the rules dart's
    tests build alone (`char_class`, `escape`, `range`) are `pub`. Dart's node classes became a
    `Node` enum with `Rc` children, since the builder's callbacks get references. A `map` can't
    fail, so the parser builds ranges and quantifications unchecked and `Node::from_string`
    checks the tree afterwards, returning a `RegexpError` (`Parse`, `InvalidRange`,
    `InvalidQuantification`, `Unsupported` for compiling `&`), where dart throws during the
    parse; `Node::range` and `Node::quantification` are the checked constructors. The NFA keeps
    its states in a `Vec` and links them by index, since dart's graph has cycles. Its transitions
    are char ranges, not dart's one map entry per UTF-16 code unit: a complement covers every
    `char` (dart's covers 0 to 0xFFFF) in a few entries instead of 1.1 million. Positions count
    chars, not code units, so `.` matches an emoji. `RegexpPattern` is a trait with dart's
    `match_as_prefix`/`all_matches` (Rust's `Pattern` is unstable); `match_as_prefix` panics on
    a start past the end, where dart throws a `RangeError`. Dart's `_collectAcceptedCodePoints`
    caches which states reach the end and can cache a wrong `false` through a cycle; ours
    searches from each state.
  - **markdown** — done (`tests/example-grammars/markdown/`, from `v7.3.0`, 2026-12-23; all of
    `test/markdown/`, 111 tests). Dart's three grammar mixins are one `#[grammar]`, rules in dart's
    order. Each node is a struct with dart's class name (`HeadingNode`), and the `BlockNode` and
    `InlineNode` enums stand in for dart's sealed classes, with `From` for each node. Optional
    and defaulted arguments are builders (`FencedCodeBlockNode::new(code).info("dart")`,
    `ListItemNode::new(..).task(true).checked(false)`; not `is_task`, which clippy rejects for a
    builder). `start`/`stop` are a `Span` whose `PartialEq` is always true and whose `Hash` does
    nothing, so the nodes derive equality that ignores positions, as dart's hand-written `==` does;
    set one with `.at(start, stop)`. Positions count chars. `MarkdownNode` has `span()` and
    `accept(&mut dyn MarkdownVisitor<R>)`; visitor methods take `&mut self`, because the
    highlighter collects spans as it walks. `Display` is dart's `toString`. Block rules return
    `BlockNode` and inline rules `InlineNode`, so tests compare with `.into()`. Dart's
    `_fencedCodeBlock(fence, ..)` is a free function that the two fence rules call with the rules it
    uses, and `[newlineSequence, endOfInput()]` is `line_end(..)`. Dart has two `_combineInlines`,
    the inline one keeping spans and the block one dropping them; both are ported. A blockquote
    parses its lines again with a thread-local default grammar, as dart's does with
    `defaultParser`, so its blocks' spans count from the blockquote's text, and the highlighter
    misplaces them, as dart's does. The linter test passes with Info issues left out. Not ported:
    dart's `web/` page.
  - **python** — done (`tests/example-grammars/python/`, from `v7.3.0`, 2026-12-23; all of
    `test/python/` but one test, 150 tests). Dart's five grammar mixins are one `#[grammar]`, rules
    in dart's order, file by file. Dart keeps the `Indent` and the bracket nesting depth in
    fields; a `#[grammar]` module holds only rules, so here they're thread-locals, shared by every
    `PythonGrammar` on a thread. A parse leaves both as it found them, even when it fails: `ignore`
    leaves the brackets in a drop guard, as dart's does in a `finally`. Dart's `ref1` rules
    (`token`, `keyword`, `delimitedString`, `_parameterList`, `_buildParamItem`, ...) are free
    functions given the rules they use, such as the whitespace rule. So each `tok(",", &ws)` is a
    new parser where dart shares one, and the grammar has about 2400 parsers. Dart's
    `ExpressionNode Function(ExpressionNode)` selectors are a `Selector` enum, because a value must
    be `Debug`; its records are small structs and enums (`CallArguments`, `CallArg`, `ParamItem`,
    `PatternArguments`, `MappingItem`). The AST is a struct per node with dart's field names in
    snake case (`type` is `r#type`), with the enums `StatementNode`, `ExpressionNode`,
    `PatternNode` (variants without dart's `Match` prefix) and `TypeParamNode`, no builders, and
    `Display` as dart's `toString`. `ConstantNode`'s `Object?` is `ConstantValue` (`None`, `Bool`,
    `Int(i64)`, `Float`, `Str`); a complex number keeps its text as a `Str`, as in dart, and a
    float shows as Rust's `Debug` writes it. `parse_python` returns `Result<ModuleNode, Failure>`
    where dart throws. An integer that doesn't fit 64 bits panics, as dart's `int.parse` throws.
    Dart's quirks are kept, and the tests pin them: `Point()` reads as a capture (an `.optional()`
    of an `.optional()` can't tell no arguments from no brackets), `from . import x` has level 2
    (the dots' text includes the whitespace after them), `assert x, "m"` and `with a, b:` read
    the comma into a tuple, and an `except*` handler is marked by a name starting with `*`. The
    linter test runs only the non-Info rules, as dart's `linter` does by default; "Duplicate
    parser" alone would add about a second ([linter.md](linter.md)). Not ported: the test that `token(123)`
    throws, since `token` takes a parser.
  - **json, math, tabular, uri** — updated to `v7.3.0` (2026-12-23); each also gained Dart's
    linter test, run with the non-Info rules as Dart's `linter` does by default.
    - **json** is a new port: Dart's rule names (`value`, `object_elements`, `string_token`, ...)
      and all of `json_test.dart` but the "Json type alias" test, which checks Dart typing.
      `Json` is an enum; objects are an `IndexMap`, keeping Dart's `Map` order and its "last
      value wins" for a repeated key; numbers are all `f64`. `value` ends with
      `failure("value expected")` and needs `.with_joiner(SELECT_LAST)` to report it, since our
      choices default to the farthest failure. String pieces are UTF-16
      code units, decoded once the string is complete: Dart's strings are UTF-16, so
      `"\uD83D\uDE00"` joins into one emoji there, and a lone half becomes U+FFFD here.
      `parse_json` returns a `Result` where Dart throws.
    - **math**: `^` now binds tighter than the prefix operators (its group comes first), so
      `-2 ^ 2` is `-4`; Dart added many power and precedence cases, a tree check for
      `e ^ - x ^ 2`, unknown functions (which panic here, where Dart throws) and failures.
    - **tabular**: only syntax changed upstream. Added the CSV failures and the single-field
      cases. The linter runs on `start()`, Dart's `build()`: the definition's own children are
      only its four settings.
    - **uri**: parsers now use `skip` and `plus_string(..)`/`star_string(..)`, as Dart's do; the
      old `.plus().input_with_message(..)` would trip the "Character repeater" warning. Added
      the authority failure edge cases and the query tests.
  - **bibtex** — ported again from `v7.3.0` (2026-12-23), as `tests/example-grammars/bibtex/`:
    `node.rs` (Dart's `field.dart` and `node.dart`), `definition.rs`, `normalize.rs`, and one test
    file per Dart test file. A file is read into `BibTeXNode`s (entries, `@string` macros,
    preambles and comments, including text between entries), and `BibTeXField::value()`
    normalizes LaTeX to plain text, worked out once and kept in a `OnceCell`, as Dart's
    `late final` is. Fields are equal when their raw key and value are.
    - The module is `bib_te_x_definition`, so the macro names the struct `BibTeXDefinition`. Dart's
      `type` rule is `type_token`, and `bibtexNodeParser` is the grammar's `node()` accessor.
    - Dart's `LatexDecoderDefinition` takes `convertDashes`; a `#[grammar]` rule can't take an
      argument, so `latex_decoder(convert_dashes)` builds it, with a `SettableParser` for
      `safe_element`. The accent tables are pairs of strings, plain letters and accented ones in
      the same order, checked by a test. An HTML entity naming no `char` (past U+10FFFF, or a
      surrogate) stays as written, where Dart would throw.
    - Not ported: the streaming tests (`parseStream`, `parseStreamChunks`, `parseWith`, `onError`
      recovery), since we don't port streaming, and the check of `web/bibtex/bibtex.html`. Where
      Dart uses `parseIterable` on a whole file, the tests parse the whole document.
    - Kept, as ours: `scg_bib_size_and_round_trip`, which fetches `scg.bib` on every run. Dart's
      v7.3.0 tests replaced it with fixtures, which are ported too.
    - The linter tests run every rule but the ones Dart leaves out, Info ones included, and pass.
  - Decided: keep self-contained grammar+test examples (tabular-shaped) in
    `tests/example-grammars/`; revisit a separate `rust-petitparser-examples` workspace crate only
    when something needs a real binary (lisp/prolog REPLs) or its own dependencies.
