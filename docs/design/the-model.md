# The model: operations vs plotting (Revision R)

Status: decided; R1 built (see editor.md), R2 and R3 open · Front: R · Touches: all crates
Dates: decided 2026-11-21
Checked by: `document/tests/lines.rs`, `reading.rs`, `subplots.rs` (R1: operations apart from drawing, a subplot per way to draw); `mathcore/tests/graph.rs`, `properties.rs` (`a_functions_graph_is_the_function`); R2 and R3 are open: unchecked.

The user's design: operations give a typed result, a shape (n, m); plotting shows a result by its shape. Its stages and what waits on them. The R1 implementation (the editor) is in editor.md. Moved from ROADMAP.md word for word.

## Revision R: operations on functions, and plotting their results (major design revision)

Decided 2026-11-21, after M2–M4, and sharpened the same day. Implementation is to be
discussed before it starts; this section records the model and what it changes.

### The model: two separate things

**1. Operations do math.** An operation is applied to a function (and sometimes a point) and
gives a result *of some type*. In the user's words: a gradient is something applied to a
function that results in some type of behavior, whether it's another function that can be
plotted, or a slope field, or a point, or a number.

```text
operation                    result               (its type)
∇f                           a vector field       (shown as arrows; a slope field)
tangent plane of f at P      a function           (a linear one)
∂f/∂x, det(Hessian of f)     a function
critical points of f         points
f(P), ∇f(P), D_u f(P)        a number, a vector, a number
```

**2. Plotting shows a result**, in a way that depends on the result's *type*, not on which
operation made it. A function can be plotted; so can a vector field, a point.

```text
result type      ways to plot it                           options
function         graph (curve or surface), contour          contour's interval
vector field     arrows (later: slope field, streamlines)   scaled | normed;
                                                            on the box floor | on the graph
point            a dot (draggable, if it can move)
number, vector   a value (in the list, the readout)
```

So the distinction is: **"what is it" (an operation's result) is separate from "how is it
shown" (a plot of that result)**.

### The type is a shape: every value is a map ℝⁿ → ℝᵐ (decided 2026-11-21)

Rather than a zoo of types, a value is a map from n inputs to m output components, and its
type is just the pair (n, m). One structure holds any of them: the input names and the
component expressions (what `Equation` and `Parametric` already are, merged).

```text
(n, m)    what it is            plotted as (by default; other styles where they fit)
(0, 1)    a number              a value
(0, 2|3)  a point               a dot
(1, 1)    a curve y = f(x)      a graph
(1, 3)    a parametric curve    a space curve
(2, 1)    a surface z = f(x,y)  a graph, or contours
(2, 2)    a vector field        arrows (scaled | normed; floor | on the graph)
(2, 3)    a parametric surface  a surface (spheres and tori for free)
```

- **Operations are rules on shapes:** ∇ takes (n, 1) to (n, n); evaluating at a point takes
  (n, m) to (0, m); a tangent at P keeps (n, 1); divergence takes (n, n) to (n, 1); curl
  keeps (3, 3); the Jacobian gives an m×n matrix (with Step 9). A type error is a shape
  mismatch: "∇ needs one output; this has 2".
- **Plotting dispatches on the shape** and a chosen style, which is where M4's `normed`
  and "on the floor" live (for every (2, 2) value, not just ∇f).
- **The limit:** shapes don't tell apart things that look the same (a point and a vector are
  both (0, 2)). A small tag can be added if that ever matters.

- A **contour is a way of plotting a function**, like its graph. It isn't an operation.
- A **tangent plane is an operation** (f, at a point) whose result is a function, which is
  plotted (a patch of its graph, with a dot at the point).
- A **gradient is an operation** whose result is a vector field, plotted as arrows. M4's
  `normed` and "on the floor" are options of *plotting a vector field*, so any vector field
  gets them, not just ∇f. The same result can also feed further operations without being
  plotted: ∇f at P is a vector, ∇f · u a directional derivative.
- **Functions are defined once.** An operation refers to f; nothing holds its own copy of
  the equation text, as `contour z = …`, `tangent z = … at (1, 2)` and `gradient z = …` do
  now. Change f (its text, or a slider it uses) and every result and plot built from it
  follows.
- **The plot list shows the structure:** a function, the operations applied to it, and how
  each result is plotted.

### Why

- It's how the math is thought of: ∇f, a tangent plane and level curves aren't objects on
  their own; each is something done to f, and means nothing without it.
- Today they drift apart: editing a surface's row leaves its contour, gradient and tangent
  plane on the old equation, since each kept its own copy.
- It makes the next ones (Hessian determinant / the second derivative test, directional
  derivatives, normal vectors, the ODE step's slope fields) the same kind of thing, instead
  of one more standalone plot kind each: an operation giving a typed result, plotted by its
  type. A slope field is then a vector field plotted as arrows, whatever made it.
- It lines up with Step 9 (vectors and matrices as values): a vector field and ∇f(P) are
  the first vector-valued results.

### What carries over

The drawing code (M1's box, M2's tangent patches and dots, M4's arrows and `normed`), picking
and dragging (M3), hiding, definitions and the dependency checks ("Can't remove a: used by
…", refusing changes that would break a plot), and `meaning` all stay. What changes is where
a plot's function comes from: a reference, not its own text.

### Stages (decided 2026-11-21)

Each stage is useful by itself, and the next one builds on it. The guardrails for all of
them: typing a formula stays a shortcut (`contour z = x^2 + y^2` keeps working, as a function
nobody named), and the result types are a short list driven by the courses, not a general
computer algebra system.

- [x] **R1. One function, many plots** (done 2026-11-22 as the editor, E1–E4: see "R1 plan").
      Plots refer to a function (by name, `contour f`,
      `gradient f`, `tangent f at (1, 2)`, or by picking its row) instead of holding their
      own copy of the formula. A typed formula is an unnamed function. Contour becomes a
      way of plotting a function (like its graph), not an operation. The plot list shows a
      function with what's built on it beneath it. Fixes the drifting copies, and mostly
      reuses what exists: definitions, dependency checks, re-reading plots when a
      definition changes. Most of the value, least risk: the next step, before `hessdet`.
- [ ] **R2. Named points.** `P = (1, 2)`: a point of its own, shared by everything "at P"
      (tangent plane, later normals and directional derivatives), dragged once to move
      them all. Builds on M3's points and dragging.
- [ ] **R3. Typed results, as shapes.** Values are maps ℝⁿ → ℝᵐ (see "The type is a shape"):
      `g = ∇f` is (2, 2), ∇f(P) is (0, 2), f(P) and D_u f(P) are (0, 1), critical points are
      (0, 2|3). Plotting picks how to show a value by its shape (a (2, 2) as arrows, with
      M4's scaled / normed and floor / on-the-graph options). Vector values are Step 9's
      design, so R3 is done as part of Step 9 rather than as its own project. Ideas to weigh
      then: U1 (the Jacobian as the one derivative), U3 (implicit equations as contours),
      U4 (graphs as parametric surfaces), U5 (evaluation as composition).

### Before more plot kinds

`hessdet` (the rest of the M pass) and later derived plots should wait for R1, so they're
built as plots applied to f from the start.
