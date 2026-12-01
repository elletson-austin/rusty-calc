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
      (Step 5a–5c, docs/design/odes.md); second-order phase planes (`… phase`, 5d)
- [ ] Particles and the Lorenz demo drawn (5e)
- [ ] Linear algebra: vectors, matrices as transformations of the grid (ROADMAP Step 9)
  - [ ] A generic `Matrix<K>` (determinant, inverse, row reduction, rank written once):
        `Matrix<Rational>` for exact answers (`rref`), `Matrix<f64>` for numeric ones,
        `Matrix<ModP>` for the modular methods; D2's Jacobian builds on it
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
      Maybe generic, depending on Step 8's design (complex.md): `Complex<f64>` as another
      evaluator `Scalar`, and exact ℚ(i) as a `Field` for `Poly<K>` (C4b's ℂ roots, trig
      through e^(ix))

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
- [ ] Guards decided by intervals with rational ends (sin(1) ≠ 0, π − 3 > 0): an
      `Interval` number type for the evaluator's `Scalar` trait (as `Dual` is), so any
      expression gets bounds from the same code; also guaranteed bounds for plots
- [x] Big integers: exact numbers up to 2^32768 (I3a, cas/i3-risch.md)
- [ ] Arithmetic modulo a prime as a field: a `ModP` type for I3b's `Field` trait, so
      `solve_mod` is Gauss–Jordan over `ModP` and `gcd_mod` is `Poly<ModP>::gcd` (two
      algorithms written twice today, over ℚ and mod p, each written once); with I3b

## Integration (front I, docs/design/cas/c3-integration.md)
- [x] Antiderivatives: `integrate(f, x)`, `integrate(f)` (the table, u-substitution, by
      parts, partial fractions; ln|x|, no + C), checked by differentiating in the tests
- [x] Exact definite integrals where f and the answer are defined everywhere
      (`integrate(x^2, x, 0, 1)` is `1/3`), numeric otherwise
- [x] Trig powers (I2, docs/design/cas/i2-trig-powers.md): sinᵐcosⁿ, tanᵐsecⁿ, cotᵐcscⁿ by
      reduction formulas for every power, odd ones too; product-to-sum for different
      angles (sin 2x·cos 3x); each rule cites Stewart by section
- [ ] sin, cos, tan at multiples of π exactly (sin(π) = 0), so ∫₀^π sin²x prints `pi/2`,
      not `(pi - sin(pi)*cos(pi))/2` (Canon's `exact_value` knows only 0 today)
- [ ] Trig powers beyond I2: x·sin²x (parts after reduction), sin²(2x)·cos(3x), sec·csc
- [ ] A quadratic to a power: 1/(1 + x²)², by the reduction formula
- [ ] Show the steps: a `steps` command (the integrator already records them)
- [ ] Exact ∫₁² 1/x = ln 2: f undefined only outside [a, b], with the interval bounds above
- [ ] The Risch algorithm (I3, docs/design/cas/i3-risch.md): the fallback after SIN that
      finds the antiderivative or proves there's none, for rational functions and towers
      of exp and ln (no tan, no roots)
  - [x] I3a: big integers
  - [ ] I3b: generic `Poly<K>` over a `Field` trait (today's `Poly` becomes
        `Poly<Rational>`, unchanged), subresultants
  - [ ] I3c: rational functions decided (Hermite, Lazard–Rioboo–Trager, ln/atan or
        `RootSum`); then judge whether to go on
  - [ ] I3d–I3f: the tower, the ln and exp cases ("e^(x^2) has no elementary
        antiderivative")

## Derivatives (front D, docs/design/derivatives.md)
- [x] Dual numbers: derivatives' values at points from the evaluator (gradient arrows,
      tangent slopes); gradients of `min`/`max` draw
- [x] No derivative at a kink: `diff(abs(x))` is `sign(x) {x ≠ 0}`, no tangent at |x|'s corner
- [ ] The Jacobian as the one derivative: `jacobian(F)`, ∇, div, curl, the Hessian (with Step 9)
- [ ] Bug (found 2026-11-30, 20 000-case property run): `exp((3^2)^3)*x^0`, the dual pass
      gives NaN (e⁷²⁹ = ∞ times 0) where `diff` gives 0; `dual_numbers_agree_with_diff`
      fails on it. Not persisted to the regressions file, so the fast tier stays green.
