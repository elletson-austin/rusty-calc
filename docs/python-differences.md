# Deliberate differences from the Python version

Status: record (closed for new features since the freeze) · Front: — · Touches: parity tests in mathcore, document, render
Dates: since 2026-11-21

**History.** The parity tests were retired on 2026-12-04 (organization.md, "O8i as built") and
this list is frozen. The regression tests (`tests/regression.rs` in mathcore, document and
render) now hold today's behavior, these differences folded in.

The parity tests' KNOWN_DIFFERENCES entries are explained here. Moved from ROADMAP.md word for word.

## Deliberate differences from the Python version

Closed for new features since the freeze (2026-11-21): Python gets none, so a feature added
here isn't a "difference". This list still records every change to behavior the parity tests
cover.

- **Malformed `diff`/`integrate`/argument counts are parse errors** (`sin(x, 2)` fails at
  parse time, not compile time), because each call is its own `Expr` variant. So their
  messages end with the position: `sin() can't take 2 argument(s) (at position 0)`.
- **`substitute` works out `diff(...)` first.** Python substituted into `diff(f, x)` naively,
  turning `diff(f, x)` with x = 3 into `diff(f(3), 3)`, which is meaningless. Nothing reached
  that path yet.
- **Nesting deeper than 200 levels is an error**, rather than a crash.
- **A contour interval ≤ 0 gives no levels**, where Python raised `ZeroDivisionError`.
- **Only ASCII digits are numbers.** Python's `isdigit()` also accepted `²`, then `float()` raised a
  `ValueError` that isn't a `MathError`.
- **Evaluation is one point at a time** (`Compiled::eval(&[f64])`) instead of numpy arrays.
  Sampling loops over points; it's fast without vectorization, and can go parallel later.
- **The Lorenz simulation isn't ported as GPU code.** Per the Python roadmap's Step 5 it
  becomes a preset of general ODE systems in `mathcore`. Until then `add lorenz` and
  `remove lorenz` still work: the document holds its parameters as plain data.
- **Undo and redo** (`undo`/`redo` commands, plus a line in `help`): Python roadmap Step 1g,
  which the Python version doesn't have yet.
- **Ranges must be finite.** `range x -inf inf` is refused ("Ranges must be finite numbers.");
  Python accepted it and broke the view.
- **Simulation parameters are checked.** `steps`, `num_points` and `seed` need a whole number
  ≥ 0; Python stored any value.
- **Actions take ids instead of plot objects**, so a stale id (a plot already removed) gives
  the error "That plot no longer exists." instead of a Python `ValueError`.
- **Camera matrices use wgpu's depth range (0..1)** instead of OpenGL's (−1..1). Where things
  land on screen (x, y) is unchanged.
- **Cameras are values.** Python's `camera.orbit(dx, dy)` changed the camera; here
  `camera.orbited(dx, dy)` returns a new one.
- **The Lorenz attractor isn't drawn.** `add lorenz` still adds it to the document, and the
  3D view says it returns with ODE systems (Python roadmap Step 5).
- **`range` works in 3D** (M1): it sets a wall of the 3D box, which plots are cut off at.
  Python refused it there ("Ranges only apply in 2D views"). In the parity script, `range x
  1 2` typed in 3D now sets the box. 3D contours pick their levels inside the box's height,
  so `contour z = x^2 + y^2` shows levels 1..9 where Python drew 20..180 out of view (the
  render parity case uses a box tall enough to hold Python's levels, and matches).
- **Plots are matched by meaning, not exact text** (2026-11-21). `mathcore::meaning` reads a
  plot's text without the definitions: spacing, parentheses, implicit multiplication, number
  formatting, an inferred `y =` and a parametric curve's default range don't matter
  (`y=x^2`, `y = x^2` and `x^2` are one plot); since C1e (2026-11-23) neither does the
  canonical form's order and collecting (`x + 1` and `1 + x`, `x*x` and `x^2`), but what
  cancelled does (`x/x` and `1` differ), as do defined names (`a*x` vs `2x` while `a = 2`). It
  decides what `remove` removes, what's "already plotted", and which contour
  `contour … every 5` changes. Editing a row into a copy of another plot is refused too, so
  there's at most one plot per meaning and kind. Parity: with `z = x*y` and `contour x*y`
  plotted, `remove x*y` now asks which (Python removed the contour, the one with that text).
- **New function names change how words split** (Step 6): `gamma`, `lgamma`, `digamma`,
  `polygamma`, `factorial`, `tangent` (and the reserved `at`, `point`, `hide`, `unhide`, `gradient`, `normed`), the trig family's `asec acsc acot sech csch coth asech
  acsch acoth`, and (6c, 6d, 2026-11-24) `erf`, `erfc`, `beta` and `besselJ`. A file
  defining `gamma = 2` or `beta = 2` no longer opens cleanly, and `acot(x)` with a
  constant `a` defined is now arccot, where Python read it as `a*cot(x)` (as `asin` already
  worked in both); likewise `erf(x)` is the error function, where Python split the word into letters.
- **WASD moves the 3D camera while the pointer is over the view** (Python: while the view
  had keyboard focus), unless a text box has focus.
- **Limits on what can be typed and plotted** (found by stress testing; each was a crash or
  a hang in the Rust port, and most were in the Python version too). `tests/stress.rs` in
  mathcore, render and app checks each one on a 1 MB stack with a timeout:

  | Limit | Value | Without it |
  |---|---|---|
  | Expression depth (`MAX_DEPTH`) | 100 levels (a 100-term sum) | stack overflow: the app crashed at ~300 |
  | Expression length (`MAX_LENGTH`) | 10 000 characters | a pasted megabyte froze the app |
  | Derivative size (`MAX_SIZE`) | 20 000 nodes | 10 nested `diff()`s never finished |
  | Evaluation cost (`MAX_COST`) | 50 M per point (3 nested integrals are fine, 4 aren't) | `show` of 4–5 nested integrals hung |
  | Plot cost (`MAX_PLOT_COST`) | 20 M evaluations to draw | plotting a 3-deep integral froze the app |
  | Contour levels | the loop is bounded | `every 1e-6` over huge values hung |
  | Grid lines | 400 per axis (an axis gets its own spacing past that) | `range x -1e6 1e6` + `range y 0 0.001` ran out of memory |
  | Range width | finite, within ±1e30, and wide enough for the GPU's 7 digits | infinite or blurry views |
  | Numbers | larger than f64 (`1e400`) is a parse error | became `inf`, which prints as `i*n*f` |
  | GPU vertices | points beyond f32 are left out | sent to the GPU as infinity |
  | Viewport texture | clamped to the GPU's maximum size | a huge window failed to render |
  | Output log | the last 1 000 messages | the UI slowed down over a long session |

  The app's main thread also gets an 8 MB stack on Windows (default 1 MB), like Linux
  and macOS, through `crates/app/build.rs`.
- **Numbers are exact, and pi and e are symbols** (Track C, C1b, 2026-11-22): typed
  decimals are exact fractions, an integer over an integer is one number, and arithmetic
  on exact numbers stays exact, so `show 1/3` prints `1/3` (Python: 0.3333333333333333)
  and `0.1 + 0.2 - 0.3` is exactly 0. `pi` and `e` print as their names (`pi*cos(pi*x)`,
  not `3.141592653589793*cos(…)`) and become numbers only when compiled. `approx(…)`
  marks a number approximate. A literal too small to be a fraction (`1e-400`) is
  approximate rather than an error. (Document parity: one `KNOWN_DIFFERENCES` entry.)
  Since I3a (2026-11-29, `cas/i3-risch.md`) an exact number holds up to 2^32768 (nearly
  10 000 digits), so `show 10^400` prints `1e400`, worked out exactly, where Python's
  float overflowed and left `10^400` (one mathcore `KNOWN_DIFFERENCES` entry);
  `1e-400` is exact too, and only literals past that bound are approximate.
- **Simplifying goes through the canonical form, with guards** (Track C, C1d,
  2026-11-23): derivatives and `show` collect like terms and print in a fixed order
  (`2*x*cos(x^2) - cos(x)`, not `cos(x^2)*(2*x) - cos(x)`; `12*x^2`, not `4*(3*x^2)`),
  and what cancels is kept as guards (`show x/x` is `1 {x ≠ 0}`, where Python printed
  `x/x`). Mathcore parity: 23 `KNOWN_DIFFERENCES` entries, each checked equal to
  Python's answer on a grid of points (`known_differences_mean_the_same`).
- **Antiderivatives, and exact definite integrals** (Track C, C3, `cas/c3-integration.md`,
  2026-11-25): `integrate(f, x)` and `integrate(f)` are antiderivatives (Python: an
  error), and `integrate(f, t, a, b)` is exact where f and the answer are defined
  everywhere: `integrate(cos(t), t, 0, x)` is `sin(x)`. So the readout of that plot at
  x = 1234 is 0.60193, where Python's 64-point numeric integral over [0, 1234] gave 48.21
  (sin 1234 = 0.60193). Mathcore parity: one `KNOWN_DIFFERENCES` entry
  (`show integrate(x)`); render's readout parity: one.
- **No derivative at a kink** (front D, `derivatives.md`, decision 5, 2026-11-25):
  `diff(|x|)` is `sign(x) {x ≠ 0}` and `diff(sign(x))` is `0 {x ≠ 0}` (Python: `sign(x)`
  and `0`, so sign(0) = 0 made |x|′(0) = 0). The tangent of |x| at 0 is refused ("isn't
  differentiable at x = 0") instead of drawn flat. Mathcore parity: two more
  `KNOWN_DIFFERENCES` entries, equal to Python's answers wherever x ≠ 0.
- **`i` is the imaginary unit, never a variable** (Track C, C4b, `cas/c4-solving.md`;
  `complex.md`'s decision, 2026-11-21): `i` reads like `pi`, with i² = −1, so `show i*i`
  is `-1` where Python had a variable i, `i = 3` is refused as a built-in name, and a
  plot with i in it (`y = i*x`) is refused with a message until Step 8. No parity case
  used i, so no `KNOWN_DIFFERENCES` entry.
- **Every view keeps its own camera** (Python roadmap Step 3b): coming back to 3D, or to
  a plane, restores the view you left there (angle, zoom, center, projection), and a
  plane you haven't visited starts from its default. The Python version converted one
  camera into the other: the new 3D camera kept the 2D zoom, so after `range x -5 5` the
  3D view started far too close (its roadmap's Step 3 lists that as a bug), and a 2D view
  started at the 3D camera's center and distance.
- **Scrolling a 2D view zooms toward the cursor** (Python roadmap Step 3d); the Python
  version zooms about the middle of the view.
- **Palette colors are rounded to 8 bits per channel** (blue is `#5c9efa`, which is
  0.3608 rather than 0.36 red): invisible, and it makes saved colors exact.
- **Tab over the view toggles the projection without moving keyboard focus**, and clicking
  or dragging the view takes focus away from text boxes, so WASD keeps working. (The first
  Rust version let egui's Tab focus-switching put focus in a text box, which stopped WASD.)
- **The 2D grid is grey graph paper in three levels** (every 0.2, 1 and 5 units at the default
  zoom, white at 4%, 9% and 19%, the axes at 60% and 1.5 px), and the hover readout and the
  curves' names are one legend panel at the top right (`docs/design/view-2d.md`). Python had one
  grid spacing with every 5th line brighter, and a separate readout box. The grid parity case
  (`grids_differ_from_the_python_version_on_purpose`) holds the Rust numbers.
