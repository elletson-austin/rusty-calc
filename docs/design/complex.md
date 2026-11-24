# Complex numbers (opt-in)

Status: decided 2026-11-21, not built; needs a second look against C1's exact Number · Front: S · Touches: mathcore, render, app
Dates: decided 2026-11-21

Step 8. Written before Track C made numbers exact (Number = Exact | Approx): revisit before building. Moved from ROADMAP.md word for word.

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

- [ ] **8a. `Complex`** with its functions, tested against identities (properties:
      exp(ln z) = z, |zw| = |z||w|, Euler's formula, Cauchy–Riemann by finite differences).
- [ ] **8b. Generic evaluation** (`Scalar`, `eval_complex`), with a timing check that real
      plots are no slower, and every existing test unchanged.
- [ ] **8c. `i` in the parser**, refused by the real compiler; `show` prints complex values.
- [ ] **8d. The complex-plane view and complex plots**: domain coloring, readout
      (z, f(z), |f|, arg), save/load and the round-trip property.
- [ ] **8e. The modulus surface in 3D.**
- [ ] **8f. Complex definitions and complex sliders.** A complex constant inlines as its
      value (a complex literal, still one node). `slider c complex <re lo> <re hi> <im lo>
      <im hi>` gives c two sliders, Re and Im (each a `Slider`, -10 to 10 by default and
      widened to the value, like 4d); `slider c lo hi` makes it real again (refused while
      c's value isn't real). Dragging either slider is one undo step (the Step 4d
      gesture), and changes only its own part. Saved as a `slider … complex` line;
      added to the round-trip property.
