# Complex numbers (opt-in)

Status: decided 2026-11-21, revised 2026-11-24 by O3; 8a, 8b, 8c and 8f built 2026-12-25, 8d and 8e 2026-12-27 ("As built", at the end) · Front: S · Touches: mathcore, render, app
Dates: decided 2026-11-21; second look 2026-11-24 (`values.md`, decisions 4, 8, 16–18)
Checked by: `mathcore/tests/complex.rs` (i, Canon's a + b·i, the complex evaluator, complex constants), the complex properties and stress cases, `document/tests/complex.rs` (the two sliders, `show`), and a screenshot of the sliders. Complex plots are not built, so nothing checks them.

Step 8. Written before Track C made numbers exact (Number = Exact | Approx) and before O3; read "O3 revisions" at the end first. Moved from ROADMAP.md word for word.

## Step 8: Complex numbers (opt-in)

**Goal:** complex values when you ask for them (`show`, a complex-plane view), and no change
at all to the real plots: same speed, same results.

### The design (decided 2026-11-21)

- **Two evaluators, one compiler.** The compiled tree (`Node`) stays as it is. `eval_node`
  becomes generic over a small `Scalar` trait implemented by `f64` and a new
  `mathcore::Complex { re, im }`. Rust compiles a separate copy for each type
  (monomorphization), so the real copy is the same code it is today: no added cost unless
  complex is used. This is the "second real use" CLAUDE.md asks for before a generic. A
  third: dual numbers (U2), exact derivatives from the same evaluator.
- **`Complex` is mathcore's own type** (about 200 lines: arithmetic, exp, ln, powers,
  trig, sqrt, abs, arg, conj, re, im), not a dependency. Principal branches for ln, sqrt
  and powers; the branch cuts show as seams in the pictures, which is worth seeing.
- **`i` is the imaginary unit.** A new `Expr` variant (it can't be an `f64` `Num`), so
  every `match` on `Expr` points at its few new cases. The real compiler refuses it with
  a message pointing at the complex view, so `y = i*x` fails cleanly instead of drawing NaN.
- **Functions that only make sense for reals** (floor, ceil, sign, min, max) give NaN
  (undefined) for a non-real argument, the way `sqrt(-1)` is NaN in real plots now.
- **`show` prints complex results:** `show (1+i)^2` → `2i`, `show e^(i*pi)` → `-1`.
- **The complex-plane view:** a new view mode, Re horizontal and Im vertical, with the
  2D grid and navigation it already has. A complex plot (`complex z^2 + 1`, a new plot
  kind) is drawn there by **domain coloring**: each pixel's hue is arg f(z) and its
  brightness |f(z)|, so zeros, poles and branch cuts stand out. In 3D the same plot is
  the **modulus surface** |f(z)|, colored by arg.
- **Speed of the picture:** a grid of about 256×256 complex evaluations per view, sent to
  the GPU as a texture (a new `Shape::Image`), kept under a cost limit like
  `MAX_PLOT_COST`, and re-made only when the view changes (the frame plan's signatures
  already do that). If panning feels slow, compiling the expression to a WGSL shader
  is the fast path (DESIGN.md: "start CPU, revisit if slow").

### Decisions (2026-11-21)

- **`i` is always the imaginary unit**, like `e`. It can't be a variable name any more
  (`integrate(i^2, i, 0, x)` is refused): a deliberate difference from the Python version.
- **A complex plot is typed `complex <expression in z>`**, like `contour`. Inside it `z` is
  the complex variable; everywhere else `z` stays the 3D axis.
- **The generic evaluator is approved** (the `Scalar` trait above), as CLAUDE.md requires
  for a generic.
- **Definitions can be complex** (`c = 1 + 2i`), and a slider can be complex, **by explicit
  choice only**: a constant's slider is real unless you make it complex
  (`slider c complex …`, or a toggle on its row). A complex slider is **two sliders**, one
  for the real part and one for the imaginary part, each with its own range, step and
  number box, like the real slider (decided 2026-11-21, instead of a 2D pad). A complex
  constant is refused in real plots, and making a constant complex while a real plot uses
  it is refused with nothing changed, naming the plot ("Can't make c complex: y = c*x would
  stop working"), the same rule as every definition change in Step 4.
- Later: images of grid lines under f (conformal maps), roots and poles as dots,
  contour integrals.

### Sub-steps

- [x] **8a. `Complex`** with its functions, tested against identities (properties:
      exp(ln z) = z, |zw| = |z||w|, Euler's formula, Cauchy–Riemann by finite differences).
- [x] **8b. Generic evaluation** (`Scalar`, `eval_complex`), with a timing check that real
      plots are no slower, and every existing test unchanged.
- [x] **8c. `i` in the parser**, refused by the real compiler; `show` prints complex values.
- [x] **8d. Complex plots** (as built below): domain coloring of a function over a grid
      (`w = c^2 + 1`, `plot colormap`), in the xy view (no view mode of its own and no
      `complex` keyword: `maps.md`, "Decided since, and open"), readout (z, f(z), |f|, arg),
      save/load and the round-trip property.
- [x] **8e. The modulus surface in 3D** (as built below): the same `plot colormap` line, in
      the 3D view.
- [x] **8f. Complex definitions and complex sliders.** A complex constant inlines as its
      value (a complex literal, still one node). `slider c complex <re lo> <re hi> <im lo>
      <im hi>` gives c two sliders, Re and Im (each a `Slider`, -10 to 10 by default and
      widened to the value, like 4d); `slider c lo hi` makes it real again (refused while
      c's value isn't real). Dragging either slider is one undo step (the Step 4d
      gesture), and changes only its own part. Saved as a `slider … complex` line;
      added to the round-trip property.

### O3 revisions (2026-11-24; `values.md` decisions 4, 8, 16–18)

Where this file and O3 disagree, O3 wins (and since 2026-12-25 `maps.md`: no `complex` keyword and no
view mode of its own; a complex function is colored over a `grid` of points the user makes):

- **`i` is `Expr::Const(I)`**, like `pi`, not a new `Expr` variant; Canon has i² = −1.
  `Number` is unchanged: exact complex numbers are a + b·i with rational a, b; the
  evaluator's `Complex { re, im }` is the approximate pair.
- **"The real compiler refuses `i`"** becomes a ⚠ from the value's type: `y = i*x` is
  ℝ → ℂ, and a graph needs ℝ → ℝ.
- **Fields are never declared** (decision 8): a value is over ℝ unless `i` survives Canon,
  a definition's value is complex, or it's a complex plot. The `complex <expression in z>`
  keyword stays (decision 16).
- **Sliders follow the value** (decision 17): `c = 1 + 2i` gets the Re/Im pair without
  being told; `slider c complex …` is dropped. Making c complex while a real plot uses it
  is allowed, and that plot shows ⚠ (the editor never refuses a line).
- **Styles for maps that cross fields** (decision 18): ℝ → ℂ as a curve in the complex
  plane, ℂ → ℝ as a surface over it (this file's modulus surface).

## As built: 8a, 8b, 8c, 8f (2026-12-25)

**The evaluator.** `mathcore::Complex` (`numeric/complex.rs`, the one root sums already used,
now public with `f64` parts) is a third `Scalar`; its side of the trait is
`numeric/complex_scalar.rs`. `compile_complex(expr, inputs)` gives a `CompiledComplex`
with `eval(&[Complex]) -> Complex`; it builds the same `Node` tree as `compile`, with one
new node, `Node::I`.

- A real input gives the real evaluator's answer to the bit, where that has a finite one:
  each operation on real operands is tried in real arithmetic first. So `cbrt(-8)` is -2,
  while `(-8)^(1/3)`, which has no real answer, is the principal 1 + √3·i.
- On a branch cut a real argument is taken from above: arg(-1) = π, `atanh(2)` has
  Im = -π/2.
- Only of real numbers (NaN elsewhere): floor, ceil, sign, gamma, lgamma, digamma,
  factorial, erf, erfc, the two-argument functions, a sum's bounds, an integral's bounds
  (the numeric integral runs along the real line) and `rootsum`.
- A comparison of values that aren't real fails. `!= 0` and "defined" are still answered.
  A message for `{z <= 2}` belongs to the caller that reads such a line, from the types of
  its sides; the evaluator only gives NaN.

**The real compiler** refuses `i` as before ("needs a real number"), except under `|…|`
with no variables, which is worked out to its number. So `|c|` is real, in formulas and in
types.

**Constants.** `c = -0.8 + 0.156i` is a definition of type ℂ, exact while its arithmetic is
(`(1 + i)^2`), else two approximate numbers worked out from the body as written (not from
Canon's rewriting of it, so each function takes its principal branch). One whose imaginary
part comes out 0 is a real constant; in an approximate value a part below 10⁻¹⁴ of the
modulus counts as rounding, so `e^(i*pi)` is -1. A complex constant is written into the
functions and formulas that use it, in the GPU's text too (it has no complex inputs yet).

**Sliders.** Differs from the plan: there is no `slider c complex` (O3, decision 17). A
constant whose body is a written `a + bi`, `bi` or `i` has a Re and an Im slider; `a + 0i`
keeps both, so a drag through 0 doesn't lose one. The line is rewritten `c = a + bi`, the
part not dragged keeping its digits. Ranges are saved as
`slider c <re lo> <re hi> <im lo> <im hi> step <re> <im>`. Making a constant complex, by a
slider or by typing, is never refused: the lines that need a real number say so.

**`show`** prints an exact a + b·i as it is, and any other closed complex value as decimals
(`show e^(i)` is `0.5403023059 + 0.8414709848*i`).

**Found, and left.**

- `diff`'s rules are the real ones. Over ℂ, acosh's `1/sqrt(x^2 - 1)` is the derivative only
  where Re z > 0, and those with `abs` in them (abs, asec, acsc) aren't derivatives at all.
  A complex plot of a `diff` needs that looked at first.
- A long chain of exact complex constants (`k_n = k_(n-1)^2 + c`) reads in under a second in
  a release build (20 to 60 links: 0.3 to 0.9 s), far slower than the same real chain
  (milliseconds): Canon multiplies out numbers of up to `MAX_BITS`. Bounded, not fast.
- A row that is only a complex value (`c^2`) says it needs a real number; `show` answers it.
- No `re`, `im`, `arg` or `conj` functions (not asked for).

## As built: 8d, domain coloring (2026-12-27)

**What works.** `c = grid(-2 - 2i, 2 + 2i, 400)`, `w = c^2 + 1`, and `plot colormap` under it
(the "+" offers it) color each point's cell by w's angle (hue: red at 0, green at 2π/3, blue at
−2π/3, cyan at π) and size (lightness: black at 0, the pure hue at |w| = 1, white toward ∞). Grey
is "no value here": a division by exactly 0, or an overflow that became inf − inf. An infinity
alone is white. A pole is white around; the GPU's points are f32, so a grid point meant to be
on it is often a hair beside it and white too (the readout, in f64, says it has no value).
The legend has the hue bar and, at the cursor,
`c = 1 + 1i: w = 1 + 2i, |w| = 2.23607, arg = 1.10715`. It's drawn in the xy view.

**Where it is.** mathcore `maps/coloring.rs` (`Coloring`, `coloring_of`),
`work_out/grid_out.rs` (`values_on_grid`: a formula of a grid's points is `Resolved::OnGrid`).
document `plot/coloring.rs`, `reading/coloring.rs` (`PlotKind::Domain`). render `pictures.rs`
(`Paint::Values`, `domain_color`, the CPU reference), `legend.rs`. app `shaders.wgsl`
(`domain_color`): it is the pictures path with a map of one step.

**Choices.**
- Only a formula over one grid in ℂ is a value at each point; over a grid in ℝ the name is
  refused as before. A value can be built from another, from functions and constants.
- Constants are read from the buffer, so a slider builds no new shader.
- A formula the GPU lacks (`erf`) keeps its line, with a warning, and draws nothing.
- `plot colormap` is the only style; others say so.
- The GPU is f32: far past 1e38 a point is white or grey where the CPU still has a number.

## As built: 8e, the modulus surface (2026-12-27, round 33)

**What works.** 8d's line, seen in 3D: under `c = grid(-2 - 2i, 2 + 2i, 400)` and
`w = c^2 + 1`, `plot colormap` draws the surface |w| over the plane (Re c on x, Im c on y) in
`view 3d`, and the flat picture in the xy view as before. Each point has the hue of w's angle,
at full strength: the flat picture's darkening by size is left to the height. No new word; the
one change in what the app says is that a value's line no longer notes "the picture is drawn in
the xy view" in 3D.

**The words are open** (a choice made while building, easy to change): the-model.md makes a
new way to draw a new subplot style. Here the 3D view picks the surface, as it does for where
dots and curves go. A style of its own (`plot surface`, say) would be a new `Style` offered by
"+", `plot colormap` meaning what it does now in the xy view; files written today stay valid.

**Where it is.** render `meshes/modulus.rs`, built from `Coloring::at` (mathcore's complex
evaluator, not the GPU). Nothing new in mathcore or document.

**Choices.**
- Sampled at the grid's own points where there are at most 100 a side, else 100 evenly over
  the grid's rectangle (what the box shows of it).
- Cut at the box's floor and ceiling: a crossing is found by halving the edge 16 times and
  working w out there, so a pole leaves along a rim at the box's height. A pole between
  samples whose neighbours are all inside the box isn't seen, as for any sampled surface.
- A corner with no value leaves a hole. w = 0 has no angle and takes angle 0's hue.
- At most `MAX_PLOT_COST` in all: past it, the crossings are interpolated, and a value too
  slow for the samples alone draws nothing and says so.
- It's drawn from the CPU's values, so it also draws where the flat picture can't (a grid too
  fine for f32, a function the GPU lacks); the line's warning is about the flat one.

**The key and the value at the cursor (round 34).** In 3D a modulus surface has the legend's
panel, top right: its formula, the hues' bar and "height: |w|" (`render/legend.rs`,
`surface_legend`). No other plot has a legend in 3D. With the cursor on the surface a dot marks
the point and the panel reads it as the flat picture does, `c = 0.5 + 1.5i: w = …, |w| = …,
arg = …`; (Re, Im) is rounded to what a pixel shows, and w is worked out there. The point is
found by the ray on the value itself (`render/picking.rs`, `value_under`, in at most 1000
steps, fewer for a slow value, none for one too slow), not on the drawn triangles. Other
surfaces in front of it don't hide it from the cursor.

**Its light (round 34).** The side a viewer sees first is turned from the light above and drew at
3 tenths of its hue. A modulus vertex's normal has length 2 (`SOFT_NORMAL`), which the shader
reads as soft light: 0.65 ambient and 0.35 diffuse (other surfaces: 0.3 and 1).

**Left.** A value at the cursor on a `z = f(x, y)` surface: `surface_hit` takes any height, but
which plots are read, and where it's shown in 3D, is a design question.

## As built: the 3D legend for every surface (round 35, P1)

The panel is shown in 3D whenever a surface is drawn: a row for every surface (graphs, tangent
planes, parametric ones, modulus surfaces), in document order, at most `MAX_LEGEND_ROWS`. With
the cursor on a surface, the header is its (x, y), each z = f(x, y) row (a tangent plane's too)
says its z there (`—` where undefined or outside its restriction), and a dot marks the point
on that surface. `value_under` now finds graphs z = f(x, y), tangent planes and modulus
surfaces, the nearest first, so a surface in front does hide a modulus surface from the cursor.

A graph can jump (1/x), and a ray passing between the two sheets changes side without meeting
anything: a crossing farther than a millionth of the box's side from the graph is passed over.
The points are found on the function, not the drawn triangles. Contours, curves and points
have no row, and parametric surfaces and x = f(y, z) aren't picked.
