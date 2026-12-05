# Derivatives: dual numbers, and the Jacobian chosen by measurement

Status: D1 (dual numbers) built; D2 (the Jacobian) being built 2026-12-05: J paths for every derivative, chosen per operation by measurement (decision 6) · Front: D · Touches: mathcore (numeric/compile.rs, numeric/dual.rs, cas/calculus.rs, equation.rs, tangent.rs), render (gradient arrows, readout)
Dates: decided 2026-11-24/25
Checked by: `mathcore/tests/dual.rs`, `calculus.rs` (`derivatives_match_finite_differences`), `compile.rs`, `equation.rs`; `properties.rs` (`dual_numbers_agree_with_diff`, `diff_matches_finite_differences`, `mixed_partials_commute`); `stress.rs` (the stack of `hessdet` and parsing, "derivative's stack"). D2 is a design only: unchecked.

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
