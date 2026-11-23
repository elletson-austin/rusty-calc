# Todos

The live todo list (moved here from the Python version, which is frozen). One task per
session. ROADMAP.md has the plan and the "done when" for each step; its **"Start here"**
section says what's next. The Python version's DESIGN.md still explains the vision and
principles.

**Next: the user's pick from ROADMAP "Start here" (open items).** Stage R1 (the editor,
E1–E4), `hessdet` (M5) and the M6 polish (M6a–d, ending with regions) done 2026-11-22.

## Architecture (in order; details in ROADMAP.md)
- [x] Port to Rust (P0–P6), with parity tests against the Python version
- [x] Step 2: Save and open as command scripts (`.calc` files)
- [x] Step 3: Frame plan and cameras as data (fixes 2D→3D zoom carry-over)
- [x] Step 4: Definitions, sliders, parametric curves
- [ ] **Revision R: operations vs plotting.** Operations (gradient, tangent plane, …) apply to
      a function and give a typed result (a function, vector field, point or number); plotting
      shows a result by its type (a function as a graph or contours, a vector field as
      arrows). Functions are defined once. In stages:
  - [x] R1: one function, many plots (the editor: R1a, E1–E4)
  - [ ] R2: named points
  - [ ] R3: typed results (with Step 9)
- [ ] Step 5: ODE systems in mathcore; Lorenz becomes a preset (with the ODE course)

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
- [ ] Critical points of a surface, classified by the second derivative test (needs `solve`)
- [x] Tangent plane to a surface at a point: `tangent z = f at (a, b)`, and `tangent(f, a[, b])`
- [x] Tangent line to a curve: `tangent y = x^2 at 1`
- [x] Drag a tangent's point (along the surface in 3D, along the curve in 2D)
- [x] Points: `(1, 2, 3)`, `(a, b)`; drag them (2D, and level in 3D with the wheel for height)
- [x] Axis labels (x, y, z) and tick numbers in the 3D view (on the edges facing the camera)
- [x] Color surfaces by height: `plot colormap` (a viridis-like ramp over the box's height)

## Next semester
- [ ] General ODE systems (dx/dt = …), with Lorenz as a preset; slope fields, phase portraits
- [ ] Linear algebra: vectors, matrices as transformations of the grid (ROADMAP Step 9)
- [ ] Sequences and series: partial sums, convergence (ROADMAP Step 7a)

## Math core (ROADMAP Steps 6–8)
- [x] gamma, lgamma, digamma, polygamma
- [x] `x!`
- [x] The trig family: asec acsc acot, sech csch coth, asech acsch acoth
- [ ] erf/erfc, beta
- [ ] Bessel J
- [ ] `sum(f, n, a, b)` and `product`: partial sums, convergence
- [ ] `taylor(f, x, a, n)`: Taylor polynomials beside the function
- [ ] `solve`: roots and intersections
- [ ] `piecewise(cond, a, b)` and comparisons
- [ ] Complex numbers, opt-in: `i`, complex `show`, a complex-plane view with domain
      coloring, modulus surfaces in 3D. Real plots unchanged. Complex constants with an
      explicitly chosen complex slider (two sliders: real part and imaginary part).

## Polish
- [x] 2D hover readout: cursor coordinates, curve values (with a dot), f(x, y) of surfaces/contours
- [x] Save/load a scene to a file
- [x] Undo and redo
- [x] `remove`, "already plotted" and contour updates match plots by meaning, not exact text
- [x] Hide/show toggle per plot (click the row's color dot; `hide`, `unhide`)

## Homemade CAS (ROADMAP Track C; whenever it's fun)
- [ ] Canonical forms: flatten, order and collect terms (so `x + 1` and `1 + x` match), exact
      rational coefficients, guards that keep cancelled holes ("for x ≠ 0"). The form
      itself is built (C1c, 2026-11-23); `simplify` and plot matching don't use it yet
- [ ] Polynomials: expand, factor the easy cases, square-free factoring, partial fractions
- [ ] Symbolic integration of basic forms (u-substitution, by parts, partial fractions),
      checked by differentiating, with the numeric integral as the fallback
- [ ] Solving linear and quadratic equations symbolically; linear systems
- [ ] Trig identities (sin² + cos² = 1) by polynomial reduction
