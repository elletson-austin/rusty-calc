# Unifying ideas

Status: ideas, to weigh when their steps are designed; U1 and U2 taken up · Front: U · Touches: —
Dates: recorded 2026-11-21; U1, U2 taken up 2026-11-25

Taken up so far (2026-11-25, front D, `design/derivatives.md`): **U2 is built** as D1, dual
numbers for derivatives at points (one direction per pass; the rules come from `diff`);
**U1 is a design**, D2, to build with Step 9's matrices. U7's interval bounds are a later
Track C item (deciding guards, and exact ∫₁² 1/x).

Moved from ROADMAP.md word for word.

## Unifying ideas (to build on; recorded 2026-11-21)

Each is the same kind of move as "a type is a shape (n, m)": find the one thing several
features secretly are, and build that once. None is scheduled on its own; each says which
step it belongs to, to be weighed when that step is designed.

- **U1. The Jacobian is the one derivative** (for R3, with Step 9's matrices). For a map
  ℝⁿ → ℝᵐ, J is the m×n matrix of partials, and its size *is* the shape. Most of
  multivariable calculus is J plus a little linear algebra: ∇f is J of a one-output map
  (transposed); the tangent line or plane is f(p) + J(p)(x − p) (what `linearize` does);
  the directional derivative is J·u; divergence is J's trace; curl comes from J − Jᵀ; the
  Hessian is J of ∇f, so `hessdet` is det(J(∇f)). Five operations become one, plus matrix
  arithmetic.
- **U2. Dual numbers: exact derivatives for free** (for Step 8's generic evaluator). Evaluate
  with a + bε, where ε² = 0: f(x + ε) = f(x) + f′(x)ε, so one evaluation gives the value and
  the exact derivative, with no symbolic `diff` and no growing expressions. The same
  `Scalar` trait as Step 8's complex numbers, implemented by f64, `Complex` and `Dual`.
  Gradient fields and Jacobians get faster, and can't fail where `diff` does (`min`, `max`).
- **U3. Implicit equations are contours** (for R1/R3, and Step 7). `x^2 + y^2 = 1` is the
  level-0 contour of x² + y² − 1, so implicit curves come from the marching squares that
  exist. In 3D, an implicit surface (x² + y² + z² = 1) is the same one dimension up
  (marching cubes): an isosurface of a (3, 1) map.
- **U4. A graph is a parametric surface** (for R3, and rendering). z = f(x, y) is the map
  (x, y) → (x, y, f(x, y)), so graphs (2, 1) and parametric surfaces (2, 3) can share one
  surface renderer, and curves (1, 1) and (1, 3) one curve renderer.
- **U5. Evaluating at a point is composition** (for R2/R3). A point is a map with no inputs,
  (0, n), so f(P) is f after P. One operation, composition (with its shapes checked:
  n outputs into n inputs), covers evaluation, substitution and chains like f(g(t)).
- **U6. An ODE is a vector field** (for Step 5). y′ = F(x, y) is the field (1, F(x, y)), shape
  (2, 2), so a slope field is "plot a vector field as arrows" (M4, normed), and a system
  x′ = F(x) is a vector field whose solution curves are its flow.
- **U7. Interval arithmetic: honest bounds** (for Step 7's `solve`, U3's implicit plots, and
  curve breaking). Evaluate f over an interval to get guaranteed bounds on its values there:
  "can this cell contain a zero?" (reliable implicit plots and root finding), "is there an
  asymptote here?" (curve breaking that a sampled midpoint can't fool).
