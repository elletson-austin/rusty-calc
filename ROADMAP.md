# Port roadmap

The plan for bringing The Calcutorium (`../the-calcutorium`, ~4,200 lines of Python) to Rust.
Steps go in order; each ends with every test passing and clippy clean. Tick boxes as they finish.

**"Compatible" means:** the same expression language, commands and behavior, so a `.calc`
script (Python roadmap Step 2) works in both versions. Differences are listed at the bottom.

The Python roadmap's Step 1 design (one immutable `Document`, pure actions, undo) is built
in directly instead of porting the event-based `Scene` first. It suits egui's model well:
the UI reads the document every frame, so no change events are needed.

## Order at a glance

| Step | What | Ports from Python |
|---|---|---|
| P0 ✅ | Workspace + `mathcore` | `mathcore/`, its tests |
| P1 ✅ | `document` crate: plots, view, document, pure actions, commands, undo | `scene.py`, `app/`, `test_app.py` |
| P2 ✅ | `render` crate, pure half: meshes, readout, camera math | `render/meshes.py`, `readout.py`, `camera.py`, their tests |
| P3 ✅ | eframe shell: command bar, output log, plot list, panels | `ui/` minus the viewport |
| P4 | wgpu viewport: grid, curves, surfaces, contours, 3D + 2D cameras, labels | `renderer.py`, `viewport.py`, `overlay.py`, shaders |
| P5 | Screenshot tests at 1x and 1.5x scaling | `test_ui.py` |
| P6 | Parity check against Python, then retire the Python version | — |

After P6, development continues with the Python roadmap's Steps 2–5 (save/open, cameras as
data, definitions and sliders, ODE systems), written in Rust.

## P0: Workspace and math core ✅

- [x] Cargo workspace, edition 2024, `unsafe` forbidden, clippy clean with `-D warnings`
- [x] `mathcore`: tokenizer, parser, `Expr` enum, printing, `free_vars`
- [x] `diff`, `expand_calculus`, `simplify`, `substitute`
- [x] `compile` → `Compiled::eval` (replaces the numpy compiler; 64-node Gauss–Legendre integrals)
- [x] `parse_equation`, `sample_curve`, `sample_surface`, `marching_squares`, `contour_levels`,
      `sample_contours`, `nice_spacing`
- [x] Every Python mathcore test ported, plus property tests (Python roadmap Step 0c):
      print/parse round trip, parse never panics, simplify keeps values, diff matches finite
      differences, mixed partials commute

## P1: The document (crate `document`, no UI) ✅

- [x] `Plot` (private fields; `Plot::new` checks the equation fits) with
      `enum PlotKind { Curve, Surface, Contour { interval: Option<f64> } }`
- [x] `ViewState { mode: ViewMode, ranges }` with `enum ViewMode { ThreeD, Plane(Plane) }`;
      ranges can only be set through `with_range` (Python roadmap 1a)
- [x] `Document { entries, view, next_id }`, `Entry { id: ObjectId, object: SceneObject }`;
      every method returns a new document; ids are never reused (Python roadmap 1b, 1c)
- [x] Pure actions `fn(&Document, args) -> Outcome { doc, messages, value }` (Python roadmap 1d)
- [x] `commands::run(&Document, line) -> Outcome`, the same commands as `app/commands.py`
- [x] `Session`: current document, undo/redo (max 200; no-op actions make no step), message
      log; `undo`/`redo` commands (Python roadmap 1g)
- [x] `test_app.py` ported (`tests/actions.rs`, `tests/commands.rs`), undo/redo tests in
      `tests/session.rs`
- [x] **Parity test** (`tests/parity.rs`): 49 commands run through both versions give the
      same messages, line for line, except the differences listed below.
      `tests/parity/replay.py` regenerates the Python side.

Not ported, on purpose: the Python roadmap's `Changes`/`diff_documents`. egui redraws from
the document every frame, so widgets don't need to be told what changed. The GPU cache
(P4) compares each plot's value against what it last uploaded instead.

## P2: Render, pure half (crate `render`) ✅

The crate has no GPU code at all and doesn't depend on wgpu, so purity is enforced by
dependencies. The GPU half moves to the app crate in P4.

- [x] `meshes`: `plot_mesh(&Plot, Region) -> Option<Mesh>`, where `Region` is `ThreeD` or
      `Plane { plane, h_range, v_range }` and `Mesh` is `Lines(Vec<LineVertex>)` or
      `Triangles(Vec<SurfaceVertex>)`. Vertices are `#[repr(C)]` + `bytemuck::Pod`, ready to
      upload. `axes_mesh`, `grid_mesh` (with `GridLabels`). Python's `BUILDERS` table became an
      exhaustive `match` on `PlotKind`: a kind without a builder doesn't compile.
- [x] `readout`: plots + cursor → `Vec<ReadoutLine>`; `plane_point` for pixel → plane.
- [x] `camera`: `Camera3D` and `Camera2D` as values (`orbited`, `zoomed`, `panned`, ... return a
      new camera), `f64` math (`glam` `DVec3`/`DMat4`), wgpu clip space (depth 0..1).
- [x] `test_meshes.py` and `test_readout.py` ported, plus camera tests (depth stays in 0..1,
      z up, orbit/zoom limits).
- [x] **Parity test** (`tests/parity.rs`): vertex counts for 13 plots and 3 grids match the
      Python version exactly, so both make the same asymptote, undefined-point and contour
      decisions.

## P3: The eframe shell (crate `rusty-calc`, in `crates/app`) ✅

- [x] Window layout like the Python version: sidebar (Plots / Simulations / View tabs above
      the output log), viewport placeholder, command bar under it
- [x] Command bar: Enter runs a line and keeps focus, ↑/↓ history (`History`, unit-tested),
      typed lines echoed as `> line`
- [x] Plot list: color dot, kind, editable equation (a bad edit puts the old text back), contour
      interval box (0 = auto; one undo step per drag or typed value), remove button
- [x] Simulations and View panels; every button calls the same pure action as the typed
      command, through `session.apply`
- [x] Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z undo and redo, except when a text box has focus (then
      the text box undoes typing)
- [x] Every input has an accessible name (kittest checks this automatically)
- [x] UI tests (`crates/app/tests/ui.rs`, egui_kittest): typing, clicking, editing rows,
      shortcuts, all without a window. `render_window_screenshot` renders each tab to
      `crates/app/tests/output/` with the GPU (run with `--ignored`)

The app crate still follows the workspace determinism bans: nothing in P3 needed the clock
or files.

## P4: The wgpu viewport

- GPU code lives in the app crate (a `gpu` module), not in `render`: `render` stays free of
  wgpu so its purity is enforced by dependencies.
- Same pattern as `../mandelbrot-eframe-example`: eframe's wgpu device, an
  `egui_wgpu::CallbackTrait` that draws the scene into the viewport rectangle.
- Cameras are held by the viewport for now (they're values, so this is one field each);
  the Python roadmap's Step 3 decides whether they move into the document.
- WGSL ports of the grid, curve and surface shaders (surfaces lit on both sides).
- GPU buffers cached per `(id, signature)`; rebuilt only when the plot, plane or range changes.
- 3D (z up, orbit, zoom, WASD, Tab for perspective/orthographic) and 2D xy/xz/yz (pan, zoom, ranges).
- Axis labels and the hover readout drawn with egui's painter (no GL state to fight).

## P5: Screenshot tests

- Rendering already works offscreen (P3's `render_window_screenshot`); P5 adds pixel checks.
- `egui_kittest` with its wgpu renderer: render a frame, check pixels, save PNGs to
  `tests/output/`. Run at 1x and 1.5x `pixels_per_point`, so pixel checks scale.

## P6: Parity and switch-over

- A script runs the same expressions through both versions and compares values
  (derivatives, integrals, contour levels).
- Use rusty-calc for a week of coursework; then freeze the Python version.

## Deliberate differences from the Python version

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
