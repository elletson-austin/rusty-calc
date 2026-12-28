# Track O: organization and foundations

Status: O1–O6 done; O7–O8 open (a code review) · Front: O · Touches: docs, Cargo workspace, tests
Dates: recorded 2026-11-24; O1, O5 and O2a built 2026-11-24; O7–O8 recorded 2026-12-02 and 03
Checked by: `document/tests/doc_budget.rs` (O8a), `file_length.rs` (O8b), `wildcard_arms.rs` (O8c); `mathcore/tests/layers.rs` (O6 folders and O8d ranks); every crate's `tests/stress.rs` (O5); clippy (`clippy.toml`, the workspace lints: O8e `must_use`).

Moved from ROADMAP.md word for word; "O1 as built" added after.

## Track O: organization and foundations (recorded 2026-11-24)

From the "fronts" discussion of 2026-11-24: the architecture scales (crates pointing down,
closed enums matched exhaustively, pure functions, determinism lints); what strains first is
how the project is organized. Five items, in the user's order:

- [x] **O1: the docs are a map, not a log.** ROADMAP.md (~2,800 lines) mixes plan, design
  write-ups, "as built" notes and history, and "Start here" has become a changelog. Split:
  a short ROADMAP (one entry per front: status, next, the crates it touches); finished and
  decided designs move to `docs/design/`, one file per design; history to its own file.
  Moving text only, no rewording. The structure is drafted in the O1 discussion.
- [ ] **O2: split `mathcore` by kind of work.** Its 28 flat modules hold three things: the
  language (tokenizer, parser, expr, number, rational), exact symbolic work (canon,
  simplify, poly, factor, apart, linear, meaning) and numeric work (compile, sampling,
  grid, contours, quadrature, special, …). Crates `lang` ← `cas`, `lang` ← `numeric` make
  each front's territory visible and let the compiler enforce "the CAS never touches
  floats". One mechanical step, no behavior change; best done while it's ~7,500 lines.
  **Postponed (2026-11-24): not mechanical after all.** See "O2 discussion" below.
  **Done 2026-11-24 as the groundwork:** O2a (reading and working out split), the CAS's
  floats made exact, the parser's stack margin. The move into crates became O6.
- [x] **O3: design "what is a value?" before Steps 5 and 9.** Vectors, matrices, complex
  numbers and ODE systems all ask whether a result is a scalar `Expr` or a value with a
  shape (n, m) (Revision R). Write the R3 / Step 9 design first, even if it's built later;
  Step 5's ODE systems (vector fields, shape (n, n)) are then designed in its vocabulary.
- [x] **O4: a design record for numbers.** Whether i128 stays or bigints come later only
  matters if it stays swappable: `Rational`'s internals private behind its `checked_*`
  API. Write that down, with the three open i128 limits (stack margin C2c′, gcd C2d,
  solver C2e). **Decided 2026-11-24: `numbers.md`** (O4a–O4c to build).
- [x] **O5: tiered tests.** Fast tier on every change (target under a minute); the 200k
  property runs and stress tests when a step finishes.
- [x] **O6: the crate structure** (added 2026-11-24, at the user's request, from O2b). Which
  crates `mathcore` becomes, which way they depend, and what's in each: discussed first
  ("O6 discussion" below), then built. O2's groundwork made it possible. **Done
  2026-11-24, not as crates:** the math stays in `mathcore`, its concerns in folders
  ("O6, corrected" below).

How the fronts run together: parallel in planning, serial in shared changes. Only one front
at a time changes `Expr`, `Number` or the file format. Known collisions: `solve` (Track C's
exact solving vs Step 7's numeric roots; critical points need it) and Step 8 (complex) vs
exact `Number` (Step 8's design predates C1 and needs a second look).

**O1 as built** (2026-11-24). The user chose topic names over step ids, moving text word
for word, and Todos.md kept as the checklist (its "Next" paragraph dropped). ROADMAP.md went
from 2,808 lines to ~110: "Start here", one entry per front (O, C, R, M, S, F, U),
collisions, how sessions go, and Steps 5, 7 and 9 (not yet designed, kept as they were).
Every other line moved to `docs/` unchanged, under a header (status, front, crates, dates);
a script checked each file against its source line ranges byte for byte. Two places were
reordered, not reworded: the old "Start here" went to the top of `docs/history.md`, and the
C2 material that sat after the C2c′ design (decisions 1–12, C2d and C2e as built) moved into
`cas/c2-polynomials.md`, leaving `cas/domain.md` as C2c′ alone. Code comments, CLAUDE.md and
Todos.md now point at the docs files instead of ROADMAP sections.

**O2 discussion** (2026-11-24). Mapping `mathcore`'s module dependencies showed the split
isn't mechanical:

- **The parser sits at the top, not the bottom.** `parser.rs` works out operations while
  reading: `expand` (canon), `factor`, `apart`, `tangent`, `hessdet` (calculus), user
  functions inlined from `Definitions`, and `approx(…)` folding constants through
  `compile`. Crates can't form a cycle, so a `lang` crate under `cas` and `numeric` can't
  hold this parser.
- **The CAS evaluates in floats in two places:** `simplify::always_holds` decides a guard
  with no variables (`{sqrt(2) defined}`) by compiling it and evaluating in f64, and
  `meaning` uses `compile`.
- `canon` ↔ `simplify` and `expr` ↔ `number` call each other: fine, as long as each pair
  stays in one crate.

How others do it: Mathematica parses `Expand[(x+1)^2]` into a tree with an `Expand` head
and a separate evaluation works it out; Lean's parser reads syntax and a separate
elaboration pass resolves names; SymPy works things out while building expressions (like
ours now, and known for being hard to reason about).

The layering proposed: `lang` (expr, number, rational, tokenizer, the parser reading syntax
only, error) ← `numeric` (compile, quadrature, special, grid, sampling, contours, ticks) ←
`cas` (canon, simplify, calculus, poly, factor, apart, linear) ← `mathcore` (the pass that
works out operations, definitions, equation, parametric, tangent, hessdet, restrict,
meaning; it re-exports everything, so `document` and `render` keep their imports). The top
pass is Revision R's operations given one home. O2 would become O2a (split the parser into
reading and working out, inside today's crate, same behavior) and O2b (the move into crates).

**The user's answers** (2026-11-24, in a menu):
1. **O2 is postponed**; O3 comes next. The split stays wanted, with this layering as the
   starting point when it's picked up.
2. **How an unworked operation is held** between reading and working out (a separate
   `Syntax` tree, or an `Expr::Apply` variant the pass removes) is **decided in the O2a
   design**, with code sketches of both.
3. **The CAS's floats are fixed inside O2**, not accepted: `always_holds` and `meaning`
   become exact first, so the compiler enforces "the CAS never touches floats" from the
   day the crates exist (`cas` would not depend on `numeric`).
   **As built (2026-12-12):** `always_holds` became exact in O2a (Canon's `exact_sign`); what
   it couldn't tell (sin(1) ≠ 0, π − 3 > 0) is now decided by intervals with rational ends,
   `exact/interval.rs` and `cas/enclose.rs`, still no floats (c3-integration.md, "Intervals as
   built").

**O5 as built** (2026-11-24). Measured first (debug, warm, 20 cores): `cargo test` took
~57 s, and three stress tests set the wall time: mathcore's deepest expressions (27 s),
render's hostile commands (24 s), mathcore's deepest `hessdet` (16 s). Every other binary
finished in under a second, apart from the property tests at 256 cases (8 s). The user's
choices, in a menu:
1. **The tiers are files, not attributes.** Each crate's `tests/stress.rs` (mathcore,
   document, render) is a `[[test]]` with `required-features = ["slow-tests"]`, so
   `cargo test` doesn't build it, and no test code moved. `#[ignore]` stays for the GPU
   tests only. Rejected: a feature-gated `#[ignore]` on each test (noisy, and the tier
   isn't visible in the file layout) and cargo-nextest (an external tool, tiers in filters).
2. **Every stress test is in the full tier**, not only the slow ones: one rule, nothing to
   re-time. The cost: a stack-margin regression shows up when a step finishes, not on
   every change.
3. **The full tier's property runs are 20k cases** (release, ~1 min), as CLAUDE.md already
   had it. The "200k" in the O5 line above was a slip.

Result: the fast tier, `cargo test`, takes ~15 s warm. The full tier is
`cargo test --workspace --all-features` (~70 s, in debug because the 1 MB stack limit is
about debug builds), then `PROPTEST_CASES=20000 cargo test --release --test properties`
(~60 s). Clippy gets `--all-features` so the stress files are still linted.

**O2a decided** (2026-11-24, in a menu, with code sketches of both): **a separate `Syntax`
tree**, not an `Expr::Apply` variant. `Expr` then never holds an operation that hasn't
been worked out, and the compiler enforces it; with `Apply`, every exhaustive match (canon,
compile, simplify, calculus, printing) would need an arm that should never be reached. The
cost accepted: a second tree, nine variants close to `Expr`'s.

**O2a as built** (2026-11-24). Parsing is two passes, inside today's crate:

```text
text ──read (parser.rs)──▶ Syntax (syntax.rs) ──work_out (work_out.rs, Definitions)──▶ Expr
```

- `parser.rs` reads only: it needs the defined names to tokenize by (`ab` is one name when
  it's defined), not `Definitions`. It keeps the depth counting, the limits on conditions
  and chains, and the `x!!` refusal. `Syntax` has `Name` (variable, parameter or defined
  constant: decided later), `Call` (a built-in name), `UserCall`, `Factorial`, `Abs` and
  `Guarded` with `SyntaxCondition`s as written (`NotEqual(a, b)`, not yet `a − b`).
- `work_out.rs` holds `parse`, `parse_with` and `parse_in` (read, then work out) and
  everything the parser used to do along the way: names looked up (and refused when
  broken), defined functions written out (with the running `inlined` bound), `build_call`
  (`expand`, `factor`, `apart`, `approx`, `tangent`, `hessdet`; `diff` and `integrate` still
  become `Expr::Diff` and `Expr::Integrate`), and the folds `-3` and `1/3`. It works bottom
  up in reading order, so it does what the parser did: a constant whose value makes `-a`
  or `1/a` a number still folds.
- **The one change in behavior:** a mistake in writing is now found before anything is
  worked out. `hessdet(x) +` says "Unexpected end of input", not hessdet's usage message
  (a test in `tests/parser.rs`). No other test changed; the full tier and 20k property
  cases pass.
- **Stack, measured** (debug, deepest accepted `sin(…)`, 98 levels, one process per size):
  parsing needs ~833 KB of the 1 MB stack, `meaning` the same, and **reading alone needs
  all of it**. Working out is lighter than reading. So the margin (C2c′'s "found, not
  fixed") belongs to the reader's frames, ~8.5 KB per level across its eight functions per
  nesting level. That's now a syntax-only change, still open.

Left in O2: the CAS's floats (`simplify::always_holds`, `meaning`'s range ends) made exact
(answer 3 above), the reader's stack margin, then O2b, the move into crates.

**O2: the CAS's floats** (2026-11-24). The user asked why rationals can't do it; the
answer split the two uses. Measured first: deciding a guard in f64 was not only unwanted
but wrong. f64 says sin(π) ≈ 1.2e-16 and tan(π/2) ≈ 1.6e16, so `sin(pi)/sin(pi)`
simplified to `1` and `tan(pi/2) - tan(pi/2)` to `0`, both dropping a guard that fails.
The user's choice, in a menu: **(c), exact now, intervals later.** Guards are decided
exactly, a guard that can't be is kept (never wrong, only wordy), and deciding more with
intervals with rational ends is a later Track C item (as SymPy raises precision until a
sign is sure).

**As built** (2026-11-24):
- `simplify::decided` answers holds, fails or can't tell. One with two answers wasn't
  enough: `fails_everywhere` was "no variables and not `always_holds`", so a guard it
  couldn't decide would have counted as failing.
- It decides by `Canon::exact_sign`: an exact number, or one term that is an exact number
  times powers of π and e (both positive), so `pi/pi` is still `1` and `{-pi ≥ 0}` fails.
  A comparison `a < b` goes by the sign of a − b. `(pi - 3)/(pi - 3)` is now
  `1 {pi - 3 ≠ 0}`: true, kept until intervals.
- `meaning`'s range ends are simplified like any expression: `2pi`, `2*pi` and `pi + pi`
  are the same end; `6.283185307179586`, a fraction near 2π, is another (a change from
  C1, noted there). The default range became text, `DEFAULT_T_RANGE = ("0", "2*pi")`,
  read like a typed range by `parametric` and compared exactly by `meaning`: one home.
- `Rel::admits(Ordering)` decides a comparison for f64 (`Rel::holds`) and exact numbers alike.
- The property `dropped_guards_hold` checks in f64, away from 0, that a dropped guard
  holds; a planted wrong sign was caught. It can't catch a guard dropped that is exactly
  0 but undecided (sin(π)): f64 can't see that either, so the example tests in
  `tests/simplify.rs` hold that half.
- **The rule, made precise:** the CAS never evaluates through `numeric` (no `compile`), so
  `cas` won't depend on it. It still carries the approximate numbers the user wrote
  (`approx(…)`, `Number::Approx`, part of `lang`) and folds them: canon looks at their sign
  and whether one is 0. With this, `canon`, `simplify`, `calculus`, `poly`, `factor`,
  `apart`, `linear` and `modular` use nothing from `compile`, `quadrature`, `special`,
  `grid`, `sampling`, `contours` or `ticks`. (`meaning` sits above, in `mathcore`.)

Left in O2: the reader's stack margin, then O2b.

**O2: the reader's stack margin, as built** (2026-11-24). Measured by probing the stack
pointer in each function (temporary code), and on real small stacks one process per size
(Windows rounds a thread's stack to 64 KB, so those numbers are coarse):
- Before: reading the deepest `sin(…)` (98 levels) took seven frames per level, 8.7 KB
  (`postfix` alone 3.1 KB), ~833 KB in all. Once reading was lean, working out was the
  deepest (619 KB): `WorkOut::all` collected into a `Result<Vec<_>>`, which in a debug
  build adds several generic frames to every level.
- The rule that worked: in a debug build a frame holds every local and temporary of its
  function, whatever branch runs, and every `?` adds some. So each recursive function
  keeps one call that recurses, then a tail call that runs after it returns (`binary` →
  `chain`, `operand` → `after_primary`, `expression` → `with_conditions`); everything
  else is in out-of-line helpers that return before it recurses (`signs`, `factorial`,
  `opening`, `close`, `operator`). `unary`, `power` and `postfix` became `operand`, which
  counts signs in a loop instead of recursing, with the same depth counting and error
  positions; `arguments` folded into `primary`. `WorkOut::all` is a loop.
- After: four frames per level, ~3.2 KB; reading takes ~311 KB, working out ~184 KB.
  Every deepest shape parses in ≤ ~320 KB (was up to ~833 KB). `meaning` of the deepest
  `sin(…)` or `x^x^…` takes ~450 KB, now in simplify, not the parser.
- A new stress test, `parsing_the_deepest_expressions_fits_half_the_stack`, parses the
  deepest of every shape on 512 KB; the old parser overflows it.
- **Found, not fixed:** the tightest operation is now `hessdet` of the deepest
  `sin(…(x*y)…)`, ~897 KB of 1 MB, in calculus.rs's `derivative` (known since F 6c). The
  same rule would apply there.

O2 is done with this; the move into crates is O6.

## O6: the crate structure

**O6 discussion** (2026-11-24, opened at the user's request after O2's groundwork). The
module dependencies mapped again, after O2:

- **The language is a clean bottom.** `error`, `exact/`, `number`, `expr`, `tokenizer`,
  `syntax`, `parser` (~1,800 lines) use nothing else. `expr` ↔ `number` call each other
  (one crate).
- **The CAS no longer uses numeric code.** `canon`, `simplify`, `factor`, `poly`, `apart`,
  `linear`, `modular`, `calculus` (~3,400 lines) use only the language and each other
  (`canon` ↔ `simplify` ↔ `factor` ↔ `poly` call around: one crate).
- **But numeric code uses the CAS:** `compile` calls `calculus::expand_calculus`, working
  out `diff(…)` before compiling it. So the old sketch (`lang` ← `numeric` ← `cas`) runs
  the wrong way: today it's `lang` ← `cas` ← `numeric`.
- **`sampling` and `contours` aren't numeric leaves:** they take an `Equation` or a
  `Parametric`, which live at the top (`equation.rs`, `parametric.rs`). Only
  `marching_squares` and the contour levels are pure numbers.
- **The numeric leaves:** `quadrature`, `special`, `grid`, `ticks` use nothing; `compile`
  uses them (and `calculus`).
- **The top** (~2,500 lines): `work_out`, `definitions`, `equation`, `parametric`,
  `restrict`, `tangent`, `hessdet`, `meaning`, `sampling`, `contours`.
- **Crossing cost:** about six `pub(crate)` items would cross a crate line and become
  `pub` (`expr::children`, `with_children`, `parser::read`, `TOO_DEEP`,
  `simplify_keeping_holes`, …). `document`, `render` and the app import only through
  `mathcore`'s re-exports, so a top crate named `mathcore` keeps them unchanged.

How others do it: rustc and rust-analyzer split by stage into many small crates
(`rustc_lexer`, `rustc_parse`, `rustc_ast`, …; `syntax`, `parser`, `hir`, `ide`), the
syntax at the bottom; SymPy is one package of subpackages (`core`, `polys`, `simplify`,
`integrals`), boundaries by convention only; Lean 4 is one package, `Lean.Parser` /
`Lean.Elab` / `Lean.Meta` as module trees.

**The user's answers** (2026-11-24, in a menu; **superseded** by "O6, corrected" below: the
menu asked only how to split `mathcore`, never whether):
1. **`lang` ← `cas` ← `numeric`**, as the code runs today: numeric turns exact math into
   numbers and works out `diff(…)` first; `cas` can't see `numeric`, so "the CAS never
   evaluates numerically" is enforced. Rejected: `cas` and `numeric` as siblings, which
   would give `compile` an `Expr::Diff` arm that should never run (the objection that
   ruled out `Expr::Apply` in O2a).
2. **Five crates: `exact` on its own**, under `lang`. `Integer` and `Rational` (the only
   code that knows they're i128 inside) get a crate boundary, so "outside `exact`, no code
   does arithmetic on i128 parts" holds by the compiler, not only by module privacy.
3. **Everything else imports through `mathcore`**, which re-exports as now: `document`,
   `render` and the app don't change. Direct dependencies can come later if they help.
4. **`sampling` and `contours` split:** `Grid`, `linspace`, `marching_squares` and the
   contour levels go to `numeric`; `sample_curve`, `sample_surface`, `sample_parametric`
   and `sample_contours` stay at the top, next to `Equation` and `Parametric`.

The structure decided:

```text
mathcore  work_out, definitions, equation, parametric, restrict, tangent, hessdet,
   │      meaning, sampling (sample_*), sample_contours; re-exports every crate below
numeric   compile, quadrature, special, grid, ticks, contours (marching_squares, levels)
   │
cas       canon, simplify, factor, poly, apart, linear, modular, calculus
   │
lang      error, number, expr, tokenizer, syntax, parser
   │
exact     Integer, Rational
```

Still to settle when it's built (no decision needed unless the user wants one): each
test file moves to the crate of what it tests; `properties.rs`, `regression.rs` (was `parity.rs`) and
`stress.rs` stay in `mathcore`, since they run everything end to end; the determinism
lints and `slow-tests` feature apply to every new crate.

**O6, corrected** (2026-11-24). The five crates were built in the working tree and then
set aside (in a git stash, not committed): the user stopped it. In their words, "the
parser and all symbolic work goes inside of the mathcore. it is where the math happens"
and "the mathcore is the heart of the program, it is where the math the user needs to be
done gets done. the CAS and numeric work are just pieces to do that." The split had come
from O2's wording (written in the planning discussion), carried forward as if decided;
the menu above offered only ways to split, with no "keep it in mathcore". What the user
wants: the math stays in `mathcore`, one crate, with its concerns separated inside it
("keep them in math core but just separate the concerns"), grouped by how tangled they
are with each other.

**O6 as built** (2026-11-24). `mathcore/src` in folders, one crate:

```text
(top)     work_out, definitions, equation, parametric, restrict, tangent, hessdet,
          meaning, sampling: what the user asks for, using the pieces below
numeric/  compile, quadrature, special, grid, ticks, contours (the levels)
cas/      canon, simplify, factor, poly, apart, linear, modular, calculus
lang/     error, number, expr, tokenizer, syntax, parser
exact/    Integer, Rational
```

- Each folder uses only itself and the ones below it: `lang` uses `exact`; `cas` uses
  `exact` and `lang` (never `numeric`: O2); `numeric` uses `lang` and `cas`; nothing below
  the top uses the top. Inside one crate the compiler can't hold that, so
  `tests/layers.rs` does, by reading each folder's `crate::…` paths (a planted
  `crate::numeric` in a CAS file fails it).
- Each folder's `mod.rs` says what the concern is; its modules are `pub(crate)`, so
  every `pub(crate)` item still reaches wherever it did, and nothing became `pub`. Paths
  read `crate::cas::canon::Canon`. `lib.rs` re-exports the same names as before, so
  `document`, `render`, the app and every test are unchanged.
- From answer 4, kept: `sample_contours` (with `ContourLevel` and `Segment3`) moved to
  `sampling.rs`, since it takes an `Equation`; `numeric/contours.rs` keeps the pure
  levels and marching squares, so `numeric/` doesn't reach up.
- Tests: the full tier passes 904, the 902 of before plus the two in `layers.rs` (a
  baseline counted in a git worktree had looked like 852: there one app test that saves
  files fails and cargo stopped early; `--no-fail-fast` gave 901 + 1).

## O7 and O8: the code review (2026-12-02 and 03)

The user asked whether the codebase is clean, after a knowledge graph of the repo
(graphify, `graphify-out/`: 4,444 nodes, 167 communities; code read by AST, the 37 docs by
model). Nothing built yet; the list is in ROADMAP.md, front O.

**What holds** (checked, not taken from CLAUDE.md): `.unwrap()` in `src/` is almost all in
`#[cfg(test)]` modules or `risch_checks.rs` (one in `numeric/compile.rs`); no `.expect(`;
six `#[allow]`s (four the file-I/O opt-outs, two `too_many_arguments`); ~28k lines of
source to ~19k of tests; crate and folder dependencies point down. Why it reads as
disciplined: the rules are checked by machines (clippy.toml's bans, `unsafe` forbidden,
`layers.rs`, HELP vs `RESERVED_NAMES`, commands printed back), hostile input is designed
for (`MAX_DEPTH`, stack margins measured and held by stress tests), actions are pure and
the document a value, and decisions have "as built" notes. The guardrails, not memory,
keep the code clean, which is why CLAUDE.md growing (O7a) matters.

**O7, concerns:**
- O7a (done 2026-12-05, "O7a as built"): CLAUDE.md's architecture block grows into a
  changelog of Risch files.
- O7b: cycles among the files at the top of mathcore (`definitions ↔ work_out`,
  `tangent ↔ work_out`, `lib.rs ↔ work_out`, `definitions ↔ equation`) and in
  `numeric/` (`compile ↔ dual`, `compile ↔ root_sum`); `layers.rs` checks folders only.
- O7c: big files with weak inner links (graphify's cohesion 0.055 around `meshes.rs`,
  0.044 around `plot.rs`): `canon.rs` 1,416 lines, `actions.rs` 1,238, `meshes.rs` 1,133,
  `plot.rs` 853.
- O7d: `Expr` has 270 edges across 38 communities; every new variant touches canon,
  calculus, compile, dual, integrate and wgsl.
- O7e: the Risch scope against the course steps: the user's question.
- O7f: 146 `_ =>` arms in `src/`; those sampled match egui events and tuples (allowed);
  not all checked.
- O7g: the I3f work was uncommitted.

**O8, proposed fixes,** and what was decided about them:
- Ratchets: O8a a line budget on CLAUDE.md and "Start here"; O8b a file-length cap whose
  exemptions may only shrink; O8c a `_ =>` count that may only fall; O8d ranks for the top
  of mathcore in `layers.rs`.
- Types: O8e `#[must_use]` (none in `src/`); O8f a `Var` type for names, low priority (no
  bug of the kind known); O8h traversal through `children()` / `with_children()`, found
  mostly done already (`calculus.rs`, `canon.rs`, `integrate.rs`, `definitions.rs` use them),
  so only a check of passes that match every variant needlessly.
- O8g, nested work limits. Proposed: one `Budget` passed down in place of the ~40 limits.
  The user's objection: merging limits loses exactly what failed. A design that kept it (a
  `Site` per spend, sub-budgets) was sketched; **the user's call (2026-12-03): a test, not
  a parameter**, no `&mut Budget` through the work-bounded functions. Where the limits
  nest: `decide` runs once after SIN, but the rational case (`integrate_rational`) runs
  inside SIN's search (`integrate.rs`, the end of `product` and u-substitution's
  integrand), so up to `BUDGET` = 400 attempts can each start one. Probing ~35 such
  integrands: all ended within 2 s in debug but one family, slow in the Risch algorithm
  (`cas/i3-risch.md`, "Found by the code review": 50 s debug, 10 s release). So the stress
  test waits for that fix: it would fail today.
**O8a as built (2026-12-03).** `crates/document/tests/doc_budget.rs` counts lines of
CLAUDE.md (281 -> budget 310), its architecture block, the lines between the fences (124
-> 136), and ROADMAP.md's "Start here" from its heading to the next `## ` (33 -> 36),
about +10%. A missing or renamed heading fails the test, never passes it. The failure
says which section, its size and budget, and to move history to `docs/history.md` and
details to `docs/design/` rather than raise the number (the user's call).

**O8b as built (2026-12-03).** `crates/document/tests/file_length.rs` fails when a `.rs`
file under `crates/*/src/` is over 800 lines. Five files are over today and listed with
their size: `document/actions.rs` 1280, `document/plot.rs` 873, `mathcore/cas/canon.rs`
1777, `mathcore/lang/expr.rs` 811, `render/meshes.rs` 1142. A listed file that grew fails
(split it); one that shrank passes (the user's call, 2026-12-03: lowering the number is
welcome, not required); a listed name that is no longer a file fails. Lines are
`str::lines().count()`. The walk over the sources is `tests/ratchet_common/mod.rs`, shared
with O8c.

**O8b splits (2026-12-04): `canon.rs` and `actions.rs`.** Moves only, no logic edits; both
left the list. `cas/canon.rs` (core types, `Canon::of`, polynomial and factoring views, 423
lines) + `canon/`: `rules.rs` (exact values, whole numbers C4c, radicals), `guards.rs`
(`combine`, `note`, `add_implied`), `arith.rs` (sums, products, powers, Gaussian terms),
`expansion.rs` (C2a, `expand`; not `expand.rs`, which would clash with the function),
`print.rs` (back to `Expr`). Children `use super::*` and see the parent's private items;
what a sibling needs is `pub(super)` (items, and the fields of `Whole`, `Shift`, `Built`).
`document/actions.rs` (the types, plots, subplots: 720) + `actions/`: `lines.rs`,
`definitions.rs` (with sliders), `math.rs`, `settings.rs` (presets, view); each is
`pub use`d, so callers' paths are unchanged. `wildcard_arms.rs`'s counts moved with the
code (same arms, no new ones).

**O8c as built (2026-12-03).** `crates/document/tests/wildcard_arms.rs` counts the text
`_ =>` per file under `crates/*/src/`: 151 in 53 files today (146 on 2026-12-02: the
count is of the text, so comments and `#[cfg(test)]` modules count). Per file, so a new arm
names its file; a file not listed has none. A count that rose fails (name the variants, or
the user decides); one that fell passes (the user's call, 2026-12-03). It does not tell
an allowed arm (an egui event, a tuple) from a hiding one: the count only makes each new
one a decision.

**O8d as built (2026-12-03).** `tests/layers.rs` gives every file directly in
`mathcore/src/` a rank, and every file of `numeric/` another, and a file may import
(`crate::name` / `crate::numeric::name`) only files of lower rank. Same mechanism for both.
Ranks, read from the imports: top: `work_out` 1, `definitions` 2, `equation` 3, `sampling`
4, `parametric` 5, `tangent` `restrict` `hessdet` `meaning` `solve` `ode` `risch_checks` 6,
`lib` 7; `numeric/`: `grid` `ticks` `random` `special` `quadrature` 1, `contours` `compile`
2, `complex` `dual` `wgsl` `ode` 3, `roots` 4, `root_sum` 5. The edges that go up, in an
exemption list that may only shrink (an edge no longer there fails): `work_out -> definitions`,
`work_out -> tangent`, `definitions -> equation`, `sampling -> parametric` (a cycle O7b
missed: `parametric` and `sampling` import each other), and in `numeric/` `compile -> dual`,
`compile -> root_sum`. (`compile -> root_sum -> complex -> compile` is a third cycle there,
broken by the same `compile -> root_sum` edge.) `lib.rs` has no `crate::` import, only
`pub use`, so O7b's `lib.rs <-> work_out` is not an import cycle the test can see; it is
ranked top and not checked. A file with no rank, or a `crate::{…}` import the test can't
read, fails with what to do. Not refactored: the ranks fit the code as it is.

**O7b as built (2026-12-04).** Every exemption of O8d is gone; both lists in `layers.rs`
are empty and must stay so. Pure moves, no behavior change, `mathcore`'s exports unchanged
(`lib.rs` takes each name from its new file). Each cycle:
- `compile ↔ dual`: `eval_jvp` and `gradient_at` (the only uses of `Dual` in `compile`) are
  now an `impl Compiled` block in `dual.rs`; `Compiled`'s fields and `eval_node` are
  `pub(super)` for it. `eval_node`'s frame is untouched.
- `compile → root_sum → complex → compile`: the `Scalar` trait, `f64`'s impl and
  `apply`/`apply2` (functions of plain numbers) moved to the new `numeric/scalar.rs`, which
  `complex`, `root_sum` and `dual` import instead of `compile`. Ranks in `numeric/`:
  `scalar` 2, `complex` 3, `roots` 4, `root_sum` 5, `compile` 6, `dual` `find_*` `wgsl`
  `ode` 7.
- `work_out ↔ definitions`: the resolved set and what reading asks of it (`Definitions`,
  `Resolved`, `Constants`, the queries and `call`) moved to the new `defined.rs`, rank 0;
  `definitions.rs` keeps `Definition`, `parse_definition`, `Problem` and the `impl` that
  builds a set by parsing each body (`new`, `resolve_each`, `resolve`), so it sits above
  `work_out`. `Definitions`'s fields are `pub(crate)` for that second `impl`.
- `definitions ↔ equation`: `Axis` moved to the new `axis.rs` (rank 0).
- `parametric ↔ sampling`: `Point` moved to `axis.rs` too; `sampling` is above `parametric`.
- `tangent ↔ work_out`: `linearize`, `tangent_call` and what they use moved to the new
  `linearization.rs` (rank 0); `tangent.rs` keeps the plot (`Tangent`, `parse_tangent_with`).
Top ranks: `axis` `defined` `field_ops` `linearization` `taylor` 0, `work_out` 1,
`definitions` 2, `equation` 3, `vector` `parametric` 4, `sampling` 5, the rest as before.
`lib.rs ↔ work_out` was only `pub use`, not an import; left as it is.

**O8e as built (2026-12-03).** `must_use_candidate` and `return_self_not_must_use` are
`warn` in the root `Cargo.toml`'s `[workspace.lints.clippy]` (so `-D warnings` makes them
errors). Why workspace-wide, not per crate: Cargo can't combine `lints.workspace = true`
with a crate's own lint list, and repeating the whole table in three crates would let them
drift. The app (the impure shell) opts out with one `#![allow]` in `crates/app/src/lib.rs`,
with a comment. `cargo clippy --fix` applied 379 attributes: mathcore 208, document 128,
render 43 (plus 5 by hand: the `Field` trait's `zero`/`one`/`negate`, `Condition::map` and
`rebuilt`, which the lint reports but can't fix). No reason strings. Not taken:
`let_underscore_must_use` (restriction group; it flags the very `let _ =` this note asks for
when a drop is on purpose: 37 hits) and `double_must_use` (already on in `style`). **Types
are not marked** (`Expr`, `Poly<K>`, `Document`, `Outcome`): once a type is `#[must_use]`,
`double_must_use` rejects the attribute on every function returning it, and
`must_use_candidate` skips such functions anyway, so the type mark would mean deleting
~300 attributes for no gain in coverage. **Bugs found: none.** rustc's "unused result"
warning fired in three places, all tests that call `Compiled::eval` only to see it doesn't
panic or that it panics (`tests/stress.rs` twice, `tests/compile.rs`); each is now
`let _ =` with a comment. No `src/` caller dropped a result.

- Process: O8i retire the Python parity tests (Python frozen 2026-11-21; done, see
  "O8i as built"); O8j run
  `cargo-mutants` once on mathcore; O8k a "checked by" line in each design file.

**O7f as built (2026-12-03).** The `_ =>` arms outside the solve, integrate and document
files were read one by one (97 of them in `app`, `render` and `mathcore`). **22 are gone**,
by file: `app/editor.rs` 1, `render/meshes.rs` 1, `mathcore` `cas/calculus.rs` 3,
`cas/canon.rs` 5, `cas/risch/convert.rs` 2, `cas/risch/tower.rs` 1, `cas/simplify.rs` 2,
`definitions.rs` 1, `numeric/compile.rs` 2, `numeric/wgsl.rs` 1, `restrict.rs` 1,
`risch_checks.rs` 1, `work_out.rs` 1. Where the enum is small (`Expr` 11 variants, `Node`,
`Atom`, `Number`, `Monomial`, `Tower`, `Mark`) the variants are named. Four were a bare "is
it this one?" test, which a `let ... else` or `matches!` says better than a match with one
real arm (`canon.rs`'s `radical_base`, two `filter_map`s, `meshes.rs`'s colormap test);
`risch_checks.rs` became an `if let` plus the `children()` walk. The other 75 stay: egui
events, tuples of mixed things (`(plot.kind(), window)`, `(i, c)`), slices, numbers, chars,
`Option` and `Ordering`. **Seven match our own enums and stay**, because the enum is big and
the arm means "anything else is not it": `Tok` (23 variants: `binary_op`, the parser's `in`
and condition arms, the tokenizer's brace count, `definitions.rs`'s variable scan) and `Func`
(39: `canon.rs`'s exact trig values, `dual.rs`'s floor/ceil rule). Naming them would add
~30 lines each for no new safety: a new token or function defaults to "not a binary
operator" and "no exact trig value", and the compiler already points at their real homes
(`apply`, `derivative_of`). If the user wants them named anyway, it is a mechanical change.
The numbers in `tests/wildcard_arms.rs` fell by 22 (151 -> 129 in all; the rest are in files
other fronts own).

**O7c (meshes) as built (2026-12-03).** `render/src/meshes.rs` (1,141 lines) is now the
directory `render/src/meshes/`, one file per concern, no behavior change (the render tests
and the 25 screenshot tests pass unchanged; every public path is the same, re-exported from
`mod.rs`): `mod.rs` 250 (the vertex and mesh types, `Region`, `plot_mesh`, the helpers every
builder uses: `lines`, `span`, `to_f32`, `fits_f32`), `axes.rs` 203 (the box, ticks, the 2D
grid), `curves.rs` 126 (curves, parametric curves, ODE solutions), `surfaces.rs` 97 (surfaces,
`Paint`, `triangles`, `face_normal`), `fields.rs` 215 (gradients, arrows, slopes, points,
tangents), `contours.rs` 140 (contours, hessdet), `regions.rs` 161 (restrictions, clipping,
outlines). The cut follows the old file's own section markers. Two helpers moved to where
they have one home: `span` (used by four of the files) to `mod.rs`, `face_normal` (only
`triangles` calls it) to `surfaces.rs`. The sum is 51 lines more than before: each file's
imports. Graphify's cohesion of 0.055 was the sections not talking to each other; they
still call `mod.rs`'s helpers and `fields.rs` calls `surfaces.rs`'s `triangles`, and that is
all. `meshes.rs`'s line left `tests/file_length.rs` (four files remain over the cap), and
its `_ =>` count (5) went to `contours.rs` 2, `curves.rs` 1, `fields.rs` 2 in
`tests/wildcard_arms.rs`.

**O8k as built (2026-12-03).** A `Checked by:` line (line 5 of the header, after `Dates:`)
in 19 design files, the test files that enforce what the file describes, and the main tests
by name where a file's step has them. Found by reading each test file's header comment (they
name their step, `C2e`, `M6d-4`, `5e2`) and grepping `properties.rs` and `stress.rs` for the
topic. Not given the line, because other fronts own them: `cas/c4-solving.md`,
`cas/c3-integration.md`, `cas/i2-trig-powers.md`, `editor.md` (and `README.md`, not edited
by this front). Files with nothing to say, said so: `analysis.md` ("none yet"),
`values.md` ("none, a design only"); `complex.md`, `derivatives.md` and `the-model.md` name
only what is built and say the rest is unchecked. What this found: **no test says which
step it guards beyond its comment**, so the line goes stale as tests are renamed (nothing
checks the line); a test could read the line and see that each file it names exists, if
that proves worth it. `app/tests/ui.rs` and `screens.rs` guard many files at once and are
named only where one design is mostly about them.

**O8h as built (2026-12-03).** The passes over `Expr` that matched every variant were read
(the files with `Expr::Integrate` arms). **Converted to `children()` / `with_children()`,
five, same behavior** (all tests, and `cargo test -p mathcore --all-features --test stress`,
pass): `definitions.rs`'s `occurrences` (only `Var` is its own case; the rest summed the
children), `lang/expr.rs`'s `collect_free_vars` (six arms became one over `children`; the
two binders stay), `cas/calculus.rs`'s `bound_vars` (a binder inserts its name, then every
node recurses through `children`), `substitute` and `substitute_all` (`Neg`, `Bin`, `Call`,
`Call2` now go through `each_child` like `Guarded` did: their `neg`/`call` helpers are
plain constructors, so the node is the same), and `work_out.rs`'s `approximate` (the same
for those four, plus `Diff` and `Integrate`; `RootSum` stays its own arm, its polynomial
stays exact). **Left, because variants differ:** `derivative` and `expand_calculus`
(calculus; each variant has its own rule), the binders' arms in `substitute*` and
`lifted` (a bound variable shields its integrand; a root sum renames), `compile.rs`'s
`lower` and `root_sum.rs`'s `lower` (they build a different type, `Node` and `CNode`, and
refuse different variants), `canon.rs`'s `walk` and `note` (each variant is its own atom
or piece), `to_text` (printing), `with_children` and `children` themselves, and
`simplify.rs`'s `defined` (which variants have a guard). **Stack:** `substitute` now
recurses through `each_child` (three more frames in a debug build: `each_child`, the
`collect`, the closure) where it called itself. `stress.rs`'s `everything` substitutes into
the deepest accepted trees on a small stack (`the_deepest_accepted_expressions_work_everywhere`)
and passes, so it fits; how much margin is left was not measured.

**O8i as built (2026-12-04).** The parity tests are retired, with the user's approval, and
the coverage kept. `{mathcore,document,render}/tests/parity.rs` became `regression.rs` and
their `parity/` folders `regression/` (mathcore: `cases.txt`, `expected.txt`; document:
`commands.txt`, `expected_log.txt`; render: `readout_expected.txt`). The three Python scripts
(`generate.py`, `replay.py`, `readout_cases.py`) are deleted. The fixtures now hold today's
Rust answers: every `KNOWN_DIFFERENCES` entry was folded into them (mathcore 31 entries, 30
changed lines, one entry already equalled Python's text; document 5 entries; render 1 entry)
and the lists are gone, with the same checks as before (exact text, numbers to 1e-9, dots
to 1e-9). Case counts are unchanged: mathcore 132 cases, document 49 log lines from 50
commands, render 13 mesh cases, 3 grids, 8 readout lines. The tests were renamed
(`math_answers_stay_the_same`, `command_messages_stay_the_same`, `plot_mesh_vertex_counts`,
`grid_vertex_counts_and_labels`, `readout_text_and_dots`). **One test went:** mathcore's
`known_differences_mean_the_same`, which compared each changed text with Python's by
numbers on a grid; it needed Python's answers as an oracle. `docs/python-differences.md`
stays as history.

**O7a as built (2026-12-05).** CLAUDE.md's architecture block lost its mathcore changelog:
the mathcore entry went from 113 lines to 25 (block 136 -> 50 lines in all, its budget 136 -> 60, CLAUDE.md 294 ->
208), one line per folder pointing here and to the design files. Nothing was dropped; the
detail moved:

- **The Risch files** (levels, structure, convert, hermite, log_part, primitive, parametric,
  exponential, rde, logderivative, rational, tower, surd, mod): `cas/i3-risch.md`, "The
  files", checked against `cas/risch/`. Stale there: the older tree lacked four files and
  put the residue criterion in `hermite.rs` (it is `log_part.rs`).
- **exact/**: `Integer` (an i64, or limbs up to `MAX_BITS` = 32768 bits, I3a), `Rational`,
  `ModP` (arithmetic mod a prime), `Field` (I3b); the only code that knows what is inside a
  number (`nat.rs` holds the limbs). `numbers.md`.
- **lang/**: `parser.rs` reads text into `Syntax`, what was written; `Expr` (with
  `Expr::Sum`, `Expr::Piecewise` (Step 7, `analysis.md`), `Expr::Guarded`, `Expr::RootSum`),
  `Func`, `Number` (exact `Rational` or approximate f64; pi, e and i are `Expr::Const`
  symbols), `components.rs` (`F(…).x` rewritten to the component). `values.md`, `complex.md`.
- **cas/**: `Canon` (like terms collected, kept in print order; `i² = −1` and exact a + b·i,
  C4b; `{n in Z}` guards make n whole for `Canon`: (−1)ⁿ, trig at r + π·n, C4c; `expand`
  multiplies out, bounded by terms and work; the real compiler refuses i): `c1-canon.md`,
  `complex.md`. `simplify` (into `Canon` and back; what cancelled becomes guards, x ≠ 0;
  common polynomial factors cancel by gcd; the expanded form when strictly smaller).
  `Expr::Guarded` (a value and its `Condition`s, `x {x ≠ 0}`, lifted to the top when
  parsed; compiles to NaN where one fails; expand, factor and diff return what cancelled
  as conditions; the same braces as a drawing line's restriction): `cas/domain.md`.
  `poly.rs` (`Poly`: one atom, dense, `Poly<K>` over any `Field`, `Poly` alone is
  `Poly<Rational>` (I3b); `div_rem`, gcd modulo primes, square-free, subresultants and
  resultants (work-bounded); None on overflow): `c2-polynomials.md`. `factor.rs` (over the
  rationals: common factor, rational roots, quadratic factors by Kronecker, homogeneous in
  two atoms; worked out while parsing, like expand). `apart.rs` (partial fractions by an
  exact linear system: `linear.rs`, `solve_linear`, modulo primes first, then Gauss–Jordan
  over `Rational`). `modular.rs` (primes, residues, Chinese remainders, rational
  reconstruction). `mpoly.rs` (polynomials in several variables, gcd by Brown's modular
  algorithm, for the Risch tower and `fraction_free.rs`). `integrate.rs` (C3: antiderivatives
  by SIN's methods, table, u-substitution, parts, partial fractions; exact definite
  integrals where f and the answer are defined everywhere; worked out while parsing;
  `trig_integrals.rs` and `quadratic_power.rs` are I2's): `c3-integration.md`,
  `i2-trig-powers.md`. `solve.rs` (C4: exact roots, a command's printed answer, not an
  `Expr`; polynomials factored first, rational roots and quadratic factors by Kronecker,
  then the formula; `Canon` makes √q exact, √8 = 2√2; non-real roots listed after the real
  ones, C4b; then `numeric/find_roots.rs` in a range, 7c), `isolate.rs` (C4d: x once,
  undone step by step, trig giving families `{n in Z}`), `system.rs` (C4e: linear systems by
  `solve_linear`; C4g, with parameters, by `fraction_free.rs` (Bareiss), `solve_parameters.rs`):
  `c4-solving.md`.
- **numeric/**: `compile` (the real compiler; `apply`, `node_cost`), `sample`, `contours`,
  parametric curves and points, special functions (`special.rs`), derivatives at points by
  dual numbers (`dual.rs`, `eval_jvp`; the rules come from `diff`: `derivatives.md`), `ode`,
  `root_sum.rs` (evaluates `RootSum`), `find_roots`, `find_critical`, `quadrature`, `wgsl`.
- **the top** (what reads text and plots): two passes (`lang/parser.rs` reads text into
  `Syntax`; `work_out.rs` gives it its meaning, an `Expr`: definitions inlined,
  expand/factor/apart/approx/tangent/hessdet/taylor worked out); `meaning.rs` (when two plot
  texts are the same plot), `tangent.rs` and `linearization.rs` (tangents; `linearize`),
  `hessdet.rs`, `taylor.rs`, `critical.rs`, `equation.rs` and `axis.rs`, `definitions.rs` and
  `defined.rs`, `restrict.rs`, `parametric.rs`, `sampling.rs`, `solve.rs`. Shaped values
  above `Expr`: `vector.rs` a field (9a), `field_ops.rs` (9b), `shaped.rs` a point or vector
  (9c, `work_out/shape_out.rs`), `matrix.rs` a matrix (9d; det, rref by `fraction_free.rs`'s
  reduce). `vectors.md`, `vectors-matrices.md`, `field-operations.md`.
- **Left out of CLAUDE.md on purpose:** the block's old line "the user's call, O6": the
  parser and all symbolic work belong in `mathcore` (the Rules say it too).

**O8f as built (2026-12-05).** `mathcore/src/lang/var.rs`: `Var(String)`, exported as
`mathcore::Var`. `Var::new(&str) -> Result<Var>` (user text: a `MathError`),
`Var::literal(&str)` (our own names: `expect`s), `Var::is_valid`, `as_str`, `into_string`,
Display, `Ord`/`Hash`, `PartialEq<str>`/`<&str>`/`<String>`, `Borrow<str>`. What it admits is
what the tokenizer can produce as one variable: one or more alphabetic characters of any
script, then any number of primes. So `x`, `theta`, `θ`, `y''`, the hidden component names
`Fˣ` and the operand mark `Fᵛ` (`FIELD_MARK`; modifier letters are alphabetic), `λ`
(eigen's variable), the unit vectors; not `x1`, `x_1`, `x y`, `''`, or an empty name. Digits
are out because `x1` reads as `x·1`: such a name could never be printed and read back.
- Now `Var`: `Expr::Var`, `Expr::Diff`'s variable, the `var` of `Integrate`, `RootSum` and
  `Sum`, `Shape::Sum`, and Canon's `Atom::Var`, `Parity`, `Diff`, `Integrate`, `RootSum`.
  Left as `&str`/`String` on purpose: function parameters naming a variable (`diff(expr,
  var: &str)`), `free_vars`' set, `Definitions`' names, the compiler's scope, and the
  document and app crates (they only compare names, and the sweep stayed mechanical).
- `Expr::var(&str)` goes through `Var::literal`: it panics on an invalid name, so a name
  from the user must not reach it unchecked. The public entry points that take a name as
  text check it first with `Var::new`: `solve_equation`, `solve_system`, `apart`,
  `antiderivative`, `definite` (no answer), `taylor`, and `work_out`'s name reader.
- Surprises: `solve`'s `unknown_name` called `Expr::var(unknown)` to test the text (now
  `Var::new` first); `tests/systems.rs` built unknowns `x0`, `x1`, ... "that can't be
  typed" (now CJK letters); nothing else in the code or tests built an invalid name, and the
  regression outputs didn't change. The synthetic names (`fresh_name`'s letters, `nth`'s
  `y'`, Risch's `z`) all passed.
- Tests: `var_names_of_a_parsed_expression_are_valid` and `var_new_never_panics` in
  `tests/properties.rs`.

## O9: architecture for the long horizon (discussed 2026-12-06; O9e, O9f decided 2026-12-10)

From a conversation about where the project goes (motive: completeness, `cas/decisions.md`
decision 4: three kinds of answer, four reasons for "can't tell"). O9a and O9b are built
(`verdict.md`), O9c, O9d and O9f C too (below).

**Accepted by the user:**
- O9a: one answer type, `Verdict<T>`: found (exact or approximate; all of them or only
  those found), none (with its proof), can't tell (with its reason). Replaces the
  per-feature shapes (`Undecided`, `Decided`, `SystemSolutions`, `ConstrainedVerdict`,
  hessdet's `Verdict`, `solve`'s `Answer`, `NumericRoots`, `ExactCritical`) and the
  answer wording written twice (`cas/solve.rs` and the app's `solved_math.rs`).
  **Built 2026-12-22** (`verdict.md`, "O9a as built"): `lang/verdict.rs`; the wording in
  one home, `cas/words.rs`.
- O9b: completeness measured per area (decision 4's reasons over the property tests'
  questions). Open: a test whose count may only fall, or a report of the reasons each run
  (recommended). **Decided 2026-12-22: a report; built** ("O9b as built", below).
- O9c: mathcore's flat top level (31 files): feature pairs (`critical`/`critical_exact`,
  `constrained`/`constrained_exact`, `matrix`/`matrix_numbers`) and two `solve.rs` (the
  top's numeric one and `cas/solve.rs`). How far to go (a rename, or folders per
  feature) is still to be asked. **Decided 2026-12-22: folders per feature; built** ("O9c as built").
- O9d: one module per command (as `steps.rs`, `critical_points.rs`,
  `constrained_extrema.rs` already are), so `commands.rs` becomes a thin table; the
  document crate's files are near the 800-line cap.

**Decided (the user, 2026-12-10, accepting the recommendations):**
- O9e: **`Expr` stays a scalar.** A kind of object goes inside `Expr` only when its value
  is a scalar, of type X → ℝ (or ℂ) in R3's types (`types.rs`); anything of another type
  goes beside it, as a container of `Expr`s: shaped values (vectors, matrices, as today),
  sets and intervals, logic formulas, sequences. This replaces the proposed test (`diff`,
  `compile` and `simplify` all meaningful), which a matrix passes. `Integrate`, `Sum` and
  `RootSum` are inside: each is one number.
- O9f A: `Expr` keeps only "the user wrote an integral". "None was found" is O9a's
  `Verdict<Expr>` (found; none, with Risch's proof; can't tell, with the reason), which
  carries the held integral to show and to compute numerically. A follows from O9a.
- O9f B: `Condition` in its own file now (`lang/condition.rs`, with `Rel`), used by
  `Guarded` and `Piecewise`. When `or` arrives (`{x < 0 or x > 1}`) it becomes a logic
  formula, beside `Expr` by O9e. Quantifiers (CAD, Tarski) wait until something needs them.
- O9f C: three binders, not four: `Diff` binds nothing (in `diff(f, x)` x stays free, and
  substitution expands it first). `Integrate`, `Sum` and `RootSum` stay three variants (they
  mean different things; exhaustive matches want them apart), with **binding in one home**:
  one function giving a binder's variable, the parts it binds and the parts it doesn't,
  used by `free_vars`, `substitute`, `substitute_all` and `bound_vars`, and a property
  that substitution never captures, for each binder. Found while checking: `substitute`
  into an `Integrate` didn't rename on capture (x → t in ∫₀¹ x·t dt gave ∫₀¹ t·t dt)
  while the others did.

**O9f C as built (2026-12-22):**
- `lang/binding.rs`: `binder(expr) -> Option<Binder { var, inside, outside }>` (exhaustive
  over `Expr`; the parts, `inside` then `outside`, are the node's children in order) and
  `rebound(expr, var, parts)`, the node with a new variable and parts. `free_vars`,
  `bound_vars` and substitution read the rule from there. `lift_guards` keeps its own
  per-node rules (where a condition goes is about guards, not binding).
- `substitute` is now `substitute_all` of one name, so there is one substitution.
- The capture found while designing (x → t into an integral) had been fixed already, on
  2026-12-10. Another was left: renaming and substituting were two passes, so a value for
  the new name replaced the renamed variable (x → t, u → 5 gave ∫₀⁵ exp(t·5²) du). The
  renaming now goes into the map of values, one pass. The properties
  `substituting_into_*_never_captures` (integral, sum, root sum) fail on the old code.
- A root sum's z is now renamed only when a value that is really put in holds z (before:
  whenever any value did). `fresh_name` also skips `i`, which reads as the constant.
- Found: a root sum whose body holds a `sum` can't be evaluated (`compile` refuses it).

**O9d as built (2026-12-22):** `commands.rs` (700 → 444 lines, 119 of them `HELP`) is the
table: `Command`, the dispatch of `parse`, `Display` and `run_command`, and the file
commands (which the app runs). Its families are in `document/src/commands/`: `plot` (plot,
gradient, tangent, the color), `levels` (contour, hessdet), `remove` (remove, hide,
`Removal`), `slider`, `view` (view, range, scale, types), `preset`, `calls` (the start of
`solve(…)`, `critical(…)`, `equilibria(…)`, `extrema(…)`). The questions' answers stay in
their own modules. `RESERVED_NAMES` stays in `actions/definitions.rs`. No behaviour change:
the wildcard arms in the moved parsers became `if let` / `let else` (the ratchet, O8c).

**O9b as built (2026-12-22):** `mathcore/tests/completeness.rs` asks each area a fixed set
of the property tests' kinds of question (drawn from one seed) and prints how each was
answered; it fails only on a panic or a malformed verdict (a `Found` holding nothing with
coverage `All`, a can't-tell with no words). Not a ratchet: the counts may go either way.
It is in the fast tier (~3 s in a debug build); see the table with
`cargo test -p mathcore --test completeness -- --nocapture`. "solve" is the exact methods
alone (`solve_equation`); "solve, range" is `solve(…, x, -5, 5)`, which searches
numerically where they can't tell; "error" is a `MathError` (bad input, or a refusal
kept as an error). The first table:

| area          | exact, all | exact, some | approx, all | approx, some | none | undecidable | unknown | too costly | outside scope | error | total |
|---|---|---|---|---|---|---|---|---|---|---|---|
| solve         |         40 |           7 |           0 |            0 |    0 |           0 |       0 |          0 |            13 |     0 |    60 |
| solve, range  |         19 |           1 |           0 |            7 |    0 |           0 |       0 |          0 |             3 |     0 |    30 |
| systems       |         21 |           0 |           0 |            0 |    2 |           0 |       0 |          0 |            17 |     0 |    40 |
| integrate     |         23 |           0 |           0 |            0 |    9 |           0 |       0 |          0 |             8 |     0 |    40 |
| definite      |         16 |           0 |           0 |            0 |    0 |           0 |       0 |          0 |            24 |     0 |    40 |
| critical      |         16 |           0 |           0 |            0 |    2 |           0 |       0 |          0 |             6 |     0 |    24 |
| constrained   |          2 |           0 |           0 |            0 |    0 |           0 |       0 |          0 |            14 |     0 |    16 |
| equilibria    |          0 |           0 |           0 |            0 |    5 |           0 |       0 |          0 |            11 |     0 |    16 |

Read: no method yet says "undecidable" or "unknown" (Richardson's and Schanuel's reasons
exist in the type, unused); every can't-tell is outside the scope. The weakest areas are
constrained extrema and equilibria of random quadratics (31 of the can't-tells, with
critical points, are "a factor with no exact roots": the exact search lists only points
whose coordinates it can write), definite integrals (half "not shown continuous", half
"no elementary antiderivative"), nonlinear systems (`solve_system` is linear only) and
`e^(bx) = c + ax` (Lambert W). A quintic is "exact, some": its factor is left unsolved.
"approx, all" is empty by design: a numeric
search never proves it saw every root.

**O9c as built (2026-12-22):** folders per feature at mathcore's top (the user's choice). A
mechanical move; `lib.rs`'s public names are unchanged. This replaces the flat map of the top
in "O7a as built". Each `mod.rs` only declares its files, so every import names the file.

| folder (`mathcore/src/`) | files (the old name where it changed) |
|---|---|
| `plot/` | `axis`, `equation`, `parametric`, `restrict`, `tangent`, `sampling`, `meaning` |
| `definitions/` | `set` (`defined.rs`), `parse` (`definitions.rs`) |
| `types/` | `value` (`types.rs`), `rules`, `formula` (`typing.rs`) |
| `derivatives/` | `jacobian`, `paths` (`derivative_paths.rs`), `linearization`, `taylor` |
| `vectors/` | `shaped`, `field` (`vector.rs`), `operations` (`field_ops.rs`) |
| `matrix/` | `value` (`matrix.rs`), `numbers` (`matrix_numbers.rs`), `eigen` |
| `critical/` | `numeric` (`critical.rs`), `exact` (`critical_exact.rs`), `hessdet` |
| `constrained/` | `numeric` (`constrained.rs`), `exact` (`constrained_exact.rs`) |

Left at the top: `work_out` and `ode` (a file with its own subfolder already), `equilibria`
(one file for both its methods), `exact_points` (shared by critical, constrained and
equilibria), `settled` (the lowest helper, used by several folders), `solve_call`
(`solve.rs`, renamed so it isn't taken for `cas/solve.rs`) and `risch_checks` (tests).

`tests/layers.rs` ranks files by module path (`plot::axis`), with the ranks they had and no
exemptions; it rejects `super::` and grouped `crate::folder::{…}` imports in a feature
folder, which it couldn't follow. The ranks are per file, not per folder: seen as wholes,
folders import each other both ways (`definitions/parse` uses `work_out`, which uses
`definitions/set`, which holds `matrix/value`), as the files did before.

**Was undecided (2026-12-06), as discussed then:**
- O9e: new kinds of object inside `Expr` or beside it (as matrices and points are). A
  proposed test: inside only if `diff`, `compile` and `simplify` all have a meaning for it.
- O9f: `Expr`'s duties. Today: the hub (17 files match every variant), what is plotted,
  the domain (guards), exactness, held questions (`Diff`, `Integrate`, `Sum`), answers
  with no other form (`RootSum`), the source for printing. Three tensions:
  A. value or question: a held `Integrate` means both "the user wrote an integral" and
  "none was found"; `Verdict` could take the second. B. `Condition` will want and/or/not
  and quantifiers (CAD, Tarski), becoming its own type. C. four binders (`Diff`,
  `Integrate`, `Sum`, `RootSum`): keep four variants, or one; either way the binding
  rules (substitution, free variables) should have one home (not checked yet).


## Property test times (2026-12-11)

Each test of `crates/mathcore/tests/properties.rs` alone, `PROPTEST_CASES=20000`, release build, the test binary run directly (`--exact <name>`), wall time. All 115 passed. The machine was shared with three other agents building and testing at the same time, so the times are noisy (the slow ones by perhaps 1.5x); the order and the sizes are what to read. Total: 3492 s (58 min).

| Test | Seconds |
|---|---:|
| exact_critical_points_make_the_gradient_zero | 657.6 |
| every_rational_function_is_integrated | 596.4 |
| rational_functions_are_integrated | 528.7 |
| poly_factor_overflow_is_never_wrong | 371.4 |
| a_planted_common_factor_cancels | 128.7 |
| critical_points_are_in_the_range_with_a_small_gradient | 125.0 |
| exact_constrained_points_are_on_the_curve_with_parallel_gradients | 120.2 |
| constrained_points_are_on_the_curve_with_parallel_gradients | 114.6 |
| big_integers_follow_the_laws | 100.5 |
| many_distinct_roots_solve_by_the_cover_up_rule | 70.1 |
| curl_of_grad_and_div_of_curl_vanish | 66.7 |
| parameters_in_systems_agree_with_the_substituted_system | 36.8 |
| special_cases_agree_with_the_substituted_system | 35.0 |
| poly_factors_multiply_back | 31.2 |
| an_operations_result_type_is_its_rule | 30.1 |
| a_rational_factor_in_x_is_found_with_parameters | 28.9 |
| partial_fractions_add_back_up | 24.9 |
| matrices::matrix_powers_add_and_negative_powers_undo | 23.4 |
| expand_follows_the_algebra | 21.3 |
| meaning_ignores_order | 20.7 |
| trig_powers_are_found | 18.3 |
| solve_undoes_to_a_planted_root | 17.5 |
| derivative_paths_agree | 17.1 |
| analysis_nodes_print_and_read_back | 16.1 |
| a_shifted_bowl_has_its_one_extremum_at_its_centre | 15.2 |
| numeric_roots_are_roots_in_range | 14.1 |
| a_planted_exact_minimum_is_found | 13.5 |
| gcd_agrees_with_euclid | 12.8 |
| meaning_ignores_how_its_written | 12.7 |
| solve_finds_planted_roots | 11.0 |
| antiderivatives_differentiate_back | 10.8 |
| symbolic_coefficients_give_the_real_roots | 10.8 |
| matrices::the_inverse_undoes_the_matrix | 10.2 |
| planted_linear_forms_are_found | 7.6 |
| matrices::determinant_and_transpose_rules | 7.5 |
| systems_give_back_a_planted_solution | 6.8 |
| poly_overflow_is_none_never_wrong | 6.8 |
| exact_definite_integrals_match_numeric | 6.8 |
| constants_as_names_mean_their_values | 6.5 |
| a_range_splits_at_any_point | 6.5 |
| expand_is_idempotent | 6.2 |
| eigenpairs_satisfy_a_v_equals_lambda_v | 6.0 |
| square_free_parts_multiply_back | 5.2 |
| printing_round_trips | 4.7 |
| meaning_is_the_simplified_form | 4.2 |
| taylor_of_a_fraction_matches_it_near_the_point | 3.9 |
| big_exact_numbers_print_and_read_back_exactly | 3.6 |
| subresultants_are_their_determinants | 3.5 |
| canon_reads_back_as_itself | 3.5 |
| whole_number_rules_keep_the_value | 3.2 |
| taylor_of_a_polynomial_is_itself | 3.1 |
| gcd_is_the_greatest_common_divisor | 3.0 |
| definitions_inline_to_the_same_value | 2.9 |
| lifting_keeps_the_value | 2.9 |
| linear_systems_give_back_a_planted_solution | 2.8 |
| var_names_of_a_parsed_expression_are_valid | 2.8 |
| factor_keeps_the_value | 2.7 |
| a_sum_is_a_staircase | 2.7 |
| rationals_follow_the_field_laws | 2.7 |
| dropped_guards_hold | 2.6 |
| a_functions_graph_is_the_function | 2.5 |
| poly_factor_finds_planted_roots | 2.5 |
| a_gradient_fields_arrows_are_the_partials_at_each_point | 2.4 |
| rational_arithmetic_never_panics | 2.4 |
| factoring_a_fraction_adds_no_conditions | 2.3 |
| the_first_piece_that_holds_wins | 2.1 |
| canon_ignores_grouping | 2.0 |
| factor_is_idempotent | 2.0 |
| a_sum_is_its_terms | 1.9 |
| dual_numbers_add_the_terms_derivatives | 1.8 |
| square_free_finds_planted_multiplicities | 1.7 |
| gaussian_arithmetic_is_exact | 1.7 |
| expand_keeps_the_value | 1.5 |
| guards_hold_where_the_input_is_defined | 1.5 |
| expand_and_factor_keep_holes | 1.5 |
| a_condition_that_always_holds_is_no_condition | 1.5 |
| simplify_is_idempotent | 1.4 |
| dual_numbers_agree_with_diff | 1.4 |
| canon_ignores_order | 1.4 |
| approx_keeps_the_value | 1.4 |
| the_smaller_form_is_never_bigger | 1.2 |
| parametric_never_panics | 1.2 |
| canon_cancels_exactly | 1.2 |
| matrices::the_determinant_is_the_cofactor_expansion | 1.1 |
| poly_arithmetic_matches_values | 1.1 |
| diff_matches_finite_differences | 1.0 |
| resolve_each_accounts_for_every_definition | 1.0 |
| integer_arithmetic_matches_i128 | 1.0 |
| factoring_then_expanding_is_expanding | 0.9 |
| mixed_partials_commute | 0.9 |
| literals_read_as_their_value | 0.9 |
| canon_keeps_the_value | 0.9 |
| whatever_parses_evaluates_without_panicking | 0.8 |
| polys_round_trip_through_canon | 0.8 |
| decimal_reading_agrees_with_f64 | 0.7 |
| square_roots_square_back | 0.7 |
| simplify_keeps_the_value_of_fractions | 0.6 |
| parse_never_panics | 0.6 |
| simplify_keeps_holes | 0.6 |
| div_rem_divides | 0.6 |
| an_expanded_polynomial_is_a_plain_sum | 0.5 |
| rational_powers_are_repeated_products | 0.5 |
| integer_gcd_and_lcm_are_right | 0.5 |
| simplify_keeps_the_value | 0.5 |
| rational_order_is_by_value | 0.4 |
| to_f64_is_the_nearest_float | 0.4 |
| decimals_round_trip | 0.3 |
| primitive_parts_are_primitive | 0.3 |
| simplify_keeps_exact_numbers_exact | 0.3 |
| floats_round_trip_through_rationals | 0.2 |
| small_rational_arithmetic_matches_cross_multiplying | 0.2 |
| var_new_never_panics | 0.2 |
| a_perfect_power_to_a_fractional_power_is_exact | 0.1 |
| rationals_are_in_lowest_terms | 0.1 |
| number_folding_agrees_with_f64 | 0.1 |

Four tests are 62% of the time (2154 s): `exact_critical_points_make_the_gradient_zero` (658 s), `every_rational_function_is_integrated` (596 s), `rational_functions_are_integrated` (529 s) and `poly_factor_overflow_is_never_wrong` (371 s). The next seven (70-130 s) take about 730 s, and the other 104 together about 610 s. Cutting a test's cases or strength is the user's call, not made here; the ways to shorten the four are cheaper generators (smaller degrees and coefficients for the rational-function and critical-point inputs, which the properties draw wide) or splitting each into a cheap broad property and a deep one run only in the 20,000-case pass.

### Fewer cases, not smaller inputs (2026-12-11, the user's call)

Round 18 first made the four cheaper by shrinking their inputs (cubic surfaces, degree-4
rational functions, quadratic wide factoring: about 480 s in all). The user turned that down:
"use complex surfaces like degree 5-6 rational ones and quartic surfaces, just do fewer cases".
So the inputs are the original ones again and each test has its own share of the cases:
`exact_critical_points_make_the_gradient_zero` an eighth (2,500 at 20,000),
`every_rational_function_is_integrated` and `rational_functions_are_integrated` a 128th (156;
they were a 32nd), `poly_factor_overflow_is_never_wrong` a quarter (5,000).

| Test | Before (s) | With fewer cases (s, idle machine) |
|---|---:|---:|
| exact_critical_points_make_the_gradient_zero | 658 | 618 |
| every_rational_function_is_integrated | 596 | 473 |
| rational_functions_are_integrated | 529 | 444 |
| poly_factor_overflow_is_never_wrong | 371 | 285 |

**Found: the time is in a few cases, not in their number.** A quarter or an eighth of the
cases saves 7–25%. `every_rational_function_is_integrated` at 20 cases took 69 s (3.4 s a
case on average); at 156 cases, 473 s. A few inputs take minutes each and dominate the total,
so cutting cases mostly trades away coverage, and the times vary run to run with which
monsters are drawn. Shortening these further means finding those inputs and seeing why one
integration (or one exact critical-point search) takes minutes: a work limit that is too
high, or a slow step worth fixing.

### Why a few inputs take minutes (round 19, 2026-12-11)

**There are no such inputs; the "fewer cases" never applied under `PROPTEST_CASES`.** Each of
the four was run alone at `PROPTEST_CASES=20000` (release, the four at once on one machine)
with a temporary guard timing every case (not committed). The slowest single case of each:
`exact_critical_points_make_the_gradient_zero` 0.80 s, `every_rational_function_is_integrated`
0.84 s, `rational_functions_are_integrated` 1.94 s, `poly_factor_overflow_is_never_wrong`
under 0.5 s. Cases over half a second: 8, 22, 55 and 0, adding up to 5, 14 and 43 s. The time
is the number of cases: each test ran **about 20,000 cases**, not the 2,500 / 156 / 5,000
that round 18 wrote down, at 10-30 ms a case.

**Cause.** The `proptest!` macro applies `contextualize_config` to a test's own config
(`#![proptest_config(ProptestConfig { cases: default().cases / 128, .. })]`) and that lets
`PROPTEST_CASES` override `cases` again. So the divisor works only in the fast tier (256 / 128
= 2) and does nothing at 20,000 (checked: `PROPTEST_CASES=256` ran about 256 cases of
`every_rational_function_is_integrated`). The round 18 numbers ("3.4 s a case", "a few inputs
take minutes") came from reading a total as if it were 156 cases. Nothing in `cas/` is slow
enough to bound or speed up: the worst case is 1.9 s.

**The fix** (`properties.rs`): `proptest_divided! { 128; fn … }` is `proptest!` for a test that
runs a share of the cases; `divided(n)` takes `ProptestConfig::default()` (which has read
`PROPTEST_CASES`) and divides `cases` after that, and the macro hands the config straight to
`proptest!`'s own body (`proptest_helper!`), so shrinking, the `.proptest-regressions` file
and the test names are as before. The four blocks use it with their divisors (4, 8, 8, 128;
neither the divisors nor the generators changed). Counted with a temporary `eprintln!` per
case: at `PROPTEST_CASES=20000` the cases run are 2569, 225, 225 and 5069, that is the share
(2,500, 156, 156, 5,000) plus the 69 saved failing inputs of the regressions file that
proptest replays first; at 256 they are 101, 71, 71 and 133 (32, 2, 2, 64 + 69).

| Test | Cases at 20,000 | Slowest case (s) | Before (s, four at once, every case run) | After (s, alone, release) |
|---|---:|---:|---:|---:|
| exact_critical_points_make_the_gradient_zero | 2,569 | 0.80 | 548 | 88 |
| every_rational_function_is_integrated | 225 | 0.84 | 382 | 6 |
| rational_functions_are_integrated | 225 | 1.94 | 342 | 6 |
| poly_factor_overflow_is_never_wrong | 5,069 | < 0.5 | 236 | 99 |

The four now take 199 s together instead of 1,508 s. Round 18's own column (618, 473, 444,
285 s) was measured the same way as "before" here: all 20,000 cases ran.

### Guards enclosed by intervals (round 21, 2026-12-22)

The 20,000-case run went from 186 s after round 19 to 1097 s after round 20. Each test was
timed alone on both sides: the growth was round 20's guards decided by intervals (73224b5),
in the tests whose inputs have constant guards. Nothing was wrong in the answers; an
enclosure was slow, in four ways, each fixed where it arose (no generator, case count or
property changed, and every decided answer stays decided):

- **A gcd by Euclid on every dyadic fraction.** An interval's ends are n/2^k, and reducing
  one ran hundreds of bignum divisions. `Integer::gcd` answers a power of two by counting
  twos.
- **Three precisions for what none can decide.** ln of −1 or asin of 1.46 failed at 64 bits
  and was worked out again at 128 and 256, where it costs ten times as much. A failure that's
  proven (`enclose::Fail::Never`: a variable, or an interval wholly outside the domain) stops.
- **Both ends of a single number.** `exp`, `ln` and `atan` of an exact number summed the same
  series twice (`Precision::from_ends`).
- **A first try at 64 bits.** Most guards are far from 0; 32 bits is now tried first
  (`enclose::LEVELS`), about three times as fast where the guard is decided.

`PROPTEST_RNG_SEED=7`, `PROPTEST_CASES=20000`, release, each test alone (s; "head" was run
six at once, the others one at a time, so read the sizes):

| Test | Before round 20 | After round 20 | Fixed |
|---|---:|---:|---:|
| solve_undoes_to_a_planted_root | 29 | 965 (no seed) | 101 |
| meaning_ignores_how_its_written | 17 | 190 (no seed) | 27 |
| whole_number_rules_keep_the_value | 6 | 151 (no seed) | 11 |
| meaning_ignores_order | 26 | 147 (no seed) | 34 |
| analysis_nodes_print_and_read_back | 19 | 112 | 48 |
| meaning_is_the_simplified_form | 8 | 31 (no seed) | 10 |
| printing_round_trips | 6 | 12 | 11 |
| the whole run | 186 | 1097 | 179 |

What's left over "before" is work that wasn't done then: guards that are now decided, and
in the random-expression tests `definite` integrating what it refused at once. The new round
20 and 21 properties take 1 to 80 s each, under the slowest old ones.

### The GPU tests on Linux (2026-12-23)

Three repairs, all pre-existing and none to do with what they were found alongside. The
screenshot tests failed 66 of 66 on this machine, and the cause was none of the things it
looked like (the RADV "not a conformant Vulkan implementation" warning is Mesa's and is
harmless; it is printed straight to stderr and no `MESA_LOG_*` setting silences it).

1. **`tests/output/` is gitignored, so a fresh checkout has no such folder** and
   `image.save` failed with `NotFound` — reported as "tests/output is writable", which sent
   the search the wrong way. `shot` now makes the folder.
2. **Two or three of the 66 then failed per run, a different pair each time**, with
   `BadAccess` from inside `wgpu_hal::gles::egl`. wgpu's GL backend enumerates the same
   GPUs a second time through EGL, and an EGL context may only be current on one thread at
   a time, so a parallel run races. `shared_gpu` now asks for `Backends::PRIMARY` (Vulkan,
   Metal, DX12 — not GL), which is what the app uses anyway. Four consecutive runs green
   after it; the adapter sort by `DeviceType` never excluded a backend, only ranked
   device kinds.
3. **`files.rs`'s path tests assumed Windows.** `C:/math` is an absolute path only there;
   everywhere else it is relative, so `calc_path` rightly put it inside the folder and the
   assertions failed. The tests now build a root for the platform, and the `..` case says
   which behaviour it expects and why: `std::path::absolute` folds `..` away on Windows,
   while POSIX keeps it, since `a/../b` and `b` are different files when `a` is a symlink.
   Both name the same file, so the app is right either way.

The lesson worth keeping: a test's `expect` message is a claim about the failure, and two
of these three were found slowly because the message named a cause ("is writable") that
was not the real one.

### Property test times, round 25 (2026-12-23)

**As built.** After round 24 the 20,000-case run took 465 s. Each of the 146 properties was
timed alone before and after (release, one at a time, other agents on the machine): 3,226 s in all, 30 of them
over 30 s. No one case was slow; the newest properties mostly ran every case, and several
older ones had grown to 90-200 s. Sixteen got a share of the cases with `proptest_divided!`
(no range, generator or check changed). The whole run now takes 144 s.

| Test | Share of the cases | Before (s) | After (s) |
|---|---:|---:|---:|
| polynomials_times_trig_powers_are_found | 1/8 | 204 | 18 |
| a_linear_function_on_an_ellipsoid_has_a_min_and_a_max | 1/16 (was 1/4) | 123 | 18 |
| exact_stationary_points_in_space_make_the_gradient_zero | 1/16 (was 1/4) | 120 | 19 |
| found_equilibria_in_space_are_in_the_box_where_the_field_is_zero | 1/32 (was 1/8) | 93 | 20 |
| constrained_points_are_on_the_curve_with_parallel_gradients | 1/4 | 148 | 32 |
| critical_points_are_in_the_range_with_a_small_gradient | 1/4 | 142 | 29 |
| a_planted_common_factor_cancels | 1/4 | 127 | 23 |
| exact_constrained_points_are_on_the_curve_with_parallel_gradients | 1/4 | 120 | 34 |
| found_equilibria_are_in_the_range_where_the_field_is_zero | 1/4 | 116 | 25 |
| big_integers_follow_the_laws | 1/4 | 107 | 30 |
| linear_equilibria_in_space_have_the_kind_and_eigenpairs_of_their_matrix | 1/4 | 95 | 17 |
| sec_csc_powers_are_found | 1/4 | 94 | 27 |
| polynomial_trig_parts_differentiate_back | 1/4 | 91 | 22 |
| trig_powers_are_found | 1/4 | 91 | 27 |
| curl_of_grad_and_div_of_curl_vanish | 1/4 | 86 | 14 |
| an_unwound_rootsum_changes_by_the_integral_of_its_derivative | 1/4 | 81 | 16 |

The fast tier's counts fall with these (256 cases divided: 8 for the 1/32, 16 for 1/16).
`critical_points_are_in_the_range_with_a_small_gradient` failed once at 20,000 cases before
the change and passed after (a random draw, not fixed): c = [1, 2, 1, 2, 2, 1, 1, -1],
lo = -5.848288432665916, hi = 1.1875638904125287 leaves a gradient of 2.8e-5 at
(-1.0031, 0.0031), a degenerate point, over the bound of 9.5e-6.

**O8j as built (2026-12-20).** The first full run, over the whole workspace (14,884 mutants,
~79 h at -j 3, commit 81e0fe3; report in `target/mutants/mutants.out/`). Caught or timed
out, by crate: mathcore 98.9% (85 missed), document 90% (136), render 78% (473), typeset 47%
(287), app 34% (705: GPU and UI code only the ignored screenshot tests reach). mathcore's 85
were all `constrained.rs`: `classify`'s second-order test Q was never checked, because the
neighbour comparison behind it gives the right verdict anyway. Q, the neighbour verdict and
the unit tangent are now functions of their own with unit tests against hand values.
document's real gaps got tests (Session's log and redo, `same_content`, `splice` ids, each
drawing word's usage message, `styles::drawn`'s table and edges, slider and range limits,
the old `lorenz` line, cost limits). Two checks no input could fail are gone (`set_range`'s
finite width, `matrix_plot::constant`'s finite value: `Definitions` refuses a non-finite
constant). Left as they are, changing nothing observable: `>` vs `>=` on float cost limits,
`level_words`' `b > e` (two words never share a position), the tangent's sign (both
directions are tried). A recheck of the changed files was stopped at 25 of 327; its misses
were those, the vector/point column guards in `display.rs` and `display_of`'s indent guard
(likely redundant). render, typeset and app not yet looked at.

**O8j round 25 as built (2026-12-23).** The first pass over render's and the app's pure
survivors, tests only (`crates/{render,app}/tests/mutants_*.rs`). Survivors of the full run
targeted (kills are by construction of the tests; only `focus.rs` was spot-checked, on a
partial run, and its misses got tests): render `focus.rs` 109, `meshes/fields.rs` 96,
`integral.rs` 57, `meshes/matrices.rs` 49, `picking.rs` 48, `camera.rs` 24, `surfaces.rs` 20,
`contours.rs` 19, `grid.rs` 15, `axes.rs` 12, `meshes/mod.rs` 7, `frame.rs` 6; app
`syntax.rs` 14, `display_math.rs` 14 (`eigen_math`), `highlight.rs` 7, `messages.rs` 5,
`files.rs` 11. Equivalent, so left: float `>` vs `>=` at an exact threshold (tiny
determinants and lengths, `ray_at`'s guards, the levels' 1.5); the NaN guards behind a filter
that drops NaN anyway (`arrow_list`, slopes, `arrow_strokes`); `head_sides` at exactly 0.9;
the tolerance that says a parametric curve closes (`* span` or `/ span`); a parametric
plot's restriction test (none can be written); `integral.rs`'s leaf count and split margin
(cost only); the file dialogs and the two font family names (nothing a test can call or
tell). Not looked at: `regions.rs`, `readout.rs`, `curves.rs`, `extrema.rs`, the app's
widgets and viewport, typeset. **Found** (test ignored in `app/tests/mutants_text.rs`):
`syntax::word` leaves the second of two run-together names uncolored (`xy`, `xsin(x)`),
because the tokenizer's implicit `*` shares its position.

**O8j round 35 as built (2026-12-28).** The four render files no mutation run had covered,
tests only (`crates/render/tests/mutants_{regions,readout,curves,extrema}.rs`, 43 tests).
Checked by changing the source by hand, one change at a time (`cargo mutants` isn't installed
here): all 60 changes tried fail a test (curves 14, readout 18, regions 15, extrema 13);
`regions.rs`'s `search_ranges` is held by the extrema tests, through the ranges its note
prints. Left, as equivalent or out of a test's reach: `restricted`'s grid and dot arms (no
restricted plot makes them); `crossing`'s range check (m ≤ 0 at one end and > 0 at the other
keeps t in 0..1); the outline's NaN branch (m is never NaN) and `clip_triangle`'s shortcut
for a triangle wholly inside; a cut vertex's normal (its edge's first end: any end would
do); `value_between`'s equal times and non-finite height (a solution's times rise, its
points are finite); the readout keys of kinds that never read a value; the search errors
`extrema_mesh` passes on (ranges no view gives). Nothing found wrong.

**O8j typeset as built (2026-12-23).** Tests only (`crates/typeset/tests/mutants_layout.rs`,
`layout_numbers.txt`, `mutants_caps.rs`). The layout's numbers are held whole: every glyph,
rule and stroke of 39 displays, with metrics in which each character has its own size. The
rest: the depth cap through every kind of child of `Expr` and `Syntax`, the node and display
caps at their exact values, `atom_count` and `depth_up_to` per variant, the forms of a product
and a difference, names with subscripts. `cargo mutants -p typeset` (21 min at -j 3): 631
mutants, 77 unviable, 547 of the other 554 caught (was 47% on the full run), 7 left, all
equivalent: `Boxed::put`'s width (every caller sets the width afterwards), `fraction`'s two
`max`es against the bar (the numerator and denominator already reach past it, three
mutants), `scripts`' `room < want` against `<=` (adds 0), a grid's ascent before centering
(always 0), and an accent mark's descent (never the lowest thing).
