# C3: symbolic integration

Status: decided (design), not built · Front: C · Touches: mathcore (cas/integrate.rs, work_out.rs, cas/apart.rs), document (help text)
Dates: discussed and decided 2026-11-25

Track C's third item (`decisions.md`): antiderivatives of basic forms, as Moses's SIN did.

## Where it starts

`integrate(f, t, a, b)` is a definite integral, always numeric (64-node Gauss–Legendre,
`numeric/quadrature.rs`); `diff` of one uses the fundamental theorem. There is no
antiderivative. `apart` (C2) was built for this step.

How others do it: Mathematica runs the full Risch algorithm plus heuristics; Rubi applies
~6 700 rewrite rules, the way a person would; SymPy tries a table, then `manualintegrate`
(u-substitution and parts, as a student would, which can list its steps), then Risch, then
special functions; Maxima began from SIN. Desmos has no antiderivatives, only numeric
definite integrals. Risch (deciding whether an elementary antiderivative exists) is out of
scope.

## Decisions (2026-11-25, the user's, in menus)

1. **`integrate(f, x)` is the antiderivative, anywhere a formula goes:** `show` it, plot it,
   define `F(x) = integrate(f, x)`. Worked out when the line is read (in `work_out`, like
   `factor` and `apart`), so what follows sees only the result. **A definite integral is
   exact when it can be**, F(b) − F(a): `integrate(x^2, x, 0, 1)` is `1/3`. Rejected:
   antiderivatives only (definite integrals staying numeric); only in `show`.
2. **Over ℝ, no + C:** ∫1/x = `ln(abs(x))`, valid on both sides of 0 (everything is over ℝ
   unless something says otherwise, `values.md` decision 8). The result is one
   antiderivative, a function to plot, as SymPy and Mathematica print it. Rejected: "+ C"
   in `show`; SymPy's `log(x)` (undefined for x < 0 over ℝ).
3. **When nothing is found, say so:** an error on the line, "no antiderivative found for
   e^(x^2) (it may have none in elementary functions)". These methods can't tell "none
   exists" from "not found", and the message says which it can't tell. The definite form
   still works, numerically. Rejected: falling back to a numeric ∫ from a base point (the
   base point is a guess, and the result would look like a formula).
4. **Steps recorded, shown later:** each method records what it did (u = x², by parts with
   u = x, dv = eˣ dx, partial fractions, a table entry), but only the answer is shown for
   now; a `steps` command can come later without changing the integrator. Rejected: steps
   from the start; answers only, ever.
5. **An exact definite integral only where f is defined everywhere:** F(b) − F(a) is
   right only if f is continuous on [a, b] (∫₋₁¹ 1/x² is not −2: it diverges). So it's used
   when the integrand has no place it's undefined (no guards: polynomials, sin, cos, exp,
   atan, …), for any bounds, numbers or variables (`integrate(cos(t), t, 0, x)` is
   `sin(x)`); everything else stays numeric as today (∫₁² 1/x is 0.693…, though ln 2 is
   right). Deciding [a, b] avoids the trouble needs bounds on where f is defined: a later
   step, with Track C's intervals. Rejected for now: finding where f's conditions fail by
   exact roots, for number bounds.
6. **SIN's core, in the first version:** linearity and a table; derivative-divides
   (u-substitution); integration by parts for polynomial × eˣ/sin/cos, and for ln, atan,
   asin; rational functions by `apart` (linear factors → ln and powers; irreducible
   quadratics → ln and atan). Later steps can add trig powers (sinᵐ·cosⁿ) and trig
   substitution. Rejected for now: table and u-substitution only; trig powers too.
7. **Answers are checked in the tests, not at run time:** the property tests differentiate
   every antiderivative and compare it with the integrand (Track C's oracle: exactly by
   simplifying, else at seeded random points); at run time the answer is trusted. Rejected:
   checking each answer as it's computed (a rule's bug would become "not found" instead of
   reaching the user, at the cost of a diff per integral).

## The design (to refine when building)

```text
cas/integrate.rs   antiderivative(f, x) → Result<Integrated>
                   Integrated { result: Expr, steps: Vec<Step> }
                   methods tried in order, each a pure function (f, x) → Option<…>:
                     1. constants out, sums term by term (linearity)
                     2. the table (xⁿ, 1/x, eˣ, aˣ, sin, cos, sec², 1/(1+x²), 1/√(1−x²), …,
                        each also with a linear argument ax + b)
                     3. derivative-divides: for each subexpression u, if f/u′ has no x
                        outside u, integrate in u and put u back
                     4. by parts (tabular for polynomial × eˣ/sin/cos; ln, atan, asin as
                        u with dv = dx)
                     5. rational functions: apart, then each partial fraction by the table
                        (completing the square for an irreducible quadratic)
work_out.rs        integrate(f, x) → antiderivative; integrate(f, t, a, b) → F(b) − F(a)
                   when f has no guards and F is found, else Expr::Integrate (numeric)
```

- **The variable is given**, as for `diff`: `integrate(f, x)`; `integrate(f)` when f has
  exactly one variable, like `diff(f)`.
- **Guards:** the antiderivative keeps the integrand's (C2c′): ∫ x/x is `x {x ≠ 0}`.
- **Bounded:** recursion (u-substitution and parts call the integrator again) has a depth
  limit and a work budget, like `expand`; past it, "not found".
- **Tests:** examples from a Calc II table; the property that differentiating the answer
  gives back the integrand, on random integrands made by differentiating random functions
  (so an answer is known to exist), with the share found measured; definite integrals
  equal to the numeric ones where both exist.
