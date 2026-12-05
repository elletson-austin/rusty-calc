# Step 9, the rest: points, vectors and matrices as values

Status: decided; nothing built · Front: S (Step 9; R2 named points and R3 typed results fold in; D2's Jacobian builds on it) · Touches: mathcore (the top: shaped values and their arithmetic; lang/ for `[[…]]`, `[…; …]` and `vector`), document (reading a definition whose value is a point, vector or matrix; the `dot`, `arrow`, `eigen`, `morph` lines), render (arrows from a point, the moved grid, eigen lines), typeset (matrices, vectors), app (the row's "+" menu, dragging a named point)
Dates: discussed and decided 2026-12-04
Checked by: none (a design only)

The slices of Step 9 after 9a (vector fields, `vectors.md`) and 9b (field operations,
`field-operations.md`): constant points, vectors and matrices as values, for next
semester's linear algebra (DESIGN.md: vectors, matrices as transformations of the grid,
eigenvectors). Builds on O3 (`values.md`): a value is a shape over a number set, shapes live
above `Expr` (decision 3), a name can hold any value (9), components `P.x` and entries
`A[1, 2]` (11), a drawing is a value plus a style (12). The options were shown as mockups
(https://claude.ai/artifact/BJXP91C6XrPw6KXxg3XifH).

## Decisions (2026-12-04, the user's)

1. **A matrix is typed as nested rows, `[[1, 2], [3, 4]]`; `[1, 2; 3, 4]` is read as the
   same matrix.** A line is saved as typed, so both forms round-trip; what the app writes
   itself (`show` in the log) uses nested rows. (Offered and turned down: `matrix((1, 2),
   (3, 4))`.) This is what `display.md` already assumed.
2. **`[1, 2, 3]` (no inner brackets, no `;`) is an error for now**, saying how to write a
   row (`[[1, 2, 3]]` or `[1, 2, 3;]`): kept free for lists later (solve's roots as values).
3. **How a value is written says whether it is a point or a vector.** values.md's "a tag
   only if that ever matters": it matters for drawing, so the tag is added.
   - `P = (2, 1)`: a bare tuple is a **point**; drawn as a dot by default.
   - `v = vector(2, 1)`: a **vector**; drawn as an arrow from the origin by default.
   - `ihat`, `jhat`, `khat` are built-in vectors, so `2*ihat + jhat` is a vector.
   - The drawing line can override: `arrow [from Q]` under a point, `dot` under a vector.
   (Offered: one kind, the drawing line alone decides, which was recommended; words on
   both, `point(…)` and `vector(…)`.)
4. **Arithmetic keeps the tag**, permissively (the user's choice, like Desmos's points):
   vector ± vector, number·vector → vector; point ± vector, vector + point → point;
   **point ± point and number·point → a point** (point − point too: the user's call,
   so the arrow from Q to P is written `vector(P - Q)` or drawn `arrow from Q` under P).
   Matrix·vector → vector, matrix·point → point (a transformation moves points).
   `vector(P)` turns a point into a vector with the same components.
5. **Plotting a matrix draws the moved grid**: the grid after A over the grey one, with
   where î and ĵ land (A's columns). Extras are lines of their own under the matrix, offered
   by the row's "+": **`eigen`** (the real eigenvector lines through the origin, each with
   its λ; complex eigenvalues are said on the line, nothing drawn) and **`morph t`** (the
   grid at (1 − t)I + tA, t a slider from 0 to 1). (Offered: the unit square's image as an
   area for det, recommended; not chosen.)

Chosen by Claude as recommended, the user not objecting (change freely):

6. **The hats' size follows the hats used**: an expression with only `ihat`/`jhat` is 2D
   (`2*ihat + jhat` = vector(2, 1)); `khat` anywhere makes it 3D, and a 2D vector meeting
   a 3D one is padded with 0. A plane problem never turns 3D by accident.
7. **`vector(…)` builds a vector; `vec(v)` stays a display mark** (an arrow over a name,
   round 7), not an alias.

## The design (to refine when building)

- **Values.** O3's shaped value above `Expr`: a point or vector is k scalar `Expr`s and its
  tag; a matrix m×n of them (rows of equal length, else a clear message). Entries may use
  sliders and parameters (`R = [[cos(t), -sin(t)], [sin(t), cos(t)]]`). Operations go
  entry by entry into ordinary `Expr`s, each simplified by Canon (O3 decision 3), so
  results are exact where the entries are.
- **Operations** (words, like 9b; the display shows the notation): `A*B`, `A*v`, `+`, `−`,
  number·A; `det(A)`, `inverse(A)` (with `{det ≠ 0}` as its guard when det is symbolic),
  `transpose(A)`, `rref(A)`, `rank(A)`, `eigen(A)` (the characteristic polynomial solved
  by `solve`, so its roots, guards and ℂ roots print as C4 prints them); `dot`, `cross`,
  `norm` take vectors (9b's, now on constant vectors too). `A[1, 2]`, `v.x`. A shape
  mismatch is a ⚠ naming both shapes ("A*B needs A's columns = B's rows: 2×3 times 2×2").
- **Where the arithmetic lives.** Exact linear algebra over `Rational` already exists
  (`cas/linear.rs`: `solve_linear`, `reduce`); `rref`/`rank` of numeric matrices reuse it.
  Symbolic entries need fraction-free elimination over Canon, the same work as C4f's next
  step (parameters in linear systems): one home for both. Todos' generic `Matrix<K>` is
  weighed then (CLAUDE.md: generics only with a second real use).
- **Named points are R2.** `P = (1, 2)` with a `dot` line is draggable (M3's dragging);
  everything "at P" (tangent planes, `arrow from P`) follows. Dragging rewrites the
  definition's text.
- **Drawing.** Point: a dot (labelled with its name). Vector: an arrow from the origin or
  `from Q` (a point, named or written). Matrix (2×2): the moved grid in the 2D view; 3×3
  in 3D is later. `eigen`, `morph t` as in decision 5.
- **Display.** Points `(2, 1)`, vectors as columns with v⃗ (typeset's `Math::column`,
  `display.md` decision 8), matrices in brackets.

## Slices (each one a round's step)

- **9c. Points and vectors as values:** decisions 2–4, 6, 7; `ihat`/`jhat`/`khat` as
  values (they're display marks today, round 7); `dot`/`arrow [from Q]` lines; R2's
  dragging. The display column switches vectors (and vector fields' values) from tuples
  to columns here (the user, 2026-12-04; round 8 built tuples), so points stay `(2, 1)`.
- **9d. Matrices as values:** decision 1, the operations above but `eigen`, display.
- **9e. Drawing a matrix:** the moved grid; `morph t`.
- **9f. Eigen:** `eigen(A)`, the `eigen` line.
- **Then D2**, the Jacobian, on 9d's matrices (`derivatives.md`).
