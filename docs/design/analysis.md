# Step 7: analysis tools

Status: built (2026-12-04; see the "as built" notes of 7a–7d) · Front: S · Touches: mathcore (lang/ for `Expr::Sum` and the piecewise braces, work_out.rs for `taylor`, cas/ for diff and Canon, numeric/ for compile, dual, wgsl and the roots), document (the `solve` command, help)
Dates: discussed and decided 2026-12-03
Checked by: none yet (nothing is built; when it is, its tests go in `mathcore/tests/` and `properties.rs`).

For next semester's analysis course: partial sums and products, Taylor polynomials,
piecewise functions and numeric roots. The four sub-steps are independent features; this
file holds their decisions and the order they're built in.

## Decisions (2026-12-03, the user's, in menus)

1. **Sum and product bounds may be the plot variable.** `sum(f, n, a, b)` and
   `product(f, n, a, b)`: a and b are any expressions, taken down to whole numbers
   (`floor`) at each point, so `y = sum(1/n^2, n, 1, x)` draws the partial sums as a
   staircase over x: convergence as a picture. A fixed maximum term count per evaluation
   (about 100,000; measured when built); past it the value is undefined and the plot says
   why. No infinite bounds (`sum(…, n, 1, inf)`): a partial sum to a tolerance gives a
   confident wrong number for a slowly converging or divergent series. (Offered: constant
   bounds only; infinite bounds too.)
2. **Taylor polynomials print in powers of (x − a).** `taylor(e^x, x, 1, 2)` →
   `e + e·(x − 1) + e/2·(x − 1)²`, the textbook form; exact coefficients where the CAS can
   make them; `expand(taylor(…))` gives powers of x. (Offered: collected in x.)
3. **Piecewise functions use Desmos's braces.** `{x < 0: -x, x}`,
   `{x < 0: -1, x > 0: 1, 0}`: pairs of a condition and a value, the first whose condition
   holds wins; an optional last value with no condition is "otherwise"; with none, the
   function is undefined where no condition holds. Braces already mean guards
   (`x {x ≠ 0}`); the two are told apart by position: braces after a whole expression are
   guards (as today), braces where a value starts are a piecewise. (Offered:
   `piecewise(c1, a1, …, else)`, the recommendation; `if(c, a, b)` nested.)
4. **Numeric roots look in the view unless told otherwise.** When `solve`'s exact methods
   (C4) give up, `solve(cos(x) = x, x)` searches the current view's x range and says so
   ("roots in −10 ≤ x ≤ 10, approximate"); `solve(…, x, -5, 5)` names the range. The range
   reaches mathcore as an explicit argument (mathcore is pure). (Offered: a range always
   required.)

## The design (to refine when building)

**7a. `sum` and `product`.** One `Expr` variant with a bound variable, like `Integrate`:
`Expr::Sum { kind: Sum | Product, f, var, lo, hi }` (an enum for the kind, not two
variants or a string). `var` is bound in `f` only, not in the bounds. Evaluated term by
term in `numeric/compile.rs`; its `node_cost` is the term cap times f's cost unless the
bounds are constants. `diff` goes inside (with respect to anything but `var`; a bound that
depends on the variable is a step function, so the derivative of the sum is the sum of
derivatives wherever it's defined, and the jumps are where `floor(b)` jumps). Canon treats
it as an atom. Dual numbers: termwise. The GPU refuses it at first (`numeric/wgsl.rs`, G1:
"written for the GPU or refused"). Symbolic closed forms (Σk = n(n+1)/2, geometric sums):
built, "Closed forms for sums, as built" below. Empty ranges: a sum of none is 0, a
product of none 1.

**7b. `taylor(f, x, a, n)`.** Worked out while parsing, like `hessdet`: no new `Expr`
variant. Σₖ f⁽ᵏ⁾(a)/k! · (x − a)ᵏ for k = 0..n, each derivative from `diff`, each
coefficient simplified, zero terms dropped. n is a whole number once definitions are
inlined (a slider works: the line is worked out again when it moves), 0 ≤ n ≤ a cap
(about 20; diff's growth decides, measured when built); a must not contain x. One
variable only; the multivariable Taylor polynomial waits for Step 9. Plotted beside f
like any function; the error f − taylor is an ordinary expression.

**7b as built (2026-12-04).** `mathcore/src/derivatives/taylor.rs` (top, rank 0 in `tests/layers.rs`:
it imports nothing above `cas/` and `numeric/`, so `work_out` may import it without an
exemption); `work_out.rs` only dispatches. Coefficient k is `diff` applied k times, put
at a (`substitute`), divided by k! and simplified; the sum is built as a tree, not
simplified, so it keeps powers of (x − a): `taylor(e^x, x, 1, 2)` is
`e + e*(x - 1) + e/2*(x - 1)^2`, and `expand` of it `e*x^2/2 + e/2`. A negative
coefficient subtracts, a coefficient of 1 is the bare power, a negative point adds. Cap
`MAX_TAYLOR_ORDER` = 20 (an `i64` holds 20!): `sin(sin(x))`, `exp(sin(x))` and `tan(x)`
take 0.04–0.25 s at order 20 in a debug build. Found: `diff`'s quotient rule squares
the denominator, so a rational function with an irreducible denominator
(`1/(1+x^2)`, `atan(x)`) reaches only order 7–8 before `diff`'s 20000-term limit ("the
derivative of order 8: too big"); fixing it is a change to the quotient rule in
`calculus.rs` (or a series-division path for rational f), not to taylor. Where f or a
derivative isn't a finite number at a, an error (`taylor(sqrt(x), x, 0, 1)`).

**7b, rational f (as built, round 5).** The series-division path, in `taylor.rs`, so `diff`
and the parity tests are untouched. Tried first: simplifying each derivative before the
next `diff`: no help (still "too big" at order 7–9, and slower), since the blow-up is in
one quotient rule step on a sum-of-terms numerator. Now: when `a` is an exact number and f
is p/q (`over_one_denominator`, then `Poly::of`, exact coefficients, degrees at most
`MAX_SERIES_DEGREE` = 200) with q(a) ≠ 0, shift both to a (Horner) and divide as power
series, cₖ = (pₖ − Σⱼ qⱼ cₖ₋ⱼ)/q₀, exact over `Rational` (k ≤ 20, so about 20·deg
operations, each size-bounded by `Rational`). If f isn't a fraction but f′ is (`atan(x)`,
`ln(1 + x)`), cₖ = f′'s series coefficient k−1 over k, and c₀ = f(a) the usual way (so
`atan(1)` stays as `atan(1)`). Anything else (a parameter in f, a point that's an
expression, a pole at a, too large) goes the derivative way as before: no input turned
from an answer into an error. Measured in a debug build: `taylor(1/(1+x^2), x, 0, 20)`
and `atan(x)` 1–2 ms (before: error at order 8 and 9 after 0.8–1 s); x/(1+x+x²),
(1+x²)⁻² the same. The output is the same shape as before (powers of (x − a), exact
coefficients, `0.5` for ½ standing alone).

**7b, fractions in terms (as built, round 9).** The Todos line "taylor shows `0.5x²` beside
`1/6 x³`" was not approximate coefficients: both paths give exact `Rational`s (checked for
`e^x`, `sin`, `cos`, `ln(1+x)`). An exact number prints as a decimal when it has a finite
one (½ → `0.5`, ¼ → `0.25`, ⅕ → `0.2`) and as `p/q` otherwise, so a factor `0.5*x^2` sat
beside `1/6*x^3`. Standing alone a constant term keeps the convention (`0.5 - (x - 1)/2 +
…`). `add_term` now writes an exact non-integer coefficient p/q in front of a power as
`p*power/q` (`power/q` for p = 1): `x^2/2 + x^3/6`, `(x - 1)^2/4`. Symbolic coefficients
(`e/2*(x - 1)^2`) are unchanged. Test: `exact_fractions_print_as_fractions_not_decimals`.
A negative symbolic coefficient printed `+ -sin(1)/2*(x - 1)^2`: cause, `split_sign` looked
only at the top node, but the sign of a quotient or product sits on its first factor
(`Div(Neg(sin(1)), 2)`). Fixed there (it now looks down the first factors); the printer is
right to keep `a + -b` (it prints what parses back to the same tree). Test:
`a_negative_symbolic_coefficient_subtracts`.

**7d. Piecewise.** A new `Expr` variant holding the pieces: `Vec<(Condition, Expr)>` and
an optional otherwise (the conditions are the guards' `Condition`, comparisons and sets
already parsed and compiled). Compiled as a chain of selects (NaN where nothing holds);
on the GPU WGSL's `select`. `diff` and dual numbers piece by piece, the conditions kept:
at a boundary the derivative is the one-sided derivative of whichever piece holds there,
so a corner like `{x < 0: -x, x}` at 0 gives 1 where the true answer is "none"; written
down as a known limit (D1 gives none at `abs`'s kink). Canon treats it as an atom.
Curves already break at jumps. Antiderivatives of piecewise functions: later.

**7c. Numeric roots.** Inside C4's `solve`, after the exact methods (C4 decision 1): sample
f − g over the range, bisect each sign change, and refine by Newton (derivatives from dual
numbers); a touching root (even multiplicity) shows as a near-zero minimum of |f − g|,
refined too. Results are marked approximate and say the range. Intersections of two
curves are `solve(f = g, x)`. Dots on the plot: later. Interval arithmetic's guarantee
("no root in here", `ideas.md`, U7): later.

**7c as built (2026-12-04).** `solve(cos(x) = x, x, -5, 5)` prints
`roots in -5 ≤ x ≤ 5, approximate: x ≈ 0.7390851332` (ten significant digits; `no roots
found in 1 ≤ x ≤ 3, approximate` when the search sees none). The root finder is
`numeric/find_roots.rs` (rank 3 in `tests/layers.rs`; `find_roots(&Compiled, lo, hi)`),
the fallback is wired in the top-level `solve_call.rs` (`solve_in(text, defs, view)`;
`solve_with` is `solve_in` with no view), so `cas/` never uses `numeric/`. It samples
4001 points; bisects each sign change (60 halvings) and polishes by Newton on
`eval_jvp`'s slope while it stays in the bracket; drops a "root" whose value did not come
down (poles of 1/x or tan, jumps of floor); finds a touching root as a local minimum of |f|
with no sign change beside it, by bisecting f′ (dual numbers) and keeping the point when |f|
there is under 1e-10 of the samples' size; a dip that crosses zero between two samples
gives two simple roots. At most 50 roots (`MAX_ROOTS`), the answer then says so.
`Answer::Numeric(NumericRoots)`. Chosen: the exact answer comes first and the range is
then ignored (`solve(x^2 = 2, x, 0, 5)` is still `x = -sqrt(2) or x = sqrt(2)`); the
fallback is taken when `cas::solve::gave_up` (a "can't solve exactly yet" or
approximate-number refusal) or when exact solving left a factor unsolved
(`x^5 - x - 1`: then every real root in the range is searched, the exact ones included);
a bound that is not a number (`solve(f = g, x, y, z)`) is a system as before; with no
range at all (`solve_with`, no view) the refusal stands. The document passes
`ViewState::x_range()`: the fixed x range (`range x …`), else the default −10 ≤ x ≤ 10,
so a panned or auto-fitted camera in the app is not seen (it would need the app to put
its camera's x range into the call). Known limits: a root needs a sample either side, so
two roots closer than the grid step with no dip between show as none, and a near-touching
f = x² + 1e-12 is not told from a root only by its size.

## Order and collisions

7b first: it changes no `Expr` and stands alone. Then 7a and 7d: both add an `Expr`
variant, so one after the other (ROADMAP, "Collisions": one front at a time changes
`Expr`), as one agent's session. 7c last, after C4e: it builds inside `solve`.

## 7a as built (2026-12-04)

`Expr::Sum { kind: SumKind::{Sum, Product}, f, var, lo, hi }` (`lang/analysis.rs` holds `SumKind`,
`sum_call`, the shape Canon keeps; `lang/func.rs` is `Func`/`Func2`/`Constant`, split out of
expr.rs for O8b). Differences from the design and what was found:

- **Evaluation** (`numeric/compile.rs`, `Node::Sum`): bounds floored; count = ⌊hi⌋ − ⌊lo⌋ + 1.
  `MAX_SUM_TERMS` = 100 000, measured in a debug build: ~4 ms for `sin(n)/n`, ~11 ms with
  `gamma`. Past it, a NaN bound, or a bound past 2^53, the value is NaN. Constant bounds past
  the cap are refused at compile time with the reason (`sum(…) from 1 to 200000 has 200000
  terms; the most is 100000`). With variable bounds the plot just has no value there: **the
  plot doesn't yet say why** (that message is the document's, reading.rs).
- **Cost**: `node_cost` counts the cap when a bound moves, the real count when both are
  constants. A sum inside another's body multiplies (refused past `MAX_COST`); inside a
  bound it adds.
- **Derivatives**: `diff` goes inside the sum (bounds' own derivatives dropped: steps); a
  product gives ∏f · Σ f′/f, which is undefined where a term is 0 (a known limit; dual
  numbers, which run the terms themselves, have no such hole). Dual numbers need no code: the
  evaluator is generic. The GPU refuses with "particles can't use sum".
- **Canon** treats a sum as an atom, children canonical, and does not note what its terms
  need (as `rootsum`); a sum with a written condition inside has no canonical form (left as
  typed).
- **Depth**: a sum, product or piecewise function counts as 3 levels in `depth` (it nests a
  third as deep): its frames on compile's and simplify's paths are ~2× a call's, and the
  deepest `hessdet` at half the stack needs it (stress.rs, `shapes`).
- `substitute_all` shares one helper for a bound variable (`substitute_bound`) between
  integrals and sums.

## Closed forms for sums, as built (2026-12-24)

`cas/sums.rs` (new file, rank: folder-only, `cas/` may use `exact/` and `lang/`): `closed_form(f,
var, lo, hi) -> Verdict<Expr>`, a linear combination of a body free of the index
(`b - a + 1` times it), Σ varᵖ for a whole p up to `MAX_POWER` = 10 (Faulhaber's formula,
from the Bernoulli numbers' defining recurrence Σⱼ C(m+1, j) Bⱼ = 0, built with `Integer`
and `Rational` only), and Σ rᵛᵃʳ for r free of the index (geometric; r = 1 is a separate
case when r is a literal number, else the formula's own `/(r - 1)` carries the
restriction). `MAX_POWER` = 10: an analysis course's sums (k, k², k³, k⁴) are far below
it, and a higher one is Gosper's algorithm's job, not a bigger table. `MAX_TERMS` = 32
bounds the body's additive terms. Telescoping, hypergeometric terms and Gosper's algorithm
are out of scope; a term `split_term` doesn't recognize (a function of the index, two
factors that both use it, a rational function of it, a non-whole or too-high power) is
`CantTell::outside_scope`, never `None` (decision 4: not finding one here doesn't prove
there isn't one).

**Where it's applied**: `cas::sums::rewrite`, called from `cas/simplify.rs`'s `simplified`,
before canonicalizing. It rewrites a `sum(f, var, lo, hi)` only where `lo` or `hi` has a
free variable (can't be counted); one with whole-number bounds is untouched, so today's
counted answer (`numeric/compile.rs`) never churns. `rewrite` walks the whole tree
(`with_children`/`children`, as `decided_pieces` does for pieces), with a quick `has_sum`
refusal first so simplifying something with no sum in it costs nothing extra.
`SumKind::Product` is left alone everywhere (out of scope). `rewrite`'s own output is the
unsimplified formula (`n*(n+1)/2`-shaped); what a line shows is that put through the rest
of `simplified`'s pipeline, which may expand or factor it further (whichever has fewer
nodes, C2 decision 6) — `sum(k, k, 1, n)`'s formula shows as `floor(n)^2/2 + floor(n)/2`, not a product.

**Found**: a pre-existing test, `a_sum_is_an_atom_for_the_canonical_form`
(`tests/analysis.rs`), asserted the old behavior directly (`sum(n, n, 1, x) + sum(n, n, 1,
x)` stayed `2*sum(n, n, 1, x)`); it's now two tests, one showing the new closed form and one showing a sum with no closed form found is still an atom, same as
before. This is the change the task set out to make, not a regression.

**The empty range and the floors** (found in the combined tree, before the merge). The
formula is the telescoping identity F(hi) − F(lo − 1), which is the counted sum only for
whole bounds with hi ≥ lo − 1. Below that it's the signed identity (`sum(k, k, 1, n)` gave 3
at n = −3), so every closed form is a piecewise, 0 where hi < lo. Between whole numbers it
was a smooth curve through the staircase (4.375 at n = 2.5, where decision 1's floored bounds
count 3), so the formula is in `floor(n)`: `{n < 1: 0, floor(n)^2/2 + floor(n)/2}`. The
condition keeps a plain n where the lower bound is a whole number (⌊n⌋ < 1 is n < 1). Canon
folds `floor` and `ceil` of a whole number for this. A symbolic r carries no explicit
`{r ≠ 1}`: at r = 1 the closed form has no value (its division by r − 1 shows it), where
counting has one.

**Nested sums are bounded.** A formula writes its bounds several times, so sums nested in
each other's bounds (`sum(1, k, 1, sum(1, k, 1, …))`) multiplied at every level and used
25 GB in the stress tests. A sum of more than `MAX_NODES` = 200 nodes (body and bounds) keeps
its `Sum`, and a rewritten tree deeper than `MAX_DEPTH` is dropped
(`closed_forms_of_nested_sums_are_bounded`).

**Not done**: telescoping, hypergeometric terms, Gosper's algorithm (the obvious next
step, for sums a whole-number power and a geometric term can't cover: harmonic sums,
1/(k(k+1)), binomial coefficients); `work_out.rs` doesn't gain a named operation for this
(the call site is `simplify.rs` alone, reversible if a named operation turns out to be
wanted); `SumKind::Product`'s own closed forms (Γ-function style) are untouched.

## 7d as built (2026-12-04)

`Expr::Piecewise { pieces: Vec<(Condition, Expr)>, otherwise: Option<Box<Expr>> }`.

- **Grammar**: `primary` sees `{` where a value starts and reads `cond: value, …, otherwise`
  (`Tok::Colon`); braces after a whole value stay guards, and a colon there is refused with a
  message saying so. At most 64 pieces. The reader counts a piecewise function as 3 levels.
- A piece's value keeps its own conditions: `lift_guards` doesn't take them to the top
  (`{x < 0: 1/x {x ≠ 0}, 0}` has a value at 0).
- **Compile**: a chain of `passes` checks, first wins, NaN when none and no otherwise; WGSL
  is nested `select`s (every value computed), checked by naga (app/tests/wgsl.rs).
- **Derivatives**: piece by piece, conditions kept, also when no piece depends on the
  variable. **Known limit**: at a boundary the one-sided derivative of the piece that holds
  there comes out (`{x < 0: -x, x}` at 0 gives 1, where there is none), as `abs`'s kink does.
- Canon: an atom, as for sums.
- **Splitting a line**: `split_restrictions` doesn't take a brace group with a colon directly
  in it for restrictions (`y = {x < 0: -x, x} {x > -2}`), and `split_tuple` (ODE and parametric
  tuples) doesn't split at commas inside braces. A line that is a piecewise function alone
  works; the document's own reading of lines with `{` (reading.rs) was not checked.

## Numeric integrals that know their error, as built (2026-12-27)

The user's decisions: `show` prints only the digits the numeric integral supports, marked
`≈`; an integral that doesn't settle is "can't tell", never a number; plots keep the fixed
64-node rule, so sliders stay fast. Before this, `show` printed ten digits of the fixed rule
whether or not they were right: ∫₀¹⁰⁰⁰ e^(−t²) came out 0.8630713199 (it is 0.8862269255),
∫₀⁵⁰ sin(t²) 3.182271338 (0.6190601187), ∫₋₁² |t| 2.500392582 (2.5).

**The estimate is not a proof.** It is `Verdict::approximate` (`Rigour::Estimated`). No rule
that samples can see a feature narrower than the gaps between its samples when something
smooth lies under it.

- **The rule** (`numeric/adaptive.rs`): Gauss–Kronrod 7/15 on pieces halved where the error
  is. Chosen over adaptive Simpson (low order), Lobatto (samples the ends, where integrable
  singularities are) and tanh-sinh (poor at interior jumps and kinks).
  A piece's error is the largest of: 50·|K15 − G7|; 100 × its whole variation where the
  highest polynomial degrees over the samples don't die out (|K15 − G7| alone is small by
  accident for some kinks); the gap at an end × how far f there is from the polynomial
  (a jump between an end and the first node is otherwise invisible); and rounding.
- **Bounds.** At most 4000 pieces to an integral and 30 million node evaluations to a value.
  First pieces: equal parts, 0, and every scale near 0, more of them for an integral that is
  neither inside another nor around one.
- **Settled** means an error of at most 1e-4 of the value, or 1e-10 of ∫|f| (a value that
  cancels to 0). Else "can't tell": no value near a point, doesn't settle near a point, too
  much work, or 0 at every point sampled.
- **The whole expression** (`numeric/bounded.rs`): a third value type for `compile.rs`'s
  evaluator, a value with a bound on its error (first-order for arithmetic; a function is
  evaluated at both ends of its argument's error), over ℝ or ℂ. So rounding and
  cancellation count, inside an integrand too, and so does an integral in a product, an
  argument, a bound or another integral. A condition or a floor nearer its limit than the
  error makes the value "can't tell".
- **Overflow.** A number too large to hold, from parts known to within an error, is certainly
  huge and not a pole (a sum or product has none; a function is finite beside its pole), and
  what is divided by it is 0 to within 1/MAX. So `t^3/(e^t - 1)` integrates to `inf`
  (π⁴/15). A value that isn't finite where the rule samples is still "no finite value".
- **What is printed** (document's `actions/math.rs`): the most digits, at most ten, that both
  ends of value ± error round to; `≈ 0` where not one is shared, the value is within its
  error of 0 and the error is at most 1e-9. A value with no numeric integral prints as before
  (a definite integral that `show` gets from an antiderivative is one of those).
- **Infinite bounds**, in both rules, by a change of variable. Adaptive: an infinite end
  starts 1 past the finite one (past ±1 on the whole line), with t = a + (1 − x)/x there, so
  that infinity is at x = 0 and a singularity at the finite end is met in t itself: floating
  point is finest at 0 in both. Fixed rule (64 nodes): the same map over half lines, and
  t = x/(1 − x²) over ℝ (about 1e-8 for a Gaussian). Only an infinity written as one counts
  (a constant or an input, under + − ×): 1/0 and ln(0) stay poles.
- **Tests**: `mathcore/tests/numeric_integrals.rs`, `numeric/adaptive.rs`'s own,
  `document/tests/numeric_integrals.rs` (with the property: every printed digit of an
  integral with a known value is right), two cases in `mathcore/tests/stress.rs`.

Found on the way, not fixed here (the CAS): `show integrate(floor(t), t, 0, 10.5)` prints
`inf`, and `integrate(sign(t - 0.50001), t, -1, 2)` prints `nan`: the antiderivative has a /0.

### Slow tails, as built (2026-12-27, round 33)

An integral to ±inf that the rule can't settle, whose integrand goes on oscillating
(`sin(t)/(t + sqrt(t))`, `cos(t)/ln(t + 2)`), is summed between its zeros
(`numeric/alternating.rs`): the lobes make an alternating series, and two neighbouring m-fold
averages of its partial sums bracket its sum when the m-th and (m+1)-th differences of the
lobes' sizes keep their signs (Euler's transformation). Only for a real integrand, an
integral inside no other, and only after the rule has failed. 20 lobes are looked at, of 32
to 256. A constant's rule can use up its work before it fails, so a tail then gets half a
constant's work of its own, once in a value.

**Proven first (2026-12-28, round 35).** The sum is given only when the integral is proven to
converge (`cas/integrate/ends/fades.rs`; the user: can't tell unless proven), by Dirichlet's
test: f = g·sin φ or g·cos φ, and beyond some point φ′ keeps one sign, φ has no finite limit
and h = g/φ′ is monotone and tends to 0; a sum of such terms converges when each does (a
term not of the shape is tried multiplied out). f must also have a value everywhere from
where the sum starts (`inside`), or a pole far out would be summed over. The limits are
`infinity.rs`'s. The sign of h′ is read by `inside`'s reading beyond a cut, factor by factor
(a whole that goes to 0, −1/t², can't be shown off 0 there; its factors can) and with its
own denominators asked for, or by h′'s leading term s·(c + o(1)), c decided and not 0.
Only on the failure path: an integral the rule settles costs what it did.

- **Still seen, not proven:** that the lobes alternate and that their differences keep the
  signs (−1)ʲ, checked on the last 20. The error is an estimate.
- **The expression** is found by compiling each integral inside no other and matching the
  node (`bounded.rs`; `Measured` keeps the expressions for the searches). The index of a sum
  around the integral is put in at its value. An integrand that names anything else isn't
  proven: a constant known only to within an error. (The searches refuse to differentiate an
  integral whose integrand has their variable, before and after.)
- **"Can't tell" now, had a value before**, all convergent: two waves in one term
  (sin t·cos t/t, sin t·sin 2t/(t + 1)), a power of a wave (sin³t/t), a g that isn't a
  monotone function (sin t/(t + sin(2t)/2 + 1)), steps and two-argument functions
  (`floor`, `max(t, 1)`), a wave that isn't sin or cos (J₀, J₁(t)/t), and what
  `infinity.rs` can't read (tanh, Γ's relatives, a power sin 1).
- **A value now, none before:** sin t/ln ln(t + 9), sin t² from 1, cos t³ (the lobes of the
  last two narrow, which the old look at |f| far out refused).
- **Seen and left:** sin t² from 0 to inf comes out of the adaptive rule as −1e15 ± 6e16
  (so no digits), before and after.

**Refused** ("can't tell"): lobes that don't fall (`max(sin(t), -sin(t))/(1 + t)` has one
sign), a level that isn't 0 (`sin(t)*(1 + 1/t)`), widening lobes (`sin(pi*ln(t))/t`), and a
g that swings although it tends to 0 (`sin(t)/(sqrt(t) + sin(t))`, which diverges).
Tests: `mathcore/tests/slow_tails.rs`.

### A constant defined by an integral

- **The value** of `a = integrate(…)` (real or complex, definitions/set.rs) is the adaptive
  rule's. "Can't tell" is the definition's error, in the integral's own words, and nothing is
  stored; nor is a value whose error is over a twentieth of it.
- **The display column** shows `≈` and the digits the error supports, at most six, for any
  row whose value has a numeric integral in it, or says why it can't tell.
- **Work.** A constant and a row's column get 1 million node evaluations, not `show`'s 30
  million: a slider inside the integral works it out on every drag tick. Measured, release,
  `k` over 60 values: about 1 ms when it settles easily, up to 46 ms when it can't. So an
  integral near that limit can be a number to `show` and "too much work" as a constant.
- **What is still claimed** is in "Constants' errors", below.

#### Constants' errors, as built (2026-12-27, round 33)

A constant's error is kept and carried to what is printed. `Number` and `Expr` didn't change.

- **Kept** (`definitions/uncertain.rs`): the definitions remember, by name, the value and error
  of each constant, coordinate and matrix entry that has one: from a numeric integral, or from
  another such constant (`b = 2*a`; a complex one's error is one distance for both parts).
  A body that arithmetic alone settles (`a - a`, `0*a`) is exact again. One whose error leaves
  nothing (`1000000*a - 2768765`, `floor(100000*a)`) is "can't tell", as an integral is.
- **The held reading.** From the first such constant on, the definitions are kept a second time
  with those names left as names (`Definitions::holding`): a function's body, a point's and a
  matrix's are read with them. What is printed is read there and evaluated with the errors
  (`Definitions::estimate`); plots and exact work read the values as before. So no operation
  was told about errors: `show 2*a`, `f(2)`, `det(A)`, `P + Q`, `sum(n*a, n, 1, 3)` all go
  through the one `Bounded` evaluator.
- **Printed**: `show` (ten digits) and the display column (six) mark `≈` and keep the digits
  the error supports, on each numeric part of a point, vector or matrix in `show`. The column
  puts one `≈` before the whole point, vector or matrix (`Worked::Rounded`), so an exact part
  beside a numeric one stands after it too.
- **Coordinates and entries** with a numeric integral are the adaptive rule's, stored as
  numbers (plots and drags use them), and one that can't tell is the definition's error, naming
  the part. Before, it was the fixed rule's value, and one that didn't settle was dropped.
- **Independent errors.** Two uses of one constant are bounded separately (first order, no
  correlation): `b - 2*a` with `b = 2*a` is "can't tell", not 0, when a's error is large.
- **Work.** A file with no such constant does nothing new. With one, each later function is
  read twice; a constant made from others adds no integration. A slider, release, 60 values: 0.4 to
  2.5 ms where the integrals settle, at most 27 ms where one is refused or is a slow tail
  (40 ms for two slow tails in a chain); 46 ms was the worst before.
- **Still claimed** (all digits printed): the cursor's values, and what the exact methods
  answer with a constant's value in it (`solve(x = a, x)`; `solve`, `eigen` and `rank` treat
  it as any approximate number). Formulas and numeric searches are below.

### Numeric searches that know their error, as built (round 34)

A function with a numeric integral or an uncertain constant in it is searched as any other,
with the fixed rule and the constants' values; each point the search saw is then worked out
again by the adaptive rule with the errors (`numeric/measured.rs`). A function with neither
is never brought there, so its answers and its speed are what they were. Plots, sliders and
flows keep the fixed rule.

- **A formula with letters left** (`definitions/set/formula.rs`): each constant is moved up
  and down by its error and the formula simplified again; a number that moves keeps the
  digits that supports (`show a*x`: `≈ approx(4.236531157)*x`). Where that changes the
  formula's shape (a sign not known, a coefficient 1 to within the error) each constant is
  rounded where it stands instead.
- **A root** (`solve_call.rs`) is listed when f's sign is shown to change within an error of
  it, f's value and error both the adaptive rule's: the digits both ends of that range share.
  The reach starts at 2·(|f| + error)/|slope| (the fixed rule's slope, which only aims) and
  is widened; the signs decide, so no bound on f′ is needed. A double root has no sign change
  and is "can't tell". "All" and "none" need the proof to hold with each constant moved too;
  with an integral in the equation there is no proof, as before.
- **A point of a system** (critical points, constrained extrema, equilibria): Newton steps on
  the measured values, then each coordinate is off by at most |J⁻¹|·(|F| + error), twice
  over. "Can't tell" where J can't be told from singular or F doesn't come down to its error.
  A variable that only its own equation holds, already 0 there (z in y² + z⁴), keeps the
  search's value. A kind (min, saddle, stable) is said only if turning every entry of the
  Hessian or Jacobian up and down by its error leaves it; eigenvalues keep the digits that
  hold over the same turns. Where Q = 0 on a constraint, the neighbours' f must differ by
  more than their errors.
- **The search is still the fixed rule's.** Where that is wrong it can miss a point, which is
  why such a list is "found", never "all"; a point it invents fails the sign or residual test
  and is said as "can't tell". `solve(integrate(sin(t^2), t, 0, x) = 1/2, x, 0, 20)` listed
  27 roots, 22 of them not there; now 5 and "can't tell".
- **Curves of critical points or extrema** are said without f's values along them.

## P(k)·r^k and telescoping sums, as built (2026-12-28, round 35 C5)

`cas/sums/rational.rs`. P(k)·r^k: (r − 1)qⱼ = pⱼ + Σ_{i>j} C(i, j)(−1)^(i−j) qᵢ, and the sum
is Q(N)·r^(N+1) − Q(L−1)·r^L; r = 1 is Faulhaber's formula, r = 0 stays a sum. Telescoping:
the terms of no other shape together, over one denominator; the residues of each class of
roots must add to 0, roots at most 32 apart, the lower bound an exact number past every root
of every denominator as written.

**Found, left.** `simplify` cancels inside a sum it keeps (older than this round):
`sum((k - 1)/((k - 1)*k*(k + 1)), k, 1, n)` stays a sum, printed `sum(1/(k*(k + 1)), …)`, and
that text, read back, has the closed form. The hole at k = 1 is lost in the first step.
