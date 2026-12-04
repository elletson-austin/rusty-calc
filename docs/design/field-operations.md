# Step 9b: field operations

Status: decided; nothing built · Front: S (Step 9; R3's typed results, D2's first uses) · Touches: mathcore (lang/ for the `nabla` word; the top: the operations on vector fields, worked out while parsing), document (reading a definition whose body is an operation), render (nothing new: 9a's arrows)
Dates: discussed and decided 2026-12-04

The second slice of Step 9, after 9a (`vectors.md`): the operations of a vector calculus
course on 9a's vector fields. Each one is worked out while parsing into ordinary `Expr`s,
one per component, like `hessdet` (O3's decision 3: operations go component by component).

## Decisions (2026-12-04, the user's, in menus)

1. **Results are defined like 9a.** `G(x, y, z) = curl(F)` (or `∇×F`) reads as a vector
   field: arrows under it, `show G(1, 2, 3)`, `G(…).x`. `d(x, y, z) = div(F)` is an
   ordinary scalar function. `|F|` and `F·G` can be used inside any scalar formula. A bare
   `curl(F)` row draws nothing (naming never draws, `values.md` decision 9). (Offered:
   bare rows drawing arrows too.)
2. **The 2D curl is the scalar ∂Q/∂x − ∂P/∂y** for F(x, y) = (P, Q): Stewart's scalar
   curl, the k-component, what Green's theorem uses. (Offered: an error; the vector
   (0, 0, …).)
3. **Typed as words; the symbols are the display's** (revised 2026-12-04 by the display
   design, `display.md` decision 3; first decided as "named functions and symbols
   both"). You type `div(F)`, `curl(F)`, `grad(f)` or `nabla f`, `norm(F)` or `|F|`,
   `dot(F, G)`, `cross(F, G)`; the typeset column shows ∇·F⃗, ∇×F⃗, ∇f, ‖F⃗‖, F⃗·G⃗,
   F⃗×G⃗. No `∇`, `·` or `×` is typed. `nabla` is a reserved word (like `pi`);
   `nabla f` (nabla then a scalar function's name) is `grad(f)`.
4. ~~`·` and `×` are read by type~~: withdrawn with decision 3's revision (nothing types
   `·` or `×`); `*` stays the only multiplication.

## The design (to refine when building)

- **Operations.** For F = (P, Q[, R]) over (x, y[, z]): `div` → ∂P/∂x + ∂Q/∂y (+ ∂R/∂z),
  a scalar; `curl` → in ℝ³ the vector (∂R/∂y − ∂Q/∂z, ∂P/∂z − ∂R/∂x, ∂Q/∂x − ∂P/∂y), in
  ℝ² the scalar of decision 2; `grad(f)` → the vector of f's partials in the definition's
  parameters (`g(x, y) = grad(f)`: f's variables must be among them); `norm` → √(ΣFᵢ²);
  `dot` → ΣFᵢGᵢ; `cross` → ℝ³ only. Each partial from `diff`; each component simplified.
  Arguments are named vector fields (or, for `grad`, a named scalar function or a
  formula); fields of different dimensions in `dot`/`cross` are a clear message.
- **Types.** An operation's result is a vector or a scalar; a vector result inside a
  scalar formula is 9a's type error ("… is a vector field; use ….x"); a vector body with
  the wrong number of components for the definition's parameters says so.
- **Words.** `nabla` is a reserved word: `nabla f` reads as `grad(f)`. `|F|` with F a
  vector field is `norm(F)`, `abs` otherwise. Where the type isn't known in the parser,
  the choice is made where definitions are resolved (work_out), not by guessing in the
  grammar. How each displays is `display.md`'s.
- **`gradient` under f** stays a shortcut (`values.md` decision 13); `g = grad(f)` with
  `arrows` under it is the same drawing.
- **Bounds.** The partials are `diff`'s, bounded as it is; a stress case for the deepest
  F and for curl of curl of curl.

## Later

Vector arithmetic (F + G, c·F), line and surface integrals, the Jacobian as D2's one
derivative, named constant vectors and points.
