# Constrained extrema (Lagrange multipliers)

Status: built, numeric and exact (2026-12-05; see "As built" and "Exact extrema") · Front: S (multivariable calculus) · Touches: mathcore (numeric/: a search on the constraint curve; the top: λ and the classification), document (the `extrema on` subplot, the `extrema(f, g = c)` command, help), render (the curve, dots and their labels), app (the row's "+" menu)
Dates: decided 2026-12-05 (the user: numeric first, exact later through the resultant solver of critical-points work)

Extrema of f(x, y) on a curve g(x, y) = c, as Lagrange's condition ∇f = λ∇g gives them.
It reuses critical-points.md's search machinery (`find_critical::derivatives`,
`find_stationary`, seeding on a grid, merging, snapping, the cost check of a subplot).

## Design

1. **Math.** Without λ, in two variables: h = f_x·g_y − f_y·g_x = 0 and g − c = 0. The
   constraint is written `lhs = rhs` and read as g = lhs − rhs, c = 0, so a sign flip in
   how it is typed flips λ's sign (`1 = x^2 + y^2` gives −λ). Newton on (h, g) in (x, y);
   the Jacobian is h's gradient (from the Hessians of f and g, the dual-number passes of
   `derivatives`) over g's gradient.
2. **Seeds.** A 25×25 grid of the view's range, each moved onto the curve by steps along ∇g
   (at most 30). Not the contour code: moving a seed needs no second grid, and the curve
   found this way is exactly g = 0 rather than a segment's interpolation.
3. **Singular points** (∇g = 0 on the curve: a cusp, a crossing) satisfy h = 0 trivially and
   Lagrange does not apply. They are the critical points of g (`find_stationary`) that lie
   on the curve, reported apart, and regular points within 1e-4 of the range of one are dropped.
4. **λ** is f_x/g_x, or f_y/g_y where |g_y| is larger.
5. **Classification: the second-order condition on the curve, not neighbours.** Q = (f − λg)'s
   Hessian applied to the tangent (−g_y, g_x): Q > 0 min, Q < 0 max (the bordered Hessian
   of a two-variable problem is Q's sign, up to the sign of −1). It is exact given the
   derivatives and costs no extra evaluations. Where |Q| ≤ 1e-8 times the size of its
   terms the test says nothing, and then f is compared at the two neighbours along the curve
   (1e-3 of the range's side away, moved back onto g = 0): both higher min, both lower max,
   one each "neither" (an inflection), anything else "test fails". The neighbour test alone
   would be noisier and needs a step size; Q alone says nothing at degenerate points.
6. **Bounded.** 625 seeds, 30 projection steps and 50 Newton steps each, at most 100 points
   and 100 singular points; the answer says when it stopped.
7. **Command.** `extrema(f, g = c)`: f a function name, an expression or an equation (as
   `critical(` takes them), the constraint an equation in f's two inputs. Output as
   `critical(f)`'s, with λ.
8. **Subplot.** `extrema on x^2 + y^2 = 1` under a surface (`Style::Extrema { on }`,
   `PlotKind::Extrema`, `Source::Extrema(Box<ConstrainedSurface>)`); the "+" menu offers it
   with the unit circle in f's inputs, to be edited. Saved as its words.

## As built (2026-12-05)

- **Files.** `mathcore/src/numeric/find_constrained.rs` (rank 8: it uses find_critical),
  `mathcore/src/constrained/numeric.rs` (top, rank 9: `ConstrainedSurface::new(&Equation, "g = c",
  &Definitions)`, `.find(x, y)`, `.curve(x, y)` by marching squares at level 0, `.cost()`),
  `document/src/constrained_extrema.rs`, `render/src/meshes/extrema.rs`.
- **Output.** `extrema(x + y, x^2 + y^2 = 1)` prints `extrema on x^2 + y^2 = 1 in -10 ≤ x ≤
  10, -10 ≤ y ≤ 10, approximate:` then `(x, y) ≈ (0.707107, 0.707107), z ≈ 1.41421, λ ≈
  0.707107: max` (and the min); a singular point reads `(x, y) ≈ (0, 0), z ≈ 0: singular
  point of the constraint (its gradient is 0)`; none: `no extrema found on … approximate`.
  Verdict words: max, min, neither, test fails.
- **Drawing.** 3D: the curve on the surface at (x, y, f), dots and words; the curve is cut
  where it leaves the box. 2D: flat in the plane, over the sampling window like contours
  (`frame.rs` lists `Extrema` beside `Critical`). The legend row reads `extrema <constraint>`.
- **Found while building.** A Newton run that reaches the step cap while wandering can end
  near a point by luck, at |g| ≈ 1e-8 while the real point is 1e-16 away (the property
  test found it: a quadratic f on a circle). Such a run is now dropped: only a run whose step
  settled is kept. A multiple root that converges only linearly can be lost this way.
- **Known limits.** Approximate: a point no seed reaches is missed; a constraint with
  several components all get seeds, but an isolated tiny component can fall between seeds.
  A constant f on the curve (h ≡ 0) gives no points. The constraint is two variables, f's own.
- **Tests.** mathcore/tests/constrained.rs (textbook: x + y on the unit circle, xy on
  x² + y² = 2 with λ = ±1/2, x² + y² on x + y = 1, y² = x³ and xy = 0 singular, inflection
  "neither", x⁴ degenerate min), property `constrained_points_are_on_the_curve_with_parallel_gradients`,
  stress `constrained_extrema_of_hostile_surfaces_and_constraints`, document/tests/extrema.rs
  and a regression case, render/tests/extrema.rs, screens `extrema_on_a_constraint_curve`.
- **Next.** More than two variables: built, see "Three variables". The exact version is below.

## Exact extrema (built 2026-12-05)

The user's call: numeric first, exact later through the resultant solver. `extrema(f, g = c)`
solves h = f_x·g_y − f_y·g_x = 0 and g = 0 exactly when it can, and falls through to the
numeric search above (today's output, `≈`, with its range) when not.

### Design

1. **The two equations** go to `cas/stationary.rs`'s `solve_stationary(p, q, [x, y])`, which
   already took any two equations (critical points call it with f_x, f_y): factor pairs,
   isolation, resultants, Sturm, the same caps. So "generalizing it" was no change, and
   `exact_critical` is not a wrapper of anything new; both callers are siblings above it.
2. **λ** = f_x/g_x at the point, or f_y/g_y where g_x = 0 there (signs decided exactly,
   else in floats). ∇g = 0 at the point: **singular point of the constraint**, listed, not
   classified (h = 0 is trivial there; the Lagrange condition doesn't apply).
3. **Classification**: Q = L_xx·g_y² − 2·L_xy·g_x·g_y + L_yy·g_x² for L = f − λg, the numeric
   code's Q on exact values (`Canon::exact_sign` when it can sign the value, else floats with
   |v| < 1e-10 as 0). Q > 0 min, Q < 0 max, Q = 0 "test fails". The neighbour comparison of the
   numeric code is not done exactly: **a degenerate point is "test fails" in the exact answer**
   where the numeric search could say min or "neither" (x⁴ degenerate minima, inflections).
4. **Over the whole plane**, as `critical(f)` is; points where f, g or their partials are
   undefined are dropped (decided at the point; undecided falls through).
5. **Families** (a trig constraint: `y + sin x = 0` gives x = π/2 + π·m) as in critical-points.md:
   infinitely many, each family once with the indices, classified at the indices 0 … 3, each
   different (height, λ, verdict) listed: sampled, not proved.

Falls through when: h or g is 0 everywhere or they share a factor (a curve of solutions, a
constant f), a root has no closed form (a quintic), the equations are not polynomial in x and y
after isolation fails (`sin x + sin y = 1`), a candidate can't be decided, a cap is passed.

### As built

- **Files.** `mathcore/src/constrained/exact.rs` (top, rank 9: `exact_constrained(f, g, names)`,
  `constrained_in_window`, `ExactConstrained`), `ConstrainedSurface::exact()` and
  `.exact_in_window()`. What it shares with `critical/exact.rs` went to **`exact_points.rs`**
  (rank 8: the domain check, family indices and their assignments, `sign`, `numeric`, the
  ordering, `in_window`), a generic `outcomes_at` taking the classifier, so there is one copy.
  `constrained` moved to rank 10 (it holds `ConstrainedVerdict`, now defined in
  `constrained/exact.rs` and re-exported), `lib` stays 11.
- **Output.** `extrema(x + y, x^2 + y^2 = 1)` prints `extrema on x^2 + y^2 = 1, exact
  (isolation):`, `(x, y) = (sqrt(2)/2, sqrt(2)/2), z = sqrt(2), λ = sqrt(2)/2: max` and the min.
  x²y on x² + y² = 3 (isolation and resultants) gives max 2 at (±√2, 1), λ = 1; min −2 at
  (±√2, −1); (0, √3) a min and (0, −√3) a max, z = 0 (x²√(3 − x²) ≥ 0 there). `y² = x³` with
  x + y: the cusp `(0, 0), z = 0: singular point of the constraint (its gradient is 0)` and
  (4/9, −8/27). x³ − 3xy + y³ = 0 (the folium) goes by resultants. A family:
  `(x, y) = (pi/2 + pi*m, -sin(pi*m + pi/2)) {m in Z}, z = -1, λ = 1: min, or z = 1, λ = 1: max`.
  No points: `no extrema on x^2 + y^2 = -1, exact (isolation)`. Numbers print as the CAS has
  them (0.5 for ½, as in `critical`).
- **Drawing.** The extrema subplot draws the exact points that lie inside the sampling window
  (families enumerated over the indices −100 … 100, at most 100 points shown, the note says
  when cut), each classified at its own indices; the constraint curve is still the marching
  squares one. The note says "approximate" only when the numeric search answered.
- **Found while building.** `solve_stationary` needed no change; its "a factor of both
  equations" check turned out to be the right "curve of solutions" test for h and g too.
- **Tests.** mathcore/tests/constrained_exact.rs (the textbook cases above, a fall-through, the
  window), property `exact_constrained_points_are_on_the_curve_with_parallel_gradients`
  (random conics, h = 0 and g = 0 to 1e-9, λ checked), stress
  `exact_constrained_extrema_of_hostile_surfaces_answer_or_refuse_on_half_the_stack`,
  document/tests/extrema.rs and the regression log (the two old `extrema(` lines now print the
  exact form on purpose; two lines added: a family and a numeric fall-through),
  render/tests/{extrema,critical}.rs, screens `exact_families_are_drawn_over_the_view`.
- **Not done.** Exact neighbour comparison at a degenerate point;
  caching the exact solve between mesh rebuilds (it runs again each time the region changes).

## Three variables (built 2026-12-23)

`extrema(f, g = c)` in x, y, z: when f is a function of three axes, or f or the constraint
uses all three (so `extrema(x + y, z = 1)` is still refused as before). Checked against
Stewart §14.8.

- **Exact** (`constrained/space.rs`): ∇f × ∇g = 0 (all three components, so no pivot is
  assumed) with g = 0, four equations in `solve_stationary3`. λ = f_k/g_k for the first
  g_k ≠ 0; ∇g = 0 is a singular point, listed apart. λ is not an unknown: eliminating it
  first leaves equations linear in one unknown far more often.
- **Numeric** (`numeric/find_constrained_space.rs`): Newton on (∇f − λ∇g, g) in (x, y, z, λ)
  from 729 seeds moved onto the surface.
- **Test.** The bordered Hessian's, said on the tangent plane: with g_k ≠ 0,
  v_i = g_k e_i − g_i e_k for the other two i give a basis, M_ij = v_iᵀ (H_f − λH_g) v_j.
  det M < 0: neither; det M > 0: min where M_ii > 0, else max; det M = 0: test fails. This is
  the sign test on the bordered Hessian's last two leading minors, without needing the
  variables reordered so that the first border entry is not 0.
- **Known limits.** (A curve of extrema: since told apart, see below.) The exact search can't tell a curve
  such as x² + y² on the unit sphere's equator. No
  neighbour comparison where the test fails. No `extrema on` line draws these.

## Curves of extrema (built 2026-12-23)

The known limit above, for the numeric search (`constrained/curves.rs`). Where f keeps its
value along the constraint (in space: along the set where Lagrange's condition holds), the
points aren't listed; the answer is "can't tell: the extrema form a curve: z ≈ 1 all along
it" (in space "a curve or a surface"), or, beside isolated points, "some extrema form …".

- **The check.** From a point, step along the constraint's tangent (in space: along the
  tangent direction in which f − λg has no second derivative) by 1% and 3% of the range's
  side, move back onto the constraint (the stationary set), and require half the step's
  distance covered and f the same to rounding (`same_value`). Both steps, on one side.
- **Every point is checked**, whatever its test said: on x² + y² + (x² + y² − 1)x the
  neighbour test calls rounding noise a minimum.
- **Seeds too.** The seeds moved onto the constraint are checked, since Newton may settle on
  no point of a curve (the planar search then used to say "none found").
- **Not covered.** A curve whose whole length is under half a percent of the range; a set the
  exact search handles (it gives families or gives up, and the numeric one then runs).

## As built: rows and the view (2026-12-23)

- `extrema(f, g = c)` with f or g in x, y, z is an editor row (`document/space_search.rs`):
  the list in the display column (`points_list.rs`), the points as dots in the 3D box
  (`render/meshes/space.rs`). In the plane it stays the `extrema on g = c` line.
- Numeric searches follow the view (`document/window.rs`): the app reports what the camera
  shows once it's at rest (`Session::see`, no undo step), and the planar searches cover
  that, the ones in space the 3D box. A numeric answer says "found in …". Exact answers are
  over everything.
