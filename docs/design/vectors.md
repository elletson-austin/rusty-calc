# Step 9a: vector functions and their arrows

Status: decided; nothing built · Front: S (Step 9; the first slice of R3's typed results) · Touches: mathcore (the top: a shaped definition, evaluating it), document (reading a definition whose body is a tuple, the `arrows` subplot, `show`), render (arrows in 3D, colored by size), app (the row's "+" menu)
Dates: discussed and decided 2026-12-03

The first slice of Step 9, asked for by the user: type `F(x, y, z) = (x, y, z)`, get its
values, and see the field as arrows in the 3D box. It builds on O3's decisions
(`values.md`), which already settle what a vector function is; this file adds what the
user decided for the slice, and its scope.

## What O3 already settled

- A vector function is a **shaped value** (decisions 1, 3): `F(x, y, z) = (x, y, z)` is
  ℝ³ → ℝ³, a struct above `Expr` holding its parameters and one scalar `Expr` per
  component. `Expr` doesn't change, so this slice can be built beside Step 7's `Expr`
  work (ROADMAP, "Collisions").
- Operations go component by component into ordinary `Expr`s (decision 3); evaluating
  F at a point is one of them.
- Naming never draws (decision 9, E1): a definition line defines; drawing is a subplot
  style under it (R1), as `arrows` already is under an ODE system (5c).
- A value is drawn by its type; a vector field's default style is arrows (decision 12).
- Components: `F(1, 2, 3).x`, `.y`, `.z` (decision 11).

## Decisions (2026-12-03, the user's, in a menu)

1. **Vectors are written in parentheses**, `F(x, y, z) = (x, y, z)`, as `values.md`
   wrote and Desmos does; one notation for points and vectors. (Offered: angle brackets
   `<x, y, z>` and ⟨x, y, z⟩, the recommendation; angle brackets only. Turned down: `<`
   would also be less-than, in guards and Step 7's piecewise braces.)
2. **Arrows in 3D fill the box on a grid, their length by the field's size, colored by
   |F|; `normed` makes them all one length** (color still shows |F|). The longest arrow
   fits a grid cell; `density n` changes the grid (a default near 7×7×7, measured when
   built). Like Stewart's and GeoGebra's pictures. (Offered: one length always; arrows
   only on a slice z = c.)
3. **The slice is vector functions and their arrows**: ℝ² → ℝ² and ℝ³ → ℝ³ definitions,
   evaluating them (`show F(1, 2, 3)` → `(1, 2, 3)`), components, arrows in 2D and 3D.
   Not in this slice (offered, not chosen now): named constant vectors and points
   (`v = (1, 2, 3)`, R2's named points), field operations (div, curl, |F|, dot and cross
   products, `g = grad(f)` as a value), space curves through the vector syntax.

## The design (to refine when building)

- **Reading.** A definition `F(params) = (e₁, …, eₖ)` whose body is a tuple
  (`parametric.rs`'s `split_tuple`) with k = the number of parameters, 2 or 3, is a
  vector field. One parameter with a tuple body stays today's parametric curve. Any other
  count (ℝ² → ℝ³, a parametric surface) is a clear message for now. Each component is
  worked out like a scalar definition's body (definitions inlined, sliders as values).
- **Evaluating.** `F(1, 2, 3)` is the tuple of its components at the point; `show` prints
  it as `(1, 2, 3)`, each component simplified like `show` does now. `F(a, b, c).x`
  is a scalar and can be used inside formulas; F itself inside a scalar formula is a type
  error saying so ("F is a vector field; use F(…).x", decision 14's ⚠ on that line).
- **Drawing.** Under F's row, an indented `arrows [normed] [density n]` line (the row's
  "+" menu offers it, like `slopes` and `arrows` under a system). ℝ² → ℝ²: the plane in
  the 2D view, the box's floor in 3D, like gradient arrows (M4). ℝ³ → ℝ³: a grid filling
  the 3D box; in the 2D view a ⚠ saying it's drawn in 3D. Arrows where a component is
  undefined are skipped. The color scale's ends are the smallest and largest |F| on the
  grid; the readout on hover gives F at the arrow's tail.
- **Reuse.** The gradient's arrows (M4) and a system's arrows (5c) already draw ℝ² → ℝ²:
  the 3D arrows extend the same mesh code, one home, not a third copy. `gradient` under f
  stays a shortcut (decision 13); once `g = grad(f)` is a value (a later slice) it's this
  same drawing.
- **The file format.** A vector definition is saved as its text already; `arrows`' words
  follow the style rule (trailing words, `script.rs`'s round trip in `PIECES`).

## Later slices of Step 9

Named constant vectors and points; field operations (div, curl, |F|, dot, cross, grad as
a value); space curves `r(t) = (…)`; matrices (`values.md`'s grid transformation, the
generic `Matrix<K>` in Todos); D2's Jacobian and R3's typed results throughout.
