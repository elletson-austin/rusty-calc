# Values: what a result is (O3)

Status: decided (design only, nothing built) · Front: O (for S: Steps 5, 8, 9; R: stage R3) · Touches: mathcore, document, render
Dates: discussed and decided 2026-11-24
Checked by: none (a design only: no code until the user says so). `mathcore/tests/complex.rs` checks what C4b built from decision 4.

What a value is, settled once before Steps 5 (ODEs), 8 (complex) and 9 (vectors and
matrices) each answer it their own way. Builds on the shape model in `the-model.md` ("The
type is a shape") and the unifying ideas U1, U5, U6 in `../ideas.md`. A design only: no code
until the user says so.

## Decisions (2026-11-24, the user's)

1. **A value's type is (field, input shape, output shape).** The field is ℝ or ℂ; a shape
   is a scalar, a vector (m) or a matrix (m×k). This sharpens the earlier "(n, m)": the
   user's correction was that a matrix is just ℝ⁰ → ℝ^(m×k), and the output keeps its
   arrangement because operations care about it (ℝ^(2×2) and ℝ⁴ hold the same numbers,
   but only the first has a product and a determinant).

   | value | type |
   |---|---|
   | a number | ℝ⁰ → ℝ |
   | a point or vector | ℝ⁰ → ℝ² |
   | a curve y = f(x) | ℝ¹ → ℝ |
   | a surface z = f(x, y) | ℝ² → ℝ |
   | a vector field, ∇f | ℝ² → ℝ² |
   | a constant matrix A | ℝ⁰ → ℝ^(2×2) |
   | a rotation R(θ) | ℝ¹ → ℝ^(2×2) |
   | the Jacobian of a field | ℝ² → ℝ^(2×2) |
   | z² + 1 | ℂ¹ → ℂ |

2. **A change of field lives in `Expr`; a change of shape lives in the layer above.** In
   the user's words: complex goes inside `Expr` because the difference is a change in
   field, while a change in shape is handled by the layer above. The argument: ℂ is a
   field (its elements multiply and divide like numbers); ℝ² is only a vector space.
   Shapes describe arrangement over a field. The linear-algebra course makes it concrete:
   [[0, −1], [1, 0]] has eigenvalues ±i, so complex matrices are a matrix shape over ℂ,
   not a shape of shapes.

3. **Shapes above `Expr`.** `Expr` stays one formula with one number as its value. A
   shaped value is a struct above it: its inputs and its output components, each a scalar
   `Expr` (the `Equation`/`Parametric` merge the shape model already asked for).
   Operations (∇, A·B, det, evaluating at a point) work component by component into
   ordinary `Expr`s, in the top layer of the O2 layering. Typed shaped syntax
   (`(1, 2) + (3, 4)`) is held by the reader and split into components when worked out,
   which leans O2a's open question toward a separate `Syntax` tree.

   *Why a canonical form over shapes isn't needed:* concrete vectors and matrices (known
   components) are equal exactly when their components are, so `Canon` per component is
   a canonical form for the whole value. A canonical form over *abstract* shaped objects
   (a symbol A with unwritten entries, proving A(B + C) = AB + AC) would need a product
   that doesn't commute, breaking Canon's sorting of factors; real CASes keep that apart
   (SymPy's `MatrixSymbol`, Mathematica's `NonCommutativeMultiply`). Out of scope.

4. **Complex numbers in `Expr`: `i` is a constant**, like `pi`, with Canon's rule
   i² = −1. `Number` is unchanged: 3 + 2i is `3 + 2·i`, so exact complex numbers are a
   pair of rationals for free (Canon's a + bi), and approximate ones are the evaluator's
   `Complex { re, im }` pair of floats (Step 8's design, `complex.md`). z² + 1 stays one
   formula of one variable: diff in z, `factor(x^2 + 1)` = (x − i)(x + i) and
   e^(iπ) = −1 follow. The cost: what only makes sense over ℝ (`<`, restrictions, Canon's
   sign out front, floor, min, max) must know the field, so each value carries it and real
   plots refuse complex values. How others do it: Mathematica's `I` and SymPy's `I` are
   atoms with I² = −1, the same choice.

   *The alternative weighed:* complex as a shape (z = (x, y), two real `Expr`s). Nothing
   changes in Expr, Canon or the compiler and everything stays ordered, but the product
   isn't per component (a hidden scalar type anyway), e^z, ln z, z^w expand into messy
   real and imaginary parts with branch cuts baked in, and f′(z) must be rebuilt from a
   Jacobian with Cauchy–Riemann.

5. **An ODE's solution is a way to plot a field, not a value.** Values stay formulas. A
   trajectory is a plot style of a vector field from a point (`flow F from P`; syntax for
   Step 5), beside arrows and slope fields: two styles of one value (U6). Lorenz becomes a
   defined field, a named point (R2) and a flow plot.

More decisions, the same day (in a menu and in the user's words):

6. **A type is a space → a space, each side a field raised to a shape**, as written in
   class: ∇f: ℝ² → ℝ², det: ℝ^(2×2) → ℝ, R(θ): ℝ → ℝ^(2×2), e^(it): ℝ → ℂ, |z|: ℂ → ℝ.
   This refines decision 1: each side has its own field, because some maps cross (e^(it)
   takes a real t to a point of the complex plane). The earlier (n, m) is the case
   ℝⁿ → ℝᵐ.
7. **Shaped inputs are in the model, built later.** The notation allows ℝ^(2×2) → ℝ now;
   user functions of a matrix (f(A) = A²) are built when Step 9 needs them. Above `Expr`,
   the top layer names A's entries as scalar variables (a₁₁, a₁₂, …), so `Expr` never
   sees a matrix and decision 3 holds.
8. **Everything is over ℝ unless something says otherwise.** In the user's words: "just
   assume it's over the ℝ field unless something tells you otherwise. I don't want to go
   through the trouble of saying what field each constant I am working on falls under."
   No field is ever declared. What says otherwise: `i` surviving Canon (so (i·x)² = −x²
   is real, e^(it) is complex), a definition whose value is complex (`c = 1 + 2i` is
   complex because of its value), and a complex plot (`complex <expression in z>`, where
   z is the complex variable). Shapes come from how a value is written: a tuple is a
   vector, a matrix literal a matrix, the inputs are its variables.
   **For Step 8's second look:** `complex.md` decided a constant's slider is real unless
   made complex explicitly (`slider c complex …`). Decision 8 points the other way: `c`
   with a complex value is complex without being told, so its slider would be the Re/Im
   pair. To settle in that review.

### How values live in the document

Today a definition is a name, parameters and body text, inlined while parsing; scalar only
(`a = 2`, `f(x, y) = …`); every line is re-read when anything changes; a naming line draws
nothing, indented lines under it draw (E1). Decided 2026-11-24, in a menu:

9. **A name can hold any value:** `g = grad(f)`, `P = (1, 2)`, `A = [[1, 2], [3, 4]]`.
   One kind of definition for every type. Revision R's **stage R2 (named points) folds
   into this**: P is a named ℝ⁰ → ℝ² value, and dragging it moves everything "at P".
   Results follow their sources as definitions do now (re-read when f changes; never a
   frozen copy). Naming never draws; drawing stays explicit (E1).
10. **A named result inherits its inputs:** `g = grad(f)` is ℝ² → ℝ² in x, y because f
    was defined `f(x, y) = …`; ∇ differentiates in f's parameters, in order. Explicit
    through f's definition, never guessed (CLAUDE.md's rule), and written as in class
    (g = ∇f).
11. **Components, Desmos style (decided now, not left to Step 9):** `P.x`, `P.y`, `P.z`
    for a point's or vector's components, as Desmos writes points; `A[1, 2]` for a
    matrix entry, counting from 1, as Desmos indexes lists.

### How values are drawn

Today a plot has one of eight kinds (`Curve`, `Surface`, `Contour`, `Parametric`, `Point`,
`Tangent`, `Gradient`, `Hessdet`): some are ways of drawing, some are operations dressed as
plots. Decided 2026-11-24, in a menu:

12. **A drawing is a value plus a style; the type decides which styles exist.** A plain
    `plot` uses the type's default (first below); a style that doesn't fit the type
    (`contour` under a vector field) is a ⚠ on its line. `PlotKind` becomes a style,
    checked against the type when lines are read; `Gradient`, `Tangent` and `Hessdet`
    stop being kinds: they're operations whose results are drawn by their type.

    | type | styles (default first) |
    |---|---|
    | ℝ → ℝ | graph |
    | ℝ² → ℝ | surface (option `colormap`), contour |
    | ℝ⁰ → ℝ², ℝ³ | dot (draggable when it's a named point) |
    | ℝ → ℝ², ℝ³ | curve |
    | ℝ² → ℝ² | arrows (options `normed`, on the floor), `flow from P`, slope field |
    | ℝ² → ℝ³ | parametric surface |
    | ℝ⁰ → ℝ^(2×2) | grid transformation |
    | ℂ → ℂ | domain coloring, modulus surface |
    | ℝ → ℂ | curve in the complex plane (decision 18) |
    | ℂ → ℝ | surface over the complex plane (decision 18) |
    | ℝ⁰ → ℝ | its value, shown on the line |

13. **Today's operation lines stay, as shortcuts.** An indented `gradient` under f means
    the unnamed value grad(f) drawn in its default style; likewise `tangent at (1, 2)`
    and `hessdet`. Files and habits keep working (Revision R's guardrail: typed forms stay
    shortcuts).

### Type errors

Decided 2026-11-24, in a menu:

14. **A broken or changed value makes only its dependents ⚠**, found when lines are read,
    with a message naming the cause: "div needs a field ℝⁿ → ℝⁿ; g is ℝ → ℝ (from f)".
    The editor never refuses a line (E1); this is how broken definitions already work.
15. **Types are shown in math notation, with a bundled math font.** egui's built-in fonts
    lack → and ⚠ (and likely ℝ, ℂ, ∇), so the app bundles an open-licensed math font
    (e.g. Noto Sans Math) as an egui fallback font, in the app crate only. Then ℝ² → ℝ,
    ∇, ∂, ∫ and ⚠ work anywhere in the UI. Before building: check the font's license and
    which glyphs egui's defaults already have. This lifts the old rule "never put → or ⚠
    in UI text" once it's in.

### Step 8's second look

`complex.md` (2026-11-21) predates C1 and O3. Two updates follow from decisions already
made: **`i` is `Expr::Const(I)`** (decision 4), not a new `Expr` variant, and `Number` is
unchanged; **"the real compiler refuses `i`"** becomes a ⚠ from the type (decisions 12 and
14: `y = i*x` is ℝ → ℂ, a graph needs ℝ → ℝ). Decided 2026-11-24, in a menu:

16. (Dropped 2026-12-25: a `grid` of points and `colormap` draw it, maps.md.) **A complex plot keeps its keyword:** `complex <expression in z>`, as Step 8 planned;
    inside it z is the complex variable, elsewhere the 3D axis. This is the "complex plot"
    of decision 8 that says a field is ℂ. (Weighed and not chosen: letting the style
    decide the input field, so one f(z) could be drawn as a real graph or by domain
    coloring.)
17. **A constant's slider follows its value:** `c = 2` has one slider, `c = 1 + 2i` the
    Re/Im pair, switched by editing the value; `slider c complex …` is dropped. Real plots
    that use a constant made complex get ⚠ (decision 14) instead of the change being
    refused (Step 8's old rule, from before the editor never refused a line).
18. **Maps that cross fields get styles:** ℝ → ℂ (e^(it)) as a curve in the complex
    plane; ℂ → ℝ (|z|) as a surface over the complex plane (Step 8's modulus surface).
    Added to the table in decision 12.

## Settled earlier, kept

- A point and a vector are both ℝ⁰ → ℝ², told apart by a tag only if that ever matters.
- Contour is a way to plot, not an operation. Operations are rules on shapes; a shape
  mismatch is a type error on its line ("∇ needs one output; this has 2").
- Notation (`[[1, 2], [3, 4]]` or otherwise) is Step 9's choice; O3 decides the model.

### Number sets (2026-11-25, from C4)

19. **"Field" becomes "number set": ℤ ⊂ ℝ ⊂ ℂ.** C4's periodic answers (sin(x) = 1/2 gives
    x = π/6 + 2πn) are ℤ → ℝ values, and the user asked the CAS to take every set into
    account. ℤ isn't a field (no division), so a side of a type is a *number set* raised to a
    shape. ℤ lives in `Expr` like ℂ (decision 2), as a guard `{n ∈ ℤ}` that can be typed and
    reads back (`cas/c4-solving.md`, decision 5). Decision 8 still holds: everything is over
    ℝ unless something says otherwise, and `{n ∈ ℤ}` is one more thing that says so.

## Open

None. O3 was declared decided on 2026-11-24 (the user had no further questions). It is built
with Step 9 and R3 (shapes, named values, styles), Step 8 (fields) and Step 5 (flow plots).
