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

Exact critical points when ∇f = 0 is a polynomial system the CAS can solve (C4e is linear
only); constrained extrema (Lagrange multipliers); the one-variable analogue under y = f(x).

## As built (2026-12-04)

- **Search.** `numeric/find_critical.rs` (rank 3): Newton on (f_x, f_y) from 17×17 cell-centre seeds, 60 iterations at most, at most 100 points (`MAX_POINTS`, the answer says when it stopped). The Jacobian is four `eval_jvp` passes over the compiled partials (`diff` once per input, so the Hessian is exact). A run is dropped when it leaves the range padded by its size, meets a singular Jacobian or a NaN, or ends with a gradient over 1e-7·(1 + its seed's). Points are merged within 1e-5 of the range, coordinates within 1e-9 of the range of 0 are snapped to 0. A multiple root (x⁴ + y⁴) converges only linearly, so 60 steps. Known limits: a seed landing exactly on a line of critical points reports that one point, other lines are missed (singular Hessian); a point no seed reaches is missed.
- **Classifying.** `critical.rs` (top, rank 7; `CriticalSurface::new(&Equation)`, `.find(x_range, y_range)`), reusing `hessdet::Verdict`. D ≈ 0 means |D| ≤ 1e-8·max(local Hessian, the median Hessian size over the seeds)²: the median is what lets x⁴ + y⁴ say "test fails" while 1e-6(x² + y²) is still a min.
- **Command.** `critical(f)` (`Command::Critical(text)`, like `solve(`; f a function name, an expression or an equation) prints a header with the range (`critical points in -10 ≤ x ≤ 10, -10 ≤ y ≤ 10, approximate:`; `no critical points found in …`) then `(x, y) ≈ (1, 0), z ≈ -2: min`, six significant digits. The range is `ViewState::range_in(axis)` (the fixed range, else ±10), so a panned or auto-fitted camera is not seen, as in 7c. Code in `document/src/critical_points.rs`.
- **Subplot.** `critical points` is `Style::Critical` / `PlotKind::Critical` over `Source::Equation`, built by `Plot::new` (refused when the search is estimated over `MAX_PLOT_COST`: `CriticalSurface::cost`, 10 typical steps per seed). `Subplot` moved to `document/src/subplots.rs` and `VectorArrows` to `vector_arrows.rs`, to keep `actions.rs` and `plot.rs` under their length ratchets.
- **Drawing.** `render/meshes/critical.rs`: a `Place::Dot` label and a `Place::AboveLeft` word per point, no vertices; 3D at (x, y, f), 2D flat in the plane of the surface's inputs, over the sampling window (so panning does not search again; the frame cache is the "recompute when inputs change"). A note under the line says "no critical points found in …" or that the list was cut at 100. No hover readout line.
