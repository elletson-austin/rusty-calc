# Constrained extrema (Lagrange multipliers)

Status: built, numeric (2026-12-05; see "As built"); the exact version is open · Front: S (multivariable calculus) · Touches: mathcore (numeric/: a search on the constraint curve; the top: λ and the classification), document (the `extrema on` subplot, the `extrema(f, g = c)` command, help), render (the curve, dots and their labels), app (the row's "+" menu)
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
  `mathcore/src/constrained.rs` (top, rank 9: `ConstrainedSurface::new(&Equation, "g = c",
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
- **Next.** The exact version: the resultant of h and g − c, through the resultant solver of
  the critical-points work; and more than two variables (a bordered Hessian proper).
