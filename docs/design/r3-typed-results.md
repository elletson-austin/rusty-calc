# R3: typed results (O3 built)

Status: decided 2026-12-10; R3a–R3h built (R3g 2026-12-12) · Front: R (and S: next semester's courses) · Touches: mathcore (a `Type` for every value; operations as rules on shapes; parametric surfaces; shaped inputs), document (styles checked against types; `PlotKind` becomes a style; ODE systems as fields; the `types` setting), render (parametric surfaces, `contour bold`), typeset (types in math notation), app (the type caption under a row, the "+" menu writing defaults)
Dates: decided 2026-12-10 (the user, in menus and their own words, at the start of winter break)
Checked by: R3a: `mathcore/tests/types.rs`, `properties.rs` (`an_operations_result_type_is_its_rule`), `document/tests/reading.rs` (`rows_and_definitions_are_typed`).

Revision R's stage R3 (`the-model.md`), which builds O3 (`values.md`, decisions 1–19): a
value's type is a space → a space, a drawing is a value plus a style, the type decides
which styles fit. Step 9 built the values (vector fields, points, vectors, matrices) but
not the types: today every check asks what a name is on its own (`defs.shaped(..)`,
`defs.matrix(..)`, `defs.vectors().contains_key(..)` in `reading.rs`'s `draw` and
`read_indented`), each with its own message. R3 replaces those with one `Type` and one
table. Complex fields (ℂ, decisions 16–18) stay Step 8's: the type carries the field so
they slot in later.

## Decisions (2026-12-10, the user's)

1. **Built by the main session itself, not a parallel round.** In the user's words: "use
   an opus bot and do full O3 so that everything remains in context. I could see mistakes
   in this session really messing everything up further down the road." The main Opus
   session builds every stage below, in order, with no subagents.
2. **Full O3.** Types, styles by type, operations as rules on shapes, `PlotKind` becomes a
   style (`Gradient`, `Tangent`, `Hessdet` stop being kinds: operations whose results draw
   by type), parametric surfaces, shaped inputs.
3. **The rule: a line draws its value in its style, and nothing else.** The user: "I am
   worried about the mini scripting language in the editor becoming too opinionated (ex.
   tangent shows a patch, hessdet bolds the 0th contour). I'd like to strip some of this
   out while maintaining how readable it is and uses few lines." Anything more than value
   + style is a word or a guard you can see on the line. A default is fine when it is a
   neutral value a word overrides (`method rk4`, `density 10`); it is an opinion when the
   drawing adds something unseen or depends on something not on the line (the camera, a
   convention). To keep lines short, the "+" menu writes the defaults out when it makes a
   line (as `morph s` already defines `s`); a bare typed line still means the same. Every
   style is audited against this rule (stage R3d).
4. **A tangent is a whole plane.** `tangent(f, P)` is a function ℝ² → ℝ, drawn like any
   function: the whole plane in the box. Its default look comes from visible domain
   guards: the user, "it would be the whole plane but tangent(f, P) should by default put
   in some domain guards {a ≤ x ≤ b} or something like that." The line that makes a
   tangent writes the guards on it, around the point, so it still looks like today's
   patch and the guards can be edited or deleted. Dragging the point keeps the patch
   around it (guards in terms of a named point, `P.x - 1 ≤ x ≤ P.x + 1`, or rewritten
   with the point's text when it's a literal).
5. **Any contour can bold a level:** `contour bold 0` for every function. `hessdet` is the
   function D = f_xx·f_yy − f_xy², drawn as contours; the line the "+" menu writes is
   `hessdet bold 0`, so the bold level is on the line. A bare `hessdet` bolds nothing.
6. **Parametric surfaces ℝ² → ℝ³, in u and v:** `(cos(u)*sin(v), sin(u)*sin(v), cos(v))`,
   each of u and v from 0 to 2π unless `for u from a to b, v from c to d` says otherwise.
   A tuple in t alone stays a curve. A mesh over the uv square, shaded like surfaces.
7. **ODEs: one table for fields and systems** (O3 decision 5: a solution is a way to draw
   a field):
   - A vector field `F(x, y) = (…, …)` takes `from`, `slopes` and `particles` under it,
     as a prime-notation system does (gradient flow lines for `g = grad(f)` come free).
   - A system is typed and checked by the same table: `x' = y, y' = -x` is ℝ² → ℝ².
   - **Time is read from the text:** the variable on the right that is neither a state
     nor a constant (`y' = x - y` is in x; `y' = t*y` in t); none, t; two, a ⚠ naming
     them and asking to define the other as a constant. (Replaces "one equation is in x,
     a system in t", a convention one had to know.)
   - **`from (1, 0)` without a range is t from 0 to 10, forward**, the same for every
     system, never from the camera (today one equation runs across the view's x range).
     The "+" menu writes `for t from 0 to 10` (in the system's time variable).
   - **A system with time on the right is ℝ × ℝ² → ℝ²** (time kept apart from the state);
     a second-order equation shows its first-order system over (y, y′): ℝ² → ℝ², so a
     `from` tuple's order is on screen.
   - Kept as they are (already the rule): `phase` as a word per line, arrows' scaling with
     `normed`/`density`, particles' options.
8. **Types show under each typed row** (option C of the mockup,
   https://claude.ai/artifact/BAfxDNq3ryWbdGUzjHdt6E): a small caption line beneath the
   row's display, in a quiet grey, class notation: `f : ℝ² → ℝ`, `g : ℝ² → ℝ²`,
   `P ∈ ℝ²`, `A ∈ ℝ^(2×2)`, a system's `ℝ × ℝ² → ℝ²` (no name). Drawing lines show none.
   **`types on | off`** toggles it, on by default, saved in the file's settings section.
9. **Type errors name both types and what fits** (O3 decision 14): "contour draws a
   function ℝ² → ℝ; g is ℝ² → ℝ² (line 2). It draws as: arrows, from, slopes,
   particles". Only the dependents of a broken value get ⚠.

## Stages (each its own commit, every gate clean before the next)

- **R3a, the type.** mathcore: `Type { input, output }`, each side a `Space` (number set
  ℝ, later ℂ; shape scalar, vector n, matrix m×k; ℝ × ℝⁿ for time apart). Every resolved
  value has one (`Resolved` → one `ty()`; rows get theirs when read). Printed in math
  notation (typeset). Nothing visible changes. Property test: an operation's result type
  is its rule's.
- **R3b, operations as rules on shapes.** grad, div, curl, jacobian, dot, cross, norm,
  det, `A*B`, `A*v`, evaluating at a point, tangent, hessdet: one table of rules, one
  message form ("div needs a field ℝⁿ → ℝⁿ; f is ℝ² → ℝ"). Regression lines that change
  are edited on purpose, the reason in the commit.
- **R3c, styles by type.** document: one function checks a `Style` against a `Type`
  (default style first, O3 decision 12's table), replacing the scattered checks in `draw`
  and `read_indented`; decision 9's messages; `plot <name>` draws any value in its
  default style (`plot g` as arrows, `plot P + v`); `show curl(F)`.
- **R3d, `PlotKind` becomes a style, and the rule's audit.** Gradient, Tangent, Hessdet
  become operations; decisions 4 and 5 (tangent guards, `contour bold c`, `hessdet bold
  0`); every style listed with any hidden decision and its fix (recorded here). Old files
  are not converted (the user, 2026-12-10: "dont worry about old files for now"): a line
  whose look changes simply draws the new way; a conversion on load can come later.
- **R3e, ODEs** (decision 7). Systems as typed fields, time from the text, fields with
  `from`/`slopes`/`particles`, the fixed default range; the GPU flow tests
  (`--test flows -- --ignored`) after any change near `ode.rs`.
- **R3f, parametric surfaces** (decision 6); render's mesh over the uv square;
  screenshots.
- **R3g, shaped inputs** (O3 decision 7): R(θ) : ℝ → ℝ^(2×2) (evaluated to a matrix,
  `R(pi/4)*v`), f(A) for a matrix A, the top layer naming A's entries as scalars so
  `Expr` never sees a matrix. **The user's answers (2026-12-11):** ℝ → ℝ^(2×2) draws
  nothing (evaluated only, with its caption; a style may come later); f(A)'s shape comes
  from the call site (`f([[1, 2], [3, 4]])`, caption `f : ℝ^(n×n) → ℝ`), no new syntax.
- **R3h, types in the app** (decision 8): the caption line, `types on|off` (a `Command`,
  `HELP`, `RESERVED_NAMES`, the settings section, the round-trip properties);
  screenshots, looked at.

After R3, the same session: **the known small bugs, by their root causes, not patched**
(the user: "work on finding the root of these problems instead of a quick patch"):
`c^(1/4)` left unreduced by C4d's isolation (`a*x^4 - 16*a = 0` gives `16^0.25`);
`sec(pi*s) {s in Z}` read back without its guard (`canon_reads_back_as_itself`);
`taylor` printing `+ -sin(1)/2*(x - 1)^2`; the ℂ pair missing (no note) from
`eigen([[0,0,2],[1,0,0],[0,1,0]])` and `solve(x^3 = 2)`. Each: find why, say it, fix
there, a test for the cause (not only the case).

## R3a as built (2026-12-10)

- **`mathcore/src/types/value.rs`** (rank 0 of the top layer): `NumberSet` (ℤ, ℝ, ℂ), `Shape`
  (`Scalar`, `Vector(n)` with n ≥ 2, `Matrix { rows, columns }`; `Shape::vector(1)` is
  `Scalar`, so equal spaces are one value), `Space` (a set raised to a shape) and `Type`
  (`input: Vec<Space>`, a product, empty for a value; `output: Space`). `Display` writes
  class notation: `ℝ² → ℝ`, `ℝ × ℝ² → ℝ²`, `ℝ^(2×2)`; a value is its space alone (the
  caption adds `∈`, R3h). ℂ where `i` survives simplifying (`set_of`: (i·x)² is ℝ).
- **Every resolved value has a type:** `Resolved::ty()`, public as
  `Definitions::type_of(name)`; `Shaped::ty()`, `Matrix::ty(inputs)`. A function's input is
  its parameters, used or not (`f(x, y) = x` is ℝ² → ℝ).
- **A Jacobian keeps its inputs** (values.md, decision 10): `WorkOut` records the variables
  of every `jacobian` it takes (`inputs`), `parse_value_and_inputs` returns them, and
  `Resolved::Matrix { matrix, inputs }` holds them. So `J = jacobian(F)` is ℝ² → ℝ^(2×2)
  even for a linear F, whose J has number entries. This replaced the test
  `def.body.contains("jacobian")` that decided whether a matrix may hold variables.
- **Rows get theirs when read:** `typing::formula_type(text, defs)` types a bare row the
  way `document`'s bare rows read it (a system, a field operation, a curve or point, a
  value, an equation), and `LineReading.ty` holds a definition's or formula row's type;
  drawing lines, errors and answers have none. An equation in at most one axis is ℝ → ℝ
  (`y = 3` is drawn as a line); a system with its time variable on the right is
  `ℝ × ℝⁿ → ℝⁿ` (today's time variable: x for one equation, t for a system; R3e reads it
  from the text).
- **Checked by:** `mathcore/tests/types.rs` (definitions, rows, printing),
  `properties.rs`'s `an_operations_result_type_is_its_rule` (∇, Jacobian and matrix
  product types from their operands' types, for random bodies and sizes), and
  `document/tests/reading.rs`'s `rows_and_definitions_are_typed`.
- **Found, for later stages:**
  - `g = grad(f)` (values.md decision 10, a name holding a field without parameters) is
    refused today ("name it, G(x, y, z) = grad(…)"); `g(x, y) = grad(f)` works. For R3b,
    where an operation's result is typed by its rule and can be named as it is.
  - D2's cost struct `derivative_paths::Shape` is now `Workload`, so that "shape" means a
    value's shape everywhere, as values.md uses it.
  - `reading.rs` passed the 800-line cap; `Style` moved to `reading/style.rs` (R3c
    reworks it).
  - `mathcore/src/lib.rs`'s module doc had its arrows double-encoded since `ff205bf`
    (`â†’` for →): restored.
  - A bare row is parsed twice per read (its check, then its type). Not measured as a
    cost; R3c's one reading of a row should give both.
  - The full tier found a bug of I3c2's, not R3's (it fails on `main` too):
    `exact_definite_integrals_match_numeric` drew ∫ atan((x + sin(1))²) dx, whose root
    sum has sin(1) in an ln, and the root-sum evaluator refused it ("not sin"). Cause: it
    lowers only + − × ÷, powers and ln, and refused every function call, even one of no
    variable, which is a number. Fixed where it is lowered (`compile.rs`'s
    `numbers_worked_out`: a call of no variable is worked out to its number first);
    `tests/rootsum.rs`'s `a_function_of_no_variable_in_the_body_is_a_number`.
    The first version worked the body out inside `lower`'s `match`, and the stress test
    `the_hessian_determinant_of_the_deepest_expressions_fits_half_the_stack` overflowed:
    the temporary grew every level's frame. It's out of line now (`lower_sum_over_roots`).

## R3b as built (2026-12-10)

- **`mathcore/src/types/rules.rs`** (rank 1 of the top layer): `TypeRule` (grad, div, curl,
  jacobian, norm, dot, cross, det, rank, inverse, transpose, rref, product, sum,
  difference, evaluate, tangent, hessdet), `Argument` (a type, a name if it has one, and a
  word for its kind), `result_type(rule, args) -> Result<Type, Mismatch>` (the one table;
  its header lists every rule), `Mismatch` (decision 9's message, `From` it a `MathError`).
  `Operation`, `Operand` and `Rule` were taken in mathcore (D2's paths, field_ops, quadrature),
  hence `TypeRule` and `Argument`.
- **The message form:** "`<operation>` needs `<what fits>`; `<each operand>` is `<type>`",
  e.g. "div needs a field ℝⁿ → ℝⁿ; f is ℝ² → ℝ". The operation is written `A*B` (both
  operands named), `f(…)` (a named function at a point), else by its name. An operand
  without a name is called by its kind ("the matrix is ℝ^(3×3)", "the point is ℝ³"; "the
  first matrix" when two are alike); one said twice is said once (`w*w`). A hint stays
  where the old messages had one, in the "needs" part: "the matrix first: A*v", "(to
  multiply them: A*P)", "(for two vectors: dot(w, w), cross(w, w))", "a point of ℝ²".
- **Who asks the table:** `field_ops::apply` (grad, div, curl, norm, dot, cross; the
  shape checks after it became `unreachable!`), `shape_out`'s arithmetic (`fits`: + − ×
  and ÷ by a number; ÷ by and ^ of a shaped value aren't rules on shapes and keep their
  messages), its matrix functions (det, rank, inverse, transpose, rref), `jacobian(F)`'s
  operand, a call of a function at a point (`call_arguments`), `tangent` and `hessdet`
  (`Equation::ty` and `Equation::argument`). What a method can't do stays its own message
  (grad in 2 or 3 variables only; a singular matrix's inverse).
- **New on the way:** `f(P)` for a point P is f at P's coordinates (it was refused);
  `f(1, 2, 3)` for f(x, y) says "f(…) needs a point of ℝ²; f is ℝ² → ℝ, the point is ℝ³".
- **Decision 10, a named result takes its operand's parameters:** `g = grad(f)`,
  `c = curl(F)`, `dv = div(F)`, `n = nabla f`, and chains (`h = curl(c)`), by
  `inheriting_parameters` in `definitions.rs` before resolving (in `resolve_each` and
  `Definitions::new`): only when the whole body is one field operation on a name
  (`components::operation_operand`); a formula (`g = grad(x*y)`) has none to take, and
  says "grad(…) is a field in x, y: name its variables, g(x, y) = grad(…)".
- **Found by the property** (`an_operations_result_type_is_its_rule`, now checking each
  result against `result_type` itself): a Jacobian's inputs were lost through a name
  (`T = transpose(K)` was refused as a constant matrix using x): `matrix_name` now adds
  them to the value's inputs; and a number of a Jacobian (`D = det(J)`) was refused as a
  constant using variables: it is a function of J's inputs now (`function_of_inputs`).
- No regression line changed; about twenty test expectations moved to the new form
  (tests/field_ops.rs, matrix.rs, shaped.rs, tangent.rs, hessdet.rs, definitions.rs, and
  document's field_operations.rs, matrix_values.rs, tangent.rs, hessdet.rs).

## R3c as built (2026-12-10)

- **`document/src/styles.rs`**: `Drawn` (graph, surface, curve, point, field, matrix,
  number, undrawn), `drawn(type)` (decision 12's table read from the type), each one's
  styles (`Drawn::styles`, the default first), and `check(style, type, who, line)`, the
  one check: decision 9's form, "contour draws a function ℝ² → ℝ; g is ℝ² → ℝ² (line 2).
  It draws as: arrows, from (a, b), slopes, particles". `who` is the name with its line,
  `'formula'` for one written on the indented line, else "line n". It replaced
  `read_indented`'s scattered checks (parametric only plotted, ode styles, dot/arrow/morph/
  eigen, a field's arrows only) and `draw`'s.
- **A plain `plot` is the type's default:** a field or a system draws its arrows, a point
  its dot, a matrix its grid. The "+" menu then leaves out a way that draws the same as
  another (`subplots::same_as_another`: `plot` under a field; `dot` under coordinates
  typed on a row, whose `plot` is the draggable dot).
- **Points written out** (`P + v`, `2*P`) are drawn through `draw_shaped` like named ones
  (`ShapedDraw.named`); only a named point, or coordinates typed on a row, can be dragged
  (there is a definition to rewrite).
- **`plot <name>`** draws any value by its default (`plot g` → "Plotted g (arrows)",
  `plot P + v`); a constant's name still plots as the graph y = a (`styles::type_of`
  reads a number's name as its row does).
- **`show curl(F)`** writes the field out component by component (`vector(-1, -1, -1)`)
  through `mathcore::field_operation`, which `vector_operation_shape` uses too.
- **Found:** one equation `y' = -y` typed as ℝ → ℝ (a graph), so `tangent` was offered
  under it: an equation of one state now keeps time apart (ℝ × ℝ → ℝ, `typing.rs`), like a
  system with time on the right. The legend read `g arrows` as the product g·arrows: a
  field's trailing words are now upright (`display_math::TRAILING_WORDS`).
- **A system in space draws arrows** (the user's report, after R3c): `arrows` under three
  equations in x, y, z with no time on the right drew nothing ("a field in the plane: a
  system of 2 variables"), though its type was ℝ³ → ℝ³ and a named `F(x, y, z)` had 3D
  arrows. `ode::system_field` makes it the same `VectorField` (components in the axes'
  order, whatever order the equations came in); `vector_arrows::arrows_field` is the one
  lookup, read and redrawn. `slopes` stays in the plane.
- **Left for R3e:** `from`, `slopes` and `particles` under a named field (only `arrows`
  draws one; the others say "write g as a system").
- No regression line changed; test expectations moved to the new message in colormap.rs,
  hessdet.rs, matrix_drawing.rs, reading.rs, shaped_values.rs, subplots.rs, vectors.rs;
  new: document/tests/styles.rs, screens.rs `a_plain_plot_is_the_types_default`.

## R3d1 as built (2026-12-11): hessdet as D's contours, `bold c` for any contour

R3d is built in parts, each its own commit: R3d1 hessdet and `bold`, R3d2 gradient, R3d3
tangent, R3d4 the audit of every style.

- **`PlotKind::Hessdet` is gone.** A hessdet plot keeps its source (`Source::Hessdet`: the
  surface, D, and what the test says, for the hover readout) and draws as
  `PlotKind::Contour { interval, bold }`: the kind is how it's drawn, the source what it
  draws. `Plot::levels_of()` is the function a contour's levels come from (D for a
  hessdet); `Plot::name()` is the plot's name in messages, `remove` and `hide`: its
  operation's word (`hessdet`) or its kind's. `Plot::NAMES` is `PlotKind::NAMES` plus the
  operations' names.
- **`contour bold c`** for every function (decision 5): `bold` on `Style::Contour`,
  `Style::Hessdet`, `PlotKind::Contour`, `Command::Contour` and `Command::Hessdet`;
  `every n` and `bold c` in either order (`line_words::level_words`, shared by the command
  bar and indented lines). The bold level is drawn even when it isn't a multiple of the
  interval (`mathcore::including_level`, through `sample_contours`'s new `bold` argument
  in 3D, and `lines_over_bands` in 2D, where it's bright, wide and labelled).
- **The "+" menu writes `hessdet bold 0`**; a bare `hessdet` bolds nothing. Old files with
  a bare `hessdet` lose the bold zero (the user's call: old files aren't converted).
- **What changed on screen:** a hessdet looks like any contour now. In 2D, filled bands
  and black/white lines (it was red lines only); in 3D, its levels float at their heights
  inside the box (they lay on the box's floor, every level, whatever D's values). Two
  contours in one 2D view stack their bands, the last on top: as two `contour` lines
  always did, but a hessdet under a surface's contour now hides it. For the audit (R3d4).
- `plot.rs` was over the length cap (listed at 873); `PlotKind` moved to `plot/kind.rs`,
  and plot.rs (743) left the exemption list, which is empty now.
- No regression line changed (a message that would have, `'lots' isn't a number`, was
  kept by giving `level_words`'s error its usage word apart).

## R3d2 as built (2026-12-11): a gradient is the arrows of ∇f

- **`PlotKind::Gradient` is gone.** A `gradient` line draws as `PlotKind::Arrows` of a
  `VectorField`, ∇f, made by `mathcore::gradient_field(eq)`: one arrow path for named
  fields, systems in space and gradients (render's `gradient_mesh` was deleted;
  `vector_mesh` lays a two-input field on its own axes, so x = f(y, z)'s arrows are in the
  yz view and on the floor below x). `VectorArrows.graph` is the graph it's the gradient
  of: its text, `Plot::name()` (`gradient`), its label, what `{…}` may use, the readout's
  `∇ = (…)`. `Plot::restricted_graph()` is the one home of "which graph a restriction
  reads" (plot.rs and render's `region_test` both use it).
- **∇f is found by dual numbers at each point, not as a formula.** A `VectorField` is its
  axes plus either compiled components or `GradientOf(f)`: `diff` has no rule for `min`,
  and `gradient z = min(x, y)` has drawn since D1; building ∇f's formula would have lost
  it. The new property `a_gradient_fields_arrows_are_the_partials_at_each_point` checks the
  field against `diff`'s partials (the Direct path), over either pair of axes.
- `Plot::new(eq, Arrows)` refuses with a pointer to `gradient` (it said "A arrows needs
  input variable(s)"). Nothing changed on screen; no regression line changed.

## R3d3 as built (2026-12-11): a tangent drawn whole, its guards on the line

- **`PlotKind::Tangent` is gone** (hessdet's pattern): `Plot::tangent` draws a tangent plane
  as `PlotKind::Surface`, a tangent line as `PlotKind::Curve`, of `Source::Tangent`'s
  `plane`, over the whole box or view. `Plot::name()` gives `tangent` (`Plot::NAMES` ends
  hessdet, gradient, tangent), `label()` `tangent <text>`, `restricted_graph()` the plane, so
  `{…}` works on a tangent. `Plot::function()` replaced `levels_of()`: the function a curve,
  surface or contour draws (the equation's, a tangent's plane, a hessdet's D); render's
  curves, surfaces, contours, bands, readout, legend, hover focus and the integral note use
  it, so a tangent line has hover marks and a readout like any curve. `TANGENT_SAMPLES` and
  render's `TANGENT_PATCH` and `tangent_mesh` were deleted; `tangent_dot` adds the dot to a
  tangent's curve or surface mesh in `plot_mesh`.
- **The dot stays**: the handle of the `at (…)` on the line (dragging, picking unchanged).
- **Guards** (`document/src/tangent_guards.rs`, `TANGENT_GUARD` = 4): the command
  (`add_tangent`) and the "+" menu (`subplot_line`, through `with_guards`) write them on a
  plane's line: `tangent z = x^2 + y^2 at (1, 2) {-3 <= x <= 5}{-2 <= y <= 6}`; a constant
  coordinate `{a - 4 <= x <= a + 4}`; in the surface's own inputs (`x = y*z` → y, z). A
  tangent line gets none; a typed line without guards is the whole plane. A command with its
  own restriction (`add_restricted`) keeps that one only.
- **Dragging a literal point recenters its guards** (`recentered`, `recenter_line`): each
  group `{lo <= v <= hi}` of numbers centered on the old coordinate moves by the drag;
  `{0 <= x <= 1}`, `{z >= 0}` and a constant's guards stay as written.
- **Differs from the plan:** the plane is built over the graph's inputs, used or not
  (`tangent.rs`, `equation_over`): the tangent to `z = x^2 + y` at (0, 1) is `z = 1 + (y -
  1)`, which parsed back had only y and would have drawn as a curve; at a critical point it
  was `z = 0`, no inputs at all. Test: mathcore `tangent.rs`'s
  `the_plane_is_over_the_graphs_inputs_used_or_not`.
- **Found:** a legend row typeset a tangent's `at 2` as a·t·2 (before R3d3 too): `at` is a
  trailing word now (`display_math::TRAILING_WORDS`). The editor's selection of the point
  after "+" (`editor::point_of`) skips the guards. Typing over the point (the "+" menu
  selects it) leaves the guards around the old point: they're text on the line, as decided;
  only a drag moves them.
- **For the audit (R3d4):** a guarded tangent plane is a restricted surface, so it brings
  what every restricted surface does: its region's outline on the box's floor and a
  `∫∫ = …` note under its line (`3d_tangent_plane`). Neither is on the line. And a tangent's
  line shows its plane's equation as a note (`z = 2.5 + 0.5*(x - 2) + (y - 4)`).
- On screen: the 3D patch looks as before (plus the outline and the note above); a tangent
  line in 2D as before. Old files' `tangent … at (…)` lines without guards draw the whole
  plane (old files aren't converted). No regression line changed.

## R3d4, the audit (2026-12-11): every style against decision 3

Decision 3: a line draws its value in its style and nothing else; a default is fine when it
is a neutral value a word overrides; it is an opinion when the drawing adds something unseen
or depends on something not on the line (the camera, a convention). Each style, what it
draws beyond its value, and the verdict. **Fine** needs nothing; **R3e** is decided there;
**ask** is a question for the user (options and a recommendation in the round's report).

| Line | Beyond its value | Verdict |
|---|---|---|
| `plot` (curve, surface) | drawn over the view or box | fine: the function is everywhere, the view a window |
| `plot colormap` | coloured from the box's bottom to its top (the camera's z range), a colorbar | fine: the colorbar shows the scale |
| `{…}` on any graph | its region's outline on the floor (3D) or in the plane; `∫∫ = …` (`∫ = …`) noted under the line | **ask** (A): neither is on the line; a guarded tangent shows both (R3d3) |
| `contour` | no `every`: an interval picked from the values in the view, so it changes as the view moves | **ask** (B) |
| `contour` (2D) | filled bands; index lines labelled; two contours stack, the last on top | fine then; since 2026-12-11 level lines in the plot's colour, the bands removed (the user; view-2d.md) |
| `contour bold c`, `hessdet bold 0` | | fine (R3d1) |
| `tangent at (…)` | the dot (the handle of the point on the line); the plane's equation noted | fine (R3d3; the note is text, the value worked out) |
| `gradient` | arrows on a 15×15 grid of the view, the longest one grid space; in 3D on the box's floor below the output | **ask** (C): the floor is the camera's |
| `critical points` | searched in the view or box: points appear and go as it moves | **ask** (D) |
| `extrema on g = c` | the curve g = c (on the line); searched in the view | **ask** (D) |
| `from (…)` | one equation runs across the view's x range | **R3e** (decision 7: t from 0 to 10) |
| `arrows`, `slopes` | a 20×20 grid of the view; scaled to the view's longest; at z = 0 in 3D | fine: `normed`/`density` are the words (decision 7 keeps them) |
| `particles` | options on the line; seeded in the view or box | fine: decision 7 keeps particles' options |
| `dot`, `arrow` | the name at the dot or tip | fine: the name is on the line above |
| `plot` (matrix) | the grey grid, the moved one, î and ĵ's arrows | fine: the grid moved is the value drawn |
| `morph s` | the "+" menu defines `s = 0.5` with a slider | fine: written on a line (decision 3's own example) |
| `eigen` | λ beside each real line; complex eigenvalues draw nothing, with a note | fine |

The questions:

- **(A) a restriction's extras.** (1) Keep both: a region is drawn with its outline, and an
  integral over it is a fact about the line (today). (2) The outline only in 2D, where it
  is the region's edge on the plane drawn; no outline on the 3D floor. (3) Neither unless a
  word asks (`{…} outline`, `integral`). Recommended: (2), and the `∫∫` note kept (a note is
  text, not a drawing; it's the value of the line's own region).
- **(B) contour's automatic interval.** (1) Keep: `every n` overrides it. (2) The "+" menu
  writes the interval it would pick now (`contour every 2`), as `hessdet bold 0`; a bare
  `contour` stays automatic. (3) A fixed default (every 1). Recommended: (2).
- **(C) a gradient's arrows in 3D.** (1) The box's floor (today). (2) The plane z = 0, where
  a vector field's and a system's arrows lie. Recommended: (2), the same for every field.
- **(D) where critical points and extrema are searched.** (1) The view (today). (2) The
  "+" menu writes guards for the search, `critical points {-10 <= x <= 10}{-10 <= y <= 10}`,
  as a tangent's; a bare line searches the view. (3) Always the line's guards, none meaning
  the default box. Recommended: (2).

**The user's answers (2026-12-11):** (A) neither: a restricted surface (a guarded tangent
plane too) draws no outline on the floor and no `∫∫ = …` note. (B) keep: a contour's
interval stays automatic, `every n` overrides it. (C) the plane z = 0, the same for every
field. (D) the "+" menu writes guards for the search, as a tangent's line has. Also: one
equation's default range from t0 to t0 + 10 (R3e's choice 3) is right. **R3d5** builds A, C
and D, before R3f.

## R3d5 as built (2026-12-11): the audit's answers

- **(A) a restriction draws its piece and nothing else.** `frame` lists one item per plot:
  `Key::Outline`, `Key::Integral` and their `Signature`s are gone, so no plot draws its
  region's outline (on the 3D floor or in a 2D view) and none notes `∫∫ = …` or `∫ = …`.
  Read as option (3) of the question, "neither unless a word asks", for every restricted
  line, curves included (the answer is written about surfaces; the outline had to go in 2D
  too, or the guards (D) writes would draw a square around every guarded search).
  `outline_mesh` and `integral_note` stay, tested, for a word that asks (`integral`); no
  word was built. Test: render `frame.rs`'s `a_restricted_plot_draws_its_piece_and_nothing_else`,
  screens' `plots_restricted_to_regions` (the floor where the outline was is empty).
- **(C) every field's arrows in 3D lie where the third axis is 0** (`fields.rs`'s
  `vector_mesh`): a gradient's and a named two-input field's as a system's already did; the
  arrows of `x = y*z`'s gradient lie on x = 0. Tests moved from "on the floor" (-10) to 0
  in render `meshes.rs` and `vectors.rs`.
- **(D) the "+" menu writes a search's guards:** `critical points {-10 <= x <= 10}{-10 <= y
  <= 10}`, `extrema on x^2 + y^2 = 1 {-10 <= x <= 10}{-10 <= y <= 10}`: the 3D box's range of
  each input of the surface (`guards::with_search_guards`; `tangent_guards.rs` became
  `guards.rs`, a line's guards of either kind). A bare line still searches the view. The
  guards bound the search, not only what's kept: `Restriction::interval_of(var)` (mathcore)
  reads the interval the comparisons in one variable put on it (linear ones, by `diff`: a
  slope that's a number), and render's `search_ranges` (critical and extrema meshes, one
  home) searches it in place of the view's range when both ends are there; "no critical
  points found in -1 ≤ x ≤ 1, …" names the guards. Extrema can be restricted now
  (`restricted_graph` is the surface they're found on; "extrema are found in the view" is
  gone), and their curve is clipped to the guards too.
- **Found:** `restricted` dropped a mesh that had only a note, so a restricted search that
  found nothing said nothing; the note is kept now.
- (B) unchanged, as answered. One equation's range t0..t0 + 10 stays (R3e).
- Choices: the guards are the 3D box's ranges (a setting saved in the file, not the
  camera), written by the "+" menu only (the `critical points` command bar line writes
  none, as decided for the menu); a guard that isn't linear in one variable (a disk) only
  filters, the search keeping the view's range.
- No regression line changed.
- **Changed 2026-12-12 (the user's answers to round 19's choices):**
  - **(A) reversed: restricted lines show their outline and their ∫∫ note again**, curves
    and surfaces both, a guarded tangent too. Seeing them gone, the user wanted them back:
    the outline and the note are what a region on a line is for. `frame` lists
    `Key::Outline` (a restricted plot of two inputs) and `Key::Integral` (a restricted
    curve or surface) again, as before R3d5. **A search's guards stay undrawn**
    (`frame.rs`'s `bounds_a_search`: `critical points` and `extrema`): they bound a
    search, not a plot, and the "+" menu writes them on every search, so 2D would fill
    with squares. Tests: render `frame.rs`'s `a_restricted_plot_brings_its_outline_and_integral`,
    `a_searchs_guards_are_not_drawn`, `a_guarded_tangent_plane_brings_its_outline_and_integral`;
    screens' `plots_restricted_to_regions` (the outline on the floor, looked at).
  - **(D)'s guards are the view's showing when "+" is clicked**, not always the box's: the
    2D view's ranges in 2D, the 3D box's in 3D, written once as text (they don't follow
    the view later). `actions::add_subplot` takes `shown`, each axis's range (the app's
    `Viewport::shown_ranges`, through render's `shown_ranges`: a 2D view's two axes, the
    box's for the third); `subplot_choices` tries the box's (the guards don't decide what's
    offered). A panned view's ends are rounded out to a tenth of the width's order of
    magnitude (`guards::rounded_out`: (-13.27, 12.84) is `{-14 <= x <= 13}`), so the line
    reads short and covers what was shown. Tests: document `critical.rs`'s
    `the_search_guards_are_the_ranges_of_the_view_showing`, app `ui.rs`'s
    `the_plus_writes_a_searchs_guards_from_the_view_showing`.

## R3h as built (2026-12-11): types in the app

Built before R3g (independent of it; R3g waits on two questions, below its stage line).

- **document:** `display::type_caption(doc, id)`, the caption's one home: a definition
  with inputs is `f : ℝ² → ℝ`, one without is `P ∈ ℝ²` / `a ∈ ℝ` / `A ∈ ℝ^(2×2)`, a
  formula row its type alone (`ℝ² → ℝ`, a system's `ℝ × ℝ → ℝ`, a list in u and v
  `ℝ² → ℝ³`). It reads `LineReading::ty`, so a drawing line, an error, a comment and an
  answer (`solve(…)`) show none, as R3a set. `None` under `types off`.
- **The setting:** `types on | off`, `Command::Types(bool)` (parse, `Display`,
  `run_command`, `HELP`, `RESERVED_NAMES`), the pure action `actions::set_types`; it lives
  in `ViewState` (`types_shown`, `with_types_shown`) beside `range stretch`, the other
  display setting saved with the view, so `same_content` and undo cover it with no new
  code. Only `types off` is written after the settings marker (on is the default; a file
  from before opens with types on); `load_script` accepts it there.
- **app:** `display_column::show` takes the caption and sets it under the display, 13 px
  in a grey of 135 (the display is 222), the name italic, the rest upright, a matrix's
  shape raised (`ℝ^(2×2)` drawn as ℝ with 2×2 above it); the row grows by the caption's
  height. `editor.rs`'s `Row` carries it.
- **Choices:** a formula row's caption has no name (only definitions have one); the
  caption is in the display column, under the display, not under the text, so the editor
  column stays the text as typed; the command's message is "Each row shows its type." /
  "Types are hidden.".
- Tests: document `display.rs` (`a_typed_row_has_its_type_as_a_caption`, with `types
  off`/`on`), `script.rs` (written only when off; round trips; the generator's `types
  on|off`), `parse.rs` (both words, and `command()`); screens' `typed_rows_show_their_types`
  (`editor_types_on`, `editor_types_off`, looked at). No regression line changed.
- **Changed 2026-12-12 (the user's answer to round 19's choice (b)):** a constant formula
  row (`sin(theta)`, `f(3)`, `3`) is captioned `ℝ`, the type of its value, not `ℝ → ℝ`.
  `formula_type` gives a bare scalar of no input the value type ℝ (an equation, `y = 3`,
  stays ℝ → ℝ: it's in an axis); `styles::type_of` reads any number (a constant's name, a
  constant row) as the graph y = c, ℝ → ℝ, so it still plots as a horizontal line and "+"
  offers it `plot` as before. Tests: mathcore `types.rs`'s `rows_have_types`, document
  `display.rs`'s `a_constant_row_is_captioned_with_its_values_type`.

## R3f as built (2026-12-11): parametric surfaces

- **mathcore `parametric.rs`:** `ParametricSurface` (three components in u and v, `u_range`,
  `v_range`, `point(u, v)`), and `Tuple`, what a list draws: `parse_tuple_with` reads a
  surface when a component uses u or v (after constants are inlined) or the range names
  them (`for u from …`), else a curve or a point as before (`parse_parametric_with`).
  Ranges: `for u from a to b, v from c to d`, either alone keeping the other's default, the
  default `DEFAULT_T_RANGE` (0 to 2π) for each, its one home. `sample_parametric_surface`
  samples the uv square (u along the columns). Typed ℝ² → ℝ³ (`typing.rs`).
- **document:** `Source::ParametricSurface`, drawn as `PlotKind::Surface { colormap }`
  (the kind is how it's drawn: shaded like any surface, or coloured by height with
  `plot colormap`); `Plot::parametric_surface`, `parametric_surface_of`. `styles.rs` has
  `Drawn::ParametricSurface` (ℝ² → ℝ³: `plot`, `plot colormap`); `contour` under one says
  "contour draws a function ℝ² → ℝ; line 1 is ℝ² → ℝ³. It draws as: plot, plot colormap".
  It can't be restricted ("a parametric surface has its u and v ranges"); that arm of
  `with_restriction`'s match was a `_ =>` and is exhaustive now. `with_kind` and
  `with_text` moved to `plot/changes.rs` (plot.rs passed the 800-line cap).
- **render:** `surface_mesh` draws it over the uv square with `triangles`, the one surface
  mesh code; the box's clip planes cut it as they cut any surface; nothing in 2D.
- **Display, found on the way:** a list with a range was set as a product (`(cos t, sin t,
  t/4) f·o·r·t·f·r·o·m·0·t·o·6π`, a curve's too, since Step 4f). The range is now set as
  its guards, `(…), 0 ≤ t ≤ 6π` (`range_as_guards`, display.rs).
- **Choices:** u or v defined as a constant is a number, as any constant (`(u, 1)` with
  `u = 3` is a point); a list in u alone (`(cos(u), sin(u), 1)`) is a surface, degenerate
  as the user wrote it; two components in u and v are refused ("has 3 components").
- **Not done:** a named `S(u, v) = (…, …, …)` is still refused ("only vector fields with as
  many of each are built so far"): decision 6 is the list on a row; naming one is R3g's
  ground (shaped values with inputs) or later.
- Tests: mathcore `parametric.rs`, `types.rs`, `properties.rs`'s
  `a_parametric_surface_is_sampled_over_its_uv_square`; document `parametric.rs`,
  `display.rs`; render `meshes.rs`; screens' `parametric_surfaces` (a sphere inside a torus
  coloured by height). No regression line changed.

## R3e as built (2026-12-11): ODEs, time from the text, fields as systems

- **The time is read from the text** (`ode.rs`, `time_of`): after the rates are parsed and
  the constants inlined, the free variables that aren't state are counted. None: t (and t
  can't then be a state: `t' = 1, y' = t` stays refused). One: it. Two or more: "t and x
  are on the right, besides the state: one is the time, so define the other as a
  constant (x = 1)". A primed name left over (`y' = y''`) keeps its own message. "One
  equation must be in y" is gone with the convention: `x' = -x` is one equation in t.
  `OdeSystem` knows `is_one_equation()` (drawn as (time, y), the old `independent() ==
  "x"` test everywhere: render's solution mesh and readout, document's `in_space`) and
  `uses_time()`.
- **Changed answers, on purpose:** `y'' = -y` is now in t (was x); `y' = y` from (0, 1)
  is t from 0 to 10. A second-order equation's messages say t: "phase draws … uses t".
- **A named field is a system** (`system_of(text, defs)`): a name in `defs.vectors()` is
  read as the system of its components, its inputs the state, the time from `time_of` (a
  field has none on its right unless one of its constants is called t), `text` the name;
  anything else goes to `parse_ode_with`. `reading.rs`'s refusal ("draws a system's
  solutions so far, not a named field's") is gone, and `from`/`slopes`/`particles` (and a
  phase or a 3D field's arrows) all go through `system_of`. `g = grad(f)` then `from (1, 1)`
  draws a gradient flow line. The "+" menu offers a field the same lines as a system
  (`[From, Arrows, Slopes, Particles]` in the plane, `[From, Arrows, Particles]` in space).
- **The fixed range** (`ode/solution.rs`, split out of `ode.rs` at the 800-line cap):
  `Solution::range` is no longer optional and `points()` takes no view. A system without a
  range runs t over `DEFAULT_RANGE` = (0, 10) from its point. One equation `(t0, y0)` runs
  t0 to t0 + 10, forward (my choice: decision 7 says "t from 0 to 10, the same for every
  system", but one equation's start carries its own time; starting at 0 when t0 = 2 would
  step backwards from the start, so it's "10 from the start"). `VIEW_STEPS` and
  `follows_the_view` are gone; `PlotKind::Solution`'s cost is `2 * MAX_STEPS`.
- **The "+" menu writes the range** (`subplots::range_words`): `from (0, 1) for x from 0
  to 10` under `y' = x - y`, `from (0, 1, 0) for t from 0 to 10` under `y'' = -y`.
- **Not done here:** "a system is typed and checked by the same table" (decision 7's
  second point) beyond what R3c already did; a system's `ℝ × ℝⁿ → ℝⁿ` type shows with R3h.

## R3g as built (2026-12-12): shaped inputs

The user's answers (2026-12-11), built as given; the last stage of R3.

- **A function giving a matrix**, `R(theta) = [[cos(theta), -sin(theta)], [sin(theta),
  cos(theta)]]`: `Resolved::MatrixFunction { params, matrix }`, typed ℝ → ℝ^(2×2) (ℝⁿ →
  ℝ^(m×k) for n parameters). Read when a function's body doesn't work out as a number but
  does as a matrix (`definitions.rs`, `matrix_function`); its name is a function's, so
  `R(…)` is a call. Called where a value may stand (`shape_out`'s `needs_shape` and
  `value`), it is its matrix with the arguments put in (`call_out.rs`,
  `matrix_function_call`): `R(pi/2)*v` → `vector(0, 1)`, `M = R(pi)` is a constant
  matrix, `det(R(1))` a number. Where a number is wanted it says "R(…) is a matrix, not a
  number: use R(…)*v, or det(R(…))". **It draws nothing**: its type is undrawn
  (`styles::drawn`), so "+" offers nothing and a line under it says "R is ℝ → ℝ^(2×2)
  (line 1): nothing draws it; use it in a formula, R(…)" (`reading.rs`: any definition of
  an undrawn type).
- **A function of a matrix, its shape from the call**, `f(A) = det(A)`:
  `Resolved::OfMatrices { params, body }`, each parameter a number or a square matrix
  (`Input`), the body kept as typed. A parameter is a matrix when the body takes an entry
  of it (`A[1, 2]`) or a matrix word of it (`det(A)`, `inverse`, `transpose`, `rref`,
  `rank`): read from the body as written (`call_out::matrix_parameters`), never guessed
  from use. Typed `f : ℝ^(n×n) → ℝ` by a new shape, `Shape::SquareMatrix` (n × n, n from
  each call; only ever an input); `g(A, s) = s*det(A)` is ℝ^(n×n) × ℝ → ℝ. A call
  (`of_matrices_call`, from `write_out`) takes each matrix argument's size, defines the
  parameter for that call only as the n × n matrix of hidden entry names (`Aᵐab` for row
  1, column 2: letters, so variables), works the body out to a formula in those names
  (`Expr` never holds a matrix), and puts every argument and entry in at once (so `g([[s,
  1], [0, s]], 2)` keeps the argument's s apart from the parameter s). Checked once when
  defined, at a trial size (2, or the largest entry the body takes).
  `f([[1, 2], [3, 4]])` → -2, `f([[1, 2, 3]])` → "f(…) needs a square matrix ℝ^(n×n) for
  A; the argument is ℝ^(1×3)", `y = f([[x, 1], [1, x]])` is the graph of x² - 1.
- **Named surfaces**, `S(u, v) = (…, …, …)`: `resolve_vector` takes two parameters and
  three components (it refused them, "only vector fields with as many of each"); a
  `Resolved::Vector` still, so `S(…).x` is a component call as a field's, typed ℝ² → ℝ³
  (`Drawn::ParametricSurface`: `plot`, `plot colormap`). `Definitions::surface(name)`
  tells it from a field. Its name draws it (`parametric::parse_named_surface`, through
  `Plot::from_text` and `formula_type`): its components with its parameters renamed u and
  v, whatever its definition calls them or u and v are defined as elsewhere, over the uv
  square, `S for u from 0 to pi` as a list's range. Called, `S(0, pi/2)` is a point
  (`surface_call`, a value) and `P = S(0, pi/2)` a defined point. Its definition shows as
  a list, not a column, and its name without an arrow (`display.rs`).
- **Choices:** a function of a matrix gives a number only, so far ("k(…) of a matrix gives
  a number so far", for `k(A) = transpose(A)`): its output's size would depend on n;
  `F(1, 2)` of a vector field is still refused (only a surface's call is a value: making
  it a vector changes its message, left for the user); a named surface's range words name
  u and v, its definition's own names aren't read there.
- **Changed tests, on purpose:** `F(x, y) = (x, y, 0)` was refused as a field of the wrong
  size; it is a surface now (document `vectors.rs`, mathcore `vector.rs` use four
  components for the refusal). `Shape::count` and `Type::input_count` return `Option`
  (a square matrix's count is the call's).
- Tests: mathcore `shaped_inputs.rs`, `properties.rs`'s
  `a_shaped_call_is_its_body_with_the_argument_put_in`, `stress.rs`'s
  `shaped_calls_of_hostile_arguments_answer_or_refuse_on_half_the_stack`; document
  `shaped_inputs.rs`; screens' `shaped_inputs` (`3d_shaped_inputs`: the captions, the
  sphere, nothing drawn for R, looked at). No regression line changed.

## R3g follow-up as built (2026-12-22): a field's value is a vector

- `F(1, 2)` of a vector field is now a vector, as `S(0, pi/2)` of a named surface is a
  point. The user decided this in the round-21 brief, which closes R3g's "left for the
  user". `WorkOut::vector_function_call` (it was `surface_call`) covers any
  `Resolved::Vector`. A field (as many components as parameters) gives `Tag::Vector`;
  a surface, or anything else with a different count, gives `Tag::Point`. `needs_shape`
  and the argument check take any vector-valued function. So `v = F(1, 2)` is a defined
  vector (`v ∈ ℝ²`, drawn by `arrow`), `F(2, 1) + vector(1, 1)` is vector arithmetic,
  and `show F(1, 2, 3)` prints `vector(1, 4, 9)`.
- Unchanged: `F(1, 2) + 1` still says "F is a vector field; use F(…).x". It is read as a
  scalar formula there, and the scalar reader's message wins. `show F(a, 1, 1)` with a
  symbolic argument still prints the component list `(a, 2, 1)` (the show path's own
  component-by-component call).
- Changed tests, on purpose: document `vectors.rs` and `field_operations.rs` now expect
  `show F(1, 2, 3)` and `show G(1, 2, 3)` to print `vector(…)`.
- Tests: mathcore `shaped_inputs.rs`'s `a_fields_value_at_a_point_is_a_vector`,
  `properties.rs`'s `a_fields_call_is_the_vector_of_its_component_calls`, `stress.rs`'s
  `field_values_at_hostile_points_answer_or_refuse_on_half_the_stack`; document
  `vectors.rs`'s `a_fields_value_at_a_point_is_a_vector_to_define_and_draw`.

## R3g follow-up as built (2026-12-22): matrix → matrix functions

- A function of matrices may now give a square matrix the size of its matrices:
  `g(A) = transpose(A)*A` is typed `ℝ^(n×n) → ℝ^(n×n)`, and `s(A, t) = A + t*transpose(A)`
  is `ℝ^(n×n) × ℝ → ℝ^(n×n)`. Its size comes from the call, as with `f(A) = det(A)`.
  `Resolved::OfMatrices` gained `gives: Gives { Number, SquareMatrix }`. At definition,
  the trial-size check accepts a matrix only when every matrix parameter has one size n
  and the result is n×n. Anything else (`k(A) = [[A[1, 1]]]`) is refused: "gives a number
  or a square matrix its size so far".
- `of_matrices_matrix_call` gives the call's matrix (`WorkOut::value`, `needs_shape`), so
  `g(M)`, `det(g(M))`, `f(g(M))`, `g(M)*N` and `B = g(M)` all work. In a scalar formula it
  says "g(…) is a matrix, not a number: use g(…)*v, or det(g(…))", as a function giving a
  matrix does. Nothing draws one (Undrawn, like `f(A)`).
- **`g(A) = A*A`: the shape from the call site** (the user, R3g 2026-12-11; built after
  the coordinator relayed the decision). `Definitions::bodies` keeps each ordinary
  function's body as typed. A call with a square matrix argument
  (`call_site_matrix_call`) works the body out again with that parameter as the matrix,
  at its size, through the `value` path and the scalar `write_out` path alike:
  `g([[1, 2], [3, 4]])` is `[[7, 10], [15, 22]]`, `det(g(M))` is a number, `g(3)` is
  still 9. A body that fails for a matrix says so at the call: `h(A) = sin(A)` gives "In
  h(…): A is a 2×2 matrix, not a number: …", and `A + 1` is refused the same way. A
  non-square argument says "takes a number or a square matrix for A". A point or vector
  argument takes the usual call (its messages unchanged). Choice: the caption stays
  what the body shows (`g : ℝ → ℝ`); the matrix reading is the call's, and a row
  `g([[1, 2], [3, 4]])` is captioned `ℝ^(2×2)`.
- Changed test, on purpose: mathcore `shaped_inputs.rs`'s refusal case is now
  `k(A) = [[A[1, 1]]]` (`k(A) = transpose(A)` is accepted).
- Tests: mathcore `shaped_inputs.rs`'s
  `a_function_of_a_matrix_can_give_a_square_matrix_its_size`, `properties.rs`'s
  `a_matrix_functions_call_is_its_body_with_the_matrix_put_in`, `stress.rs`'s
  `matrix_valued_calls_of_hostile_matrices_answer_or_refuse_on_half_the_stack`; document
  `shaped_inputs.rs`'s `a_function_of_a_matrix_giving_a_matrix_is_typed_and_shown`; for the
  call site, mathcore `an_ordinary_function_takes_a_matrixs_shape_from_the_call_site`,
  stress `ordinary_functions_at_hostile_matrices_answer_or_refuse_on_half_the_stack`,
  document `an_ordinary_function_at_a_matrix_is_worked_out_as_one`.
