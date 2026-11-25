# History

Status: record · Front: — · Touches: —
Dates: 2026-11-18 to 2026-11-25

How the project got here: the old "Start here" sections of ROADMAP.md, newest first (as it stood when the docs were split, 2026-11-24, Track O1, and again 2026-11-25), the port's history and its order-at-a-glance table, and the port steps P0–P6. Moved from ROADMAP.md word for word.

## Start here (as of 2026-11-25)

Moved from ROADMAP.md word for word on 2026-11-25, when "Start here" had grown back into a
changelog (Tracks O, D and C3/I over 2026-11-24 and 25).

**Next: the user's pick of front.** Done 2026-11-25: C3, symbolic integration, now front I
(`cas/c3-integration.md`, "C3 as built": `integrate(f, x)` by SIN's methods, ~96% of random
integrands that have an elementary antiderivative; exact definite integrals where f and the
answer are defined everywhere).
Also done 2026-11-25: D1, dual numbers (front D,
`derivatives.md`, "D1 as built": derivatives at points from the evaluator, `diff` kept for
formulas and as the one home of the rules, no derivative at a kink; D2, the Jacobian, is a
design for Step 9). Track O is done. Done 2026-11-24: O6, `mathcore`'s
concerns in folders (`exact/`, `lang/`, `cas/`, `numeric/`, the top), one crate: the math
stays in `mathcore`, the heart of the program, and `tests/layers.rs` keeps each folder
using only the ones below it (organization.md, "O6, corrected" and "O6 as built"); the
parser's stack margin (the deepest
parse took ~833 KB of the 1 MB stack, now ~320 KB, and a stress test holds it to half;
"O2: the reader's stack margin, as built"); the CAS's floats made exact (guards with no variables decided
exactly or kept, which fixed `sin(pi)/sin(pi)` simplifying to `1`; `meaning`'s range ends
exact; organization.md, "O2: the CAS's floats"); O2a, parsing split into reading (`parser.rs` → `Syntax`) and working out
(`work_out.rs` → `Expr`), the same behavior except that a mistake in writing is found
first (organization.md, "O2a as built"). Also done 2026-11-24: O4b and O4c, the polynomial gcd and the linear solver worked out modulo
primes (`cas/c2-polynomials.md`, "O4b and O4c as built"); O5, tiered tests (`cargo test` is now the fast tier; the full tier is in
CLAUDE.md, "Commands"; organization.md, "O5 as built"); O1, this docs
structure; O3, what a value is (`docs/design/values.md`: a design only, built with Steps 5,
8, 9 and R3, which should be designed in its terms); O4's decisions (`numbers.md`: better
algorithms first, bigints low priority) and O4a (one `Integer` type in
`mathcore/src/exact/`, the four gcd copies merged; "O4a as built"). Also done 2026-11-24: F 6c and 6d, `erf`, `erfc`, `beta`
and `besselJ`, which finish Step 6 (`special-functions.md`). Fronts other than O wait for
the user's pick.

## Start here (as of 2026-11-23)

**Next: the user picks from "Open" below.** The multivariable polish M6 is done (M6a colour
by height, M6b contour level labels, M6c 3D ticks, M6d a plot restricted to a region with
its ∫/∫∫: "M6: polish" under the multivariable pass). Done 2026-11-22: stage R1 (the
editor: R1a, E1–E4; the `Editor` branch merged into `main`, work is on `main` again) and
M5, `hessdet` (the second derivative test). See "The editor" and "R1 plan" under Revision
R, and "M5 design". The optional `plot f` shortcut stays for later. R is the user's design:
keep their distinction between *operations* (giving a typed result, a shape (n, m)) and
*plotting* (showing a result by its shape).

Open, in no fixed order:

- **Track O, organization and foundations (recorded 2026-11-24; the user's chosen order
  O1 → O2 → O3, then O4, O5).** See "Track O" below. O1 (the docs restructure) is next.
- Step 5, ODE systems: before the ODE course starts (U6: slope fields are M4's arrows).
- Step 6c–d: `erf`/`erfc`, `beta`; Bessel J if a course asks.
- Track C, the homemade CAS. **Discussed and decided 2026-11-22** ("Track C decisions"):
  simplify freely with guards, exact numbers everywhere (typed decimals exact, `approx(…)`
  for approximate), start with C1 ("C1 design" under Track C). **C1a (`Rational`), C1b
  (`Number` in `Expr`, pi and e as symbols) done 2026-11-22, C1c (the canonical form
  `Canon`), C1d (`simplify` through `Canon`, guards printed `1 {x ≠ 0}`) and C1e
  (`meaning` by canonical form) done 2026-11-23: C1 is complete.** Next in Track C is C2,
  polynomials: **"C2 design" under Track C is written and decided (2026-11-23)**; build
  C2a–C2e in order. **C2a (`expand`, the two printing changes to `Canon`, and `meaning`
  by expanded form) done 2026-11-23** ("C2a as built" has what differs from the design);
  **C2b (`Poly`: arithmetic, `div_rem`, content, gcd, square-free) done 2026-11-23**
  ("C2b as built"); **C2c (`factor`) done 2026-11-23** ("C2c as built"); the two things
  it found were decided the same day (C2 decisions 11 and 12). **C2c′ (the domain in the
  tree: `x {x ≠ 0}` as a node, one brace language with M6d's restrictions) done
  2026-11-24** ("C2c′ as built", which also records a stack margin found thin). **C2d
  (`simplify` cancels common polynomial factors, keeps the smaller form; `show` keeps a
  `factor`/`expand` as asked) done 2026-11-24** ("C2d as built": `Poly::gcd` overflows
  early, a finding for the user). **C2e (`apart`, partial fractions, and the exact linear
  solver) done 2026-11-24** ("C2e as built": Canon now prints fractions in textbook order,
  the user's choice; the solver overflows with ~15 distinct roots, a finding). **C2 is
  complete.** Next in Track C is C3, symbolic integration (no design yet: discuss first);
  three limits are open for the user (stack margin C2c′, gcd C2d, solver C2e).
- Critical points (where ∇f = 0, classified by `hessdet`'s verdict) need `solve` (Step 7).

How sessions have gone: the user is asked about design choices that change what they'll
see (a short question with a recommended option), then the work is test-first, verified
(fmt, clippy, all tests, GPU screenshots when drawing changes, and looking at the images),
and recorded here before it's committed. Commits only when asked, on `main` (E1–E3 were on
an `Editor` branch, merged into `main` on 2026-11-22).

## History of the port

**"Compatible" meant:** the same expression language, commands and behavior, so a `.calc`
script works in both versions. Differences are listed at the bottom; since the freeze, only
changes to behavior the parity tests cover are added there.

The Python roadmap's Step 1 design (one immutable `Document`, pure actions, undo) was built
in directly instead of porting the event-based `Scene` first. It suits egui's model well:
the UI reads the document every frame, so no change events are needed.

## Order at a glance

| Step | What | Ports from Python |
|---|---|---|
| P0 ✅ | Workspace + `mathcore` | `mathcore/`, its tests |
| P1 ✅ | `document` crate: plots, view, document, pure actions, commands, undo | `scene.py`, `app/`, `test_app.py` |
| P2 ✅ | `render` crate, pure half: meshes, readout, camera math | `render/meshes.py`, `readout.py`, `camera.py`, their tests |
| P3 ✅ | eframe shell: command bar, output log, plot list, panels | `ui/` minus the viewport |
| P4 ✅ | wgpu viewport: grid, curves, surfaces, contours, 3D + 2D cameras, labels | `renderer.py`, `viewport.py`, `overlay.py`, shaders |
| P5 ✅ | Screenshot tests at 1x and 1.5x scaling | `test_ui.py` |
| P6 ✅ | Parity check against Python, then the Python version frozen (2026-11-21) | — |
| 2 ✅ | Save and open as `.calc` command scripts (Python roadmap Step 2) | — |
| 3 ✅ | Frame plan and cameras as data (Python roadmap Step 3) | — |
| 4 ✅ | Definitions, sliders, parametric curves (Python roadmap Step 4) | — |
| 5 | ODE systems in mathcore; Lorenz becomes a preset (Python roadmap Step 5) | — |
| 6 | Special functions: gamma family ✅, `x!` ✅, the trig family ✅; erf, beta, Bessel open | — (Rust only) |
| 7 | Analysis tools: `sum`/`product`, `taylor`, `solve`, `piecewise` | — (Rust only) |
| 8 | Complex numbers, opt-in: a complex evaluator and a complex-plane view | — (Rust only) |
| 9 | Vectors and matrices as values (its own design write-up first) | — (Rust only) |
| M | Multivariable-calculus pass, from Todos.md: 3D framing ✅, tangent planes ✅, dragging + points + hiding ✅, gradient fields ✅, `hessdet` ✅, polish M6a–d ✅ | — (Rust only) |
| **R** | **Major design revision: operations on functions give typed results; plotting shows a result by its type.** A type is a shape (n, m): a map ℝⁿ → ℝᵐ. In stages: R1 one function, many plots (next); R2 named points; R3 typed results (with Step 9) | — (Rust only) |
| C | A homemade CAS, alongside everything else: canonical forms, polynomials, basic symbolic integration, solving | — (Rust only) |
| U | Unifying ideas to weigh when their steps are designed: the Jacobian as the one derivative, dual numbers, implicit = contours, graphs as parametric surfaces, evaluation as composition, ODEs as vector fields, interval arithmetic | — (Rust only) |

The steps aren't strictly in table order any more: see "Start here" above. Step 8's design
is settled (its section); Step 9 starts with its own design write-up, which includes R3.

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

## P4: The wgpu viewport ✅

All in `crates/app/src/viewport/`. GPU code lives only in `gpu.rs`; `render` stays free of
wgpu, so its purity is enforced by dependencies.

- [x] **Offscreen drawing** (`gpu.rs`): the scene is drawn into the viewport's own texture
      (4× MSAA color + depth) and egui shows it as an image, the pattern from
      `../mandelbrot-eframe-example`. This doesn't depend on how eframe or the test harness
      set up their render pass, and the UI tests' renders include the plots.
- [x] **WGSL shaders** (`shaders.wgsl`) ported from the GLSL: lines, grid (major/minor
      alpha), surfaces (two-sided Phong lighting).
- [x] **Thick lines**: wgpu only draws 1-pixel lines, so each segment is a screen-space quad
      (one instance per segment), 2 points wide, so 3 physical pixels at 1.5×.
- [x] **Mesh cache** (`cache.rs`): GPU buffers per `Key` (axes, grid, plot id), rebuilt only
      when the `Signature` (plot value + region) changes; meshes not drawn are freed.
- [x] **Cameras** (`cameras.rs`, pure, unit-tested): `camera_for(view, current)` switches 3D ↔
      2D carrying center and distance (as in Python), and fits fixed ranges. The viewport
      holds the camera; the Python roadmap's Step 3 decides whether it moves into the document.
- [x] **Controls**: 3D drag orbits, scroll zooms, WASD moves, Tab toggles perspective /
      orthographic; 2D drag pans, scroll zooms; dragging or zooming a view with fixed ranges
      runs `auto_range`. UI tests cover orbit, zoom, pan + auto_range, and Tab.
- [x] **Overlay** (`overlay.rs`, egui painter): grid numbers, axis names, plot labels at the
      end of each curve, and the hover readout with dots on the curves. No GL state to fight:
      the Python version's `glBindVertexArray(0)` workaround has no equivalent here.
- [x] Rendered and checked by eye: 3D (lit surface, depth-tested curve, axes), 2D xy with
      contours, tan(x) asymptotes, the readout, and a 1.5× render with fixed ranges
      (`render_window_screenshots`, run with `--ignored`).

Also fixed on the way: the viewport only redraws when something happens (egui's model), not
60 times a second like the Python version (a pain point listed in its DESIGN.md).

## P5: Screenshot tests ✅

`crates/app/tests/screens.rs`: the real app through eframe with the GPU (egui_kittest's wgpu
renderer hands the app its device), rendered and checked pixel by pixel. Every test runs at
1× and 1.5× display scaling, with counts and positions scaled, never fixed. Screenshots go to
`crates/app/tests/output/<name>_<scale>x.png`.

- [x] Ported from test_ui.py: every plot drawn in 2D (the old vanishing-plot bug), the xz
      view, the hover readout (box + dot on the curve, found by diffing before/after), a
      contour in 3D, surface + contour together, ranges then back to 3D.
- [x] New orientation checks: `y = x` lies only in the bottom-left and top-right quadrants;
      in xz, `z = 3x^2` opens upward and `x = z^2/4` opens to the right.
- [x] Each check was shown to fail on a planted bug: a mirrored 2D camera, darker lines,
      and a missing hover dot.
- [x] `tour`: not a check, renders 3D, 2D and each tab to look at.

They need a GPU, so `cargo test` skips them; run them with
`cargo test -p rusty-calc --test screens -- --ignored` (about 16 s).

## P6: Parity and switch-over

Parity with the Python version is checked by tests in three crates. Each compares against output
the Python version actually produced (saved next to the test, with the script that
regenerates it), and each was shown to fail on a planted bug:

| Test | Compares | Cases |
|---|---|---|
| `document/tests/parity.rs` | every message, for a script of typed commands | 49 commands |
| `mathcore/tests/parity.rs` | derivatives and simplifications (text), evaluations including integrals and undefined points (to 1e-9), contour levels | 132 cases |
| `render/tests/parity.rs` | mesh vertex counts (asymptote, undefined-point and contour decisions) and the hover readout (text and dot positions) | 13 plots, 3 grids, 8 cursor positions × 9 plots |

Each lists its deliberate differences explicitly (see the bottom of this file).

- [x] Parity tests for messages, math, meshes and the readout
- [ ] ~~Use rusty-calc for a week of coursework, and note anything that feels different~~
      Skipped: the Python version was frozen before the week was up (decided 2026-11-21).
- [x] Freeze the Python version (2026-11-21): a note at the top of its README and CLAUDE.md
      pointing here, and no new features there. Its todo list moved to `Todos.md` here.
      The parity tests stay: they guard the behavior that was ported.

Then the Python roadmap continues here: Step 0 (guardrails) is already covered by clippy,
rustfmt, property tests and the compiler's exhaustive matches; next is Step 2, save and open
as `.calc` command scripts.
