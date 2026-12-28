# Todos

The feature checklist (moved here from the Python version, which is frozen). One task per
session. What's next is ROADMAP.md's **"Start here"**; each feature's design is in
`docs/design/`. The Python version's DESIGN.md still explains the vision and principles.

## Architecture (in order; details in docs/design/)
- [x] Port to Rust (P0–P6), with parity tests against the Python version
- [x] Step 2: Save and open as command scripts (`.calc` files)
- [x] Step 3: Frame plan and cameras as data (fixes 2D→3D zoom carry-over)
- [x] Step 4: Definitions, sliders, parametric curves
- [x] **Revision R: operations vs plotting.** Operations (gradient, tangent plane, …) apply to
      a function and give a typed result (a function, vector field, point or number); plotting
      shows a result by its type (a function as a graph or contours, a vector field as
      arrows). Functions are defined once. In stages:
  - [x] R1: one function, many plots (the editor: R1a, E1–E4)
  - [x] R2: named points (9c: a point's `dot` is dragged, its definition rewritten)
  - [x] R3: typed results, full O3 (decided 2026-12-10, docs/design/r3-typed-results.md)
    - [x] R3d5, R3f parametric surfaces, R3h type captions + `types on|off` (round 19)
    - [x] R3g shaped inputs: `R(θ) : ℝ → ℝ^(2×2)` (evaluated, not drawn), `f(A) = det(A)`
          typed ℝ^(n×n) → ℝ by the call, named `S(u, v)` surfaces (round 20)
- [x] Step 5: ODE systems in mathcore; Lorenz is a preset (2026-11-25/26, odes.md)
- [x] O7–O8, the code review of 2026-12-02 (docs/design/organization.md, "O7 and O8"; the
      list, with O7d and O7e still open questions, in ROADMAP.md, front O): ratchet tests (CLAUDE.md's length, file length,
      `_ =>` count, ranks at the top of mathcore), retiring the Python parity tests. Done
      2026-12-03: `#[must_use]` (O8e), nested work limits as a stress test (O8g), line
      budgets on CLAUDE.md and "Start here" (O8a); 2026-12-04: no import cycles (O7b),
      the parity tests became regression tests (O8i)

- [x] (round 29: audited, every numeric list says "found", or "all" where it's proven) The three kinds of answer (CLAUDE.md rule, `cas/decisions.md` decision 4, 2026-12-06):
      bring the found-but-not-proven-complete messages in line. Seen so far: numeric
      `solve` prints "roots in a ≤ x ≤ b, approximate: …" (`mathcore/src/solve.rs`), and
      numeric critical points print "critical points in …:" (`document/src/critical_points.rs`);
      both should say "found" (constrained extrema and the "none found" cases already do).
      Then audit every message that states an answer.
- [x] (round 23, O9a: `Verdict`'s `Reason`; `verdict.md`) Every "can't tell" names its reason (decision 4's four: undecidable, unknown, too
      costly, outside the scope). Start with Risch's `Undecided` (`cas/risch/convert.rs`);
      a first reading: `Trig`, `Root`, `InverseWithRoot`, `Function`, `Letter`, `Relation`,
      `Cancellation`, `Residues` are outside the scope; `TooBig` too costly; `Constant`
      outside the scope or unknown (π alone is decidable, π with e is open); `Approximate`
      outside the scope (an f64 can't be zero-tested). None is undecidable today. Then
      `integrate`'s "undecided because", `solve`'s unsolved parts, kept guards.

## Multivariable calculus (this semester)
- [x] Contour / level curves of a surface: `contour z = x^2 + y^2`
- [x] Contours at a set interval (`every 5`), settable per contour in the plot list
- [x] Parametric curves with `t`: `(cos(t), sin(t), t/4)`
- [x] Contours: label each level with its value (2D); say when the 50-line cap kicks in
- [x] 3D camera frames what's plotted: a clipping box (`range` in 3D), contours picked inside it
- [x] Restrict one plot to a region, Desmos-style (`plot {x^2 + y^2 <= 1}{y >= 0}`): its
  piece, the region's outline, and ∫ / ∫∫ over it under the line
- [x] Gradient vector field: arrows of ∇f on a grid (`gradient z = f`, `normed` for all one length)
- [x] The second derivative test: `hessdet` (D's level curves, D = 0 bold; `hessdet(f, x, y)`)
- [x] Critical points of a surface, classified by the second derivative test: a
      `critical points` subplot and `critical(f)` (round 6, docs/design/critical-points.md)
- [x] Exact critical points: isolation by factor pairs, then resultants, Sturm; families
      in n sampled, not proved (round 14, critical-points.md)
- [x] Lagrange multipliers, numeric: `extrema(f, g = c)`, an `extrema on g = c` subplot
      (round 14, constrained-extrema.md)
- [x] Lagrange multipliers exact (through the resultant solver); the critical points
      subplot drawing exact points (round 15)
- [x] (round 25, E) `critical(f)` and `solve` search the live camera's x/y range (3D
      searches the box); a numeric answer says "found in …" (the user's call, 2026-12-23)
- [x] Vector fields `F(x, y, z) = (x, y, z)`: values (`show F(1, 2, 3)`), `F(…).x`, and
      `arrows [normed] [density n]` in 2D and 3D (Step 9a, `docs/design/vectors.md`)
- [x] Field operations: div, curl, grad/`nabla f`, norm/|F|, dot, cross (Step 9b,
      round 6, docs/design/field-operations.md)
- [x] (round 25, L) `show curl(F)` (show of a vector operation); `d(u, v) = div(F)` renaming F's
      variables inside a scalar formula (by position, like `G(a, b, c) = curl(F)`)
- [ ] `show 2*curl(G)`: vector arithmetic on fields (field-operations.md, "Later")
- [x] `plot f` / `contour f` for a defined f(x, y)
- [x] Tangent plane to a surface at a point: `tangent z = f at (a, b)`, and `tangent(f, a[, b])`
- [x] Tangent line to a curve: `tangent y = x^2 at 1`
- [x] Drag a tangent's point (along the surface in 3D, along the curve in 2D)
- [x] Points: `(1, 2, 3)`, `(a, b)`; drag them (2D, and level in 3D with the wheel for height)
- [x] Axis labels (x, y, z) and tick numbers in the 3D view (on the edges facing the camera)
- [x] Color surfaces by height: `plot colormap` (a viridis-like ramp over the box's height)

## Next semester
- [x] ODE systems in prime notation (`x' = y, y' = -x`), RK4 with Euler/RK2 on request;
      solution curves (`from (1, 0)`), slope fields and arrows (`slopes`, `arrows [normed]`)
      (Step 5a–5c, docs/design/odes.md); second-order phase planes (`… phase`, 5d)
- [x] Particles and the Lorenz demo drawn (5e, 2026-11-25/26)
- [ ] Linear algebra: vectors, matrices as transformations of the grid (ROADMAP Step 9)
  - [x] 9c points and vectors as values: `P = (2, 1)`, `vector(2, 1)`, `ihat`, arithmetic
        keeping the tag, `dot`/`arrow [from Q]` lines (round 9, vectors-matrices.md)
  - [x] 9d matrices: `[[1, 2], [3, 4]]`, `A*B`, `A*v`, `det`, `inverse`, `transpose`,
        `rref`, `rank`, `A[i, j]` (round 10)
  - [x] 9e the moved grid and `morph s` (`t` is a variable name); 9f `eigen(A)` (round 11)
  - [x] The display column wraps long answers at top-level +, −, =, commas (round 12)
  - [x] `A^n` and `A^-n` (round 11)
  - [x] `A/0`, `v/0`, `P/0` are a "division by zero" error (round 12)
  - [x] (round 25, L: `cas/rational.rs`) Symbolic `A*inverse(A)` is the identity
        (`x/(x - 1) - 1/(x - 1)` is `1 {x - 1 ≠ 0}`)
  - [x] A single multivariable fraction cancels: `(x^2 - y^2)/(x - y)` (found done, round 35)
  - [ ] Nested fractions `1/(1 + 1/x)`
  - [x] (round 25, L) `plot P + v` for a named shaped value (it already worked); the
        arrow's legend label `arrow v from P`
  - [x] (round 35: `cas/field_matrix.rs`) A generic `Matrix<K>` (determinant, inverse, row reduction, rank written once):
        `Matrix<Rational>` for exact answers (`rref`), `Matrix<f64>` for numeric ones,
        `Matrix<ModP>` for the modular methods; D2's Jacobian builds on it
- [x] Sequences and series: partial sums, convergence (ROADMAP Step 7a)

## Math core (docs/design/special-functions.md, complex.md; ROADMAP Step 7)
- [x] gamma, lgamma, digamma, polygamma
- [x] `x!`
- [x] The trig family: asec acsc acot, sech csch coth, asech acsch acoth
- [x] erf/erfc, beta
- [x] Bessel J (`besselJ(n, x)`, whole n)
- [x] `sum(f, n, a, b)` and `product`: partial sums, convergence (7a, docs/design/analysis.md)
- [x] `taylor(f, x, a, n)`: Taylor polynomials beside the function (7b)
- [x] `solve`: numeric roots and intersections (7c): `solve(cos(x) = x, x[, lo, hi])`
- [x] Piecewise functions, Desmos's braces `{x < 0: -x, x}` (7d)
- [x] `taylor` of rational functions to order 20 (and of f with f′ rational: atan,
      ln(1 + x)) by exact power-series division (round 6)
- [x] A sum past 100,000 terms says why it has no value (round 18: constant bounds already
      did; a plot with a sum whose bounds move is refused, and now says that's why)
- [x] (round 35: `dots` under a solve row) Numeric roots as dots on the plot (the camera's x range into `solve`: done, round 25)
- [x] Closed forms for sums (Σkᵖ, geometric; round 28, `cas/sums.rs`)
- [x] (round 35) Antiderivatives of piecewise functions; sums P(k)·rᵏ and telescoping fractions
- [ ] More closed forms for sums: repeated roots (1/k²), Gosper
- [x] Bug (found 2026-12-05 by round 13's coverage tests; fixed in round 15, C4i): `solve(a*x + y = 1,
      2*a*x + 2*y = 3, x, y)` says "solutions only where a = 0", but it has none for any a
      (row 2 − 2·row 1 is 0 = 1). C4g's fraction-free elimination multiplies by the pivot a,
      so the leftover row is `a`, not 1; the case a = 0 needs its own elimination.
      `x + y = a, 2x + 2y = 3` (leftover `3 - 2a`) is right.
- [x] C4j (round 17): one equation's cases nest (`a*x = b`: `for a = 0: (no solutions;
      for b = 0: every x)`), guards in several parameters (`a*d - b*c ≠ 0`) are cases, a
      leftover equation among the parameters is its own case; drawn nested in the app
- [x] C4k (round 18): systems' cases nest (`x + y = a, x + y = b` → `no solutions; for
      a = b: x = b - y; y free`), drawn nested in the app; a root whose guard is decided
      false is dropped (`solve((b*c/d*d - b*c)*x = e, x)` no longer gives `x = e/0 {0 ≠ 0}`)
- [x] `solve(0*x = e, x)`: a false alarm (`e` is Euler's number); `0*x = b` gives `no
      solutions; for b = 0: every x` (round 19, tested)
      (`solve_plain`; found in round 18)
- [x] `solve(x^3 = 2)` lists its two non-real roots, r·(−1 ± √3·i)/2 (round 17); k ≥ 4
      keeps the "not listed" note
- [ ] `solve`: list the non-real roots of other powers (cos(2π/k) forms), if wanted
- [x] The four slowest 20k properties: the user kept the hard inputs (quartic surfaces,
      degree 5–6 rational functions) with fewer cases (round 18; 2154 s → 1820 s)
- [x] Why those four took minutes: no slow inputs; PROPTEST_CASES overrode their divisors.
      Now `proptest_divided!` (uses proptest's hidden `proptest_helper!`: an upgrade may
      break it); 1508 s to 199 s (round 19, organization.md)
- [x] Legend: a solution's entry has no space before "from" (`y' = x - yfrom(0,3)`; round 18)
- [x] Legend: a solution's value at the cursor shows "–" where the curve is drawn
      (`y' = x - y from (0, 3)` at x = 1; seen in round 18's screenshot)
- [x] A tangent row's display column shows the graph's formula with the guards, not the
      plane (`tangent z = (x^2+y^2)/8 at (2, 4)`; seen in round 17's screenshots)
- [ ] Exact Lagrange: the degenerate second-order case says "test fails" (the numeric
      search compares neighbours) (more than two variables: done, round 24, a command)
- [x] (round 25, E) 3-variable `critical(f)` / `extrema(f, g = c)` as editor rows: answer in the display
      column like `solve(` rows, dots in the 3D box (the user's choice, 2026-12-23)
- [x] (round 26: words break after `,` `;` `:` and before "or"; a cell holds 48 lines) Long answers in the display column shrink and are clipped at its right edge
      (`solve` roots, "found in …" headers, a center's can't tell): wrap them (E recommends)
- [x] (round 26; `critical/curves.rs`, `Item::Unanswered`) `solve(floor(x) = 2, x)` lists sample points along the step: say the roots form an
      interval (as extrema forming a curve do); curves of critical points (no constraint)
      are still listed as points; `integrate` refusals are still ⚠ errors (`MathError`s)
- [ ] Left by round 26's D: curves of critical points of x, y, z read "none found" (done,
      round 27: a curve, and a surface, both answered — a 2D surface and a wholly flat 3D
      spot share the "fill a region" wording, since the search samples directions and can't
      always tell them apart: one wording stays, the user's call, 2026-12-24);
      `(x-y)^3` (all-zero Hessian, a line along neither axis) likely not detected; a
      definition whose integral has no answer is still "uses g, which has an error" to
      its users (change the wording?); plot rows of an unanswered integral are errors
- [ ] Equilibria's point labels in the 2D view overlap when points are close
      (screenshot `editor_long_solve_wraps`: "linear center: can't tell" over "saddle")
- [x] (round 28) Integrals of cbrt are written as fractional powers and lose x < 0 (the table and
      `one_base`; older than round 26, found by F reading, not fixed); answers like
      `sqrt(3)*(2/3 - x)^(1/2)` carry an awkward constant
- [ ] Round 26 choices to confirm (the user): odd sinh/cosh powers are integrated as a
      polynomial in sinh or cosh, not by I2 decision 2's reductions (which give
      `(sinh cosh² + 2 sinh)/3`); nested fractions unfold only when not bigger and in
      expressions of at most 60 nodes (`MAX_UNNEST_NODES`: a towers stress case went
      3.9 → 87 s); `1/(1+1/x)` keeps `{x ≠ 0}` only (the result's own denominator states
      `x + 1 ≠ 0`)
- [x] (round 28: two reasons) Found by round 27's refusals file: `cas/stationary.rs`'s `no_common_root`
      has the defect its sibling `holds_at` was already fixed for in "4.4 as built" — one
      message, "a root of both: a curve of solutions, or undecided", covers both a *proven*
      shared root (`OutsideScope`, right) and a zero test nothing settled (which should get
      `CantTell::cannot_decide_zero`'s finer reason). `holds_at`'s own comment says "Two
      different failures, so two different reasons". Reached by `x' = sin(x),
      y' = sin(x) - sin(1)`; the wording is held in `tests/refusals/`.
- [x] (round 29: `eigen` returns a `Verdict`) Found by round 27: `matrix/eigen.rs:111` turns a `CantTell` into a bare
      `MathError` (`Verdict::CantTell(why) => Err(MathError::new(why.detail))`), so the
      `Reason` is discarded and the result is indistinguishable from bad user input
      (`eigen([[approx(0.5), 1], [0, 1]])`). An instance of verdict-structure.md §5.1,
      "reasons die at the boundaries"; `eigen` has no `Verdict` in its signature to put it back.
- [x] Found by round 27: parsing deeply nested text costs superlinearly — one
      `ln(1 + ln(1 + … 1))` 46 deep takes ~1.5 s to parse (27 ms at 10), and a search that
      parses at every depth on the way up sums to ~20 s. Shown not to be `MAX_SERIES`'s
      doing (same with it back at 6). Not the parser, as this line first said: the integrator,
      called while the line is worked out (fixed: it divided by a scale of 1), and
      `simplify`, quadratic in the depth (fixed 2026-12-25: 2 to 57 times faster at 40 levels,
      c1-canon.md "Nests, as built"; guards' copies are what's left, and would take `Rc`).
- [x] Found 2026-12-25 (`canon_ignores_grouping` at 20 000 cases), in `main` since round 28:
      `Canon` depended on grouping for powers of one positive base. Fixed the same day: one
      form (c1-canon.md, "Powers of one base, as built"), and u-substitution reads it
      (c3-integration.md, "u isn't written there"). `(e^x)^2` is `e^(2*x)`, `1/e^x` is
      `e^(-x)`.
- [x] (round 29; `(x^3)^(3/2)` still stays) Found 2026-12-25: `simplify(sqrt(x^3))` is `x*sqrt(x)`,
      but `(x^3)^(1/2)` stays, unless something else in the expression has work for the
      identities: `has_work`'s `scan` asks about the power under a root only for `sqrt` and
      `cbrt` calls, not for `u^(1/2)`. Also a root beside an identity (c5-trig-identities.md,
      "Only what's in the sum itself counts").
- [x] Round 29 (2026-12-25): the cubic formula (C4m), polynomials in one function (C4n), trig
      substitution, numeric roots proven complete in a range (V1)
- [x] Round 30 (2026-12-25): V1 at a domain's edge; what C4n left; integrals of rational
      functions of sin and cos and a second course's classics; `eigen` of cubics; decimals
      in the exact point lists
- [x] Round 31 (2026-12-25): iterated maps and the Mandelbrot picture; complex constants and
      their sliders; critical points and equilibria in the plane proven complete; integrals
      improper at an end
- [x] (round 30) Left by round 29, `solve`: `4^x - 6*2^x + 8 = 0` (4^x as (2^x)²),
      `cos(2x) = sin(x)`, `sin(x) + cos(x) = 1`, a polynomial in tan or ln
- [x] (round 32) A range given to an equation solved exactly was ignored (`solve(x^3 - 3*x + 1 = 0, x, 0, 1)`
      listed all three, as quadratics did)
- [x] (round 32) Left by round 30, `solve`: bases like 2 and 3 (`2^x + 3^x = 5`);
      `ln(x) + ln(x + 1) = 0`; `abs(x) = x^2`
- [x] (round 33) Left by round 30, `solve`: a product with a parameter as a factor (`a*x*ln(x)`)
- [x] (round 34) Left by round 30, `solve`: `ln(x^2) = 2` gives `sqrt(e^2)`, not e
      (`simplify` keeps `sqrt(e^2)`, `sqrt(pi^2)`, `(e^2)^(1/3)`)
- [x] (round 32, the user's calls, 2026-12-27) Two questions of round 30's S: `tan(x)*(x^2 + 1) = 0`
      keeps ±i, without the guard that always holds; `a^x = 0` is "no real solutions" with `{a ≠ 0}`
- [x] (round 33) Left by round 32, `solve`: a range with a family not linear in n (`sin(x^2) = 0` over 0..5);
      `x^3 = c` with a complex c; `(-2)^x = 0`
- [x] (round 34) Left by round 32, `solve`: `(-2)^x = 1`; `a*(-2)^x = 0`; `x^3 = a*i` in letters
- [x] (round 35) Left by round 32, `solve`: an answer that joins an interval and single roots
      (`(abs(x) + abs(x - 1) - 1)*(x - 3) = 0`): `everything` must become a list of intervals beside
      the roots, and the sign split take more than one |u| (c4-solving.md, round 34)
- [x] (round 35) Left by round 34, `solve`: `(-1)^x = 1` (every other whole number); `cos(atan(x)) = 0` lists a
      family under conditions no n meets; a factor with a letter and a range says "unknown variable"
      (`solve(x^x = a, x, 0, 5)`); `isolate.rs` split
- [ ] Left by round 34: a degenerate critical point or equilibrium the errors can't separate is
      "can't tell"; `Precision::ln` works out ln 2 on every call; `display.rs` (781), `reading.rs`
      (791), `actions.rs` (792), `integrate.rs` (786) and `bounded.rs` (795) need a split before they grow
- [ ] Left by round 35, `solve`: a·u/√(u² + c) = t (`x/sqrt(x^2 + 1) = 1/2`, `sqrt(1 - x^2)/x = 1`), which
      is also why `sin(atan(x))*abs(x)/(2*x) = 1` lost its "no real solutions"; `sin(atan(x)) = 1/2` lists a family under
      conditions that leave one n: list its members; `abs(x)/x = 1` is `every x {x ≠ 0}{x ≥ 0}`, not
      `x > 0`; `(-1)^x*(x - 1/2) = 0` lists x = 0.5 under a condition that never holds; `max` and `min`
- [ ] Left by round 35, `solve`: a cube root's two roots in ℂ can print longer than before:
      `(1 - x)^3 = -24` has `x = 1 - (i*3^(5/6) + 3^(1/3))`
- [ ] Left by round 35, critical points: the minima of `x^3 + x^4 - x^2 + y^2` (x = (-3 ± sqrt(41))/8) are
      minima by an estimate; one of them was decided exactly in round 34
- [ ] Left by round 35, `dots`: a family with more than 64 roots over the sampled window, or
      infinitely many, draws none of them (`sin(x^2) = 0` at the default view)
- [x] (round 34) Left by round 33, `solve`: a search that goes on past a domain's edge takes 2 to 3 times as long
      (`x*ln(x) = cbrt(2x - 2)` over 0..5: 219 to 600 ms, and still "found"); `AFTER_EDGE_WORK` bounds it
- [x] (round 30) Left by round 29, `eigen`: a 3×3 whose cubic doesn't factor is "not solved exactly"
- [x] (round 35: double angle) Left by round 30, `eigen`: the vectors of a cubic's root are long (powers of its
      cosine could be reduced)
- [ ] Left by round 30, `eigen`: a cubic with letters stays unsolved
- [x] (2026-12-25, the user's call: yes; c4-solving.md, "Decimals beside long roots") Left by
      round 29, long exact roots: should a cubic's root show an ≈ beside it?
- [x] (round 30) Left by the decimals: the long coordinates of exact critical points, extrema and
      equilibria (`(2*cos(8*pi/9), 0)`) have none; a root with a condition has none either
- [x] (round 30) Left by round 29, V1: a domain's edge inside the range (`sqrt(x) = cos(x)` over −10..10)
- [x] (round 33, `certify/edge.rs`) V1: a root on the edge itself (`sqrt(x) = x*cos(x)` at 0), `x*ln(x)`
- [ ] V1, still "can't tell": isolated values (`x^x = 1/4` at −2), flat edges (`x^(3/2) = x*sin(x)`:
      needs sin x ≤ x), a |u| corner with slopes of two signs, irrational edges, a jump that changes the sign; two
      proven roots closer than ten digits print the same
- [ ] Left by round 29, integrals: letters under a root beyond ±x² + a²
- [x] (round 31) Integrals improper at an end (∫₀¹ 1/√(1 − t²)): exact, or proven to diverge
- [x] (round 32) A singularity strictly inside the interval wasn't seen:
      `integrate(1/t, t, -1, 1)` printed about 0 and it diverges
- [x] (round 32, `numeric/adaptive.rs`) A numeric integral is one fixed
      64-point rule and printed ten digits whether or not that was enough: ∫₀^1000 e^(−t²) printed
      0.8630713199 (it is 0.8862269255), ∫₀^50 sin(t²) 3.182271338 (0.6190601), ∫₋₁² |t|
      2.500392582 (2.5)
- [x] (round 32) `integrate(floor(t), t)` answered `0.5*floor(t)^2/0`, and from 0 to 2 inf (it is
      1); ceil and sign too: the substitution u = floor(t) divided by u′ = 0
- [x] (round 32) Integrals to infinity: `inf`, only as a bound (the user's word, 2026-12-27)
- [x] (round 33) Left by round 32, exact integrals: the split's cost and the nests around |t|;
      `1/(cos(3t)*floor(t))` over 0 says it has no value on a whole part
- [x] (round 35) Left by round 32, exact integrals: `max`, `min` and cases; one bound with a letter
- [ ] Left by round 32, exact integrals, still numeric: a pole `isolate` can't place, floor of what isn't
      inverted, letters in both bounds, root sums at infinity
- [x] (round 34) Left by round 33, exact integrals: `abs(cos(atan(x)))` and `abs(x)*2x*tan(atan(x))` from 1 to 3
      take about 2 s in release (as in round 32; not looked into); a split piece ending at a root
      simplify can't see (`tan(atan(5)) - 5`) up to 0.25 s; a constant with no real value
      (`ln(cos(4)) + x`) is integrated as if it had one; `e^t*sin(t)*cos(t)` to inf is
      unanswered; classics not built: `sin(t)^2/t^2`, `cos(a*t)/(t^2 + b^2)`,
      `e^(-t^2)*cos(b*t)`, `t^(s-1)*e^(-t)`, Fresnel with a linear term
- [x] (round 35; the first takes 0.29 s now) Left by round 34, exact integrals:
      `floor((sin(x) - atan(pi))*abs(exp(pi)))` over 0..1 takes 1.3 s (20 pieces, each proven); `atanh(3)`, `tan(pi/2)` and `ln(sin(1)^2 + cos(1)^2 - 1)` as constant
      parts aren't seen to have no value
- [x] (round 33) Left by round 32, numeric integrals: slow oscillating tails (∫₀^∞ sin(t)/(t + √t));
      constants, points' coordinates and matrix entries keep their integral's error
- [x] (round 34) Left by round 32, numeric integrals: numeric `solve`, critical points and equilibria
      used the fixed 64-point rule; a formula with a letter left (`show a*x`) printed all of a's digits
- [ ] Left by round 34, numeric integrals: the cursor's values and plotted points' labels use the fixed
      rule; an exact root in an uncertain constant prints all its digits (`solve(x = a, x)`);
      `a*x ≈ approx(4.236531157)*x` marks the same thing twice; a root or a coefficient known to
      fewer digits than its units prints 120, not 1.2e+02 (listed points: done, round 35);
      `critical(x^2 + y^2 + 44000*a)` with a rough `a` goes the exact way and prints all its digits
- [ ] Left by round 35, exact integrals by cases: `abs(ln(x))` (a domain's edge on the line),
      `abs(e^x - 3)` (`simplify` keeps `e^ln(3)`'s difference), `abs(x^3 - x - 1)`,
      `min(sin(x), cos(x))` between numbers, `abs(a*x - 1)`
- [ ] Left by round 35, slow tails that converge but aren't proven to: powers and products of waves
      (`sin(t)^3/t`: write them as single waves), `besselJ(0, t)`, `sin(t)*tanh(t)/t`, `sin(t)/max(t, 1)`
- [x] (round 35: only when proven) Left by round 33, numeric integrals: a slow tail's lobes are seen to alternate and shrink on finitely many and assumed
      to go on (`sin(t)*(1e-9 + 1/t)` diverges and would get a value)
- [x] (round 33: gives `approx(0)`) Possible bug (round 32's 20k run; also on f4cba37, so older):
      `canon_reads_back_as_itself` fails on `1/(2726402525682093/10000000000)^approx(1e300)`
- [x] (round 33: the driver fuses multiply-adds; compared within f32's own bound now)
      Fails on this machine's GPU (RX 9070 XT, Windows; also on f4cba37): `pictures.rs`,
      `a_julia_sets_counts_are_f64s`, 2 pixels whose counts up to 20 differ from f64's
- [ ] Left by round 31, complex numbers: `re`, `im`, `arg`, `conj` as functions? (`solve(x^2 = c)`
      with a complex c: done, round 32)
- [ ] Left by round 31, V2: when the proof can't finish, a pan that leaves the window has a
      frame of about 150 ms in a debug build (23 ms in release)
- [ ] Not measured: a very long rate with 1,000,000 particles could stall a weak GPU (flows
      have no bound on their work, as a map's picture has)
- [x] (round 33) Left by round 30, integrals: `e^x*sin(x)*cos(x)`, `e^x*sin(x)^2`, `2^x*sin(x)`,
      `x*asin(x)^2`; a definite one can print `tan(pi/4)` (∫₀^(π/2) 1/(2 + cos x))
- [x] (round 31) Possible bug (found by round 30's I, older): `integrate(x/0, x)` answers `0.5*x^2/0`, and
      `1/(1 + sqrt(x/0))` an answer divided by 0 too; it should be a `MathError`
- [x] Refusals are typed (`Cause`, round 30; verdict-structure.md, "4.2 as built")
- [ ] Left by `Cause` (round 30), words that may say too much: "a curve of solutions" for a factor
      of both equations (x² + y² is one point; `x' = 0*x, y' = 1` has none); "numeric roots are
      for later" (a range in the call is searched now); limits inside a `MathError` filed as out of
      scope; Risch's "past the bounds" where logs cancel (`1/(x^5 - x - 1 + ln(x^2) - 2*ln(x))`)
- [x] (round 33: counted) Found by round 30: `wildcard_arms.rs` counts `_ =>` only, and 13 arms in 10 files are
      `_other =>`, which hides a new variant just as well: count those too?
- [x] (2026-12-25; equilibria.md, "the exact answer is kept with its plot") Found by round 29:
      critical points and equilibria were worked out again each time a 2D pan or zoom left the
      sampled window (not every frame, as this line first said), once per line drawing them, and
      on every key: up to 610 ms each time, now about 1 ms.
- [x] (round 35) Left by round 34, Canon: `tan(atan(u))` stays (it is u)
- [x] (round 35) Left by round 33, Canon: two bases sharing a radical (3 and 12) can give two forms;
      exact trig at π/12
- [ ] Left by round 35, Canon: `sqrt(sqrt(24))` and `24^(1/4)` are two forms; `6^x*sqrt(6)/sqrt(2)` and `6^x*sqrt(3)` are two forms of one number;
      `simplify` cancels inside a sum it keeps and loses the hole (`sum((k - 1)/((k - 1)*k*(k + 1)), k,
      1, n)` has no value at k = 1); `sin(2*atan(x))`, `asin(sin(x))`; `cos(x)^3/(1 - sin(x))`
- [ ] Left by round 35, V2: a positive multiple of a condition's side (`ln(2*x - 4) - x^2/2 + y^2`);
      equilibria take no signs from their rates' domains
- [ ] Left by round 33, Canon: `cbrt(x)` and `x^(1/3)` stay apart (they differ below 0)
- [x] (round 33) Found by round 29: `x^(1/2)` and `sqrt(x)` are different atoms (`x^(1/2) - sqrt(x)` stays);
      `x' = 1 - y/e^x, y' = y - e^x` lost its "a curve of solutions" reason (round 30 did
      `in_box`: a family's members are found from the box)
- [x] (round 29) Found by round 27: two refusal strings in `equilibria.rs` ("not two or three
      equations", "too many equilibria to list") look unreachable — `new` already guarantees
      two or three, and the point cap is enforced upstream before the list can only shrink.
      Inert, not false. Make them `unreachable!()` with a comment (the user's call, 2026-12-24).
- [x] (round 26: unsettled Newton runs were kept; `a_triple_critical_point_is_one_point`) Possible bug (round 25, T's 20k run, not looked into): `critical_points_are_in_the_range_with_a_small_gradient`
      failed once: z = x³ + 2y³ + x²y + 2xy² + 2x² + y² + x − y, range −5.85..1.19, a saddle at
      (−1.00309, 0.00309) with gradient 2.8e-5 > the bound ~9.5e-6; maybe a double critical
      point where Newton is slow. Seed `cc a0fd0a1bdfeed8e1991ee2a3b48b69cc739a90ba72494da7b2794fe0d5cbdeeb`
      (not kept in properties.proptest-regressions)
- [x] (round 26: the property leaves out ill-conditioned components) Possible bug (round 25's 20k run; also fails on 29f509d, so older; not looked into):
      `compiled_div_and_curl_agree_with_duals` with F = (0, sin(exp((−5x)²)), 0) at
      x ≈ 1.0991: the two curls are 6.13e14 and 5.75e14 (cos of e³⁰ ≈ 1e13 is ill-conditioned;
      the property may need to skip such inputs). Seed `09ea050a…` dropped from the regressions file
- [x] (round 26: `trig_integrals.rs`, `one_base.rs`) Integrals of hyperbolic powers (sinhᵐcoshⁿ): since round 25's cosh² − sinh² = 1,
      `∫(1 + sinh²x)·cosh x` is cosh³x and comes out in exponentials (was sinh³/3 + sinh);
      Y recommends extending `trig_integrals.rs`. Also `√((2x+1)ⁿ)·polynomial`
- [ ] `cargo mutants` over render after round 25's O8j tests, for real kill counts (M's estimate
      70–80% of ~510); left: typeset, `regions.rs`, `readout.rs`, `curves.rs`, `extrema.rs`, app widgets
- [ ] Found by round 13's coverage tests, not wrong answers (2026-12-05; all but the last
      solved by round 29, checked): not integrated:
      `e^x*x^2*e^(-x)` ("past the Risch algorithm's bounds", it's x³/3), (`1/(2x+1)^(1/2)`:
      done, round 26), `sqrt(1-x^2)`, `x*sec(x)^2`. `acot(x) = 5` keeps a false
      guard `{0 < 5 < pi}` undecided; `x^-3 = 8` keeps undecided `≠ 0` guards on its ℂ roots;
      `eigen` of [[0,0,2],[1,0,0],[0,1,0]] (and `solve(x^3 = 2)`) lists only the real root,
      no note of the ℂ pair; `Matrix::new` accepts an unsimplified `1/0` entry.
- [x] (round 18: already fixed, `an_exact_root_of_a_perfect_power_is_reduced`) Possible bug (found 2026-12-05 in round 10's review, also on main 413760b, not
      looked into): `solve(a*x^4 - a = 0, x)` is `x = -1^0.25 or x = 1^0.25 {a ≠ 0}` and
      `a*x^4 - 16*a = 0` gives `16^0.25`: C4d's isolation leaves c^(1/4) unreduced (Canon
      makes 16^(1/4) = 2 elsewhere?); `x^4 - 1 = 0` without a parameter is right.
- [x] (round 18: already fixed, adbeab1) Possible bug (found 2026-12-04 in round 5's 20k proptests, also on main f807271, not
      looked into): `canon_reads_back_as_itself` fails on `sec(pi*s) {s in Z}`: Canon
      makes it `(-1)^s` (C4c) and prints it without the `{s in Z}` guard, so reading it back
      differs. Seed `063786dbc…` dropped from properties.proptest-regressions.
- [x] (round 18: cancellation, ~10¹¹ terms; the allowance counts the terms' size) Possible bug (found 2026-12-03, not looked into): risch_checks'
      `derivatives_with_exps_in_towers_are_never_proved_to_have_none` failed once on
      `(1 + ln(e^(x^2) + 1))·(x + ln(e^(x^2) + 1)^2)/(ln(e^(x^2) + 1) + e^(x^2))`: values
      ~10¹¹ near x = −2.94, 1.5·10⁻⁸ apart against a 10⁻⁹ allowance (likely the tolerance,
      not the math; the seed wasn't kept)
- [x] (round 31) Iterated maps as rows, `z -> z^2 + c {|z| <= 2}` over `c = grid(…)`: orbits,
      Mandelbrot, Julia, the `mandelbrot` preset (docs/design/maps.md, Z1–Z5)
- [x] (round 32) A button that writes the view's ranges into a grid's corners (zoom); the
      bifurcation diagram, `from 0.5 steps 1000 skip 500`
- [x] (round 33) A slider under a full diagram (400,800 dots) cost 53 ms a tick, now 10
- [ ] Left by the maps: Newton's fractals; zooming past f32; diagram rules in braces run one at a time
- [x] (round 31) Complex numbers, opt-in: `i`, complex `show`, complex constants with two
      sliders (real part and imaginary part). Real plots unchanged.
- [x] (round 32) Domain coloring of a value over a grid (complex.md, 8d)
- [x] (round 33) Modulus surfaces in 3D (complex.md, 8e)
- [x] (round 34) Left by 8e: a key for the hues, the value at the cursor in 3D
- [x] (round 35) A value at the cursor on a surface `z = f(x, y)` in 3D (left by round 34; the user's call)
- [ ] Complex evaluation, maybe generic, depending on Step 8's design (complex.md): `Complex<f64>` as another
      evaluator `Scalar`, and exact ℚ(i) as a `Field` for `Poly<K>` (C4b's ℂ roots, trig
      through e^(ix))

## Polish
- [x] 2D hover readout: cursor coordinates, curve values (with a dot), f(x, y) of surfaces/contours
- [x] Save/load a scene to a file
- [x] Undo and redo
- [x] `remove`, "already plotted" and contour updates match plots by meaning, not exact text
- [x] Hide/show toggle per plot (click the row's color dot; `hide`, `unhide`)
- [x] The display column: each row typeset beside it, written form then result
      (docs/design/display.md; round 8), and the legend's formulas typeset
- [x] `|F|` on a vector field shown as ‖F⃗‖ in the display column (since round 8)
- [x] `taylor` prints `x^2/2` beside `x^3/6` (round 9; the coefficients were exact)
- [x] (already fixed, 4ca9bb1) `taylor`: a negative symbolic coefficient prints `+ -sin(1)/2*(x - 1)^2`
- [x] The `typeset` crate: display tree, Syntax/Expr → Math, layout (round 7)
- [x] A bundled math font (STIX Two Math), so ℝ, ∇, ⚠, ‖, î show; JetBrains Mono for rows
- [x] Syntax coloring in the rows; a parse error's span underlined
- [x] Readable messages under rows (body-size text, an icon, long ones expand)
- [x] Symbols by name: `nabla`, Greek names, `vec(p)`, `ihat`/`jhat`/`khat` (display marks)
- [x] Greek names read as one name even undefined (`theta` is θ, not t·h·e·t·a; colored as one); `xi` stays x·i (2026-12-05)
- [ ] Defining `gamma`/`beta` as constants (typed Unicode Greek names done, round 15)
- [x] `ihat`/`jhat`/`khat` as values (9c, round 9)
- [x] 2D grid as grey graph paper (0.2 / 1 / 5 and axes); legend panel with values at the
      cursor, replacing the hover readout and curve names (view-2d.md)
- [x] Legend formulas typeset in the mono font (view-2d.md decision 3; round 8)
- [x] view-2d.md's open items: curve width 2.5 pt, axis numbers with a halo, filled
      contour bands with a colorbar, focus on hover (round 14)
- [x] The #151617 background; focus for parametric curves (round 15)
- [x] Focus for ODE solutions and contours (round 18; a contour's one level line under the cursor)
- [x] 2D contours are level lines again: the filled bands and colorbar removed (the user, 2026-12-11)
- [x] Crossings across orientations; parametric curves'
      crossings with other curves
- [x] Greek letters typed as characters (round 15): `θ = 2`, `sin(θ)` read as `theta`
- [x] 2D equal scales by default, so circles are round; `range stretch` turns it off (round 15)

## Homemade CAS (docs/design/cas/; whenever it's fun)
- [x] Canonical forms: flatten, order and collect terms (so `x + 1` and `1 + x` match), exact
      rational coefficients, guards that keep cancelled holes ("for x ≠ 0"); `simplify` and
      plot matching use them (C1)
- [x] Polynomials: expand, factor the easy cases, square-free factoring, partial fractions
      (C2: `expand`, `factor`, `apart`)
- [x] Guards with no variables decided exactly, never in floats (O2: `sin(pi)/sin(pi)` keeps
      its hole)
- [x] Solving linear and quadratic equations symbolically; linear systems (C4). C4a done:
      `solve(x^2 = 2, x)`, polynomials over ℝ; C4b done: `i`, exact a + b·i, ℂ roots
      listed; C4c done: `{n in Z}` guards, (−1)ⁿ and sin(πn) = 0 in Canon; C4d done:
      one occurrence of x undone step by step (inverses, ln/exp, roots, trig families in
      n ∈ ℤ); C4e done: linear systems, `solve(x + y = 3, x - y = 1, x, y)`; C4f done:
      symbolic coefficients, `solve(a*x = b, x)` → `x = b/a {a ≠ 0}` (round 8)
- [x] `solve`: parameters in linear systems (C4g, round 9: `cas/fraction_free.rs`,
      Bareiss over Canon; guards: the determinant's factors ≠ 0)
- [x] (C4k, round 18) `solve`: a parameter in a system's denominator (cleared with `{a ≠ 0}`); a leftover
      `0 = c(a)` row as an equality guard `{a = 1}` (an error today)
- [x] `solve`: degree 3 and up with parameters (C4h, round 10: `a*x^3 + x = 0`,
      `a*x^3 - a*x = 0`; the rest listed unsolved)
- [x] (round 26, C4l: `cas/mfactor.rs`; factors of degree ≥ 3 in x not yet) `solve`: roots in x that depend on parameters in a cubic (`(x - b)*(x^3 + …)`:
      multivariate factoring)
- [x] Exact integers past ~15 digits print as floats: fixed by I3a, checked in round 6
      (numbers.md)
- [x] Exact whole numbers print in full (`2^100` is `1267650600228229401496703205376`, `20!`
      too), round ones as `1e20` (the user's call, 2026-12-25; numbers.md)
- [x] Trig identities (sin² + cos² = 1) by polynomial reduction (C5)
- [x] Guards decided by intervals with rational ends (sin(1) ≠ 0, π − 3 > 0): round 20,
      `exact/interval.rs` and `cas/enclose.rs` (a type of its own in the CAS, not the
      evaluator's `Scalar`; c3-integration.md)
- [ ] Guaranteed bounds for plots by intervals (the evaluator's side of the item above)
- [x] Big integers: exact numbers up to 2^32768 (I3a, cas/i3-risch.md)
- [x] Arithmetic modulo a prime as a field: `ModP` (exact/modp.rs), so the modular
      solver is Gauss–Jordan over `ModP` and the modular gcd is `Poly<ModP>::monic_gcd`,
      each written once (I3b)

## Integration (front I, docs/design/cas/c3-integration.md)
- [x] Antiderivatives: `integrate(f, x)`, `integrate(f)` (the table, u-substitution, by
      parts, partial fractions; ln|x|, no + C), checked by differentiating in the tests
- [x] Exact definite integrals where f and the answer are defined everywhere
      (`integrate(x^2, x, 0, 1)` is `1/3`), numeric otherwise
- [x] Trig powers (I2, docs/design/cas/i2-trig-powers.md): sinᵐcosⁿ, tanᵐsecⁿ, cotᵐcscⁿ by
      reduction formulas for every power, odd ones too; product-to-sum for different
      angles (sin 2x·cos 3x); each rule cites Stewart by section
- [x] The six trig functions at multiples of π/2 exactly (sin(π) = 0, tan(π/2) left undefined),
      so ∫₀^π sin²x prints `pi/2` (2026-11-30, canon.rs `trig_at_quarter_turn`)
- [x] (round 18: cancellation near csc's pole; compared by the terms' size) Possible bug (found 2026-12-03, not looked into): `trig_powers_are_found` failed once in
      the 20 000-case run: ∫ cos(3x + 2)²·(1/sin(3x + 2)) at x = 0.3805487214021297, the
      derivative −18687.8784 vs −18687.8803 (1e-7 relative, just over the tolerance), near a
      pole of csc. Probably cancellation between csc and cot terms (as in
      `every_rational_function_is_integrated`, now allowed for by `magnitude`), but not
      checked against the commit before C4b's Canon changes. Seed: family = 4, m = 2, n = 1, a = 3, b = 2.
- [x] Trig powers beyond I2: x·sin²x (parts after reduction), sin²(2x)·cos(3x), sec·csc
- [x] A quadratic to a power: 1/(ax² + bx + c)ⁿ, by the reduction formula
- [x] Show the steps: `steps integrate(f, x)`
- [x] Exact ∫₁² 1/x = ln 2: f undefined only outside [a, b], with the interval bounds above
      (round 20)
- [ ] The Risch algorithm (I3, docs/design/cas/i3-risch.md): the fallback after SIN that
      finds the antiderivative or proves there's none, for rational functions and towers
      of exp and ln (no tan, no roots)
  - [x] I3a: big integers
  - [x] I3b: generic `Poly<K>` over a `Field` trait (today's `Poly` becomes
        `Poly<Rational>`, unchanged), subresultants
  - [x] I3c1: rational functions by Hermite and Lazard–Rioboo–Trager, ln/atan when the
        resultant splits over ℚ into factors of degree 1 and 2 (∫ 1/(1 + x²)²)
  - [x] I3c2: `Expr::RootSum` for the rest (∫ 1/(x³ + x + 1))
  - [x] Exact definite integrals of rational functions (∫₀¹ 1/(1 + x²)² stays numeric: C3's
        decision 5 takes only integrands with no division by x)
  - [x] I3d: the tower (integrands as rational functions of x, ln, exp and atan, each new
        by the structure theorems); "may have none" says why when it's outside the scope
        ("sin is a trig function, and those aren't decided yet")
  - [x] I3e1: one ln or atan over ℚ(x) decided ("1/ln(x) has no elementary
        antiderivative"; of random derivatives in that case SIN finds 42%, Risch the rest)
  - [x] I3e2: towers of ln and atan ("ln(ln(x)) has no elementary antiderivative";
        x·ln(ln x)'s derivative found; quadratic residues as logs with √w or atans; of
        random derivatives of two-level towers SIN finds 26%, Risch the rest)
  - [x] Residues of degree 3 or more over a tower (a `rootsum` of logs of polynomials in a
        ln, atan or exp; I3h, round 18, "I3h as built")
  - [x] Evaluate (and so plot) a rootsum whose body has ln x, eˣ or atan x in its
        coefficients (I3i, round 20: atoms, one generator; several only where the branch
        is shown continuous, "I3i as built")
  - [x] A rootsum's log over several generators in general (an unwound log along the path)
  - [x] I3f1: one exp over ℚ(x) decided ("e^x^2 has no elementary antiderivative"; the
        Risch differential equation over ℚ(x); of random derivatives in that case SIN finds
        48%, Risch the rest)
  - [x] I3f2: exps anywhere in a tower ("e^e^x has no elementary antiderivative"; the RDE
        and its parametric form over towers; of random derivatives of two-level towers with
        an exp SIN finds 30%, Risch the rest)
  - [x] An exp related to an atan level read in as a new monomial (I3g, round 17:
        ∫e^(atan x)/(1+x²) = e^(atan x), ∫e^(atan x) proved none; "I3g as built")
  - [x] Slow proofs of "none": x·ln(x)·eˣ·(eˣ¹¹ + 5)/(e¹²ˣ − 3e⁷ˣ + 2) took 10 s in
        release; the residue criterion now works r out at points first, under 0.04 s
        (2026-12-03, "Found by the code review"); O8g's stress test holds it
  - [ ] Residues of degree 3 or more, and `logderivative.rs` confirming a constant, still
        work r out over K (slow when d is big), if a real integrand hits them
  - [x] A gcd for the tower that doesn't nest Euclid's level by level: a gcd in
        t₁ … t_k over ℚ by Brown's modular algorithm (`cas/mpoly.rs`, 2026-12-01;
        `MAX_EUCLID_WORK` is gone)
  - [x] SIN took minutes on nine nested ln(1/u + x²) or atan(u² + 1/x) before giving up:
        u-substitution simplified f/u′ for every u; now a size budget per integral
        (`MAX_SUBSTITUTION_WORK`), seconds in debug (2026-12-01)
- [x] ∫ (((y·x)³)²)³ dx definite was NaN: the exact answer n·y¹⁸/d had n and d each past
      f64's range, so compile made ∞/∞; it now works out n/d exactly first
      (`coefficient_over` in compile.rs, 2026-12-01)

## Derivatives (front D, docs/design/derivatives.md)
- [x] Dual numbers: derivatives' values at points from the evaluator (gradient arrows,
      tangent slopes); gradients of `min`/`max` draw
- [x] No derivative at a kink: `diff(abs(x))` is `sign(x) {x ≠ 0}`, no tangent at |x|'s corner
- [x] D2: `jacobian(F)`; a J path beside each derivative operation, the faster chosen by benchmark and re-measured each round (derivatives.md, decision 6; round 11)
- [x] A bare `jacobian(F)` row shows its matrix in the display column (round 12)
- [x] hessdet's J path prints as the direct path does: it took f_ba from its own diff (round 12; derivatives.md, "U bundle")
- [x] div and curl at many points: built once past 256 points (D2b, round 19; derivatives.md)

## Long-term ideas (not designed; the user's, 2026-12-11)
- [ ] Notebook-style documents: prose and headings between rows, sections (perhaps each
      with its own scope and view), export of a homework set (LaTeX/Markdown/PDF). Builds
      on today's `#` comment lines. Only an idea: design it when the user asks.

## For the user to decide (raise at the next round's start)
(Round 19's four, answered 2026-12-12, built in round 20: outline and ∫∫ note back on
restricted lines; a constant row captioned ℝ; "+" search guards from the showing view;
`x - x = e` says no solutions.)
- [x] Round 20: should `F(1, 2)` of a named field be a vector (a value), as `S(0, pi/2)`
      of a named surface is a point? Yes (2026-12-21; round 21)
- [x] Round 20: functions from matrices to matrices (`g(A) = A*A`)? Yes (2026-12-21;
      round 21). R3g has ℝ → matrix and matrix → ℝ only.
- [x] Round 20, unexplained: the interval enclosures' `MAX_SERIES = 6` is a sharp cliff
      (fewer terms and guards stop being decided). Investigated, round 27: it is an
      admission cutoff counting *nodes* that need a series, not a precision knob — both
      call sites refuse the whole enclosure above it, so a refused guard is cheaper than a
      decided one. The 6 was calibrated before round 21 made every precision level 5–6×
      cheaper; raised to 16 against measured cost (`cas/c3-integration.md`, "MAX_SERIES as
      built"). A flat sum of calls is cheap at any count; deep *nesting* is what costs.
- [x] Round 20: I3i refuses a rootsum's ln mixing generators unless its branch is shown
      continuous ("the branch of its ln can't be shown continuous"); the general case is
      an unwound log along the path. Build it (2026-12-21; round 21).
- [x] Round 21: equilibria whose linearization is a center say "linear center: can't
      tell", with the reason (2026-12-21)
- [x] Round 21: eigenvector and separatrix lines use fixed orange/blue (the mockup's), so
      their legend swatch (the line's colour) doesn't match. Follow the line's colour? Yes
      (2026-12-22; round 24's S3)
- [x] Round 21: a family's equilibrium kinds print "stable spiral …; or saddle …" without
      which index gives which (critical points do the same). Leave as is (2026-12-22)
- [ ] Round 22, C5's open questions: double angles and sin(−x) = −sin x (done, round
      24); 1 + tan² = sec² and cosh² − sinh² = 1 (done, round 25); `ln(1/3)` as `-ln(3)`
      and `x*ln(2) + x*ln(3)` as `x*ln(6)` (yes, the user, 2026-12-25; done, round 30). Open:
      reduce a whole quotient (cos²x/(1 − sin x) = 1 + sin x)
- [ ] Round 23 (O9a): should a "can't tell" show as an answer row with its reason, instead
      of today's ⚠ error? (Yes, the user's call 2026-12-23; built for `solve` rows in round 25.) Should solve's refusals still errors
      ("numbers too big", parameter refusals, "too many special cases") become can't tell?
      No, they stay errors: more specific, and good information (the user, 2026-12-25). Not migrated: equilibria's `LinearCenter`/`Degenerate`
      kinds. `tests/completeness.rs` adds ~3 s to the fast tier: fine, or behind slow-tests?
- [ ] Round 23 (O9f C): should a root sum whose body holds a `sum` be evaluable? Today
      `compile` refuses it with a clear error.
- [x] (round 24, P: all fixed; `1 + (x - 2)` is the typesetter's convention, harmless)
      Possible gaps found in rounds 21–22: simplify leaves `sqrt(u)^2` for a radical u;
      the typesetter drops parentheses in `1 + (x - 2)`; `ln(3/2)` prints `ln(1.5)`;
      a polynomial times sec²/tan² (x·sec²x) not integrated; tests/layers.rs doesn't rank
      files in numeric/ subfolders; the hessdet stress test's ln(ln(…)) shape is near its
      60 s limit (48 s of it, debug); `solve(x^3 = 2, x)`'s two non-real roots print
      `(−1 − √3i)` and `(−1 + i√3)`, i on different sides (seen round 23, also before)
- [x] (round 25, E: yes, the user's call 2026-12-23) Round 24 (S4): extrema that form a
      curve say "can't tell: the extrema form a curve: f ≈ 1 all along it"
- [x] (round 25, E: follow the box, the user's call) Round 24 (S3): the display column's
      searches follow the view. Open: draw a 3D saddle's 2-D stable/unstable manifolds?
- [x] (round 25, Y: all four done) Round 24 (P): parity for sec, csc, cot; `x^(1/4)` shown
      as a fraction exponent; `sqrt(x^3)` → `x*sqrt(x)`, `cbrt(x)^3` → x; `1 − (−x)y`.
      Still open: identities rebuild Canon without `{n in Z}` guards, so parity skips a
      (−1)ⁿ; `sqrt(x^5)` stays (x²√x is bigger; Y recommends keeping it);
      `sec(1-x) - sec(x-1)` is 0 with two equivalent `defined` conditions (wordy)
- [x] (round 25, T: 465 → 144 s; 16 slow properties take a share of the cases, from ¼
      down to 1/32, so the fast tier runs as few as 8 cases of those) Round 24: the 20k
      release properties went 190 → 465 s
- [x] (round 25: fixed at merge, `syntax::word`) The editor left the second of two
      run-together names uncolored (`xy`, `xsin(x)`); found by M's mutation tests
