# Step 9b: field operations

Status: built (2026-12-04; see "Step 9b as built") · Front: S (Step 9; R3's typed results, D2's first uses) · Touches: mathcore (lang/ for the `nabla` word; the top: the operations on vector fields, worked out while parsing), document (reading a definition whose body is an operation), render (nothing new: 9a's arrows)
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

## Step 9b as built (2026-12-04)

- **Where.** `mathcore/src/vectors/operations.rs` (rank 0 among the top files; pure: `FieldOp`,
  `Operand::{Vector, Scalar}`, `apply`) is the mathematics, each partial from `diff`, each
  component simplified, size and depth checked. `work_out.rs` finds the operands.
- **Operands without touching the grammar.** Before reading, `lang/components.rs`'s
  `rewrite_operands` marks each bare defined-function name inside an operation's arguments
  with a modifier letter (`div(F)` is read as `div(Fᵛ)`, a name, so the reader accepts it),
  writes `nabla f` / `nabla (…)` as `grad(fᵛ)` / `grad(…)`, and `|F|` with F a vector field as
  `norm(Fᵛ)`: decided there, where the definitions are known. `WorkOut::operand` turns a
  marked name into the field or function, a nested operation into its result (so
  `div(curl(F))`, `curl(grad(f))` compose), anything else into a scalar formula.
- **A definition whose whole body is `curl(F)`, `cross(F, G)`, `grad(f)` or `nabla f`** is a
  vector field: `Definition::vector_length` counts its components from its parameters (3 for
  curl/cross in three parameters; 2 or 3 for grad), before anything is resolved, so the field
  is a name for others. Its components are renamed to the definition's parameters
  (`G(a, b, c) = curl(F)`), `grad` takes its partials in them (a function's extra variable is
  an error, a missing one a 0 partial). `div`, `norm`, `dot`, and the 2D `curl` give scalars,
  usable in any formula; a vector in a scalar formula is a message (`curl() gives a vector
  field, not a number: …`).
- **Bare rows.** `curl(F)` on a row of its own reads as an `Item::Function` that draws
  nothing and has no "+" menu (`mathcore::vector_operation_value`); `arrows` under it is the
  usual error. A bare `div(F)` is an ordinary formula row.
- **Reserved.** `div curl grad norm dot cross nabla` are built-in names (the tokenizer's
  list), so they can't be defined; this changes how a run of letters splits (`dot` is no
  longer d·o·t).
- **Choices.** Operations apply only to named fields/functions, formulas (grad), and nested
  operations; not to `F(1, 2, 3)` calls. A field's own variable names are used when an
  operation is inside a scalar formula (`d(u, v) = div(F)` with F(x, y) says unknown
  variables); in a whole-body definition they are renamed. `|F|` works for a bare field name
  only.
- **Tests.** `mathcore/tests/field_ops.rs`, `document/tests/field_operations.rs`, the property
  `curl_of_grad_and_div_of_curl_vanish`, and the stress case
  `field_operations_on_the_deepest_fields_are_bounded`.

## Later

Vector arithmetic (F + G, c·F), line and surface integrals, the Jacobian as D2's one
derivative, named constant vectors and points.

## `show` of the plane's curl (2026-12-23)

`show curl(F)` in space already wrote the vector out (R3c). In the plane the curl is a
scalar, and `show` said "curl(F) is a scalar, not a vector field"; now it is `show`'s like
`div(F)`: `curl(F) = 2*x + 1` (`document/src/vector_rows.rs`).

## A scalar operation in a definition's own names (2026-12-23)

`d(u, v) = div(F)` with F(x, y) said "unknown variable(s) x, y" (`norm` too; a divergence
that came out a number went through). A vector result was already renamed
(`G(a, b, c) = curl(F)`); now a scalar one is too: `div`, `norm`, `dot` and the plane's
`curl` of a named field, in a whole body, a formula or a component
(`work_out/field_out.rs`, `in_parameters`).

- **By position**, as the vector case and a call are: the field's k-th variable is the k-th
  parameter, so `p(y, x) = div(F)` is div F at (y, x), where it was read by name before.
- With another number of parameters the field's names must be among them
  (`w(x, y, z) = div(F)` of F(x, y) still reads); else an error naming the variables.
- A formula's variables are its own: `norm(grad(u*v))` isn't renamed.
- `work_out.rs` passed the 800-line cap: the field operations moved to `work_out/field_out.rs`.
