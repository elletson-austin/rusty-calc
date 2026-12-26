# Critical points of a surface

Status: built (2026-12-04; see "As built") · Front: S (multivariable calculus) · Touches: mathcore (numeric/: a 2D root search; the top: classifying by the second derivative test), document (the `critical points` subplot, the `critical` command, help), render (dots and their labels), app (the row's "+" menu)
Dates: discussed and decided 2026-12-04

Critical points of z = f(x, y), found where ∇f = 0 and classified by the second
derivative test, as a multivariable course does them. It builds on 7c's numeric roots
(`analysis.md`), M5's `hessdet` and D1's dual numbers.

## Decisions (2026-12-04, the user's, in a menu)

1. **A subplot and a command.** An indented `critical points` line under f(x, y)'s row
   draws dots on the surface (3D) and the contours (2D), each labelled max, min or saddle;
   `critical(f)` as a command lists them. (Offered: command only; subplot only.)
2. **Numeric, in the view** (as 7c, decision 4 of `analysis.md`): the search covers the
   view's x and y range, and the answer says so ("in −10 ≤ x ≤ 10, −10 ≤ y ≤ 10,
   approximate"); the range reaches mathcore as an explicit argument.

## The design (to refine when building)

- **Finding.** Solve fₓ = 0, f_y = 0 by Newton's method in two variables (the Jacobian of
  ∇f is the Hessian, from dual numbers or `diff`) started from a fixed grid of seeds over
  the range; keep the converged points inside it, merged when closer than a tolerance.
  Bounded: seeds, iterations per seed, points kept. The one-variable search of 7c lives in
  `numeric/find_roots.rs`; this one sits beside it, sharing what it can.
- **Classifying.** D = f_xx·f_yy − f_xy² (`hessdet`'s): D > 0 and f_xx > 0 min, f_xx < 0
  max; D < 0 saddle; D ≈ 0 "test fails" (said, not guessed).
- **Printing.** `critical(f)` → one line per point: `(x, y) ≈ (0, 0), f ≈ 1: max`.
- **Drawing.** Dots like M2's points, at (x, y, f(x, y)) in 3D; labels in the 3D box's
  label code; recomputed when the view or a slider moves (bounded work per frame: the
  search runs when its inputs change, like a mesh).
- **The file format.** `critical points` is a style line, saved as its words (`PIECES`).

## Later

Exact critical points: see "Exact critical points" below (built 2026-12-05); constrained extrema (built too: constrained-extrema.md)
(Lagrange multipliers); the one-variable analogue under y = f(x).

## As built (2026-12-04)

- **Search.** `numeric/find_critical.rs` (rank 3): Newton on (f_x, f_y) from 17×17 cell-centre seeds, 60 iterations at most, at most 100 points (`MAX_POINTS`, the answer says when it stopped). The Jacobian is four `eval_jvp` passes over the compiled partials (`diff` once per input, so the Hessian is exact). A run is dropped when it leaves the range padded by its size, meets a singular Jacobian or a NaN, or ends with a gradient over 1e-7·(1 + its seed's). Points are merged within 1e-5 of the range, coordinates within 1e-9 of the range of 0 are snapped to 0. A multiple root (x⁴ + y⁴) converges only linearly, so 60 steps. Known limits: a seed landing exactly on a line of critical points reports that one point, other lines are missed (singular Hessian); a point no seed reaches is missed.
- **Classifying.** `critical/numeric.rs` (top, rank 7; `CriticalSurface::new(&Equation)`, `.find(x_range, y_range)`), reusing `hessdet::Verdict`. D ≈ 0 means |D| ≤ 1e-8·max(local Hessian, the median Hessian size over the seeds)²: the median is what lets x⁴ + y⁴ say "test fails" while 1e-6(x² + y²) is still a min.
- **Command.** `critical(f)` (`Command::Critical(text)`, like `solve(`; f a function name, an expression or an equation) prints a header with the range (`critical points in -10 ≤ x ≤ 10, -10 ≤ y ≤ 10, approximate:`; `no critical points found in …`) then `(x, y) ≈ (1, 0), z ≈ -2: min`, six significant digits. The range is `ViewState::range_in(axis)` (the fixed range, else ±10), so a panned or auto-fitted camera is not seen, as in 7c. Code in `document/src/critical_points.rs`.
- **Subplot.** `critical points` is `Style::Critical` / `PlotKind::Critical` over `Source::Equation`, built by `Plot::new` (refused when the search is estimated over `MAX_PLOT_COST`: `CriticalSurface::cost`, 10 typical steps per seed). `Subplot` moved to `document/src/subplots.rs` and `VectorArrows` to `vector_arrows.rs`, to keep `actions.rs` and `plot.rs` under their length ratchets.
- **Drawing.** `render/meshes/critical.rs`: a `Place::Dot` label and a `Place::AboveLeft` word per point, no vertices; 3D at (x, y, f), 2D flat in the plane of the surface's inputs, over the sampling window (so panning does not search again; the frame cache is the "recompute when inputs change"). A note under the line says "no critical points found in …" or that the list was cut at 100. No hover readout line.

## Exact critical points (2026-12-05)

(Since 2026-12-25 a plot keeps its exact answer, so a pan doesn't work it out again:
equilibria.md, "the exact answer is kept with its plot".)

Decided by the user (method) 2026-12-05; built the same day. `critical(f)` solves ∇f = 0 exactly when it can and falls through to the numeric search above when not.

### Design

For f(x, y), in this order, each step falling through on failure:

1. **Factor pairs, isolation.** f_x and f_y are put over one denominator and their numerators factored (`factors_of`); factors that are numbers or e^u are dropped. A product is 0 where a factor is, so each pair (g from f_x, h from f_y) is a case. A case is solved by: independent factors (g in x only, h in y only: cos x = 0 and cos y = 0) solved apart and crossed; both in one unknown (a common root would leave the other free: a curve) checked for no common root; else g solved for one unknown by `solve_equation` with the other a parameter (roots that carry conditions refused), the roots put in h, and the one unknown left solved again. x³ − 3xy + y³: x² − y = 0 → y = x², then y² − x → x⁴ − x → x = 0, 1.
2. **Resultants**, for a case isolation can't do and polynomial in both unknowns: the roots of Res_y(g, h) (in x) and of Res_x(g, h) (in y) are every candidate coordinate (the resultant also vanishes where both leading coefficients do), each pair is tried exactly in g and h. The Sylvester determinant is `fraction_free::reduce`'s (one home); `cas/resultant.rs` only builds the matrix.
3. **Numeric**: today's search, marked approximate.

Falls through when: a factor is in both partials or an equation holds everywhere (a curve of critical points: x²y²); a root can't be had in closed form (an irreducible factor of degree ≥ 3 with real roots); a root holds only under conditions; a candidate can't be decided exactly; any cap is passed; a parameter other than x, y is in f.

Choices: (a) over the **whole plane**, not the view's range (an exact answer is not a search); (b) a **factor with no formula but no real root** (x⁴ + 1 in x⁹ − x) is set aside by Sturm's count (`cas/real_roots.rs`, exact); (c) points where f or its partials are **undefined** are dropped (domain conditions decided at the point; one that can't be decided falls through); (d) x·y·e^(−x²−y²) is **exact** (its exponential is never 0, so the factors split), contrary to the brief's expectation.

**Families.** A solution family in a whole number (`pi/2 + pi*m`) is infinitely many points; the answer says "infinitely many" and lists each family once, with its indices (`m` for x, `k` for y, the first letters not among the unknowns). The test's verdict can depend on the indices (sin x·sin y: max where m + k is even, min where odd), so a family is classified at the indices 0 … 3 and each different (height, verdict) is listed. This, and the check that a family's roots are not roots of the other equation in a one-unknown pair (tried at 0 … 11), are **sampled, not proved**: right for the periodic functions families come from.

**Classifying.** The Hessian is evaluated at the exact point (`simplify`), D's sign decided exactly when `Canon::exact_sign` can (rationals, a + b√m, multiples of π), else in floating point with |v| < 1e-10 meaning 0 ("test fails").

**Printing.** `critical points, exact (isolation):` (or `resultants`, `isolation and resultants`; `, infinitely many` after it for families; `no critical points, exact` when there are none), then `(x, y) = (1, 1), z = -1: min`, one line each, in order of x then y; a family `(x, y) = (pi/2 + pi*m, pi/2 + pi*k) {k, m in Z}, z = 1: max, or z = -1: min`. The numeric output is unchanged (`≈`, with its range).

**Bounds.** At most 8 factors each (`MAX_FACTORS`), a Sylvester matrix of at most 12 rows (`MAX_SYLVESTER`: the degrees in the variable add up to 12), 64 candidate pairs, 64 points (`MAX_STATIONARY_POINTS`), and `fraction_free`'s work limit. A stress case in mathcore's `tests/stress.rs`.

### As built

- `cas/resultant.rs` (`resultant(f, g, v)`, public; up to sign), `cas/real_roots.rs` (Sturm), `cas/stationary.rs` (`solve_stationary(p, q, [x, y])`, errors mean "no exact method"), `critical/exact.rs` (top rank 9; `exact_critical(f, names)`, `ExactCritical`), `CriticalSurface::exact()`; `critical` is rank 10 and `lib` 11 in `tests/layers.rs`.
- `critical(f)` in `document/src/critical_points.rs` tries `exact()` first. The existing document tests that printed `≈` for a polynomial surface now print the exact lines; the range test uses a surface with no exact method (`x² + y² − 2x + sin(xy)/10`). Regression log: two lines added for `critical(…)`.
- **The subplot draws the exact points** (changed the same day, with constrained-extrema.md's "Exact extrema"): those inside the sampling window, a family enumerated over its indices −100 … 100 (`exact_points.rs`, `INDEX_WINDOW`; at most 100 points shown, the note says when cut), each classified exactly at its own indices (`critical_exact::exact_in_window`, `CriticalSurface::exact_in_window`); the numeric search draws when no exact method answers, and only then does the note say "approximate". The code shared with the extrema (the domain check, the family indices, signs, ordering) moved to `exact_points.rs`.
- Not done: parameters (sliders) in f, non-real roots, a rigorous family check.

## Three variables (built 2026-12-23)

`critical(f)` for f(x, y, z): a function of three axes (its parameters in any order) or an
expression in all of x, y and z. Checked against Stewart §14.7 (two variables) and the
eigenvalue form of the second derivative test.

- **Exact** (`cas/stationary.rs`, `solve_stationary3(equations, [x, y, z])`): up to four
  equations. A factor is taken from each (at most `MAX_CASES` = 64 cases); in a case, one
  equation is solved for one unknown (only roots that hold unconditionally; the equations in
  fewest unknowns first), the roots go into the others, and what is left is in two unknowns:
  a pair goes to the two-unknown solver, the other equations are checked at its points.
  An equation that is 0 everywhere takes no part. The two-unknown answers are untouched.
  It returns arrays of 3 (`Stationary3`), a type of its own rather than a Vec: the callers
  know how many unknowns they have, and `equilibria.rs` keeps the two-unknown type.
- **Numeric** (`numeric/find_space.rs`): Newton from 9³ = 729 seeds in the view's box, the
  2D search's tolerances. The command refuses a search past `MAX_PLOT_COST`.
- **Test** (`critical/space.rs`): the Hessian is symmetric, so Descartes' rule on its
  characteristic polynomial λ³ − tλ² + sλ − d counts the positive and negative eigenvalues
  exactly from the signs of t (trace), s (principal minors) and d (determinant), with no
  eigenvalues worked out. Both signs present: saddle, even with a zero among them (the
  brief said "a zero: the test fails"; indefinite with a zero is still provably a saddle).
  All of one sign: min or max. A zero and the rest of one sign: test fails.
- **Shown** as the command's lines only: `(x, y, z) = (1, 1, 1), f = 1: saddle`. There is no
  subplot: a row `f(x, y, z) = …` draws nothing, so there is no row to put `critical points`
  under (open, below).
- **Not done.** Resultants in three unknowns (a case where no equation has unconditional
  roots, like a sphere against two other curved surfaces, is can't tell and goes numeric);
  dots in the 3D box; an editor row that shows the list in the display column.

## As built: rows and the view (2026-12-23)

- `critical(f)` in x, y, z is an editor row (`document/space_search.rs`): the list in the
  display column, the points as dots in the 3D box. In the plane it stays the
  `critical points` line or the command.
- A numeric search covers what the views show (in space the 3D box), and its header says
  "found in …" (`document/window.rs`; constrained-extrema.md, the same date).
- Not built: telling curves of critical points apart (the extrema on a constraint are).

## Curves of critical points (round 26, as built)

`critical(x^2)` as a surface, `(x − y)²`, `(y − x²)²`: the planar numeric search says "can't
tell: the critical points form a curve: z ≈ 0 all along it" ("fill a region" for a constant;
"some critical points …" beside isolated ones, which stay listed). It used to find nothing
(a singular Hessian stops Newton), or list points along a circle. `critical/curves.rs`: a
point whose Hessian has a flat direction is stepped 1% and 3% of the range's side along it,
corrected back across it, and is on a curve if ∇f stays 0 to rounding and f the same
(`constrained/curves.rs`'s steps and words). Seeds whose Hessian is singular are settled
across the flat direction and looked at too. The `critical points` line's note says the
same. Not covered: functions of three variables (a curve there is still "none found"), and a
curve whose Hessian is wholly 0 and runs along neither axis (`(x − y)^3`).

## A run cut off while moving (round 26, as built)

The 20k run's saddle with a gradient of 3e-5: `x³ + 2y³ + x²y + 2xy² + 2x² + y² + x − y` has a
triple root of ∇f at (−1, 0), which floating point places to about 1e-5, and Newton approaches
it linearly. A run whose 60 steps ran out was still kept if its gradient was below 1e-7 of its
seed's, which for a far seed allows 4e-5, so the one point was listed about ten times along the
flat direction. The module's own rule ("hasn't settled is dropped") is now enforced: the last
step must be shorter than the distance two points are merged within (`find_critical.rs`, and
`find_space.rs` likewise). Test `a_triple_critical_point_is_one_point`; the seed is in
`properties.proptest-regressions`.

## Curves and surfaces of critical points in space (round 27, as built)

The gap round 26 left: `critical(x^2 + y^2)` (the z-axis critical throughout) or
`critical((x - y)^2)` (the whole plane x = y) used to find nothing numerically (a singular
Jacobian stops Newton everywhere on the flat set) or list spurious points. Now both say
"can't tell", with the reason naming what f is there: `the critical points form a curve: f ≈
0 all along it` for the z-axis, `the critical points fill a region: f ≈ 0 all over it` for
the plane. A 3×3 Hessian can be flat in one dimension (a curve) or two (a surface), unlike
the plane's single flat direction, so `critical/curves.rs` gained a 3D partner alongside the
2D one it already had: `Flats3` finds the Hessian's eigenvalues and eigenvectors (a closed
form for a symmetric 3×3, `eigen3`: Smith's trigonometric solution of the characteristic
cubic for the values, a cross product of two rows of `H − λI` for each eigenvector, completed
by Gram-Schmidt when an eigenvalue repeats and a cross product alone can't find its whole
eigenspace), then steps along each flat eigenvector (or, when the whole Hessian is flat, the
three coordinate axes) the same 1%-and-3%-of-the-range way as the plane, corrected back using
whatever curvature is left. One flat direction that goes on is `Along::Curve`; two or three
is `Along::Region` — **the wording does not tell a true 2D surface from a fully
three-dimensional flat spot**, reusing the plane's "fill a region" phrasing for both (round
26 already uses it for a constant function; a surface is at least as much "more than a line"),
since the search cannot always tell the two apart and a wrong guess would be worse than the
honest "more than a curve." The four phrasings, verbatim: `the critical points form a curve: f
≈ 0 all along it`; `some critical points form a curve: f ≈ 0 all along it` (beside points left
listed); `the critical points fill a region: f ≈ 0 all over it`; `some critical points fill a
region: f ≈ 0 all over it`. Reused unchanged: `constrained::curves::curve_of_critical_points`
(the planar wording function already took a `region: bool`, so a surface and a volume both
pass `true`) and `STEPS`/`same_value`/`add_value`/`is_known`.

`critical::space::SpaceCurves` is the 3D partner of `critical::numeric::CriticalCurves`:
`CriticalVolume::find` filters the regular search's points through it first (a point on a
curve or surface is taken off the list and its value recorded), then settles every one of
the `SEEDS_PER_SIDE`³ = 729 seeds across its flat direction(s) and looks at those too, the
way the plane's `look_from_seeds` does. `numeric/find_space.rs` gained `find_every_in_space`
(untruncated), the 3D partner of `find_critical::find_every_stationary`, so curve points can
be taken off the list before `MAX_POINTS` is applied — the same reason the plane needed its
own untruncated search. `document/critical_points.rs`'s `space_list` (the `critical(f)`
command) and `space_search.rs`'s `critical_dots` (the editor row) both now read
`found.shapes.reason(...)`, the same way their 2D counterparts already read `found.curves`.

Checked: `x^2 + y^2` (a curve, the z-axis), `(x - y)^2` (a surface, the plane x = y),
`(y - x^2)^2 + z^2` (a curve beside the test's existing isolated point, `x^4 + y^4 + z^4`,
which stays listed and unclaimed). Property tests generalise round 26's: a plane
`(ax + by + cz + d)² + k` and a line `(x − a)² + (y − b)² + k`, each with an isolated quartic
point left alone. Not done: telling a surface from a genuinely three-dimensional flat spot in
the wording (open, above); a curve or surface whose Hessian is wholly 0 and runs along none
of the coordinate axes or their pairwise diagonals (the plane's own open question,
`(x − y)^3`, carried over unexamined in 3D).

## As built: decimals beside long points, and families drawn from the box (2026-12-25)

`critical(f)` and `extrema(f, g = c)`, in the plane and in space, print where a long exact
point is: `(x, y) = (2*cos(8*pi/9), 0) ≈ (-1.87939, 0), z = … ≈ -4.05861: min`. The command
and the row in space are the same cells (`document/src/points_list.rs`, `exact_row`), now for
the plane's lines too.

- **The rule** is `solve`'s (c4-solving.md), in `cas/decimals.rs` (`long_decimals`): values
  read together (a point's coordinates) get decimals when one is long (8 nodes; 16 for one
  that isn't real), each to six right digits, a fraction too (`0.333333`). The point has them
  once, after it; the value and λ each have their own when long. None for a family, or when a
  value can't be enclosed.
- **Chosen:** a short value beside a long point has none (`z = 2`, `λ = 0`).
- Worked out with the list, when the document is read: about 0.5 ms (release) for three
  points with cosine coordinates.
- **Families are drawn from the box** (`exact_points.rs`, `in_box`), in 2D windows and the 3D
  box, for equilibria too. A coordinate `a + b*n` with one index says which n can land in its
  range; those are tried, at most 201² assignments, the middle ones past that (the list then
  counts as cut). An index no coordinate places so keeps −100 … 100
  (`family_reaches_any_box`; the note says not every member was tried). So a box far from the
  origin shows its dots, and an empty one is "none, exact". No solver is known to make such a
  family; the window stays for one that would.

**Checked:** `z = sin(x)*sin(y)` over 1000 ≤ x ≤ 1010 has all 39 points; the property
`decimals_beside_a_points_coordinates_are_its_coordinates`.
