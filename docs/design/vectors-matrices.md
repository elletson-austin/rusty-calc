# Step 9, the rest: points, vectors and matrices as values

Status: 9c (points and vectors), 9d (matrices as values) and 9e (drawing a matrix) and 9f (eigen(A)) built · Front: S (Step 9; R2 named points and R3 typed results fold in; D2's Jacobian builds on it) · Touches: mathcore (the top: shaped values and their arithmetic; lang/ for `[[…]]`, `[…; …]` and `vector`), document (reading a definition whose value is a point, vector or matrix; the `dot`, `arrow`, `eigen`, `morph` lines), render (arrows from a point, the moved grid, eigen lines), typeset (matrices, vectors), app (the row's "+" menu, dragging a named point)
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
- **9f. Eigen:** `eigen(A)`, the `eigen` line. Done (2026-12-05): see "9f as built".
- **Then D2**, the Jacobian, on 9d's matrices (`derivatives.md`).

## 9c as built (2026-12-04)

Built in four commits; what differs from the design, and what was found:

- **Shapes.** `mathcore/src/vectors/shaped.rs`: `Shaped { tag: Tag{Point, Vector}, parts }`, 2 or 3
  entries, each settled by `field_ops::settled`; above `Expr`. `work_out/shape_out.rs` reads
  a value (`WorkOut::value`, `parse_shaped`); `needs_shape` decides when. The scalar path
  `expr()` is unchanged and says "not a number" for a tuple, a hat or a shaped name.
- **`Syntax::Tuple`** is new: `(a, b)` parses to it, `(a)` stays `a`. The `[1, 2, 3]` message
  says a row is `[[1, 2, 3]]` and a point or vector uses parentheses.
- **Coordinates** are constants (`Pˣ`, `Pʸ`, `Pᶻ`, via `component_name`); `P.x` is rewritten
  by `rewrite_values` (`rewrite_fields` is a wrapper). So sliding `a` in `P = (a, 2)` moves P.
- **Arithmetic** is entry by entry. Choice: a point plus or minus a vector is a point, and
  any sum with a point in it is a point; two vectors make a vector. A 2D value meeting a 3D
  one is padded with 0. `dot`, `cross`, `norm` take constant vectors (`pad_constants`).
- **`vector` is a reserved word** (and so is `arrow`, a subplot name). The layers test was
  re-ranked (shaped=1, defined=2, work_out=3, ...); `shape_out` lives under `work_out/`
  because it and `work_out` use each other.
- **Drawing lines.** `dot` and `arrow [from Q]` under a point or vector's definition
  (`Subplot::Dot`/`Arrow`, `PlotKind::Arrow`, `Source::Shaped`, in `shaped_plot.rs`). A plain
  `plot` under it is the default: dot for a point, arrow for a vector. Under a point P,
  `arrow from Q` is the arrow from Q to P; under a vector, from Q to Q + v. A vector's
  dot is at its tip. Bare `P + v` rows name a value and draw nothing (`Item::Function`).
- **R2.** A named point's dot is draggable: `move_named_point` rewrites `P = (x, y)`
  (constants slide, as for a written point). A point not written as coordinates, and a
  vector's dot, refuse with a message.
- **Render.** `arrow_mesh` reuses `arrow_list` with the spacing set so the arrow has its own
  length; name labels at the tip and beside the dot. The legend label is `arrow v`.
- **Display.** Vectors and vector fields' values are columns (`Written::Column`,
  `Worked::Column`), points stay tuples; `vector(P)` gets the arrow accent.
- **Found/gaps.** A point whose definition is broken shows a tokenizer error on `P.x`, not
  "uses P, which has an error". `show P + v` prints `(3, 4)` or `vector(2, 6)`. Moved out to
  keep the file caps: `color.rs` (plot.rs), `line_words.rs` (reading.rs).
- **Changed on purpose:** `document/tests/display.rs` (a vector field is a column),
  `tests/display_marks.rs` ("vector" is reserved), `tests/layers.rs` ranks, `tests/reading.rs`
  (the usage line lists dot and arrow).

## 9d as built (2026-12-05)

Matrices as values: `A = [[1, 2], [3, 4]]` (or `[1, 2; 3, 4]`), their arithmetic and the
operations of the design but `eigen`. Drawing one is 9e: a matrix definition row has no "+".

- **Reading.** The tokenizer has `[`, `]` and `;` (`Tok::LBracket`, `RBracket`, `Semicolon`);
  the parser reads `Syntax::Matrix(rows)` and `Syntax::Entry { matrix, row, column }` (`A[1, 2]`,
  one index pair per primary, whole numbers 1 to 8). `[1, 2, 3]` with no inner brackets and no
  `;` is still refused with decision 2's message (now raised by the parser); `[1, 2, 3;]` is a
  row. Unequal rows say "row 1 has 2 entries and row 2 has 3". At most `MAX_MATRIX` = 8 rows
  and 8 columns (lang/syntax.rs); the stress case holds 8×8 matrices of symbols to the half
  stack. `det`, `inverse`, `transpose`, `rref`, `rank` are function words (the tokenizer's
  `CALCULUS`) and reserved names.
- **Values.** `mathcore/src/matrix/value.rs` (top, rank 1): `Matrix { rows, conditions }`, entries
  settled like a point's coordinates; `Value::Matrix` in `work_out/shape_out.rs`;
  `Resolved::Matrix`, `Definitions::matrix(name)`, `matrices()`. A defined matrix is constant
  (sliders substitute their value). `parse_matrix(text, defs)` is the public reading (letters
  allowed: `inverse([[a, b], [c, d]])` is a matrix under a condition); `parse_shaped` says
  `None` for a matrix. `det(A)`, `rank(A)` and `A[1, 2]` also work in scalar formulas
  (`WorkOut::expr` → `matrix_scalar`); a bare name `A` there says "A is a 2×2 matrix, not a
  number".
- **Arithmetic** (`combine_matrix`): matrix ± matrix (same shape), matrix·matrix, number·matrix,
  matrix/number, `-A`, matrix·vector → vector, matrix·point → point (the tag kept). No
  vector·matrix, no `A^n` yet (the message says `A*A` or `inverse(A)`). A mismatch names both
  shapes and the operands where they are names: "C*A needs C's columns = A's rows: 2×3 times
  2×2", "A*v needs A's columns = v's size: 2×2 times a 3-entry v". A 2D vector is not padded to
  meet a 3×3 matrix (decision 6's padding is for vectors meeting vectors).
- **Elimination is `cas/fraction_free.rs`'s `reduce`**, unchanged: det is the pivots' D with the
  sign of `Reduced::order`'s permutation (0 when fewer pivots than rows); `inverse` reduces
  `[A | I]` and divides row k by D; `rref` divides the non-pivot entries by D; `rank` counts the
  pivots. For symbolic entries the answers hold where D ≠ 0, and say so: `Matrix::conditions`
  (printed `{a*d - b*c ≠ 0}` after the matrix, one per irreducible factor of D, none for a
  number) travels through every operation, and `A[1, 2]` and `det` of a guarded matrix come out
  `Guarded`. `rank` of symbols is the generic rank, under the same condition. A numeric
  singular matrix has "no inverse: its determinant is 0". Elimination refuses entries with `i`
  ("aren't worked out yet") and with a symbol in a denominator (`reduce`'s message); plain
  arithmetic takes both.
- **Display and `show`.** typeset has `Math::Grid` (a `Matrix` laid out in square brackets;
  vectors stay round `Matrix` columns); `Syntax::Matrix` → Grid, `A[1, 2]` → A with 1,2 below.
  `Worked::Matrix(Matrix)` is a computed matrix's result in the column (a literal is its own
  display; the conditions follow as text). `show` prints nested rows and the conditions
  (`vector_rows::show_matrix`); a bare row of a matrix names it and draws nothing
  (`names_a_value`, shared with 9c's).
- **Found.** `A*inverse(A)` with symbols isn't reduced to I by `simplify`
  (`x/(x - 1) - 1/(x - 1)`); with numbers it is. Terminating decimals print as decimals
  (`1.5`), as everywhere. `A/0` gives `1/0` entries, as `v/0` does for a vector.
- **Changed on purpose:** `tests/layers.rs` (matrix ranked 1), `tests/display_marks.rs` (the
  five words are reserved), `document/src/commands.rs` HELP (a matrix line).

### 9d follow-up as built: `A^n` and the shape messages (2026-12-05)

- **`A^n`** (`Matrix::power`, called from `combine_matrix`'s Pow arm): `A^0` is the identity,
  `A^n` for a whole n ≥ 1 by repeated squaring (the first product of an identity is skipped),
  `A^-1` is `inverse(A)`, `A^-n` is `inverse(A)^n` (its conditions travel as `inverse`'s do).
  A symbolic or fractional exponent ("a matrix is raised only to a whole number: A^2, A^-1"), a
  non-square matrix ("C^2 needs a square matrix, and C is 2×3") and `|n|` over `MAX_POWER` =
  1024 are a MathError; so is a singular `A^-n` ("S has no inverse"). `[[1, 1], [1, 0]]^500`
  is exact. **Bound:** the entries of a power grow with n (and past the exact numbers' limit
  they stay written as products, which printed a million-digit answer in 22 s before this
  check), so each product's entries are checked against `MAX_POWER_ENTRY` = 1000 nodes
  ("the matrix power got too big"). `[[a, b], [c, d]]^12` hits it; a few powers of a symbolic
  matrix work. `2^A` and `A^B` are still refused.
- **Shape messages** name an operand by its name when it has one and by its kind and shape when
  not (`Labels` holds `Option<&str>`; `name_of` in `shape_out.rs`). Both names: `C*A needs C's
  columns = A's rows: 2×3 times 2×2` as before. Otherwise `a 3×3 matrix times a vector with 2
  entries: the vector needs 3`, `C (2×3) times a 2×2 matrix: the second needs 3 rows`, `a 1×2
  matrix + A (2×2) needs two matrices of the same shape`. No "left"/"right" wording is left.
  `vector + matrix` now says "a matrix and a vector go together only as A*vector" (it said
  "times").
- Tests: `mathcore/tests/matrix.rs` (powers, messages), the property
  `matrix_powers_add_and_negative_powers_undo`, the stress case `matrix_powers_are_bounded`,
  `document/tests/matrix_values.rs`. Changed on purpose: that file's mixed-operand message
  (`C (2×2) times a 1×3 matrix`), and `A^2` no longer an error in `tests/matrix.rs`.

## 9e as built (2026-12-05)

A 2×2 matrix definition has a "+" now, offering `plot`, `morph s` and `eigen` (9f's line is built
here too, as a drawing; its operation `eigen(A)` is 9f).

- **Lines.** `Style::Morph { t }` and `Style::Eigen` in `reading.rs`; a plain `plot` under a
  matrix is its default drawing, the moved grid (`PlotKind::Grid`); `morph s` is `PlotKind::Morph`,
  `eigen` is `PlotKind::Eigen`. All three are `Source::Matrix(MatrixDraw)`
  (`document/src/matrix_plot.rs`): the entries as numbers (`Matrix::numbers`, new in
  `mathcore/src/matrix/numbers.rs`), the view (`Grid`, `Morph { slider, t }`, `Eigen { lines }`) and
  a `note`. `draw_shaped` moved from `reading.rs` to `shaped_plot.rs` (reading.rs was at its cap)
  and now covers matrices. `morph` and `eigen` and `grid` are reserved names (the kind names).
- **`morph s`, not `morph t`.** `t` is one of the four variable names (`x y z t`) and can't be
  defined, so a morph's constant can't be `t`. `morph <name>` names any defined constant that is a
  number; its slider is that constant's, in the Interactive panel. The "+" menu writes `morph s`
  and defines `s = 0.5` with a slider from 0 to 1 after it (the first of `s`, `m`, `u` that is
  neither defined nor used by any line; `Subplot::Morph`'s `morph_line`, in `subplots.rs`). A morph
  of an undefined name says to add `s = 0.5`.
- **Sliders follow.** A defined matrix is constant, so a slider in an entry is substituted when
  the definition resolves and the drawing is rebuilt with every change: nothing special in the
  drawing. Tested by sliding `a` in `A = [[a, 0], [0, 1]]` and the morph's `s`.
- **Drawing** (`render/src/meshes/matrices.rs`). The lattice's lines `x = k·h` and `y = k·h`,
  |k| ≤ 30, with `h` a whole step (`nice_spacing` of the view's shorter side over 10: 1 at the
  default zoom), each mapped by the matrix and drawn dimmer than the moved axes (the images of
  x = 0 and y = 0, bold) and the two arrows from the origin to A's columns, labelled `A·î`, `A·ĵ`.
  It is flat at z = 0: in the xy view and in the 3D box; nothing in the xz and yz views. The patch
  is ±30 steps, so it reaches past the view at the default zoom and ends in view only if A shrinks
  the plane a lot. The legend row is `grid A`, `morph A`, `eigen A`.
- **Singular matrices.** A collapsed direction has segments with both ends on one point: those
  are left out, so nothing is divided by a length (the arrow code skips a zero vector). Rank 1
  draws every line on one line, with the note "A is singular (det = 0): the grid collapses onto a
  line through the origin"; the zero matrix is a dot at the origin with its own note. A morph's
  note says where it is (`s = 0.5`), and adds the singular one where t makes it so.
- **Notes.** What there is to say about how a matrix was drawn is the mesh's `note`, shown under
  its line like a contour's widened interval: a 3×3 matrix's line (`plot`, `morph`, `eigen`) is a
  plot that draws nothing and says "A is 3×3: matrices of space are drawn in the 3D view, which
  isn't built yet"; a 2×3 or 4×4 matrix is an error naming its shape.
- **Changed on purpose:** `tests/matrix_values.rs` (a matrix definition has a "+" now),
  `tests/reading.rs` (the usage line lists `morph s, eigen`), `PIECES` in `tests/script.rs`.
  `plot.rs` shrank from 873 to 765 lines: its ODE constructors moved to `plot/systems.rs`.
- **Found.** The grey grid's unit step at a 10-unit view is 0.5, which put 80 lines on a side
  and hid the picture; a whole-number step (10 across) reads better, and the lattice dimmer than
  the axes. The first labels for eigen lines sat under the legend box: they are at 0.65 of the way
  to the view's edge now.

## 9f as built (2026-12-05)

`eigen(A)` is an answer, like `inverse(A)`: mathcore's `eigen_call` (9e) gives an `Eigen`
(`pairs`, `non_real`, `unsolved`, `conditions`); nothing new in mathcore.

- **A row `eigen(A)`** is read and draws nothing; its display is `Worked::Eigen` (document
  `display.rs`), typeset by `eigen_math` in `app/src/display_math.rs`: `λ = 1: (1, -1)ᵀ as a
  column; λ = 3: …`, then "no real eigenvalues; in ℂ: λ = −i, λ = i" (or "in ℂ also:" after real
  ones), "not solved exactly: p = 0" for factors left, and the conditions as text after.
- **`show eigen(A)`** (`vector_rows.rs`) prints `λ = 1: vector(1, -1); λ = 3: vector(1, 1)`;
  `eigen(5)` is an error. `names_a_value` counts `eigen(A)`, so `show` doesn't fall to plain
  formula parsing.
- **Tests:** `eigen_of_a_matrix_is_shown_and_displayed` (matrix_values.rs); screenshot
  `the_display_column_shows_eigen` (`display_column_eigen_*.png`, checked by eye: the column
  vectors are typeset as parenthesised columns).
- **Found.** A long complex line is cut by the display column's width (no wrapping yet).

## Eigenvectors modulo a factor, as built (2026-12-25)

`eigen([2,1,0; 1,2,1; 0,1,3])` listed its characteristic cubic as "not solved exactly", and a
4×4 of two equal blocks gave no vectors: both put an eigenvalue back into A − λI, where
nothing sees that an expression of cosines or roots makes an entry 0. Now, for a matrix of
rationals (`matrix/eigen/vectors.rs`):

- The characteristic polynomial is factored over ℚ. Modulo a factor p, whether a number is 0
  is decided exactly, so A − λI is eliminated there and the null space read off, its
  dimension right by construction. Each root of p is then put in; nothing is tested for 0.
- So the cubic formula is used (`eigenvalues`, for `equilibria`, still leaves cubics out: its
  rows show long ones as numbers). λ = 1 + 6^(1/3) has `vector(6^(2/3), 3, 6^(1/3))`.
- **A fraction** is eliminated as before. **Letters or other numbers** (√2, π) keep the
  adjugate, and no cubic formula.
- **Which form of a vector:** whole coefficients, and the shortest once the root is in, of the
  echelon basis vector, that vector scaled to make one entry 1, and (up to 3×3) the adjugate's
  columns. Quadratic answers are the same as before or shorter: `(sqrt(33)/2 + 1.5, -3)`
  stays, `(4*sqrt(3) + 2, sqrt(3) - 5, 0)` is `(sqrt(3) + 1, -1, 0)`. Above 3×3 the form is
  chosen before the root goes in (trying each took 20 s for an 8×8 of large entries).
- **A factor may still be a product** (`Poly::factor` doesn't split off cubics: λ⁶ − 4). A
  pivot without an inverse splits it (their gcd), and a root belongs to the part that
  intervals can't prove nonzero at it; if two parts stay open, `eigen` can't tell.
- **Decimals** beside long eigenvalues, as `solve` has (`Eigen::decimal_of`).
- **Not the existing fields:** `risch/extension.rs` needs p irreducible, and `linear.rs`'s
  elimination couldn't split p; the elimination was written here until `FieldMatrix` (below).

**Found:** a cubic's vector entries are long (`28*cos(…)^2/9 - …`): λ² isn't reduced by the
formula's identities. With entries near 10⁷, `Eigen::lines` adds up terms near 10¹⁴, so a
direction for drawing can be off by a fraction of a percent.

**Leaves:** a quartic or higher factor with no exact roots stays "not solved exactly".

## `FieldMatrix<K>` and the double angle, as built (round 35, 2026-12-28)

- **One elimination over a field:** `cas/field_matrix.rs`, `FieldMatrix<K: Field>`, replaces the
  four written before: `linear::reduce`/`nullspace` and `gauss_jordan` (fractions, primes), the
  eigenvectors' kernel modulo a factor (`Residue` in `eigen/vectors.rs`), and `inverse` in
  `numeric/measured.rs` (`impl Field for f64` and the largest pivot: `numeric/float_field.rs`).
  Methods `reduced`, `determinant`, `inverse`, `rank`, `null_space`, `solve`: each has a caller.
  The caller's pivot choice may hand back the inverse it worked out, so the residues' costs no
  second Euclid. `Stuck::Divisor` names the number that couldn't be divided by.
  `fraction_free.rs` stays for letters and roots. The old eliminations are kept in tests as the
  reference.
- **Matrices of fractions** take `det`, `inverse`, `rref`, `rank` from it, `fraction_free` on
  overflow. 2 to 4 times faster (n ≤ 6).
- **`inverse` of 7×7 and 8×8 matrices of fractions now answers** (the user, 2026-12-28): [A | I]
  no longer has to fit 13 columns. With a letter or a root it still says so. `eigen`'s null
  space for a fraction eigenvalue was not in M1's table and stays `fraction_free`'s.
- **Times:** fractions, primes and residues as before or faster. Floats are 1.3 to 1.4 times
  slower a call (3×3: 0.26 → 0.33 µs; 6×6: 0.60 → 0.77 µs), the checked arithmetic; accepted,
  since a whole measured search takes the same time (13.3 ms, 3.3 ms and 7.3 ms for three,
  before and after).
- **Huge entries** (accepted, 2026-12-28; no new limit). Where the answer is "too big" either
  way, both eliminations are tried and reaching it is 2 to 4 times slower: release, 8×8 `det`
  with 300-digit fractions 123 → 470 ms, `inverse` about 1 s. Debug, 8×8 with all 64
  denominators different: `det` stays under a second to 140-digit entries, `inverse` to 55;
  whole numbers stay under it past 3000 digits. Whatever `fraction_free` answered is answered
  the same (by the fallback, and tested). The other way round there is more: Gauss–Jordan's
  numbers are smaller than Bareiss's products, so `det` of an 8×8 of 100- or 150-digit
  fractions answers where it said "too big".
- **Double angle (M2):** for a root of a cubic, an entry with cos²φ is also written with
  (1 + cos 2φ)/2, entry by entry, and taken only where shorter. [[2,1,0],[1,2,1],[0,1,3]] gets
  shorter vectors for two of its roots. An entry whose cos² is inside an unexpanded square,
  `(2*cos(…)*sqrt(7) + 1)^2/9 - 1`, is left as it is.

## Division by zero (U bundle, 2026-12-05)

- `A/0`, `v/0`, `P/0` are a `MathError` "division by zero", not entries of inf or NaN (the user:
  an error for both). `settled::check_divisor` is the one home: Canon says the divisor is
  exactly 0 (`1 - 1`, a constant defined as 0), or it compiles with no inputs and evaluates
  to 0 (`0.0`, `sin(0)`). A divisor with variables is not known to be 0. Called by
  `shaped::scaled` and `Matrix::scaled`; `x/0` of plain numbers is unchanged (it is `fraction`).
- Tests: `matrix.rs` and `shaped.rs` (`dividing_a_*_by_zero_*`).

## `plot` of a named value, and `from` in the legend (2026-12-23)

- `plot P + v` and `plot w` (`w = P + v`) already drew, since R3c (a typed command, or an
  indented `plot`); now pinned by `document/tests/shaped_values.rs`.
- An arrow's legend label says where it starts: `arrow v from P`, the `from` text as typed
  (`ShapedDraw::origin_words`). The legend sets `from …` upright (`TRAILING_WORDS`).
