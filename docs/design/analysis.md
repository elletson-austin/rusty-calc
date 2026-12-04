# Step 7: analysis tools

Status: decided; nothing built · Front: S · Touches: mathcore (lang/ for `Expr::Sum` and the piecewise braces, work_out.rs for `taylor`, cas/ for diff and Canon, numeric/ for compile, dual, wgsl and the roots), document (the `solve` command, help)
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
"written for the GPU or refused"). Symbolic closed forms (Σk = n(n+1)/2, geometric sums)
are later, a CAS step of their own. Empty ranges: a sum of none is 0, a product of none 1.

**7b. `taylor(f, x, a, n)`.** Worked out while parsing, like `hessdet`: no new `Expr`
variant. Σₖ f⁽ᵏ⁾(a)/k! · (x − a)ᵏ for k = 0..n, each derivative from `diff`, each
coefficient simplified, zero terms dropped. n is a whole number once definitions are
inlined (a slider works: the line is worked out again when it moves), 0 ≤ n ≤ a cap
(about 20; diff's growth decides, measured when built); a must not contain x. One
variable only; the multivariable Taylor polynomial waits for Step 9. Plotted beside f
like any function; the error f − taylor is an ordinary expression.

**7b as built (2026-12-04).** `mathcore/src/taylor.rs` (top, rank 0 in `tests/layers.rs`:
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
the fallback is wired in the top-level `solve.rs` (`solve_in(text, defs, view)`;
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
