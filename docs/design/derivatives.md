# Derivatives: dual numbers, and the Jacobian chosen by measurement

Status: D1 (dual numbers) built; D2 (the Jacobian) built 2026-12-05: `jacobian(…)` and a J path for every derivative, chosen per operation by measurement (decision 6), except the display-column row (see "D2 as built") · Front: D · Touches: mathcore (numeric/compile.rs, numeric/dual.rs, cas/calculus.rs, plot/equation.rs, plot/tangent.rs), render (gradient arrows, readout)
Dates: decided 2026-11-24/25
Checked by: `mathcore/tests/dual.rs`, `derivative_paths.rs`, `calculus.rs` (`derivatives_match_finite_differences`), `compile.rs`, `equation.rs`; `properties.rs` (`dual_numbers_agree_with_diff`, `diff_matches_finite_differences`, `mixed_partials_commute`); `stress.rs` (the stack of `hessdet` and parsing, "derivative's stack"). `derivative_paths.rs`, `properties.rs` (`derivative_paths_agree`), `stress.rs` (`the_jacobian_path_of_the_hessian_determinant_fits_half_the_stack`), `document/tests/matrix_values.rs` (D2).

From the unifying ideas U1 and U2 (`../ideas.md`), taken up at the user's request.

## Today (before D1)

Every derivative goes the same way: symbolic `diff` builds a new formula, `compile` turns
it into an evaluator, and the evaluator gives a number. Three places need only the number
at a point and still build the formula: the gradient arrows (`Equation::gradient`, used by
render's arrows and readout), tangent slopes (`linearize`), and `hessdet`'s f_xx. A formula
can grow (the product rule doubles terms), and `diff` refuses `min` and `max`.

At kinks the derivative was a convention, not undefined: `diff(abs(x))` is `sign(x)`, and
sign(0) = 0, so `tangent` of |x| at 0 drew the flat line y = 0, though |x| has no tangent
there; `floor` and `ceil` got flat tangents at their jumps.

## Decisions (2026-11-24/25, the user's, in menus)

1. **U1, the Jacobian, is a design only for now** (D2 below), built with Step 9's matrices
   and R3. Weighed: building `jacobian(F, vars)` inside mathcore now, with gradient,
   tangents and hessdet rebuilt on it; or making J a value now (pulling Step 9 forward).
2. **U2, dual numbers, give derivatives' values at points; symbolic `diff` stays for
   formulas.** Gradient arrows and tangent slopes evaluate the original formula with dual
   inputs instead of building ∂f/∂x first. `show diff(x^2)` still prints `2*x`. Rejected:
   replacing `diff` (the CAS would lose derivatives); both paths chosen per use (two
   answers that could disagree).
3. **One direction per pass:** `Dual { re, du }`. A pass seeded with u gives f(p) and
   J(p)·u, the directional derivative; n passes give J's n columns. Rejected: a dual with
   all n partials at once (fewer passes, but an array or a Vec per node; n ≤ 3 here).
4. **The dual rules come from `diff`: one home for the calculus.** For each function,
   f′(u) is the symbolic derivative `diff(f(u), u)`, compiled once and evaluated for the
   dual part: apply(f, a + bε) = f(a) + f′(a)·b ε. A new function gets its rule in
   `cas/calculus.rs` only, and duals follow. Rejected: hand-written numeric rules in the
   dual code, kept equal to `diff` by a test (two homes of the same calculus).
5. **At a kink or jump there is no derivative, in both paths.** `diff(abs(x))` becomes
   `sign(x) {x ≠ 0}` and `diff(sign(x))` `0 {x ≠ 0}` (C2c′'s guards), so the derivative has
   no value at 0, and a tangent there is refused ("isn't differentiable"), as at the tip of
   sqrt(x² + y²). Duals give NaN there; at a jump of `floor` or `ceil` too (their formula
   stays 0: "x is not a whole number" has no condition yet); and for `min`/`max` where
   both sides are equal. Rejected: today's conventional values (abs′(0) = 0, floor′ = 0,
   a min/max taking one side, as JAX does), which draw a flat tangent at a kink.

## D1: dual numbers (being built)

```text
numeric/dual.rs     Dual { re, du }: + − × ÷, powers; each function by its compiled f′
numeric/compile.rs  the evaluator, generic over a Scalar: f64 (as today) and Dual
                    Compiled::eval_jvp(point, direction) → (f(p), J(p)·u)
```

- **The generic evaluator** is the one `complex.md` approved (a `Scalar` trait, one copy of
  the evaluator per type, the f64 copy unchanged), with dual numbers as its second real use
  and Step 8's `Complex` its third.
- **A direction that doesn't move an input doesn't change it:** when a dual's du is 0, the
  result's du is 0, even if f′ has no value there. Otherwise ∂/∂y of |x| + y at x = 0 would
  be NaN·0 = NaN.
- **Powers:** a^b with only a moving is b·a^(b−1)·a′ (so (−2)^3 works); with b moving,
  a^b·(b′·ln a + b·a′/a).
- **`min` and `max`** take the derivative of the side they pick; at a tie, the common
  derivative if both sides' are equal, NaN otherwise. `diff` still refuses them, so these
  are the one rule written in the dual code; duals succeed where `diff` fails, as U2 said.
- **`polygamma`, `beta` and `besselJ`** use `diff`'s partials in each argument; where
  `diff` refuses (polygamma or besselJ in the order), a moving order gives NaN.
- **Integrals** work through the quadrature unchanged: the bounds and the integrand carry
  their du, so differentiating under the integral sign and Leibniz's rule fall out.
- **Conditions** (C2c′'s guards) are checked on the value part.
- **Uses:** `Equation::gradient` (render's arrows and hover readout) and `linearize`'s
  slopes. `hessdet` keeps `diff`: its D is shown as a formula.
- **Tests:** the dual derivative equals the compiled `diff` at random points (each path the
  other's oracle); kinks, ties, integrals with a parameter, directional derivatives; the
  deepest expressions on the 1 MB stack.

## Decision 6 (2026-12-05, the user's): the Jacobian everywhere useful, chosen by measurement

The user: "only use it in situations where it is useful. I don't see why I should contain
the app to only using the Jacobian unless it is better for the vast majority of
scenarios." So D2 no longer rebuilds ∇, div, curl, tangents, the Hessian and `hessdet` on
J. Each keeps its own direct code (`diff` per entry; duals at points, D1), and `diff`'s
rules in `cas/calculus.rs` stay the one home of the calculus. Weighed against the table
below: J for everything computes n² derivatives where `div` needs n, J of J risks the
stack `hessdet` was split to fit ("derivative's stack"), and every answer would have to
collapse shapes (a 1×1 J is a number) and keep today's printed forms.

What D2 still is, built after 9f with R3:
- **`jacobian(F)`, an operation** (`jacobian(F, x, y)` for a bare expression: never guess
  the variables, a slider is a parameter): the m×n matrix of `diff`s, rows the outputs,
  shown typeset as 9d's matrices are; a value like any matrix (`J = jacobian(F)`; `det`,
  `eigen` at a point).
- **Where J is the natural tool:** the change-of-variables determinant (det J, square only,
  else a ⚠), linearizing a map ℝⁿ → ℝᵐ with m, n > 1 (f(p) + J(p)(x − p)), the stability
  of a system's equilibrium (J's eigenvalues, with 9f and the ODE course).
- **Conditions:** each entry's guards (`x ≠ 0`) are collected for the whole matrix, so
  `det` or a value at a point can't drop one.
- The table below stays as the mathematics (how the operations relate, worth testing:
  `div F = trace J` as a property), not as the code's structure.

**Revised the same day (the user's): J a jack of all trades, its use set by measurement.**
"Write it in as a jack of all trades, test it extensively and adapt when it is used to how
performant it is. Keep testing and optimizing over time." So:
- **Every derivative operation gets a J path** beside its direct one (∇, div, curl, the
  Hessian, `hessdet`, tangents, directional derivatives; formulas and values at points),
  and a property test that both paths agree. Both stay, so either can be chosen.
- **Which path runs is a fixed rule, not a runtime timing.** mathcore is deterministic
  (no clocks), so the choice lives in one table in mathcore (operation × what decides
  cost: n, entries needed, formula vs point, expression size), each row citing the
  measurement that set it. The measurements come from a benchmark in
  `crates/app/tests/perf.rs` (ignored; release and debug) that runs both paths per row.
- **Over time:** the benchmark is rerun each round (the round's merge checks), and a row
  changes when the numbers do; each change is recorded under "D2 as built" with the
  numbers.
- Today's printed answers hold (regression tests); a J path whose answer prints
  differently is used only once its form is made the same, or the change is the user's
  call.

## D2: the Jacobian as the one derivative (the first design, narrowed by decision 6)

For F: ℝⁿ → ℝᵐ, J is the m×n matrix of partials, and its size is the shape (`values.md`:
J of a field ℝ² → ℝ² is ℝ² → ℝ^(2×2)). The operations it unifies:

| operation | in terms of J |
|---|---|
| ∇f (f: ℝⁿ → ℝ) | J(f)ᵀ |
| directional derivative D_u f | J·u (one dual pass, D1) |
| tangent line or plane at p | f(p) + J(p)(x − p) (`linearize`) |
| divergence | trace J |
| curl (2D) | J₂₁ − J₁₂; (3D) from J − Jᵀ |
| Hessian | J(∇f) |
| `hessdet` | det J(∇f) |
| change of variables | det J |

- **Formulas:** `jacobian(fs, vars)` in `cas/calculus.rs`, an m×n grid of `diff`s; shown
  when the user asks for the matrix.
- **Numbers at a point:** n dual passes, one per input (D1), each giving a column.
- **As a value:** `J = jacobian(F)` names an ℝⁿ → ℝ^(m×n) value, drawn by its type
  (`values.md`, decisions 9 and 12); a shape error ("jacobian needs a map ℝⁿ → ℝᵐ") is a ⚠
  on its line. Notation is Step 9's.
- **Second derivatives numerically** (the Hessian at a point without formulas) would need
  duals of duals; not planned until something needs them.

## D2 as built (2026-12-05)

Built as decision 6 revised it: a J path beside every derivative operation, one table that
picks, a benchmark that sets the table.

- **Code.** `mathcore/src/derivatives/jacobian.rs`: `partials` (the raw grid of `diff`s, bounded by
  `MAX_JACOBIAN_NODES` = `MAX_SIZE`: refused with "too big", never waited for) and `at`
  (J(p) by one dual pass per output). `Matrix::jacobian` makes it a matrix value with every
  entry's guards collected. `derivative_paths.rs`: `Operation`, `Path::{Direct, Jacobian}`,
  `Workload { variables, size, points }` (named `Shape` until R3a, which gave that word to a value's shape), the `path` table (every operation × formula/point
  named, no `_` arm), and both paths of each operation (`gradient_formula`,
  `divergence_formula`, `curl_formula`, `hessian_formula`, `hessian_det_formula`;
  `gradient_at`, `directional_at`, `tangent_at`, `divergence_at`, `curl_at`).
  `field_ops.rs`, `hessdet(…)` in `work_out.rs` call `path` for their formulas. `settled`
  and `sum_of` moved out of `field_ops.rs` into `settled.rs` (rank 0) so both can use them.
  `work_out/jacobian_out.rs` reads the call; HELP has a line.
- **`jacobian(…)` forms.** `jacobian(F)` (a defined field or function, or an operation
  giving a field: `jacobian(grad(f))` is the Hessian), `jacobian(F, x, y)`, and
  `jacobian(f1, f2, x, y)`: the variables are the longest run of distinct undefined names at
  the end; a formula using any other letter is an error, a slider is a parameter.
  `det` of a Jacobian whose entries aren't polynomials (`-1/x²`) falls back to cofactors up to
  3×3 (`Matrix::cofactor_determinant`), since the fraction-free reduction wants
  polynomials.
- **What differs from the design.** `hessdet`'s J path is `f_aa·f_bb − f_ab·f_ba` from
  J(∇f), not `Matrix::det` (the same number, one less detour). The Hessian's Direct path
  takes each mixed partial once (f_xy for both f_xy and f_yx), which is why it beats J by
  ~1.3x. Gradient, div and curl print the same either way (the same `diff`s and `settled`; the
  property test `derivative_paths_agree` compares the printed text). `hessdet`'s J path does
  not (at the time): on `sin(atan(x)*(-y))` it gave an equal but longer-nested form (found by that test,
  the cause not traced), so `hessdet` stays Direct for its form as well as its speed, and
  the property compares it by value.

**The path table** (`derivative_paths::path`; microseconds per call, release, n = 2 to 4
variables, F of 62 to 381 nodes, `cargo test --release -p rusty-calc --test perf -- --ignored
--nocapture derivative_paths --test-threads=1`, 2026-12-05):

| operation | formula | at a point | measured |
|---|---|---|---|
| ∇f | Direct | Jacobian up to 512 points, else Direct | formula J/D 0.94 to 1.04: a tie, Direct keeps today's form. Point: J = D at about 700 to 900 points; at 1 point J 5 to 38 µs, D 360 to 2200 (it must `diff` and compile); at 100 points J 0.2 to 0.3x, at 1000 1.1 to 1.4x, at 10000 1.9 to 3.2x |
| directional | Direct | same rule | one point: J 7 to 33 µs, D 400 to 2100 |
| tangent | Direct | same rule | one point: J 9 to 59 µs, D 410 to 2200 |
| div | Direct | Jacobian up to 256 points, else Direct | formula J/D 1.25 to 2.3x (J makes n² diffs, Direct n); one point J 9 to 96 µs, D 450 to 2600; many points: D2b below |
| curl | Direct | Jacobian up to 256 points, else Direct | formula J/D 1.06 to 2.15x; one point J 9 to 83 µs, D 250 to 4400; many points: D2b below |
| Hessian | Direct | Direct | formula J/D 1.27 to 2.0x; no point path (needs duals of duals) |
| `hessdet` | Direct | Direct | formula J/D 1.06 to 1.41x |

- **Found.** (1) For a formula, J is never faster than the direct way: it makes every
  partial and the operation needs a few of them, so Direct wins from 1.06x (hessdet, n = 4)
  to 2.3x (div). (2) For a value at a point it is the other way, by a factor of 25 to 100 at
  one point, because duals build nothing; but for an arrow grid the compiled partials are
  built once and then 2 to 3x faster per point, and break even near 700 to 900 points
  (`POINT_CROSSOVER` = 512, on the safe side). The render crate's grids (`eq.gradient_at`,
  duals) are tens to hundreds of points, on the right side of it; nothing there changed.
  (3) div and curl at many points: built once since round 19 (D2b below), crossover 256 points
  (`FIELD_POINT_CROSSOVER`). (4) `hessdet` and the Hessian have no J path at a point.
- **Stack.** The J path of `hessdet` and the Hessian is no deeper than the direct one (the
  same `diff`s side by side, never J of a J's text), and `stress.rs`
  `the_jacobian_path_of_the_hessian_determinant_fits_half_the_stack` runs it with
  `hessian_formula` and `jacobian_partials` on the deepest input of every shape on 512 KB.
  The work bound is `MAX_JACOBIAN_NODES`.
- **Checked by:** `tests/derivative_paths.rs` (both paths agree on examples; `jacobian` as a
  matrix; guards; no guessed variables), `properties.rs` `derivative_paths_agree` (div F =
  trace J(p) and both paths equal at random points, formulas print equal),
  `document/tests/matrix_values.rs` (`show`), `app/tests/perf.rs` `derivative_paths` (the
  numbers; ignored).
- **Done since (round 12, the U bundle):** a bare `jacobian(F)` row's display column, and
  hessdet's J-path form (traced: see "U bundle" below). The round's benchmark kept every
  row of the path table (hessdet formula J/D 1.08 to 1.41x; one curl formula case at 0.93x,
  a tie, so Direct stays).

## D2b as built (round 19, 2026-12-11)

div and curl at many points get a built-once Direct path, as a gradient had.

- **Code.** `CompiledPartials` (`derivative_paths.rs`) is now the compiled partials an
  operation needs, built by `new(f, vars)` (a gradient's n), `divergence(parts, vars)` (the n
  diagonal ∂Fᵢ/∂xᵢ) or `curl(parts, vars)` (the off-diagonal ones: 2 in the plane, 6 in space;
  nothing else is differentiated), and `at(point)` gives what it was built for: the gradient,
  `[div F]`, or curl's components. `divergence_at` and `curl_at` with `Path::Direct` use it
  too (the private per-entry `PointPartials` is gone), so there is one home. They now refuse
  a divergence of a field whose component count differs from the variables' (before, it took
  the diagonal of the shorter side); no caller did that.
- **Measured** (microseconds, whole cost: build plus N points; release, 2026-12-11,
  `cargo test --release -p rusty-calc --test perf -- --ignored --nocapture derivative_paths
  --test-threads=1`). J = duals (each output compiled once, its whole row of J(p) per
  point); the ratio is J/Direct, so under 1 means duals win.

| field (nodes) | op | 1 pt | 10 | 100 | 1000 | 10000 |
|---|---|---|---|---|---|---|
| n=2, 62 | div | 0.05x | 0.05 | 0.36 | 1.79 | 3.29 |
| n=2, 62 | curl | 0.04 | 0.10 | 0.57 | 2.49 | 4.37 |
| n=2, 254 | div | 0.02 | 0.05 | 0.31 | 1.68 | 1.91 |
| n=2, 254 | curl | 0.03 | 0.08 | 0.52 | 3.00 | 5.23 |
| n=3, 93 | div | 0.05 | 0.13 | 0.82 | 3.87 | 7.01 |
| n=3, 93 | curl | 0.03 | 0.06 | 0.39 | 1.96 | 3.44 |
| n=3, 381 | div | 0.06 | 0.11 | 0.70 | 4.12 | 8.18 |
| n=3, 381 | curl | 0.02 | 0.05 | 0.37 | 1.93 | 3.66 |
| n=4, 252 | div | 0.05 | 0.15 | 0.92 | 4.85 | 9.85 |

- **Found.** Break-even is 100 points (n = 4 div) to 450 (n = 2, 254 nodes div), earlier than
  a gradient's 700 to 900: duals take a whole row of J per output, n² dual passes, where
  Direct evaluates n (div) or 2 to 6 (curl) formulas, and its build (n to 6 `diff`s plus
  compiles, 200 to 2200 µs) is paid back sooner. Past 1000 points Direct is 1.7 to 9.9x
  faster. `FIELD_POINT_CROSSOVER` = 256, between the extremes (at 256 points the worst case
  loses about 1.5x one way, the best about 2x the other); `path` uses it for div and curl at a
  point, as `POINT_CROSSOVER` for the rest. Nothing in render takes div or curl at a grid
  yet, so no caller changed.
- **Checked by:** `tests/derivative_paths.rs` (path selection by count, built-once partials
  equal the single-point path), `properties.rs` `compiled_div_and_curl_agree_with_duals`.
- **Open:** the J path of a div computes all n² partials where the diagonal's n dual passes
  would do; a leaner dual path would move the crossover up (not built).

## D1 as built (2026-11-25)

- **`numeric/dual.rs`:** `Dual { re, du, moves }`, and the table of each function's
  compiled derivative from `diff` (built once on first use, like the quadrature rule).
  **`numeric/compile.rs`:** the evaluator generic over `Scalar` (f64 and Dual; `f64`'s
  copy is the code as it was), `Compiled::eval_jvp(point, direction)` and
  `Compiled::gradient_at(point)` (one pass per input; the one home of "each input's axis
  in turn"). `Equation::gradient()`, which compiled a `diff` per input and could fail, is
  now `Equation::gradient_at(point)`, which can't.
- **Differs from the design: `moves`.** The design said a du of 0 changes nothing. Built that
  way, the tip of a cone, √(x² + y²) at the origin, got a flat tangent plane: x² + y²
  moves at rate 0 there, and dropping √'s infinite rate × 0 gave 0. A du of 0 means either
  "nothing here moves" or "it moves, at rate 0 here", so each dual carries `moves` (does
  it depend on an input that moves in this direction at all); only the first drops a
  rate. Otherwise IEEE does the rest: ∞·0 is NaN, no tangent. Found by the document tests
  of the cone (`dragging_where_there_is_no_tangent_is_refused`), now also in
  `tests/dual.rs`.
- **Where a condition fails** the result is NaN in both parts (`Scalar::undefined`), not a
  NaN constant with derivative 0.
- **Kinks (decision 5):** `diff(abs(x))` is `sign(x) {x ≠ 0}`, `diff(sign(x))` `0 {x ≠ 0}`
  (two parity `KNOWN_DIFFERENCES`, python-differences.md). The cost, accepted: the chain
  rule is pointwise, so x·|x| at 0 has no tangent here either (it has one, slope 0: the x
  cancels |x|'s kink), in both paths. Never a wrong picture, sometimes a missing one, as
  with the guards.
- **Gradient of `min`/`max`:** drawn now (the plot check "Can't draw the gradient of" is
  gone: duals differentiate where `diff` refuses).
- **Cost:** a dual pass costs 2× a plain `eval` for arithmetic, 3–4× with functions, 6.3×
  for an integral (debug, measured): `DUAL_COST = 8`, and a gradient plot counts two passes
  per arrow at that cost against `MAX_PLOT_COST`.
- **Tests:** `tests/dual.rs` (values and derivatives, partial and directional, the rules
  equal to compiled `diff`, kinks, jumps, rate-0 moving, min/max, integrals with x in the
  bound and the integrand, conditions); the property `dual_numbers_agree_with_diff`
  (a planted product-rule bug fails it); the stress tests run `eval_jvp` on the deepest
  expressions on the 1 MB stack. Full tier 917 (904 + 13), 20k properties, screenshots
  (the gradient fields look as before).
- **Fixed 2026-11-30: a zeroth power doesn't move.** a⁰ (a constant 0 power) carried
  `moves` from a, with du 0, so e⁷²⁹·x⁰ was ∞·0, NaN, where `diff` gives 0 (found by a
  20k property run). Now a⁰ is a constant. The general case stays as designed: a moving
  du of 0 times an infinite rate is NaN (the cone's tip), which is also what an
  expression that only looks moving gets (e⁷²⁹·(x − x)), where `diff` may say 0; its
  value is NaN there too, so nothing draws.

## derivative's stack (2026-11-25)

The tightest operation was `hessdet` of the deepest `sin(…(x*y)…)`: ~897 KB of the 1 MB
stack in a debug build (measured on real small stacks, one process per size). Probing the
stack pointer in every function of `cas/`, `lang/` and `numeric/` (temporary code) found it:

- **`derivative`**: one `match` with every rule and a `?` in each arm, plus the `d`
  closure as a second frame per level: ~9 KB per level, ~920 KB deep. Now `derivative`
  only dispatches, and each rule is its own function (`sum_rule`, `product_rule`,
  `quotient_rule`, `power_rule`, `chain_rule`, `two_argument_rule`, `guarded_rule`) that
  recurses into `derivative` directly and builds its result in an out-of-line helper:
  ~192 KB deep. The rules are unchanged (all tests as before; when the exponent depends
  on var, g′ is still found before f′, so errors come in the same order).
- **`expand_calculus`** (working out each `diff(…)` before differentiating or compiling)
  was the same shape and became the deepest (~495 KB with probes); split the same way.
- Now the deepest is `Canon::walk` (~380 KB with probes in). `hessdet` of the deepest
  `sin(…)` needs **~450 KB** (was ~897), and twice as fast in a debug build (7 s, was
  14.5 s). A stress test, `the_hessian_determinant_of_the_deepest_expressions_fits_half_the_stack`,
  runs it for every shape on 512 KB; the old code overflows it.

## hessdet's J path form (U bundle, 2026-12-05)

- **Cause found.** J(∇f) has f_ab and f_ba, each its own `diff` in the other order, so they
  are equal by value but can be written differently (`sin(atan(x)*(-y))`: `-(y*sin(..)*atan(x) + cos(..))/(x^2+1)` against
  the same split in two terms). Canon cannot see f_ab·f_ba is a square, so the product printed
  as a longer form than the direct path's f_ab². **Fixed** in `hessian_det_formula`: the J path
  takes f_ba as f_ab (as the direct path and the Hessian's Direct path do; the Hessian is
  symmetric where the second partials are continuous), so both print alike; the property
  `derivative_paths_agree` now compares the text. The Hessian's own J path still prints f_ba
  its own way (equal by value, never the printed form: the table keeps it Direct).

## D3, D4, D5 (the user's call 2026-12-23): the symbolic gaps closed

Three things `diff` could not do that it should have, found by probing it against cases
that ought to work. None needed a new method — two needed something the *answer type*
could not say, and one needed a theorem written down.

### D3 as built: a jump has no derivative in the symbolic path either

Decision 5 says "at a kink or jump there is no derivative, **in both paths**", and that was
true of one path. `diff(floor(x))` was a bare `0`, claiming a derivative at every whole
number; `numeric/dual.rs` gave NaN there and said why in a comment — *"decision 5; `diff`
can't say it"* — while decision 5 itself recorded the cause: *"their formula stays 0:
'x is not a whole number' has no condition yet"*.

So the gap was in `Condition`, not in the calculus. `Condition::NotInteger(Expr)` is the
negation of `Integer`, and the only negation: a condition says what must hold, and nothing
else has needed a "not". Now `diff(floor(x))` is `0 {x not in Z}`, `diff(floor(2*x))` is
`0 {2*x not in Z}` — the guard sits on the argument, where the jumps are.

It reached fourteen sites, every one found by the compiler (no `_ =>` arms on our own
enums, O7/O8): `Piece::NotInteger` in `Canon`, `Check::NotInteger` in the evaluator and in
WGSL, `ConditionKind::NotInteger`, the interval decision (`Interval::holds_no_whole_number`
already existed), `simplify`'s `decided`, the typesetter's `x ∉ ℤ`, a `Tok::NotIn` from the
words `not in` and from `∉` so a printed guard reads back, and the editor's colouring. Two
regression answers changed on purpose (`diff; floor(x); x` and `ceil`).

### D4 as built: min and max differentiate to a piecewise

D1 gave the duals min and max *because* `diff` refused them (decision 2), but the answer
was always expressible: `diff` already differentiates a `Piecewise` branch by branch, so

```text
diff(min(x, x^2), x)   {x < x^2: 1, x^2 < x: 2*x}
diff(max(x, 1), x)     {1 < x: 1, x < 1: 0}
```

with no piece covering the tie and no `otherwise`, which is how a piecewise says "no value
here" — decision 5's kink, in the formula as well as in the duals.

One exception, which the dual path already made: **where both sides change alike there is a
derivative even at a tie**, since whichever side is taken has the same rate. `diff` returns
the bare rate when the two derivatives are the same expression, so `min(x + 1, x + 1)` is 1
rather than a piecewise with a hole in it.

Two consequences found by the suite, both improvements:

- `hessdet(max(x, y), x, y)` used to be refused; it is now `0` guarded by the piecewise
  being defined — 0 off the crease, no value on x = y. Correct: max is piecewise linear.
- `taylor` of a min or max used to be refused and now works, which exposed two gaps that
  had nothing to do with D4 and made its output unreadable (`{1 < 0: 1, 0 < 1: 0}*x` where
  `0*x` was meant). Both fixed: **a piecewise whose conditions hold no variables is
  decided** (`simplify::decided_pieces`, a pre-pass, since a piecewise is an atom to
  `Canon`), and **min and max of two exact numbers are one of them** (folded in
  `canon/guards.rs`, where `Call2` becomes an atom). `taylor(max(x, 1), x, 0, 2)` is now 1.

### D5 as built: implicit differentiation

`implicitdiff(F, x, y)` is dy/dx on the curve F(x, y) = 0, by the implicit function
theorem: differentiating F(x, y(x)) = 0 gives F_x + F_y·y′ = 0, so **dy/dx = −F_x/F_y**,
guarded by F_y ≠ 0 — which is what the theorem asks for, carried as a `Condition` (C2c′)
rather than assumed. Written out while parsing, like `hessdet`, so `diff` and the compiler
never see a call. `derivatives/implicit.rs`, checked by `tests/implicit.rs`.

```text
implicitdiff(x^2 + y^2 - 1, x, y)     -x/y            the unit circle
implicitdiff(x^3 + y^3 - 3*x*y, x, y) (x^2 - y)/(x - y^2)   the folium
implicitdiff(x^2 + y^2 - 1, y, x)     -y/x            dx/dy, the other way round
```

F is what is 0, written without an `=`, as `solve`'s one-argument form reads it. (`solve`
splits its own text on `=`; inside a call there is no such token, so an equation form would
need the parser, not this.)

**The guard usually disappears, and that is right.** `−F_x/F_y` has F_y under the bar
already, so the guard says what the expression says, and `simplify` drops a guard the
result still implies — hence `-x/y`, not `-x/y {y ≠ 0}`. It earns its keep exactly when
something cancels: for F = (x − y)², F_x and F_y share 2(x − y), the quotient is 1, and
without the guard the answer would claim to hold along the whole curve.

### D6 as built: the derivative of a root sum whose polynomial moves

A root sum Σ_{p(z)=0} f(z, x) whose p holds x used to be refused ("its roots move"): each
root is really z(x), and the old code didn't say how it moves. It does, by the same implicit
function theorem D5 uses: differentiating p(z(x), x) = 0 gives p_z·z′ + p_x = 0, so
**z′ = −p_x/p_z**, and the chain rule turns d/dx f(z(x), x) into **f_x + f_z·z′**, at every
root — again a sum over the same p, since the roots themselves haven't changed, only how
each one moves.

```text
diff(rootsum(z^2 - z - x, z, z^2), x)   rootsum(-x + z^2 - z, z, 2*z/(2*z - 1)) {4*x + 1 ≠ 0}
diff(rootsum(z^2 + x, z, z^2), x)       rootsum(x + z^2, z, -1) {x ≠ 0}
diff(rootsum(z^3 - x, z, z^2), x)       rootsum(-x + z^3, z, 2/(3*z)) {x ≠ 0}
```

`cas/calculus.rs`'s `diff_moving_root_sum`, reached from `diff_root_sum` when the polynomial
depends on the differentiation variable (`derivative`'s dispatch is unchanged, as
"derivative's stack" asks: this is its own function, not a new arm in the big match).

**The guard isn't p_z ≠ 0.** The theorem needs a simple root, which is p_z ≠ 0 *at that
root* — but a root is bound (`z`), and `cas/canon.rs`'s `Canon::walk` treats a root sum as
opaque the moment anything inside it holds a guard (`holds_a_guard`, I3c2: a root sum's own
conditions are about one complex root, dropped rather than lifted). Wrapping the per-term
answer in a guard on `z` would have made the whole sum unsimplifiable — the arithmetic came
out as `0 + 2*z^1*1*(-((0 - 1)/(2*z^1*1 - 0)))`, not `-1`. p has *some* repeated root exactly
where p and p_z share one, i.e. where `resultant(p, p_z, z)` (`cas/resultant.rs`,
critical-points.md) is 0 — and that expression has no z left in it, so it can guard the whole
root sum from outside, the same way `implicitdiff` carries F_y ≠ 0 (C2c′): not assumed away,
and this time simplifiable too. res(p, p_z, z) ≠ 0 says *every* root is simple, which is what
a sum over all of them needs, and it catches a vanishing leading coefficient too — for
p = x·z² + z + 1, the guard comes out x·(4x − 1) ≠ 0, excluding x = 0, where a root runs off
to infinity, not only a genuinely repeated one.

**A repeated root everywhere is refused, not guarded.** `rootsum((z - x)^2, z, z)`'s p is a
double root for every x — `resultant` decides this exactly (it comes out literally 0, no x
left to make it otherwise) — and a guard that can never hold is not one of the three kinds
of answer (decision 4): it is an answer carrying a contradiction, not a "can't tell". C4k's
precedent (a guard decided false is resolved, not printed) applies here too, so `diff`
refuses instead, naming the cause:

```text
can't differentiate a root sum in x: its polynomial has a repeated root in z for every x
(the implicit function theorem needs a simple root)
```

**The resultant itself has a work limit, and this step's real reach is small.** Checking for
a repeated root needs `resultant(p, p_z, z)`, a Sylvester matrix of deg(p) + deg(p_z) rows —
2d − 1 for a degree-d p — bounded by `MAX_SYLVESTER` (12 rows). Since 2d − 1 is odd, the
matrix is never actually at the cap; d ≤ 6 fits (11 rows), d ≥ 7 (13 rows) never does. **So
every moving root sum of degree 7 or more is refused**, regardless of how simple its roots
are — the real ceiling this step added, not a hypothetical one. `fraction_free::reduce`'s
own entry-size limit can refuse a degree-6 case too, well before the row cap, once there are
enough symbolic parameters in p's coefficients (`tests/stress.rs`'s
`a_moving_root_sums_repeated_root_check_is_bounded` finds three parameters the most a degree-
6, several-big-coefficient case can carry before that limit bites). Both failures are a
`MathError` from `resultant`, not a wrong answer, and `diff_moving_root_sum` re-words both
into one sentence about the root sum rather than a matrix:

```text
can't differentiate a root sum in x: whether its polynomial has a repeated root in z
couldn't be checked (resultant: the degrees in z (7 and 6) are over the limit (they may add
up to 12))
```

(The inner message is `resultant`'s own, kept for detail; `coefficients_of`'s separate
`MAX_DEGREE = 16` limit can also surface here with a misleading reason for a degree ≥ 17
polynomial — a pre-existing finding recorded for front V, not changed by this step.)

**Still refused, unrelated to this step:** evaluating a root sum whose polynomial holds a
free variable at all, moving or not (`rootsum(z^2 + x, z, z)` without a `diff`). The
evaluator (`numeric/root_sum.rs`'s `lower_root_sum`) finds p's roots once, at compile time,
from exact rational coefficients; a moving p's roots aren't known until x is. Teaching it to
re-find roots per evaluation is a question about what a root sum promises numerically, not a
derivative rule, and is out of this step's scope. So `diff` now gives the moving case a
symbolic answer where it used to refuse, but that answer can't be compiled to a number any
more than the undifferentiated root sum could; checked instead by substituting actual roots
of small test polynomials into the per-root formula and comparing to the sum's value by hand
(Vieta's formulas), in `tests/rootsum.rs`.

### D7 as built (2026-12-24): derivatives of shaped values, entrywise and Jacobi's formula

The open item for next semester's linear algebra, in two pieces.

- **A function giving a matrix differentiates entrywise.** `diff(R, t)` for `R(θ) =
  [[cos(θ), -sin(θ)], [sin(θ), cos(θ)]]` is the matrix of each entry's `diff`, typed
  ℝ → ℝ^(2×2) like `R` itself: `[[-sin(θ), -cos(θ)], [cos(θ), -sin(θ)]]`. `t` must be one
  of `R`'s own parameters, written out, never guessed (a wrong name says which parameters
  there are); the result is typed by *all* of `R`'s parameters, not just the one `diff`
  was taken in, since a partial derivative can still depend on the others
  (`W(a, b) = [[a*b, a], [b, a + b]]`, `diff(W, a)` is ℝ² → ℝ^(2×2), `[[b, 1], [0, 1]]`).
  **Spelling.** `jacobian(F)` already reads a bare field or function name (its own
  variables become J's); `det`, `inverse`, `transpose`, `rref`, `rank`, `A[i, j]` read an
  already-built `Matrix` value. `diff(R, t)` sits between them: like `jacobian(F)`, it
  takes `R`'s bare name (not a call `R(θ)`, which would substitute a value and lose the
  function); like `diff(f, x)` everywhere else, the variable is a required, explicit
  second argument (never the one-argument guessed form `jacobian(F)` allows, since a
  derivative's variable is never guessed, CLAUDE.md). **Where it lives.** The reading is
  `work_out/shape_out.rs`'s `WorkOut::matrix_diff_call` (beside `matrix_function`, which
  reads `det`/`inverse`/…), dispatched from `call_value` and `needs_shape` the same way
  `jacobian` is. The arithmetic is `Matrix::entrywise_diff` (`matrix/value.rs`, beside
  `jacobian`): `diff` on every entry, `cas/calculus.rs` still the one home of the calculus.
  **The parser needed one line.** `R`'s bare name, read without a call, only parses because
  `lang/components.rs`'s `rewrite_operands` already marks a bare function's name after
  `div`, `grad`, `jacobian`, … (`OPERATIONS`) so the reader accepts a name instead of
  expecting `(`; `diff` joined that list (`OPERATIONS`, now 8 words), and `operation_operand`
  (a separate, narrower use of the same list, for `g = div(F)`'s own kind of inheritance)
  excludes `diff` the same way it already excludes `jacobian`, since `diff` always names
  its variable explicitly rather than inheriting one.
- **Jacobi's formula**, d/dt det A = tr(adj(A)·A′): `Matrix::determinant_derivative`
  (`matrix/value.rs`), built from two new matrix operations also added there —
  `Matrix::trace` and `Matrix::adjugate` (entry (i, j) the cofactor of (j, i); `adj(A)·A =
  det(A)·I` even where det A = 0, which is why this form was chosen over the equivalent
  det(A)·tr(A⁻¹A′): no invertibility guard, matching the task's steer). **One home.**
  `eigen.rs`'s `adjugate_of` (the adjugate of A − λI, for eigenvectors) already computed a
  general cofactor adjugate and only needed the shift applied first; it now calls
  `Matrix::adjugate` on the shifted matrix instead of its own copy of the cofactor loop
  (25 lines became 6), dropping the guard on the result as it always did (λ is a symbol
  standing for a value substituted later, not a parameter of its own).
  **No document spelling yet.** Nothing in the language calls Jacobi's formula: it is
  `pub` (unlike the rest of `Matrix`'s arithmetic, which is `pub(crate)`) purely so a test
  can reach it, and is checked against expanding the determinant first and differentiating
  that formula directly — `tests/matrix.rs`'s `jacobis_formula_agrees_with_the_expanded_
  determinant` (four examples, 2×2 and 3×3, trig and polynomial) and `properties.rs`'s
  property of the same name (random 2×2 or 3×3 matrices of smooth functions of one
  variable). Both compare at sample points, not by printed text: the two symbolic routes
  (cofactor-expanding the determinant vs. the adjugate-and-trace route) needn't print
  alike any more than J(∇f)'s two orders of a mixed partial did ("hessdet's J path form",
  above) — found the same way, by a text-equality assertion failing on `6*t^5 - 6*t^2` vs.
  `6*t*(t^4 - t)`, equal by value. **Open:** whether `diff(det(A), t)` should pick this path
  automatically (D2's "each operation gets both paths, chosen by measurement" would call for
  a benchmark against expanding the determinant and differentiating it directly, the way
  gradient/div/curl/Hessian/hessdet all do), or whether a named word (`jacobi(A, t)`?) is
  clearer — left for the user, since it is a real design choice, not a detail.
- **Changed:** `lang/components.rs`'s `OPERATIONS` (8 words, `operation_operand`'s guard).
- Tests: mathcore `shaped_inputs.rs`'s `diff_of_a_function_giving_a_matrix_is_entrywise`,
  `diff_of_a_matrix_function_needs_one_of_its_own_parameters`; `matrix.rs`'s
  `jacobis_formula_agrees_with_the_expanded_determinant`; `properties.rs`'s property of the
  same name.

### What is still open on this front

- Reverse mode, and second-order duals: `numeric/dual.rs` is first order, `f64`, one
  direction per pass. A second-order dual would give `hessdet` its values without the
  symbolic form whose frames are the stack problem below; it is also truncated Taylor
  arithmetic, which is what a series engine needs. Measured first, as D2 was.
- `Dual<Interval>` for front V's V1 — and the layering question it raises: `numeric/dual.rs`
  sits *above* `cas/`, so `cas/certify.rs` cannot use it (`confidence.md` §5).
- Whether a root sum whose polynomial moves should be evaluable numerically at all (D6 as
  built, above): `numeric/root_sum.rs` finds roots once, at compile time, and would need to
  re-find them per evaluation — a question about what a root sum promises, not a derivative
  rule.
- Whether `diff(det(A), t)` should take Jacobi's formula's path automatically (D7 as built,
  above), and whether Jacobi's formula wants a name of its own in the document language; a
  vector- or point-valued function's derivative (only a matrix-valued one is built).
