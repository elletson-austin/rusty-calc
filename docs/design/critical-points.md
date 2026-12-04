# Critical points of a surface

Status: decided; nothing built · Front: S (multivariable calculus) · Touches: mathcore (numeric/: a 2D root search; the top: classifying by the second derivative test), document (the `critical points` subplot, the `critical` command, help), render (dots and their labels), app (the row's "+" menu)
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
