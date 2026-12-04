# C2c′: the domain in the tree

Status: built · Front: C · Touches: mathcore (expr.rs, parser.rs, compile.rs, calculus.rs, canon.rs, simplify.rs), document (reading.rs)
Dates: designed 2026-11-23, built 2026-11-24
Checked by: `mathcore/tests/guards.rs` and `restrict.rs` (the braces); `properties.rs` (`simplify_keeps_holes`, `guards_hold_where_the_input_is_defined`); `stress.rs` (`parsing_the_deepest_expressions_fits_half_the_stack`, `simplifying_the_deepest_expressions_keeps_guards`); `document/tests/regions.rs`.

Expr::Guarded and Condition: one brace language for guards and M6d regions. Open: the stack margin (the deepest parse needs ~900 KB of 1 MB; see as built), since fixed by O2 (~320 KB; organization.md). Moved from ROADMAP.md word for word.

#### C2c′ design: the domain in the tree (written 2026-11-23, for the user's review)

**The idea in one line:** a guard is a condition on the domain of the *whole* expression,
since the domain of f + g, f·g or sin(f) is where every part is defined. So guards never
need to sit deep inside a tree: they can always go to the top. The node is then just
`Simplified` (an expression and its guards, C1d) made into part of the tree, and
**guards live only at the top** of an expression, as `show` already prints them.

```text
expand(x^2/x)              x {x ≠ 0}
factor(x^3/x - x)          x*(x - 1) {x ≠ 0}
expand(x^2/x) + 1          x + 1 {x ≠ 0}                 lifted to the top
sin(expand(x^2/x))         sin(x) {x ≠ 0}
diff(expand(x^2/x))        1 {x ≠ 0}                     a derivative keeps its domain
y = expand(x^2/x)          plots y = x with the hole at 0 (NaN there, like y = x^2/x)
```

**The node:** `Expr::Guarded(Box<Expr>, Vec<Condition>)`, never with an empty list, and
by construction never inside another node except `integrate`'s body (below). A
`Condition` is what a guard prints as, so reading the printed text back gives the same
tree:

- `NonZero(e)`: `{e ≠ 0}` (a cancelled denominator).
- `Compare(chain)`: `{x > 0}`, `{-1 ≤ x ≤ 1}`, `{x ≥ 1}`: what ln, sqrt, asin, acosh,
  atanh and fractional powers need. The same chain M6d's restrictions read (<, <=, >, >=).
- `Defined(e)`: `{tan(x) defined}`, for a piece with no simple comparison.

`simplify`'s `Guard` becomes this `Condition` (one type, not two), and C1d's `Piece`s
are read from it: `{x > 0}` is the piece "ln(x) defined" in canonical form, so `simplify`
of a guarded expression finds the guard still needed and keeps it (`simplify(x {x ≠ 0})`
is `x {x ≠ 0}`: idempotent).

**Where it's made:** `expand` and `factor` (and later anything else worked out while
parsing) run `simplify`'s bookkeeping on their input: whatever piece the input needed and
the result lost becomes a condition on the result. Nothing lost, no node: `expand((x + 1)^2)`
is plain `x^2 + 2*x + 1`, as today.

**Lifting:** building a node with a guarded child moves the child's conditions up:
`(f {g}) + h` is `(f + h) {g}`; `(f {g}) {h}` is `f {g}{h}`, duplicates dropped. Done in
the parser's builder and in every function that builds trees from parts (`diff`,
`substitute`, `Canon::to_expr`), through one helper, `Expr::guarded(e, conditions)`.
The exception is `integrate(f {g}, t, a, b)` when g uses t: then the guard says where
the integrand is defined, and stays inside (the integral of something undefined on a
set of points is the same integral; at compile time it's skipped there, so no change in
value).

**Each layer:**

- **compile:** the value is NaN where any condition fails, the value otherwise (one test
  per condition, as cheap as the comparisons M6d already compiles).
- **diff:** d/dx (f {g}) = f′ {g}, conditions kept as they are (a derivative is defined at
  most where the function is).
- **Canon:** `Canon::of` reads a guarded tree as its value; the conditions are noted as
  pieces (`of_noting`), so `simplify` keeps them as guards. `meaning` compares the value
  *and* the conditions: `y = x` and `y = x {x ≠ 0}` are different plots.
- **printing:** the conditions after the value, in braces, with no space between them
  (`x {x ≠ 0}{y ≠ 0}`), as `Simplified` prints today. Since they're always at the top,
  no parentheses are ever needed.
- **reading `{…}` in a formula:** the user can type it too (`y = x {x ≠ 0}`), the same
  braces as M6d. See question 2: the line's trailing braces are M6d's region today.

**`factor` and `expand` with conditions:** Canon reads `x^3/x - x` as x² − x, losing
x ≠ 0, so `factor` gives `x*(x - 1) {x ≠ 0}`. `factor`'s own fractions keep their holes
already (the two halves, `(x - 1)*(x + 1)/(x + 1)`), so nothing changes there, and
`factor(factor(f))` now keeps the hole the first call kept apart, as a condition.

**Tests first:** the oracle (same value, and NaN at exactly the same places as the input,
for random partial expressions at hole points: `hole_point()` already exists); printing
round-trips with guards; lifting never changes a value; `simplify` idempotent on guarded
trees; diff of a guarded tree keeps its guards; stress: a guard on each of 100 nested
levels lifts in linear time.

**Questions for the user** (in a menu):

1. Lifting: guards always at the top (recommended; one place, printed once), or kept
   where they arose (`sin(x {x ≠ 0}) + 1`)?
2. A drawing line's trailing braces: M6d made `{…}` at the end of a drawing line a
   *region* (outline, ∫/∫∫ note). A guard at the end (`y = x {x ≠ 0}`) is a condition
   too. Unify them (recommended): one condition language; inequalities still make a
   region with outline and ∫, while `≠` and `defined` only make holes (no outline,
   nothing to integrate differently). Or keep them apart: guards only inside formulas,
   regions only on drawing lines, with `≠` refused in a region.
3. Can the user type guards (`y = x {x ≠ 0}`)? Recommended yes, so printed results
   read back as themselves (`printing_round_trips` is an invariant today). Otherwise the
   node is produced and printed but never read.

**Answers** (2026-11-24, in a menu; the user took the recommendation on each):
(1) guards always at the top; (2) one condition language: a drawing line's trailing
braces and a formula's guards are the same thing, inequalities still make an M6d region
(outline, ∫), `≠` and `defined` only make holes; (3) guards can be typed, so every
printed result reads back as itself.

**Plan:** C2c′a `Condition` (from `Guard`) and the node, printing, reading, lifting;
C2c′b compile, diff, Canon, simplify, meaning; C2c′c `expand` and `factor` return it;
then C2d.

**C2c′ as built** (2026-11-24). As designed, except:

- **Lifting is one pass, `lift_guards`, at the end of parsing**, not in every tree
  builder: simpler to picture, and every layer handles a condition anywhere anyway
  (compile, Canon, diff), so a tree mid-way through parsing needs no care. A parsed tree
  has conditions only at the top (or on an integral's body when they use its variable).
- **`Expr::Guarded(Box<Expr>, Vec<Condition>)`** with `Condition::{NonZero, Compare {
  sides, ops }, Defined}` and `Rel::{Less, LessEq, Greater, GreaterEq}`, in expr.rs.
  `simplify`'s `Guard` is gone: `Simplified.guards` are `Condition`s, and
  `Simplified::to_expr()` is the result as one guarded tree. Defined pieces with a simple
  comparison become one (`ln(x)` defined is `{x > 0}`), so printed guards read back.
- **Reading:** braces after any whole expression (top, parentheses, arguments, bars);
  `≠`/`!=`, `<`, `<=`/`≤`, `>`, `>=`/`≥` and the word `defined` are tokens; `{a ≠ b}` is
  `{a - b ≠ 0}`. At most 32 conditions on one expression, 8 comparisons in one chain.
  Duplicates are dropped (`x {x ≠ 0}{x ≠ 0}` is `x {x ≠ 0}`).
- **Canon** reads a guarded node as its value, its conditions noted as pieces (a new
  `Piece::Holds` for comparison chains), so `simplify` gives them back as guards and
  `meaning` tells `y = x` from `y = x {x ≠ 0}` (and matches it with `y = x^2/x`).
- **`diff` now returns the simplified derivative with its guards** (`diff(x^2/x)` is
  `1 {x ≠ 0}`) instead of the unsimplified tree whenever something cancelled: the tree
  carries the hole now. No parity fixture was affected.
- **Pieces are compared in lowest terms** (`normalized` in simplify.rs): a nonzero piece
  split into its irreducible factors (`factor::factors_of`), others multiplied out.
  Without it, `expand` and `factor` added guards that always hold (`{(x + 1)^2 ≥ 0}`) or
  repeat a kept hole in other words. **Visible:** guards print in lowest terms:
  `simplify((x^2 - 1)/(x^2 - 1))` is `1 {x - 1 ≠ 0}{x + 1 ≠ 0}`, not `{x^2 - 1 ≠ 0}`.
  A condition with no variables that fails is dropped when the result has no value
  anywhere already (`1/0` needs no `{0 ≠ 0}`). A defined piece with a simple comparison
  is that comparison (ln(u) defined is the piece u > 0), so it meets the same condition
  written in braces (found by fresh seeds: `expand` wasn't idempotent, giving the same
  guards in another order); one already said by a nonzero piece is dropped first.
- **Drawing lines (decision 2 of the C2c′ answers):** M6d's restriction reading accepts
  `≤`/`≥`, and a group with `≠`, `!=` or `defined` is a *hole* (`Restriction::holes`),
  read by the formula parser: m is +∞ where one fails, but `has_region()` is false for
  holes alone, so no outline and no ∫ note (render's frame.rs and integral.rs ask
  `has_region`; clipping still asks `is_empty`). `split_restrictions` now takes only the
  trailing braces outside parentheses (`y = sin(x {x ≠ 0})` is a formula). **On a formula
  row or a definition, trailing braces are the formula's own conditions** (they were an
  error): `f(x) = x^2/x {x > 1}` defines f on x > 1, and a plot of f has no value below.
- **Tests:** `tests/guards.rs` (examples), the general `expr()` generator now makes
  guarded trees too (so printing, Canon and meaning properties cover them), plus
  `lifting_keeps_the_value` (nested conditions, values and printing),
  `expand_and_factor_keep_holes` (at hole points, judged by every part being finite, as
  `simplify_keeps_holes` is: ln(0) is −∞ in floats, so −1/ln(x) comes out 0 there) and
  `factoring_a_fraction_adds_no_conditions` (conditions ⊆ simplify's guards);
  `tests/restrict.rs` and `document/tests/regions.rs` for the braces on lines. Six planted
  bugs (compile ignoring checks, lifting dropping conditions, expand/factor dropping the
  domain, pieces compared as written, diff dropping conditions): all caught by the
  examples; the properties caught each after `factoring_a_fraction_adds_no_conditions`
  was added for the fourth. Clean at 200 000 cases. Fresh seeds at 200 000 found three test problems, none a wrong answer: a value read back after lifting differs by a signed zero (`0/(-1)` folds to an exact 0: C1, dropped from that property, `printing_round_trips` covers printing); `expand_keeps_the_value`'s allowance now follows lost digits through powers (`(((pi - 3)^3)^3)^0.5`); and the fraction property allows the conditions `expand` finds (factor expands, simplify doesn't yet).
- **Stack:** the parser's new `expression()` frame (one per nesting level) pushed the
  deepest `sin(sin(…))` past the 1 MB stress stack. Fixed by moving the condition reading,
  `build_call`, writing out defined functions and the too-deep error out of the recursive
  frames. **Found, not fixed:** parsing the deepest `sin(…)` needs about 900 KB in a debug
  build (measured; it did before C2c′ too), and `meaning` of it about the same, though
  `MAX_DEPTH`'s comment promised 1.5× to spare on 1 MB. About 9 KB per level, across the
  parser's eight small functions per nesting level. A parser restructure (fewer frames
  per level) would restore the margin; for the user to decide.
