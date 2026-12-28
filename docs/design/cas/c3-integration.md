# C3: symbolic integration

Status: built (I1) · Front: I (from Track C's C3, its own front since 2026-11-25) · Touches: mathcore (cas/integrate.rs, work_out.rs, cas/apart.rs), document (help text)
Dates: discussed and decided 2026-11-25

Track C's third item (`decisions.md`): antiderivatives of basic forms, as Moses's SIN did.

## Where it starts

`integrate(f, t, a, b)` is a definite integral, always numeric (64-node Gauss–Legendre,
`numeric/quadrature.rs`); `diff` of one uses the fundamental theorem. There is no
antiderivative. `apart` (C2) was built for this step.

How others do it: Mathematica runs the full Risch algorithm plus heuristics; Rubi applies
~6 700 rewrite rules, the way a person would; SymPy tries a table, then `manualintegrate`
(u-substitution and parts, as a student would, which can list its steps), then Risch, then
special functions; Maxima began from SIN. Desmos has no antiderivatives, only numeric
definite integrals. Risch (deciding whether an elementary antiderivative exists) is out of
scope.

## Decisions (2026-11-25, the user's, in menus)

1. **`integrate(f, x)` is the antiderivative, anywhere a formula goes:** `show` it, plot it,
   define `F(x) = integrate(f, x)`. Worked out when the line is read (in `work_out`, like
   `factor` and `apart`), so what follows sees only the result. **A definite integral is
   exact when it can be**, F(b) − F(a): `integrate(x^2, x, 0, 1)` is `1/3`. Rejected:
   antiderivatives only (definite integrals staying numeric); only in `show`.
2. **Over ℝ, no + C:** ∫1/x = `ln(abs(x))`, valid on both sides of 0 (everything is over ℝ
   unless something says otherwise, `values.md` decision 8). The result is one
   antiderivative, a function to plot, as SymPy and Mathematica print it. Rejected: "+ C"
   in `show`; SymPy's `log(x)` (undefined for x < 0 over ℝ).
3. **When nothing is found, say so:** an error on the line, "no antiderivative found for
   e^(x^2) (it may have none in elementary functions)". These methods can't tell "none
   exists" from "not found", and the message says which it can't tell. The definite form
   still works, numerically. Rejected: falling back to a numeric ∫ from a base point (the
   base point is a guess, and the result would look like a formula).
4. **Steps recorded, shown later:** each method records what it did (u = x², by parts with
   u = x, dv = eˣ dx, partial fractions, a table entry), but only the answer is shown for
   now; a `steps` command can come later without changing the integrator. Rejected: steps
   from the start; answers only, ever.
5. **An exact definite integral only where f is defined everywhere:** F(b) − F(a) is
   right only if f is continuous on [a, b] (∫₋₁¹ 1/x² is not −2: it diverges). So it's used
   when the integrand has no place it's undefined (no guards: polynomials, sin, cos, exp,
   atan, …), for any bounds, numbers or variables (`integrate(cos(t), t, 0, x)` is
   `sin(x)`); everything else stays numeric as today (∫₁² 1/x is 0.693…, though ln 2 is
   right). Deciding [a, b] avoids the trouble needs bounds on where f is defined: a later
   step, with Track C's intervals. Rejected for now: finding where f's conditions fail by
   exact roots, for number bounds.
6. **SIN's core, in the first version:** linearity and a table; derivative-divides
   (u-substitution); integration by parts for polynomial × eˣ/sin/cos, and for ln, atan,
   asin; rational functions by `apart` (linear factors → ln and powers; irreducible
   quadratics → ln and atan). Later steps can add trig powers (sinᵐ·cosⁿ) and trig
   substitution. Rejected for now: table and u-substitution only; trig powers too.
7. **Answers are checked in the tests, not at run time:** the property tests differentiate
   every antiderivative and compare it with the integrand (Track C's oracle: exactly by
   simplifying, else at seeded random points); at run time the answer is trusted. Rejected:
   checking each answer as it's computed (a rule's bug would become "not found" instead of
   reaching the user, at the cost of a diff per integral).

## The design (to refine when building)

```text
cas/integrate.rs   antiderivative(f, x) → Result<Integrated>
                   Integrated { result: Expr, steps: Vec<Step> }
                   methods tried in order, each a pure function (f, x) → Option<…>:
                     1. constants out, sums term by term (linearity)
                     2. the table (xⁿ, 1/x, eˣ, aˣ, sin, cos, sec², 1/(1+x²), 1/√(1−x²), …,
                        each also with a linear argument ax + b)
                     3. derivative-divides: for each subexpression u, if f/u′ has no x
                        outside u, integrate in u and put u back
                     4. by parts (tabular for polynomial × eˣ/sin/cos; ln, atan, asin as
                        u with dv = dx)
                     5. rational functions: apart, then each partial fraction by the table
                        (completing the square for an irreducible quadratic)
work_out.rs        integrate(f, x) → antiderivative; integrate(f, t, a, b) → F(b) − F(a)
                   when f has no guards and F is found, else Expr::Integrate (numeric)
```

- **The variable is given**, as for `diff`: `integrate(f, x)`; `integrate(f)` when f has
  exactly one variable, like `diff(f)`.
- **Guards:** the antiderivative keeps the integrand's (C2c′): ∫ x/x is `x {x ≠ 0}`.
- **Bounded:** recursion (u-substitution and parts call the integrator again) has a depth
  limit and a work budget, like `expand`; past it, "not found".
- **Tests:** examples from a Calc II table; the property that differentiating the answer
  gives back the integrand, on random integrands made by differentiating random functions
  (so an answer is known to exist), with the share found measured; definite integrals
  equal to the numeric ones where both exist.

## C3 as built (2026-11-25)

- **`cas/integrate.rs`:** `antiderivative(f, x) → Integrated { result, steps }` and
  `definite(f, t, lo, hi) → Option<Expr>`. The integrand is simplified, then split by
  Canon's terms (linearity, constants out); each term's factors that depend on x go
  through the methods in order: the table (one factor, a linear argument), `quadratic`
  ((Bx + C)/Q by completing the square: atan, ln, or a power for D = 0), `inverse_sqrt`
  (1/√(c + ax²): asin, asinh), `polynomial`, **`expanded`** (a sum as a factor, multiplied
  out: not in the design; found missing by measuring, below), `partial_fractions` (`apart`,
  then each fraction), `substitution` (derivative-divides over subexpressions, the calls
  themselves included: u = ln x in ln(x)/x), `parts` (tabular for a polynomial times eˣ, aˣ,
  sin, cos, sinh, cosh; u = ln, atan, asin, acos, atanh with dv = P dx). Steps are kept only
  for methods that succeed. Bounded: depth `MAX_INTEGRATE_DEPTH` = 6, a budget of 400
  attempts, 24 substitution candidates.
- **`integrate(…)` in `work_out`:** 1, 2 or 4 arguments; the definite form is `definite`
  or else the numeric `Expr::Integrate` as before.
- **Differs from the design: "defined everywhere" is about variables.** Canon notes every
  piece that must be defined, `2 ≠ 0` in x/2 included; a piece with no variable is the
  same at every point, so only pieces with a variable count. And the answer must be
  defined everywhere too, not only f: ∫₀¹ sin(x·t) dt is (1 − cos x)/x, which has a hole at
  x = 0 the integral doesn't (it's 0 there), so it stays numeric.
- **Found along the way, fixed in the canonical form:** ln(e) wasn't 1 (since C1 made e a
  symbol, `diff(e^x)` printed `ln(e)*e^x`), and functions of 0 weren't worked out (F(b) −
  F(a) left `-sin(0) + sin(x)`): `exact_value` in canon.rs now gives f(0) for the functions
  that are 0 or 1 there, ln(1) and ln(e). `Canon::exact_sign` knows √r > 0 for r > 0, eᶜ > 0
  and b^c > 0 for b > 0, so partial fractions over x² − x + 1 no longer leave
  `{sqrt(3) ≠ 0}`. `Integer::sqrt_exact` and `Rational::sqrt_exact` (in `exact/`, their
  home) give √(9/4) = 3/2 when completing the square.
- **Exact is sometimes more right than numeric:** the readout parity case at x = 1234 had
  ∫₀ˣ cos t dt = 48.21 from the 64-node rule; exact, it's sin(1234) = 0.60193. And a single
  64-node rule over a steep atan(e⁴x) was off by 3e-8 (the property now compares with the
  interval in 8 pieces; the exact answer agreed with 40 pieces to 1e-15).
- **How much it finds:** on random integrands made by differentiating random functions
  (x, y, small integers, + − ×, powers, sin, cos, exp, atan), 95–98% get an antiderivative
  (three seeds), none wrong. Not found: what needs u = x² where only x⁴ appears
  (2x/(x⁴ + 1)), trig powers (sin²x, tan²x: a later step), a quadratic to a power above 1
  (1/(1 + x²)²), and what has no elementary antiderivative (e^(x²), sin(x)/x).
- **Not textbook-shaped, but right:** ∫ 1/(3x − 2) prints `ln(abs(x - 2/3))/3` (Canon makes
  a sum's lead coefficient 1, so the 3 is outside: it differs from ln|3x − 2|/3 by a
  constant), and ∫ 1/(x² − 2) has `sqrt(8)` where 2√2 would read better.
- **Tests that needed an integral to stay numeric** (substituting into one, variable
  capture, the nested-integral cost limit, the too-slow plot) now use √ in the integrand,
  which isn't defined everywhere. The property generators make what reading makes (exact
  where `definite` is). Parity: three mathcore `KNOWN_DIFFERENCES`, one in render's
  readout (python-differences.md).
- **Tests:** `tests/integrate.rs` (a Calc II table, each answer differentiated back;
  ln|x| and no + C; guards; steps; not found; in a formula; exact and numeric definite
  integrals); properties `antiderivatives_differentiate_back` (a planted sign error in the
  table fails it) and `exact_definite_integrals_match_numeric`; stress: every deepest
  expression integrated on the 1 MB stack, and integrands with no antiderivative stop
  quickly. Full tier 931, 20k properties, screenshots.

## I: 1/Qⁿ by the reduction formula, as built (2026-12-03)

`cas/quadratic_power.rs`: ∫ dx/(ax² + bx + c)ⁿ for Δ = 4ac − b² > 0 and 2 ≤ n ≤
`MAX_QUADRATIC_POWER` (16), by Stewart's reduction, ∫ 1/Qᵐ⁺¹ = (2ax + b)/(mΔQᵐ) +
2(2m − 1)a/(mΔ)·∫ 1/Qᵐ, a loop from `quadratic`'s ∫ 1/Q (its atan). Tried right after
`quadratic`, so before partial fractions, substitution and the Risch algorithm; step
`Step::Reduction("1/Qⁿ")`. Real roots (Δ ≤ 0) are left to partial fractions; past the cap
nothing is found (the Risch algorithm's bounds refuse n = 17 too). The answers equal what
the Risch rational case gave, printed slightly differently (1/(x² + 1)³ keeps (x² + 1)² in
its denominator, not x⁴ + 2x² + 1). `quadratic_to_a_power_by_reduction` in
`tests/integrate.rs` differentiates each back; the Risch test that checked its step now
uses (3x² + 1)/(x² − 3)².

## I: the `steps` command, as built (2026-12-03)

`steps integrate(f, x)` (or `integrate(f)` with one variable; no limits) prints
`antiderivative`'s recorded steps, one message per line (`1. by parts with u = x, dv = e^x dx`),
then `∫ f dx = answer`; an error when nothing is found, as `integrate` says. The spelling follows
`show` and `solve` (a command word, then the call as typed). `Step` got a `Display` (mathcore,
`cas/integrate.rs`); the action is `steps::steps` in `crates/document/src/steps.rs`, a new file
because `actions.rs` is at its cap, and `actions::done`/`fail` became `pub(crate)` for it. The
arguments are read there with `split_tuple` and `parse_with` (the Command holds the text; the
answer is not parsed from `integrate`'s worked-out result, which has lost the integrand), so
the one-variable rule of `integrate(f)` is written twice (here and in `work_out.rs`). Steps
are in recording order, outermost method first.

## Intervals as built (2026-12-12)

Guards with no variables (`sin(1) ≠ 0`, `π − 3 > 0`) were decided only where `Canon::exact_sign`
knew the sign; the rest were kept. They are now decided by an interval with rational ends
when `exact_sign` can't, and the same intervals decide decision 5's definite integral.

- **`exact/interval.rs`**: `Interval` {lo, hi: `Rational`} and `Precision(bits)`, whose methods
  are the operations: `add`, `sub`, `mul`, `recip`, `div`, `pow` (whole k), `abs`, `sqrt`,
  `exp`, `ln`, `atan`, `sin`, `cos`, `pi`. Every result's ends are rounded outward to `bits`
  significant bits (an end over twice that size is cut: down for lo, up for hi), so sizes are
  bounded where fractions would grow without limit. Everything returns `None` instead of a
  wrong or unbounded answer. `Integer::sqrt_floor` (the one floor root, next to
  `sqrt_exact`) is what `sqrt` scales a fraction up for.
- **The series, each with its remainder bound** (all stop when the bound is under 2^-bits;
  `MAX_TERMS` = 4000): exp, sin, cos sum yᵏ/k! and the tail from term n on is at most
  2·uⁿ/n! once n + 1 ≥ 2u (u = the largest |y|); atan and atanh sum y^(2k+1)/(2k+1), tail at
  most 2·u^(2n+1) for u ≤ 1/2. π is Machin (16·atan(1/5) − 4·atan(1/239)), ln 2 = 2·atanh(1/3).
  `exp` halves the argument to ≤ 1/2 and squares back (extra bits for the squarings; |x| ≤ 1024,
  past that `None`); `ln q` writes q = y·2^m (y in (1/2, 2)) and sums atanh((y − 1)/(y + 1)),
  |argument| < 1/3, plus m·ln 2; `atan q` halves twice with t/(1 + √(1 + t²)) (q > 1 goes
  through π/2 − atan(1/q)); `sin`/`cos` subtract k·π/2 (|k| ≤ 2²⁰, else `None`; an
  interval wider than 1 is [−1, 1]) and sum the series for |r| ≲ 1.3. exp, ln, atan are
  monotone, so an interval's value is from its two ends.
- **`cas/enclose.rs`**: `Expr` → `Interval` (numbers, π, e, + − × ÷, whole and real powers,
  min/max, and the calls sin cos tan cot sec csc exp ln log sqrt atan abs sinh cosh tanh asin
  acos; anything else, or a variable, or `i`, is `None`). `sign(e)` tries 32, 64, 128 and 256 bits
  and answers when 0 is outside the interval, else `None`: "can't tell", the guard kept. A failure
  no precision can mend (a variable; `ln` of an interval nowhere over 0) stops at the first. It never
  answers "equal": an interval can't prove a value is 0 (sin²1 + cos²1 − 1 keeps its guard).
  `simplify::decided` asks `Canon::exact_sign` first, then `enclose::sign`; a `Defined` guard
  is also true when the enclosure exists at all (so `tan(π/2)`, whose cos holds 0, stays).
- **The definite integral** (`integrate::definite`): when f has pieces with `t` that must be
  defined (1/t: t ≠ 0), they are checked over the whole range of the bounds (`enclose::holds_between`:
  each side enclosed with `t` as the hull of the two bounds' intervals; `≠ 0` and `<`/`>` need
  the interval to keep off 0, `≤`/`≥` may touch). Number bounds only (a bound with a variable
  is not enclosed, so it stays numeric). Then F(b) − F(a) as before, which must come out
  unguarded. ∫₁² 1/x = ln 2, ∫₋₂⁻¹ 1/x = −ln 2, ∫₀¹ tan = −ln|cos 1|; ∫₋₁¹ 1/x, ∫₀¹ 1/x,
  ∫₃⁴ 1/(x − π), ∫₀² tan stay numeric. `Canon` got `|q|` for an exact number (`abs(2)` is 2),
  what F(2) − F(1) = ln|2| − ln|1| needed to print as ln 2.
- **`solve(x - x = e, x)`** (decision 4: a proven contradiction is "none"): the equation with
  no x left and a constant decided nonzero (`cas/solve.rs`, `add_formula_roots`) is "no
  solutions", as `0*x = e` was (e is Euler's number; `solve(x - x = sin(1), x)` too). A constant
  not decided keeps the error; so does one with parameters (`x - x = a`).
- **Found:** `tests/cases.rs` used `e` as a parameter in `(d/d - 1)*x = e`; it is Euler's
  number, so it now says "no solutions", and the test uses `k`.

## Exact definite integrals of rational functions, as built (2026-12-21)

Round 20's intervals already made most of these exact (∫₀¹ 1/(1 + x²)² printed as
`atan(1)/2 + 0.25`). What was missing or unsure, and now is (`cas/integrate/definite.rs`,
where `definite` moved for the file cap):

- **F is checked too, not only f.** F's pieces must hold over [a, b] as f's must (an
  atan(p/q) jumps where q = 0, which f needn't). F's guard is f's own, already checked.
- **Root sums:** one is let through only if it can't jump: over the roots z of a polynomial
  with no real root in [a, b], x only inside ln(x − z) (the rational case's form, I3c2).
  For a z that isn't real x − z never crosses ln's cut; for a real one outside [a, b] it
  keeps one sign, and the constant imaginary part cancels. So ∫₀¹ 1/(x³ + x + 1) is exact
  (two `rootsum`s) and ∫₋₁⁰ stays numeric. Over a tower (logs of polynomials in ln x or
  eˣ) a root sum isn't shown continuous and stays numeric.
- **Sturm's theorem where the intervals can't tell** (`real_roots::has_root_between`, used
  by `enclose::holds_between`): each x of x² − x + 1 is its own interval, so over [−1, 1]
  it was [0, 3] and ∫₋₁¹ 1/(x² − x + 1) stayed numeric; it's π√3/3. For `≠ 0`, `>`, `<`
  and |g| > 0 of a rational function of t with exact coefficients, over the hull of the
  bounds. Degree at most 64 and the chain's `Poly::work` at most 100 000, else "can't tell".
  Pieces with irrational coefficients are still the intervals' alone.
- **atan at textbook angles is written out** (π/8 + 1/4, π/4, 2π/3), through `isolate`:
  the u with tan u = v, at n = 0. So simplify and `show` still keep `atan(1)`.

## By parts with trig powers

Added 2026-12-22 (a gap found in rounds 21–22): `x*sec(x)^2` wasn't integrated. u is a
polynomial P of degree 1 to 12, dv the trig factors (powers of the six circular functions of
one linear argument), G = ∫ dv by the reduction formulas (I2), and ∫ P·g = P·G − ∫ P′·G with
the last integral integrated as usual: `x*tan(x) + ln(abs(cos(x)))`. Found only where ∫ P′·G
is: x·tan²x, x·sec⁴x, x·sec x·tan x yes; x²·sec²x, x·tan x, x·sec³x leave an integral that
isn't elementary. Hyperbolic ones (x·sech²x) aren't taken: ∫ tanh isn't in the table.

Checked by: `integrate.rs` (`polynomials_times_trig_powers_by_parts`), `properties.rs`
(`polynomial_trig_parts_differentiate_back`).

## Polynomials times roots of a linear u, as built (2026-12-23)

`linear_root` in `cas/integrate/one_base.rs`: ∫ P(x)·(ax + b)^r for a polynomial P with
exact coefficients and r not whole, by u = ax + b: P((u − b)/a) = Σ cₖuᵏ, then
∫ = Σ cₖu^(k+r+1)/((k + r + 1)·a).

```text
∫ x·√(2x + 1)     →  -(2x + 1)^(3/2)/6 + (2x + 1)^(5/2)/10
∫ 1/(2x + 1)^(1/2)  →  (2x + 1)^(1/2)
```

- A root is √u, u^(p/q), or √(uⁿ) with n odd (u^(n/2): both have values where u ≥ 0).
  `one_base` reads them the same way. Multiples of u among the factors add to r.
- `1/(2x + 1)^(1/2)` failed because the table takes a power written u^r only to the first
  power, and this is that power to −1.
- **Not `cbrt`:** u^(4/3) has no value where u < 0, and ∛u has one, so P·∛u isn't taken.
  (The table and `one_base` do write ∛u's integral as a fractional power, losing u < 0:
  found here, not changed.)
- P of degree ≤ 24 (`MAX_ROOT_DEGREE`). Symbolic coefficients (x²·√(x + a)) aren't taken.
- It runs before `expanded`, so (x + 1)²·√(x + 2) stays one substitution.

## MAX_SERIES as built (round 27, 2026-12-23)

Todos.md, round 20: `MAX_SERIES = 6` (`cas/enclose.rs`) was "a sharp cliff (fewer terms and
guards stop being decided); not investigated." Measured (debug, mathcore alone, a 1 MB stack
where noted):

- **It is an admission cutoff, not a precision knob.** `series(e)` counts *nodes* that take a
  series (π, e, a call other than `sqrt`/`abs`/`min`/`max`, a non-integer power), not Taylor
  terms; `sign` and `is_defined` refuse the whole enclosure when the count is over the limit,
  before trying any precision. A refused guard is *cheaper* than a decided one (no `LEVELS` to
  try), so the cliff is about which guards are even attempted, not a budget that silently grows
  with precision.
- **A flat sum of independent calls is cheap at any count tried.** `sin(1) + cos(1) + ... `
  summed to 10 terms, the never-decided case (the worst: every one of `LEVELS` runs), cost under
  2 ms at 256 bits; at 100 terms, under 9 ms. What actually costs seconds is a deep *nesting* of
  the same costly node — `ln(1 + ln(1 + … 1))`, or a repeated non-integer power — since each
  wrap needs the one inside it to finer precision (`GUARD_BITS` compounding), and a repeated
  non-integer power additionally blows up in magnitude (`1.1^1.3` repeated is doubly exponential
  in the nesting depth). Measured the worst shape found, `ln(1 + ln(1 + …))`, never decided
  (so every level of `LEVELS` runs): 37 ms at depth 10, 77 ms at 16, 124 ms at 20, 306 ms at 30,
  850 ms at 46 (the deepest `MAX_DEPTH = 100` parses for that shape); a repeated non-integer
  power is worse per level but hits `MAX_EXP_ARGUMENT` and refuses (cheaply) by depth ≈ 36.
  Nowhere near seconds until nesting is several times `MAX_SERIES`'s old value of 6, let alone
  its new one.
- **6 predated the speedup.** `MAX_SERIES` was added in round 20 (73224b5); round 21's "guards'
  intervals made cheap" (85ec816, this file's "By parts" neighbor's sibling commit) made every
  level about 5-6× cheaper afterward. 6 was calibrated to the pre-speedup cost, not today's.
- **Raised to 16**, with a 5× margin under the measurements above (worst found shape at 16 is
  77 ms, debug; nothing resembling "seconds" before depth ≈ 40). This decides real guards that
  combine several transcendental terms (`tests/intervals.rs`,
  `a_guard_with_more_than_six_series_nodes_is_now_decided`) that round 20's 6 refused outright,
  while keeping comfortable room before the deep-nesting cost curve (superlinear, not
  catastrophic) becomes a real concern. Past 16 the guard is still kept, cheaply
  (`a_guard_with_too_many_series_nodes_is_still_kept`); the cliff moved, it didn't disappear —
  nothing bounds the node count of a guard's constant subexpressions other than this cutoff and
  `MAX_DEPTH` itself, and a cutoff of *some* size is the right call, not its removal.
- **A caution for whoever revisits this:** two calls summed can look independent and not be —
  `ln(2) + ln(3)` is one node to `enclose::sign` after Canon rewrites it to `ln(6)`, and
  `asin(x) + acos(x)` likewise collapses by its own identity. A test meant to exercise N
  *independent* series nodes needs N genuinely different functions (or arguments that share no
  identity), or Canon quietly hands back a smaller count than the test intends.
- **Escalated, not this file's fix:** a coordinator lead about
  `definite((2*ln(t)+3*t-2*ln(t)^2-3*t*ln(t))/(ln(t)^3-t^2*ln(t)-t^3), t, 1, 1.2)` refusing as
  "a root sum in the antiderivative isn't shown continuous" turned out to be unrelated to this
  budget: `enclose::holds_between` correctly decides `t^3 - t - 1 ≠ 0` over `[1, 1.2]` (checked
  directly), so the root polynomial's own continuity check passes. The refusal is
  `cas/integrate/definite.rs`'s `root_sums_continuous`, whose second check assumes a root sum's
  body holds `ln(t − z)` (true for the rational case, `risch::rational::root_sum`); this
  antiderivative is `Σ z·ln(ln(t) − t·z)` over roots of `z³ − z − 1` (a genuine tower case, the
  `ln t` generator, not the rational one), whose `ln` argument doesn't match that shape, so the
  pattern-replace is a no-op and the body still "depends on t". That is the documented scope of
  `root_sums_continuous` ("logs of polynomials in ln t or eᵗ, over a tower, isn't shown
  continuous"), not a bug and not `enclose`'s.

## I: three integration gaps, as built (2026-12-24)

1. **`integrate(e^x*x^2*e^(-x), x)` is now `x^3/3`.** The cause was in `Canon` (`cas/canon.rs`,
   `cas/canon/`), not the integrator: `e^x` and `e^(-x)` are both `Atom::Pow(Canon(e), …)`
   with *different* exponents, so they were two separate map keys that never met — the Risch
   algorithm then saw `e^x` and `e^(-x)` as unrelated towers and gave up. `bᵘ·bᵛ = b^(u + v)`
   is always valid when `b` is a known-positive real (`b^anything` is defined and positive for
   every real exponent, unlike a variable base, where combining narrows the domain for
   negative values — that's why C1c keeps those apart). `arith.rs`'s new `known_positive`
   (`Canon::exact_sign() == Some(Greater)`, extracted from `exact_sign`'s own `√3 ≠ 0`
   reasoning as `atom_is_positive`, one home for both) and `merge_positive_power_bases` fold
   same-base `Pow` atoms' exponents together in `from_term`, so `e^x·e^(-x)` collapses to `e^0`
   to `1` the usual way. Reused for `2^x·2^(-x) = 1`, `e^(e^x + x)/e^x = e^e^x` (a Risch
   regression case, below), and any other positive base.
   - **Two knock-on fixes, found by the same change.** `note()`'s `Bin(Pow, …)` arm and
     `nonzero()` (`cas/canon/guards.rs`) both always assumed a non-whole power might be
     undefined or zero — true for a variable base, never true for a known-positive one — so
     once `e^x` and `e^(-x)` actually cancelled, the lost pieces surfaced as vacuous guards
     (`x^3/3 {e^x defined}{e^(-x) defined}`, and a division by `e^x` that cancelled away left
     `{e^x ≠ 0}`). Both now skip noting the piece at all when the base is known positive: `b^u`
     is always defined and `b^u ≠ 0` always, so there's nothing to lose.
   - **A separate fast path needed the same fix.** `expand()`'s own multiplication (`times`,
     `cas/canon/expansion.rs`) builds a product's factors directly and only routes through
     `from_term` (where the merge lives) when its own `reduces()` flags a reason to; it didn't
     know about this one, so `expand((pi^(1/3) + 1)*pi^(1/2))` left `pi^(1/3)*pi^(1/2)`
     unmerged while every other path (including re-parsing the very text it printed) merged
     it — `expand` stopped being idempotent. Found by `expand_is_idempotent` at the default
     case count before this was committed. Fixed with `has_mergeable_powers` (now
     `unmerged_base`), a cheap scan
     alongside `reduces()`'s check.
   - **Regression changes, and why:** `risch_says_why_a_tower_isnt_read`'s
     `e^x*e^(x + 1)` case now finds `e^(2*x + 1)/2` directly (the table, before Risch ever
     runs), so it no longer demonstrates "the constant e^1 isn't rational"; replaced with
     `e^x/(e^x + e^(x + 1))` (the relation is hidden in a sum, which doesn't merge, so the
     same refusal still fires). `risch_finds_with_exps_in_towers`'s `e^(e^x + x)` now prints
     as `e^e^x` (equal, simpler) instead of `e^(x + e^x)/e^x`.
2. **`cbrt` no longer loses `x < 0`.** `cbrt(x)` is defined for negative `x`; `x^(1/3)` isn't
   (C1c's convention: a non-integer power needs a nonnegative base, since combining changes
   where things are defined). The table's `call_table` and `one_base.rs`'s `one_base` both
   wrote `∫ ∛u^k` as a *plain* fractional power of `u` (`power_rule`'s shape), silently losing
   the `u < 0` half of `cbrt`'s own domain. Fixed by keeping it as a *whole* power of `∛u`
   itself: `∫ ∛u^k du = 3·∛u^(k+3)/(k+3)` (`cbrt_power_rule`, `one_base.rs` — moved there, not
   `integrate.rs`, to stay under `file_length.rs`'s 800-line cap), used by `call_table`
   directly and by `one_base` whenever every fractional power of `u` came from a literal
   `cbrt(u)` call (tracked per factor; a square root mixed in already restricts the integrand
   itself to `u ≥ 0`, so there's nothing left to preserve by leaving that case as it was).
   `cbrt(x)` is now `3*cbrt(x)^4/4`, not `3*x^(4/3)/4`; `x*cbrt(x)` is `3*cbrt(x)^7/7`.
   `cas/integrate/one_base.rs`'s own "Not cbrt" note about `linear_root` (a polynomial times a
   *non-trivial* root) is unchanged: that refusal is a separate, still-open question, not this
   gap.
   - **The awkward constant, same file, fixed alongside it:** `odd_power` (`one_base.rs`), for
     `√(c·vⁿ)` with `v` at Canon's own lead-coefficient-1, chose `s = sign(c), q = |c|` without
     checking whether `|c|` (always `aⁿ` for the written line's own coefficient `a`) has an
     *exact* `n`th root — it does whenever Canon's printing happens to keep the whole thing as
     a bare `Pow` node (`(3x − 2)³` stays clean), but not when a sign forces the coefficient
     outside instead (`(2 − 3x)³` prints as `−(3x − 2)³`, hiding the same cube root from
     `odd_power`'s own view of `c`). `sqrt((2 - 3x)^3)` was `-6*sqrt(3)*(-x + 2/3)^(5/2)/5`;
     it's now `-2*(-3*x + 2)^(5/2)/15`, with the leading `-27`'s exact cube root (`-3`) folded
     straight into the base instead of left as a stray `√3`. Uses the existing
     `Rational::root_exact`/`Integer::root_exact` (I3a; one home, not a new helper): for
     `n > 0`, `s^n = c`; for `n < 0`, `s^n = 1/c` (so `q·sⁿ = c` either way). This
     needed care with the sign of `n` (a first attempt used `|c|`'s root regardless of `n`'s
     sign and got `e^x`-style cases with `k = -3` wrong — `sqrt((-3x)^(-3))` differentiated
     back to the wrong thing; caught by `polynomials_times_half_powers_are_found` before this
     was committed). Falls back to today's `s = sign(c), q = |c|` when `|c|` (or `1/c`'s
     magnitude) isn't an exact `n`th root (`sqrt(2*(3x - 2)^3)` still shows a genuine `√6`:
     54 isn't a perfect cube, so there is no constant to avoid).
3. **`√((2x + 1)ⁿ)·polynomial` (round 26's Todos.md note, "Y recommends…"): investigated, not
   changed.** Every case tried — `x*sqrt((2x+1)^3)`, `(x+1)*sqrt((2x+1)^5)`, and with a
   negative leading coefficient, `x*sqrt((1-2x)^3)` — already integrates correctly today via
   `linear_root`'s existing substitution (checked by differentiating the answer back by hand
   and by `polynomials_times_half_powers_are_found`, which already covers exactly this shape
   — `(ax + b)^(k/2)` times a polynomial, odd `k`, either sign of `a` — at 20 000 cases).
   This looks like round 26's own "Polynomials times roots of a linear u" section (above,
   same date) already covering what the Todos.md line asked for; no failing case was found to
   fix. Adjacent shapes that *do* still refuse, found along the way and not this gap's scope:
   a non-integer root exponent under a square root (`sqrt((2x+1)^(5/3))`, not an "odd power"
   at all) and an even integer power under a square root times a polynomial
   (`x*sqrt((2x+1)^4)`, which is `x*(2x+1)^2` and should be a plain polynomial but isn't
   simplified to one before the integrator sees it) — both refuse with "roots aren't decided"
   rather than finding the easy answer. Neither is `√((2x+1)ⁿ)·polynomial` as Todos.md states
   it; flagging them for whoever looks next.

Trig substitution (√(a² − x²) by x = sin θ and its siblings) did not come up in fixing any of
these three; not added, per the user's open question on whether it belongs in scope at all.

## A scale of 1 isn't divided by, as built (2026-12-25)

The table and the power rule divided every answer by the slope of its linear argument, also
when that was 1. The leftover `/1` made simplifying `ln|t + 1|/1` beside a deep nest of
logarithms unfold the nest as fractions (`integrate.rs`, `divide`). Measured in a debug
build, `antiderivative` of `1/(t + 1) + ln(1 + ln(1 + …))`: 54 → 3.4 ms at depth 10,
959 → 38 ms at depth 40. Nests of sin, atan and exp, and long sums of sines, were never slow
this way and didn't change.

**Still open:** `simplify` alone is quadratic in the depth (`ln`: 1.2 → 18 ms, `sin`: 2.1 →
30 ms, depth 10 → 40), and `1/(t + 1) + nest - nest` for the log nest still takes 387 ms at
depth 40. The parser isn't the cause (round 27's Todos line blamed it).

## u isn't written there, as built (2026-12-25)

u-substitution replaced u where it was written in f/u′. With one form for powers of a base
(c1-canon.md, "Powers of one base") it often isn't: `sqrt(e^x)` over eˣ has `e^(-x)`. A
random comparison with the version before showed ∫√(eˣ) and thousands like it lost, though
every test passed. `integrate/substitution.rs` (`written_in`) now uses what u says when an x
is left over:

- a sum q·u + d (q a number, d without x) is q·t + d;
- with u = c·g, g is t/c; and when g is `b^v`, any `b^(k·v + d)`, k whole, is (t/c)ᵏ·bᵈ;
- a u linear in x only where the integrand gets no bigger: x scaled or shifted is still x,
  and u = x − y, then v = u + y, went round until the budget ended (0.4 ms → 70 ms).

Powers of a constant other than e are tried as u, last: `1/((2^x)^3 + 1)` has only `2^(3x)`
in it now. Those of e are the Risch algorithm's.

Compared on random integrands made of powers of e, π, 2, 3, 1/2 and 2π: about 1 in 80 found
now that wasn't (∫x/2ˣ, ∫√(2/eˣ)), about 1 in 100 000 the other way. Those are roots of a
quotient of two powers (`sqrt(2^(-x)/e^(x + 1))^3`) or have several odd constants, and say
"can't tell". No answer was wrong.

## Trig substitution, as built (2026-12-25)

`cas/integrate/trig_substitution.rs`: ∫ R(x)·√Q^h for h odd (positive or negative), Q a
quadratic with number coefficients that isn't a perfect square, R rational. All three forms:
x = m + s·sin θ, tan θ, sec θ after completing the square. `Step::TrigSubstitution` says
which ("trig substitution x = 2*sin(theta)").

**The answer isn't computed through θ.** It comes from the reduction the θ-integrals amount
to, in x (the module's doc comment has the formulas): T·y by undetermined coefficients, then
∫1/y (asin, asinh, ln|x + y|), ∫1/((x − r)y) (ln, atan or asin) and ∫(αx + β)/(Qⁿy)
(algebraic). So no trig of an inverse trig is left to rewrite, and sec θ's sign can't be
lost: every formula holds on all of the integrand's domain. ∫1/(x√(x² − 1)) is
atan(√(x² − 1)).

- **Where it sits:** last but the Risch algorithm, so the table, u-substitution and
  `one_base` answer what they did before (`x*sqrt(1-x^2)` is unchanged).
- **R's denominator** may have rational roots and powers of Q. 1/((x² + 1)√(x² + 4)) is
  refused (the textbook's x = tan θ there leaves a trig integral outside `trig_integrals`).
- **A letter:** Q = ±x² + a² with R a power of x, by x = |a|·t: asin(x/abs(a)) {a ≠ 0}.
  Other letters (x² − a, (ax)² + 1, a second factor beside a letter) aren't taken.
- **Bounds:** R's numerator and denominator, with Q^((h+1)/2) in them, have degree ≤ 24
  (`MAX_TRIG_SUBSTITUTION_DEGREE`), and |h| ≤ 24.
- **By parts:** asinh and acosh are taken as u now (asin and acos already were), so
  `asinh(x)`, `x*asin(x)`, `acosh(x)` are found.
- **Definite integrals:** two things stopped them, both fixed in `definite.rs`. F(b) − F(a)
  left asin(1) (now written out from the same table as atan), and 2t − t² ≥ 0 isn't
  decided over [0, 2] by intervals that take each t on its own: a quadratic is now written
  a(t − m)² + k first. ∫ 1/√(1 − t²) from 0 to 1 is improper and stays numeric.
- **Still numeric:** ∫₃⁴ √(t² − 4t + 3), where F's ln|t − 2 + y| isn't shown away from 0
  by intervals.
- **Cost:** a dozen and a half hopeless inputs, debug: 16.3 ms in all before, about the
  same after for those still refused.
- **Tests:** `tests/integrate.rs` (each answer checked across the whole domain, both sides
  of sec's gap); property `roots_of_quadratics_differentiate_back` (all three forms, with a
  pole); stress `trig_substitution_at_the_bounds`.

## A second course's integrals, as built (2026-12-25)

All of these were "can't tell". Three files in `cas/integrate/`, each tried late enough that
no integral answered before is answered differently (checked: the answers for every
integrand the tests reach, 3 400 of them, are the same as before; one of them is newly
found). `Step` moved to `integrate/steps.rs`.

**Rational functions of sin and cos of one linear angle** (`trig_rational`). tan, cot, sec and
csc are written in s and c, and Bioche's rules pick t = cos u, sin u, tan u or tan(u/2),
tested modulo s² + c² = 1 (`MPoly` in s and c).

```text
∫ 1/(2 + cos x)        2·atan(tan(x/2)·√3/3)·√3/3
∫ 1/(1 + sin²x)        atan(tan x·√2)·√2/2
∫ 1/(3 sin x + 4 cos x)  −ln|2(tan(x/2) − 2)/(2 tan(x/2) + 1)|/5
∫ sin x/(1 + sin x)    x + 2/(tan(x/2) + 1)
```

- **Domain:** an answer through tan u or tan(u/2) is right on each interval between the
  jumps (1/(2 + cos x) is fine at π, its antiderivative jumps). The tan call stays written,
  so `definite` sees a piece it can't show defined there and leaves the integral numeric:
  ∫₀^2π 1/(2 + cos x) = 2π/√3, not F(2π) − F(0) = 0. No continuous form is attempted.
- atan(tan u), from the log part, is written u: they differ by a constant on each interval.
- Degree at most 12 in s and c (24 in t). A function of t of degree over 6 goes straight to
  the rational case: the other methods' search (u-substitution) took seconds in release on
  degree 22.
- Not taken: two angles (sin 2x beside sin x), letters, x outside the angle.

**Closed forms** (`closed_forms`), before u-substitution (which took u = bx in e^(ax)·sin bx and
left a division by a, undefined at a = 0 where the integrand isn't):

- ∫ asin(w)ᵏ, acos, asinh, acosh for a linear w and 2 ≤ k ≤ 12, by θ = asin w and k times
  by parts.
- ∫ wʳ·sin(b ln w + d) and cos: `x*(sin(ln x) - cos(ln x))/2`. The plan expected the
  substitution u = ln x to make these e^u·sin u; derivative-divides can't (u′ = 1/x leaves
  an x), so it's a formula.
- ∫ P(x)·e^(ax+c)·sin(bx + d) and cos, deg P ≤ 12, a and b letters too (a² + b² is a
  denominator).

**Roots made rational** (`radicals`):

- Roots of one Q = (av + b)/(cv + d), v = x or e^(rx): t = Q^(1/n), n ≤ 12 their common index.
  `1/(√x + ∛x)`, `√(1 + eˣ)`, `√((x + 1)/(x − 1))`.
- ∫√((k − mx)/(k + mx)) is written `asin(x) + sqrt(1 - x^2)` (for k = m = 1), not through atan.
- An odd power of √(ax² + k), the rest in x² alone: t = x/√(ax² + k).
  `1/((x² + 1)√(x² + 4))` → `atan(x·√3/√(x² + 4))·√3/3`.

**Left:** eˣ·sin x·cos x and e^x with sin² (no product-to-sum before the formula); 2ˣ·sin x;
powers of atan; x·asin²x; (x² + x + 1) beside √(x² + 4); improper integrals (their own
design).

**Found, not changed:** an integrand with a division by 0 is answered by u-substitution with
a division by 0 (`integrate(x/0, x)` is `0.5*x^2/0`).

Checked by: `tests/integrate.rs` (exact answers, derivatives on both sides of 0, the definite
integrals across a jump), properties `rational_trig_integrals_differentiate_back`,
`exponential_waves_differentiate_back`, `rationalized_roots_differentiate_back`, stress
`rational_trig_integrals_at_the_bounds`, `closed_forms_at_the_bounds`,
`rationalized_roots_at_the_bounds`.

## Improper at an end, as built (2026-12-25)

A definite integral whose integrand or antiderivative fails only at an end is now exact
(∫₀¹ 1/√(1 − t²) = π/2, ∫₀¹ 1/√t = 2, ∫₀¹ ln t = −1) or **proven to diverge**
(∫₀¹ 1/t, ∫₀^(π/2) tan t, ∫₁² 1/(t ln t)): `Proof::Diverges`, "the integral diverges", on
the row as the other proofs are, an error from `show` and in a formula. Before, ∫₀¹ 1/t was
computed numerically and printed 9.4877…

- **The theorem.** f continuous on (a, b), F′ = f there, F with limits at the ends: then the
  improper integral is F(b⁻) − F(a⁺), and it diverges when **either** limit is infinite. One
  is enough: an integral improper at both ends converges only if each half does. So the
  design's "f keeps one sign" clause isn't needed, and the other end may be unknown.
- **Inside** (`cas/integrate/ends.rs`, `inside`): each condition of f and F that fails on
  the closed interval is shown on the open one. An end is left out only where the condition
  fails at that very point, or is 0 there: then up to a cut near it, and closed between the cuts. What
  doesn't hold in one reading is read in halves (up to 4 times, at one precision: an
  interval of sin over a wide range is loose). Near an end, a condition holds when the intervals say so (`zeros_inside` for ln t ≠ 0 at 0), or by
  the mean value theorem: d(s) = 0 exactly and d′ of one sign from the cut to s gives d's
  sign (d″ where d′(s) = 0, up to the 4th). `tan(u) defined` is cos u ≠ 0, a quotient ≠ 0 is
  its numerator ≠ 0, √u ≠ 0 is u ≠ 0.
- **At an end** (`limit`): F is read as c·xᵖ·|ln x|ᵏ·(ln |ln x|)ˡ with x = |t − s|, built up
  through sums, products, powers, ln, atan and continuous functions; the leaves are Taylor's
  theorem (the first derivative that isn't 0 at s). The strongest term wins; alike ones add
  their coefficients, and an infinite one needs a coefficient of decided sign.
- **Differs from the design: logarithms that cancel** (`ends/logs.rs`). Term by term,
  t·ln(1 − t) − t − ln|t − 1| (∫ ln(1 − t)) is ∞ − ∞. Where the terms are A·ln u with u → 0
  like a·xⁿ and Σ nA = 0 at s, the limit is Σ A(s)·ln|a| plus the rest. Without it ∫₀¹ ln(1 − t)
  and ∫₀¹ ln(1 − t²) weren't answered.
- **The integrand that divides by zero** (`integrate/zero_divisor.rs`) is the error "the
  integrand divides by zero", definite or not: a divisor (or the base of a negative power)
  that simplifies to 0, as written (the first 32) or in the simplified integrand.
  `integrate(x/0, x)` answered `0.5*x^2/0`. A property generator that builds integrals
  leaves these and the divergent ones out, since reading refuses them.
- **Bounds.** 8 failing conditions, F and each derivative up to 200 nodes, `lead` 40 deep,
  4 derivatives, 4 halvings, the intervals' `MAX_SERIES`.
- **Measured** on 600 planted F (terms tᵖ·lnᵏt·g(t), f = F′ on [0, 1]): 162 values, 280
  divergences, 158 can't tell, none wrong. The unanswered ones sampled were all "no
  antiderivative found" (a root times a logarithm), not the ends.
- **Cost.** A few points are read first (`broken`, k/8 of the way): the wrong sign, both
  signs, or no value shows at once that the condition holds nowhere like all over, and most
  refusals end there, before any interval over the range. Without that, random integrals
  that stay numeric took 12 times as long as before this step; with it, about 2 times over
  3000 random ones (release), no one more than about 50 ms slower. Reading halves also
  answers proper integrals that were numeric before (`integrate(1/sin(t)^2, t, 1, 2)`,
  `integrate(tan(t), t, -1, 1)`): about 2 in 100 of the exact answers.
- **Left.** A singularity strictly inside stays numeric, so `integrate(1/t, t, -1, 1)` still
  prints a number (6.7e-16) for an integral that doesn't exist; so do a bound with a letter
  (∫₀ˣ 1/t) and a divergent integral with no antiderivative found. ln(t)/√t has no
  antiderivative here (−4). e^u with u → −∞ isn't read, so ∫₀¹ e^(−1/t)/t² stays numeric.
  ∫₁^π 1/sin t is can't tell: csc t + cot t cancels to 0 at π and only its order would
  show that ln of it is −∞.
- **Infinite bounds** need a word for ∞ (the user's choice), then an `End` with no number:
  the same reading with x = 1/|t|, `inside` with a cut far out instead of near, and
  intervals with an infinite end (`enclose/inside.rs` has them for zeros only).

## Across a singularity or a jump, as built (2026-12-27)

∫₋₁¹ 1/t printed about 0; it is now "the integral diverges", ∫₋₁¹ 1/√|t| is 4, ∫₋₁² |t| is
5/2, ∫₀² floor(t) is 1 (`integrate/pieces.rs`).

- **First, the wrong answers.** floor, ceil and sign have the derivative `0 {…}`, which passed
  u-substitution's test for 0: `integrate(floor(t), t)` was `0.5*floor(t)^2/0`. A u is now
  skipped when u′ may be 0 on an interval (`substitution::vanishes_somewhere`: 0 under a
  guard, floor, ceil or cases in it, or 0 where each g of its |g| and sign g has one sign).
  F(b) − F(a) is never taken where f or F has a step or cases: by parts, F = t·ln(floor t)
  jumps with no condition that says so (it would give 3 ln 3 for ln 2).
- **The split.** Only when the whole interval can't tell. Candidate points: the zeros of what
  f's and F's conditions need (`ends::needs`), and where g is whole (floor, ceil) or 0
  (sign, |·|). Zeros: factors; polynomial factors of degree 1 and 2; `isolate` where t is
  written once (periodic families n = −40…40). On each piece every step and |g| is written
  as what it is there (proven by `ends::inside`), F is found, and F(b⁻) − F(a⁺) taken.
- **Completeness is not the finder's job.** Each piece is proven continuous between its ends
  by the same reading as a whole interval, so a missed point leaves "can't tell".
- **Divergence:** one infinite piece is enough, unless the integrand has no value in the
  middle of some piece (∫₋₁¹ ln t isn't an integral, so it isn't a divergent one).
- **Bounds.** 32 points, 100 nodes of integrand, 8 steps and |·| (90 nested floors took 3 s).
- **Also:** an end where F is continuous now gets F without f's guard put in: ∫₀¹ t/t was an
  error inside (0 ≠ 0 at the end), and is 1.
- **Left:** a pole at a root `isolate` and the factors don't give (1/(t⁵ + t − 1)), floor of
  what isn't inverted (floor(sin t)), cases, `max` and `min`, bounds with letters.

**Cost** (an integral is worked out on every keystroke). A piece's continuity proof costs far
more than its end limits, and a failing one most of all, so what's cheap goes first:

- with no floor or |·| and no F for f, nothing is listed (tan(x⁴): 0.5 s before); a first
  piece with no F ends it too;
- a condition or a floor or |·| with another letter, or an integral of t inside, ends it
  before anything (|s·t·u| under 21 roots inside three integrals: 6 s before, in debug);
- only an integrand of at most 100 nodes and 16 deep is split;
- a periodic family's members are sifted by interval in blocks of n, before any is tidied;
- a piece with no value anywhere stops the split;
- each piece's ends are read, and one with an infinite end is proven at once; the first that
  holds ends it, and an end that can't be read leaves the integral with nothing more proven;
- F's conditions that are f's own (cos t ≠ 0 for ln|cos t|) aren't solved or proven again;
- a ≠ 0 or > 0 whose expression is exactly 0 at a bound isn't tried there: no interval
  precision can prove it (this also speeds integrals improper at an end).

On 3000 random integrands (release), a divergence takes under 0.1 s, and an unanswered one
is within 20 ms of before the split but for 10, one of them 67 ms.

## Infinite bounds, as built (2026-12-27)

`integrate(f, t, a, b)` takes `inf` and `-inf` as bounds: ∫₁^∞ 1/t² = 1, ∫₀^∞ e^(−t²) =
√π/2, ∫₋∞^∞ 1/(1 + t²) = π; ∫₀^∞ cos t and ∫₁^∞ 1/t diverge. The word is `inf` and only
that (the user, 2026-12-27): `infinity` and `∞` aren't read.

- **The representation** is `Constant::Inf`, read only as a bound (`work_out`'s
  `bounded_integral`; anywhere else "inf is only a bound of integrate(f, t, a, b)").
  `lang::expr::infinite_bound` is the one test for it. It's never a number: `real_value`
  refuses, the intervals don't enclose it, Canon gives it no sign, d/dx of an integral puts
  no f(inf) in. `numeric/compile.rs` alone lowers it to ±f64::INFINITY, for the quadrature.
  Saved lines read back by their text; the display shows ∞.
- **Conditions out to ∞** (`ends/infinity.rs`, `inside`): a cut C (1, 8, 64, 1024 past the
  other end), the finite part as before, and beyond it each need written in u = 1/|t| and
  shown off 0 over [0, 1/C] by `zeros_inside`, with its sign at C.
- **F far out** (`ends/infinity.rs`, `limit`), x = |t|: c·e^(q(x))·xᵖ·lnᵏx·(ln ln x)ˡ, q a
  polynomial, or bounded by such a term and swinging (sin, cos of a polynomial). A swing that
  doesn't shrink is no limit, so the integral diverges. Logarithms cancel as at an end, the
  exponentials' qs too (∫₀^∞ 1/(eᵗ + 1) = ln 2). No limit for a sum of two swings.
- **erf** (`integrate/gaussian.rs`): c·e^(−at² + bt + d) has no elementary F, and a definite
  integral to ±∞ uses c·√π/(2√a)·erf(…) for it. Finite bounds and the indefinite integral are
  as they were.
- **Left:** a root sum's limit (∫₀^∞ 1/(1 + t⁴) stays the integral), infinitely many poles or
  jumps (floor, 1/sin t out to ∞), swings of different frequencies (sin t + cos 2t), a bound with a
  letter beside inf where f has a condition.


## Speed of the split, and no value on a part, as built (2026-12-27, round 33)

- **Where the time went** (3000 random definite integrals, release; before round 32 2.6 to
  3.6 s, after it 5.5 to 12 s on the same machine, now 4.3 to 7 s). No answer changed.
  - `holds_between` read a failing condition at all four precisions, and 128 and 256 bits
    never answered: most of its time. It now stops after 64 bits where no part of the
    expression moved between 32 and 64 (`enclose/settled.rs`): a condition that fails by the
    range's width fails at every precision, one that fails by rounding moves and goes on.
  - The split placed each candidate point by simplifying differences. Each point's interval
    is read once, and only overlapping ones are simplified; each piece's middle once.
  - A broken condition is now looked for beyond a finite end towards an infinite one, and at
    both sides of 0 on the whole line.
  - A periodic family with more members in the range than the split takes ends it before
    any is tidied; out to inf one cut is tried (up to a farther one holds no more often).
- **The nests** (sin(sin(…|t|…)), twice as slow as before round 32): it was the u′ = 0 check,
  which simplified u′ once more for every u tried. It is asked only of a u about to be used.
- **No value on a whole part.** A divisor whose interval is exactly 0 is proven to have no
  value (`enclose`, as 0 to a negative power is), and a split whose integrand has none on the
  middle half of a piece is `Cause::UndefinedOnAPart`, "the integrand has no value on a whole
  part of the range …", before any piece is read: 1/(cos 3t·floor t) over [−2, 2], ln t over
  [−1, 1]. It is "can't tell", as before, so the row stays.
- **Left:** a piece whose end is a root `isolate` gives but simplification can't see to be one
  (tan(atan 5) − 5) is read at all four precisions there (up to 0.25 s).

## Exponentials with sines, inverse powers, Dirichlet and Fresnel, as built (2026-12-27, round 33)

- e^u or b^u (b a positive number) times powers of sines and cosines: the powers written as
  single waves, each term `exp_wave`'s, which now takes b^u (a = ln b·u′):
  ∫ eˣ sin x cos x = eˣ(sin 2x − 2 cos 2x)/10, ∫ 2ˣ sin x. A base that is a letter or
  negative isn't.
- P(x)·θᵏ, θ the asin, acos, asinh or acosh of a linear w, k ≥ 2: in w,
  ∫ wᵐθᵏ = wᵐ⁺¹θᵏ/(m + 1) − k/(m + 1)·J(m + 1, k − 1), J(n, j) = ∫ θʲ g(θ)ⁿ dθ by one
  reduction formula for all four (`closed_forms`). k and the degree of P at most 12.
- **Dirichlet and Fresnel** (`integrate/classics.rs`), no elementary F: sin(at)/t, sin(at²),
  cos(at²), times constants and summed, from 0 to inf, from −inf to 0 or over the line
  (Gradshteyn & Ryzhik 3.721.1, 3.691.1). a is a number, not 0: a letter's sign isn't
  decided. Nothing but t ≠ 0 may be asked of t or of a letter.

## Split points that can't be, a constant with no value, more classics (2026-12-27, round 34)

- **Where 1.5 s went.** For |cos(atan t)| the split solved cos(atan t) = 0, which undoing
  gives as t = tan(π/2 + πn): 81 members, none a number, and no interval can say so, so each
  was read at all four precisions. Now, in this order:
  - a factor that one interval over two finite bounds keeps off 0 isn't solved for;
  - a family that n moves only by whole periods (`same_for_every`) is one point, and one at
    a pole of tan, sec, cot or csc (`at_a_pole`, exact: cos(π/2) is 0 to `simplify`) is none;
  - the intervals read tan(atan u), and sin(atan u)/cos(atan u), as u, which it is at every
    u. A root written tan(atan 5) − 5 costs no series (0.3 s to 20 ms).
  The same integrals take 4 to 10 ms. **Found, not changed:** `isolate` gives roots with no
  value or outside atan's range (tan(π/2 + πn) for cos(atan t) = 0), and `simplify` leaves
  tan(atan 5) as written.
- **A constant part with no real value** (ln(cos 4) + x) is the error "the integrand has no
  real value: ln(cos(4)) has none", definite or not, beside the division by 0
  (`zero_divisor.rs`, `enclose::has_no_value`): the largest constant parts, as written,
  proven `Fail::Undefined`. An undecided sign stays, and so do a piecewise's branches, what
  the intervals don't enclose (acosh, atanh) and a tangent at a pole.
- **More classics** (`classics.rs`, its header has the table and the references):
  sin²(at)/t², cos(at)/(t² + b²), t·sin(at)/(t² + b²), e^(−pt²)·cos(bt), their odd partners
  (0 over the whole line), e^(i(at² + bt + c)) over the line, and Γ(s)/p^s for
  t^(s−1)·e^(−pt), only where no F is found (t²·e^(−t) keeps its 2). A term is matched by
  its factors, and f may ask no more of t than they do: a cancelled ln t still refuses.
- **Two swings** (`ends/infinity.rs`, `one_wave`): F = S·(C + A sin u + B cos u + o(1)) with
  one u → ∞, S not shrinking and A or B not 0 has no limit. So ∫₀^∞ eᵗ sin t cos t and
  ∫₀^∞ (sin t + cos t) are proven to diverge. e^(−t) sin t cos t was already 1/5.

## By cases, as built (2026-12-28, round 35, agent I)

`integrate` of |u|, sign, min, max and cases (`integrate/cuts.rs` cuts the line,
`integrate/cases.rs` puts F together), tried only where the other methods find nothing.

- **The cuts** are the candidates `pieces.rs` finds for what decides, and for what it divides
  by or needs a value from. Completeness isn't the finder's job: each decider's sign is
  *proven* on every stretch (`ends::inside`; factor by factor for products and quotients;
  from a root and a one-signed derivative), so a missed cut leaves no answer. A cut that
  isn't 0 once simplified and isn't a pole ends it before any proof. At most 8 breakpoints,
  and the split's size limits (`MAX_SPLIT`, `MAX_SPLIT_DEPTH`).
- **Constants** from one-sided limits (`ends::limit`), none after a gap or an infinite limit.
- **Printed form** (the coordinator's answers): the integrand's own cases where one formula
  and constant serve each, else `x < b` left to right with the last as otherwise; poles are
  breakpoints; one letter bound puts the constant inside each case.
- **`steps`** starts with `split at x = 0, where abs(x) changes; each piece on its own` (the
  user), then each piece's steps.
- **Numbers print as the printer writes them:** `x - 0.5`, `-x^2/2 + x`.
- **Tests that need a numeric integral** can't write |t| as `max(t, -t)` any more; they use
  `sqrt(t^2)`.
- **I2:** the 1.3 s was in sifting periodic families: each block of n enclosed the asin
  again. Now a + b·n encloses a and b once, at 32 bits: 1.35 s to 0.29 s in release. Left:
  the failing proof on the first piece (110 ms), `isolate` (60 ms), the pieces' middles
  (50 ms) and each level's range check (40 ms).
- **I3:** `zero_divisor.rs` also refuses atanh, acosh, tan, sec, cot, csc outside their
  domains, and ln and sqrt of an argument that simplifies outside.
- **Left:** two letter bounds; a breakpoint `simplify` can't verify (ln 3 for eˣ − 3, as
  e^ln 3 stays); a domain edge inside the line (|ln x|); roots undoing doesn't give
  (x³ − x − 1; sin x − cos x, so min(sin x, cos x) even between number bounds).
