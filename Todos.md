# Todos

The feature checklist (moved here from the Python version, which is frozen). One task per
session. What's next is ROADMAP.md's **"Start here"**; each feature's design is in
`docs/design/`. The Python version's DESIGN.md still explains the vision and principles.

## Architecture (in order; details in docs/design/)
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
- [x] ODE systems in prime notation (`x' = y, y' = -x`), RK4 with Euler/RK2 on request;
      solution curves (`from (1, 0)`), slope fields and arrows (`slopes`, `arrows [normed]`)
      (Step 5a–5c, docs/design/odes.md)
- [ ] Second-order phase portraits (`phase`, 5d); particles and the Lorenz demo drawn (5e)
- [ ] Linear algebra: vectors, matrices as transformations of the grid (ROADMAP Step 9)
- [ ] Sequences and series: partial sums, convergence (ROADMAP Step 7a)

## Math core (docs/design/special-functions.md, complex.md; ROADMAP Step 7)
- [x] gamma, lgamma, digamma, polygamma
- [x] `x!`
- [x] The trig family: asec acsc acot, sech csch coth, asech acsch acoth
- [x] erf/erfc, beta
- [x] Bessel J (`besselJ(n, x)`, whole n)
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

## Homemade CAS (docs/design/cas/; whenever it's fun)
- [x] Canonical forms: flatten, order and collect terms (so `x + 1` and `1 + x` match), exact
      rational coefficients, guards that keep cancelled holes ("for x ≠ 0"); `simplify` and
      plot matching use them (C1)
- [x] Polynomials: expand, factor the easy cases, square-free factoring, partial fractions
      (C2: `expand`, `factor`, `apart`)
- [x] Guards with no variables decided exactly, never in floats (O2: `sin(pi)/sin(pi)` keeps
      its hole)
- [ ] Solving linear and quadratic equations symbolically; linear systems (C4). C4a done:
      `solve(x^2 = 2, x)`, polynomials over ℝ; next ℂ roots, families in n ∈ ℤ, systems
- [ ] Trig identities (sin² + cos² = 1) by polynomial reduction (C5)
- [ ] Guards decided by intervals with rational ends (sin(1) ≠ 0, π − 3 > 0)

## Integration (front I, docs/design/cas/c3-integration.md)
- [x] Antiderivatives: `integrate(f, x)`, `integrate(f)` (the table, u-substitution, by
      parts, partial fractions; ln|x|, no + C), checked by differentiating in the tests
- [x] Exact definite integrals where f and the answer are defined everywhere
      (`integrate(x^2, x, 0, 1)` is `1/3`), numeric otherwise
- [ ] Trig powers: sinᵐ·cosⁿ, tan² (odd powers by substitution, even by half-angle)
- [ ] A quadratic to a power: 1/(1 + x²)², by the reduction formula
- [ ] Show the steps: a `steps` command (the integrator already records them)
- [ ] Exact ∫₁² 1/x = ln 2: f undefined only outside [a, b], with the interval bounds above

## Derivatives (front D, docs/design/derivatives.md)
- [x] Dual numbers: derivatives' values at points from the evaluator (gradient arrows,
      tangent slopes); gradients of `min`/`max` draw
- [x] No derivative at a kink: `diff(abs(x))` is `sign(x) {x ≠ 0}`, no tangent at |x|'s corner
- [ ] The Jacobian as the one derivative: `jacobian(F)`, ∇, div, curl, the Hessian (with Step 9)
