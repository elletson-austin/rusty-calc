# Roadmap

The plan for The Calcutorium in Rust. It began as the port of the Python version
(`../the-calcutorium`, frozen on 2026-11-21; P0–P6 below); since then it's this project's
own plan. Each step ends with every test passing and clippy clean. Tick boxes as they
finish. Todos.md is the feature list; this file says how and in what order.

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

## Step 2: Save and open as command scripts ✅

The Python roadmap's Step 2, written in Rust (started before the coursework week was over:
it doesn't depend on it, and makes that week easier). A `.calc` file is the commands that
rebuild the document; opening one runs them through `commands::run`, the same code as the
command bar. Format and decisions as in the Python roadmap; how it landed here:

- [x] **2a. Command parsing.** `commands::run` was already pure (`(&Document, line) →
      Outcome`), so no `DocCommand` type yet (planned for Step 4, see below). The commands
      that do I/O are recognized
      by `commands::file_command(line) → Option<Result<FileCommand, usage>>` and run by
      the app. `undo`, `redo`, `new`, `open` and `save` inside a file are errors
      ("'save' only works in the command bar.").
- [x] **2b. `color #rrggbb`** (on `plot`, `contour` and bare equations; `every` before
      `color`) and **`set lorenz <param> <value> …`** (`update_simulation`; it now also
      refuses non-finite values). The palette is the Python one rounded to 8-bit channels
      (`rgb(0x5c, 0x9e, 0xfa)`), so every color a file can hold is exact.
- [x] **2c. `document::script`**: `to_script(&Document) → String` and
      `load_script(&Document, text) → Outcome<bool>`, both pure. Loading starts from
      `doc.blank()` (no objects, default view, same id counter, so ids stay unique across
      opens), keeps going after a bad line (`line N: …`, at most 20 listed), keeps only error
      messages, refuses a newer format or more than 10 000 lines without changing anything.
      Numbers are written as the shortest text that reads back exactly (`{x}` or `{x:e}`).
      Ranges kept while in 3D are written as `view xy`, the ranges, then `view 3d`.
      Tests (`document/tests/script.rs`): the example file both ways, round trips for every
      kind, color, interval, simulation parameter and view, line-numbered errors, the format
      check, and a **property test**: random typed command sequences → save → open → same
      document (`Document::same_content`, which ignores ids). Shown to fail on a planted
      precision bug and a planted view-order bug.
- [x] **2d. The app** (`crates/app/src/files.rs` is the only code that touches the disk;
      it opts out of the I/O bans function by function): `save [path]`, `open <path>`,
      `new`; a File menu with New (Ctrl+N), Open… (Ctrl+O), Save (Ctrl+S), Save As…
      (Ctrl+Shift+S) using the native dialog (`rfd`), filter `Calcutorium scenes (*.calc)`.
      A path without an extension gets `.calc`; quotes around a typed path are dropped.
      Saves go to `<file>.saving` first, then replace the file in one step. Files over 1 MB
      are refused. The window title is `name.calc — The Calcutorium`, with `*` while
      `to_script(doc)` differs from what was last saved. New, Open and closing the window
      with unsaved changes ask Save / Don't Save / Cancel (an egui modal, so it's tested).
      Opening is one undo step. `rusty-calc file.calc` opens a file at startup.
      UI tests: `crates/app/tests/files.rs`; the File menu and the prompt are in the `tour`
      screenshots.
- [x] **Review fixes** (found going over the decisions):
  - **Undo restores the file.** `Session` tracks *scenes*: every undo step since a file was
    opened (or `new`) belongs to one scene, and each scene has its file and its script as
    last saved. Open and New start a scene (`start_scene`); Save names the current scene's
    file (`mark_saved`); undo and redo carry the scene with the document. Before, opening
    `hw3`, then Ctrl+Z, then Ctrl+S wrote the previous scene into `hw3.calc`. Unsaved
    changes and the current file now live in `Session` (tested without a UI), not the app.
  - **Opening warns about lines a save drops**: comments (not the header), `show`/`help`,
    and lines with errors, once, with their line numbers. Keeping them through a save
    (a notebook rather than a snapshot) is a possible later design.
  - **Relative paths are relative to the current file's folder**, or Documents
    (`dirs::document_dir`, which follows a OneDrive-redirected folder) when there's no
    file. A path on the command line is relative to where the app started, as shells
    expect. The dialogs open in the same folder.
- [x] **2e. Docs**: README "Saving", HELP lists `color`, `set`, `save`, `open`, `new`.

Not saved (as in the Python plan): the camera, command history, running simulation state.
(Per-plot domains were never settable and were removed in M1; the 3D box, which `range`
sets in 3D, is saved.)

**Rule from here on:** anything new in the document must be reachable by a command and
written by `to_script`, or it isn't saved. The property test's command list
(`document/tests/script.rs`, `command()`) gets every new command.

## Step 3: Frame plan and cameras as data ✅

The Python roadmap's Step 3. Half of it was already true here: cameras were values since
P2 (3a), the viewport has redrawn only when something happens since P4 (3f), and 3D was
restored after a 2D view since P6. What was left was making the viewport just execute
a plan:

- [x] **3b. One camera per view mode.** `render::Cameras` holds a 3D camera and one per
      plane; `for_view(view)` picks the one for the document's view (fitted when both
      in-plane ranges are fixed), `with(camera)` stores one back. Switching views never
      converts a camera, so every view comes back the way you left it, and a plane you
      haven't visited starts from its default. The app's `cameras.rs` (`camera_for`,
      `last_3d`) is gone. Tests: the Python plan's regression (`range x -5 5` in xy, then
      3D has the default distance), each view restored, fixed ranges fit, one range
      doesn't (`render/tests/navigation.rs`, and end to end in `app/tests/ui.rs`).
- [x] **3c. `render::navigate(camera, &Input, width, height) → Navigated { camera,
      took_control }`.** The viewport turns egui's input into an `Input` (pointer, drag,
      scroll notches, WASD, seconds) in `collect_input`; everything after that is pure.
      Non-finite input is ignored and WASD's time step is capped at 0.1 s. Tests: orbit,
      3D zoom, WASD speed and directions, WASD does nothing in 2D, pan, `took_control`,
      hostile input.
- [x] **3d. Zoom toward the cursor in 2D** (`Camera2D::zoomed_at`): the world point under
      the mouse stays put, to 1e-9, for every plane, at the corners, and when the zoom
      hits its limit. 3D zoom stays toward the orbit center. Shown to fail on two planted
      bugs (no shift; shift from the unclamped factor).
- [x] **3e. Labels in meshes; `render::frame`.** `Mesh` is now `{ shape: Shape, labels:
      Vec<Label> }`, with `Shape::{Lines, Triangles, Grid}`. `grid_mesh` returns its
      numbers as `Label`s on the bottom and left edges (`GridLabels` is gone); in 2D,
      `plot_mesh` labels line meshes at their last vertex (the cache's `anchor` is gone).
      `frame(doc, camera, w, h) → Frame { view_proj, eye, region, items, size }` lists
      `DrawItem { key, signature }`s; `Signature::build()` makes the mesh, so the cache
      needs no closures. `Frame::world_to_screen` places labels (it works in 3D too, though
      plots are still only labelled in 2D, as in Python). Tests: grid labels are major
      lines only and sit on the edges, curve and contour labels at the last vertex, none in
      3D, `frame` gives axes in 3D and a grid in 2D, a surface in 2D builds nothing, fixed
      ranges map to the view's corners, grid labels land on their lines.

Done-when checks: `grep -rn "GridLabels\|anchor" crates/app` finds nothing; no camera
method mutates; `navigate` and `frame` are tested; the regression test passes; zoom
follows the cursor in 2D; the app doesn't repaint while idle (since P4).

## Step 4: Definitions and variables beyond x, y, z ✅

The Python roadmap's Step 4: `a = 2`, `f(x) = x^2 + a`, sliders, and parametric curves.
Rules as in the Python plan (names, "`f(x) = …` only defines", atomic changes, no
shadowing). How it's landing here:

- [x] **4a. The tokenizer and parser take names.** `Tok::Variable(String)` and
      `Tok::UserFunction(String)`; `tokenize_with(text, variables, functions)` matches
      defined names by the same longest-match rule as `sin` and `pi` (`rhox` is `rho*x`
      with `rho` defined). `parse` and `tokenize` are unchanged without names.
- [x] **4b. `mathcore::definitions`.** `parse_definition` (shape and names only),
      `Definitions::new(&[Definition])` (resolves in any order; duplicates, a parameter that's
      also a defined name, cycles with their path, and bad bodies are errors naming the
      definition), `parse_with` / `parse_equation_with`.
      - **Inlined while parsing,** not by an `Expr` variant: the compiler, `diff` and
        contours never see a definition, and no `match` on `Expr` changed.
      - **A constant inlines as its value** (`k = 2*pi` → `6.283…`), always one node.
      - **A call inlines its body** with all arguments substituted at once
        (`substitute_all`: `f(y, x)` with `f(x, y) = x - y` is `y - x`), renaming an
        integral's variable that an argument would capture. Each call's size is checked
        *before* it's built (and calls in one expression add up to at most `MAX_SIZE`),
        and the result must fit `MAX_DEPTH`, so nested calls can't blow up.
      - **A definition can only use names that are defined** (in any order): `b = 2*a`
        with no `a` is refused. The Python plan's "order doesn't matter" holds for the
        document's list; `to_script` writes dependency order, so files always load.
      - At most `MAX_DEFINITIONS` (200), since every name is tried at every letter.
      - Tests: `mathcore/tests/definitions.rs` (23), a property (`f(a, b)` with random
        `f`, `a`, `b` equals evaluating directly, arguments swapped too), and stress
        cases (a 200-long chain, a 200-long cycle, functions that double at every level,
        calls nested 200 deep).
- [x] **4c. Definitions in the document.** `Document` holds `definitions` (ids shared
      with objects) and the resolved `Definitions`, set together by one private
      `with_definitions`, which also re-reads every plot from its typed text
      (`Plot::with_text`). A change that doesn't resolve, or that would break a plot, is
      refused with nothing changed: "Can't remove a: used by y = a*x, contour z = a*x*y",
      "Can't change f: contour z = f(x)*y would stop working (…)". Actions `define` (an
      existing name is changed in place), `edit_definition`, `remove_definition`; typed
      `a = 2` / `f(x) = …` define, `remove a` removes. `show` and plots read against the
      definitions. `clear` and `new` remove definitions too. Command words
      (`RESERVED_NAMES`: every command in `HELP`, checked by a test, plus `every`, `color`,
      `auto`, `slider`, `lorenz`, kind names, …) can't be defined.
      Tests: `document/tests/definitions.rs` (16), including undo.
- [x] **The `Command` type** (decided 2026-11-19). `commands::parse(line) →
      Result<Command, ParseError>`, `run_command(&doc, Command)`, and `Display` printing
      the line back, beside the parser. `run` is now parse, then run. `ParseError` is a
      message, or `UnknownAxis` (`range q 1 2`), whose wording depends on the view, so
      `run` finishes it (the parity test checks that order). `to_script` is
      `script_commands(doc)` printed. Tests (`document/tests/parse.rs`): lines read as
      commands, errors, printed lines look typed, and a **property**: every kind of
      command reads back as printed, `parse(&cmd.to_string()) == Ok(cmd)`. Shown to fail
      on a planted bug (contour intervals printed to 6 digits). Every message is
      unchanged: the parity test passes as it was.
- [x] **4d. Sliders and the Definitions tab.**
      - A constant that's a plain number (`a = 2.5`, not `k = 2*pi`) has a slider, -10 to
        10 by default (widened to include its value), 100 steps. `slider a 0 5 [step 0.1]`
        sets the range (`Slider`, valid by construction: finite, `lo < hi`,
        `0 < step ≤ hi - lo`). A range stays while the constant stays a number.
      - `actions::slide(doc, id, value)` sets the constant to the value, tidied to 12
        digits (0.1 + 0.2 is written `0.3`), and the plots follow.
      - **A drag is one undo step** (`Session::begin_gesture`, `apply_in`): steps of one
        gesture change the document in place after the first, so undo goes back to before
        the drag; each step's message replaces the last, so the log shows one line. Any
        other change, undo, redo or message ends the gesture; dragging back to the start
        leaves nothing to undo. The Python plan's `coalesce=` key, as a value from the
        session. Tests in `document/tests/session.rs`.
      - **The Definitions tab** (`crates/app/src/definitions_panel.rs`): a box to define,
        one editable row per definition (like plot rows), × to remove, and a full-width
        slider under each numeric constant. The gesture lasts while the pointer is held on
        the slider (pressing on the rail already moves it); dragging stays inside the
        range, a value typed in the number box may go outside it. UI tests: defining,
        removing, and the Python plan's done-when check (`a = 2`, `y = a*x`, drag `a`'s
        slider: the plot follows, one log line, one undo restores `a = 2`), shown to fail
        when slides aren't part of a gesture. In the `tour` screenshots.
- [x] **4e. Save/load.** Definitions are saved first, each after the ones it uses, then
      `slider` lines (with the step written out), then objects. The round-trip property
      test defines, redefines and removes constants and functions, sets slider ranges,
      and plots with them (5 000 cases pass); shown to fail on a planted typed-order bug.
- [x] **4f. Parametric curves** `(cos(t), sin(t), t/4) [for t from 0 to 2*pi]`.
      - **`mathcore::parametric`**: `is_parametric` (a `(…)` with a top-level comma;
        `(x + 1)*2` and `max(x, 1)` aren't), `parse_parametric_with` (2 or 3 components,
        split at top-level commas, read against the definitions; the only variable is `t`,
        which can't be defined, so nothing shadows it), and `sample_parametric`. The
        range is optional (default 0 to 2π); its ends are expressions with no variables
        (`2*pi`, or a defined `k`), finite, `lo < hi`. `to` is now a reserved name, with
        `for`, `from` and `parametric`.
      - **`PlotKind::Parametric`.** A `Plot` holds a private `Source` (an `Equation`, or a
        `Parametric` for this kind only); `plot.equation()` is an `Option`.
        `Plot::from_text` is "what typing this plots", so typing a list plots a curve,
        editing a row turns curves, surfaces and parametric curves into each other, and a
        definition change re-reads it (a change to `k` moves the range; removing `r` that
        it uses is refused). Saved as `plot <text>`: `Command` didn't change.
      - **Drawn** over its own t range (500 points, like curves), in 3D, and in a 2D plane
        when its out-of-plane component is missing or simplifies to 0
        (`(cos(t), sin(t))` in xy, `(cos(t), 0, sin(t))` in xz). Asymptote breaking is
        shared with curves (`curve_segments` now tests every coordinate); a jump counts
        as big against the curve's own extent, so a coarse 16-turn spiral stays whole and
        `(t, tan(t))` breaks (test shown to fail with breaking turned off). No readout
        line: a curve can have several values at the cursor.
      - Tests: `mathcore/tests/parametric.rs` (9) + a never-panics property,
        `document/tests/parametric.rs` (8), the round-trip property plots parametric
        curves, render meshes (5) and readout, stress cases (5 000 components, nesting,
        huge ranges and values), a UI test, and a GPU test of the done-when check (helix
        in 3D; ellipse in xy, where the helix doesn't show). In the `tour` screenshots.

The file format stays 1: a file without definitions reads the same as before. An older
build opening a file with definitions reports each definition line as an error.

## Multivariable-calculus pass (Todos.md, while the course runs)

M2–M4 were built before Revision R: `tangent z = … at …` and `gradient z = …` each hold their
own copy of the formula. R1 reworks them as operations applied to a function; the commands
as written here keep working as shortcuts (R's guardrail), and their drawing carries over.

- [x] **M1. The 3D box** (2026-11-21). The 3D view used to look at a fixed region, so
      `z = x^2 + y^2` shot off the top and its contours floated out of sight. Chosen over
      "squash z to fit" and "zoom out until it fits": a clipping box, like Desmos 3D and
      GeoGebra, true proportions.
      - **The box** is `ViewState::bounds()`: each axis's wall, or −10..10. `range` typed in
        3D sets a wall, and `range auto` there clears them. The 2D views keep their own
        ranges, apart from the box (zooming xy in on a detail doesn't shrink the box: the
        Python plan's Step 3 regression test, which caught a first design that shared
        them). Saved as `view 3d` + `range` lines, then the 2D ranges from a 2D view.
      - **Meshes** are sampled across the box (`Region::ThreeD(bounds)`; the unused
        per-plot `domain` is gone), and 3D contour levels are picked inside its height
        (`contour_levels_within`), so `contour z = x^2 + y^2` shows levels 1..9.
      - **Clipping happens on the GPU:** `clip_lo`/`clip_hi` uniforms, and the line and
        surface fragment shaders discard what's outside (with 1e-4 of slack, so the box's
        own edges, which lie on its walls, aren't half cut away). `render` stays wgpu-free.
      - **The frame:** the axes run wall to wall, and the box's 12 edges are drawn in grey.
      - **The View tab** follows the view, like `range`: in 3D its group is "3D box" (the
        walls, kept in step when they change elsewhere, unless an edit is in progress;
        Reset Box), in 2D "Range (2D)" as before. UI tests: setting a wall from the tab,
        the fields following a typed `range` and its undo (shown to fail without the
        syncing), and 2D fields leaving the box alone. In the `tour` screenshots.
      - **The camera:** `Camera3D::framed(bounds)` aims at the box's center from the same
        angle, far enough back that it fits any view at least 3:4 wide, in either
        projection. The viewport re-frames only when the box changes, so orbiting and
        zooming stay yours. Near/far planes, the orthographic depth, the zoom limits and
        WASD speed all scale with the distance, so a box 0.002 wide and one 10⁴⁰ wide both
        work. The light sits above the box, scaled to it (`frame::light_for`).
      - Tests: levels within a range (mathcore), the box and 2D ranges kept apart, saving
        them (document), meshes over the box, the outline, framing for 5 boxes × 2
        projections × 2 aspects, light, WASD speed (render), and two GPU tests: nothing is
        drawn above the box's highest corner though the bowl rises to z = 200, and after
        `range z 0 200` all 8 corners are on screen; the steep contours show.

- [x] **M2. Tangent planes** (2026-11-21), both ways (the user's choice):
      - **`mathcore::tangent`**: `linearize(f, vars, point)` gives f(p) + Σ ∂f/∂vᵢ(p)(vᵢ − pᵢ)
        with the coefficients as numbers, written like a textbook: zero slopes drop out, a
        slope of 1 is just `(x - 4)`, negatives subtract, a negative point adds
        (`1 - 2*(x + 1)`). It refuses points where there's no tangent: undefined, or a slope
        that isn't finite (`sqrt(x^2 + y^2)` at the origin).
      - **The function** `tangent(f, a)` (the line in x) and `tangent(f, a, b)` (the plane
        in x, y), written out while parsing like a defined function: the compiler and
        `diff` never see it. `show tangent(x^2 + y^2, 1, 2)` → `5 + 2*(x - 1) + 4*(y - 2)`.
        The point must be numbers or defined constants.
      - **The plot** `tangent z = x^2 + y^2 at (1, 2)`: `PlotKind::Tangent`, its `Tangent`
        boxed in `Plot` (two equations made every Plot 448 bytes). Any surface works
        (`x = y*z at (2, 3)` is in y and z). In 3D: a 10×10 patch of the plane, 40% of the
        box across, centered on the point, and a dot (`Place::Dot`) at the point of contact
        while it's in the box. Its plot-list row shows the plane's equation; the Plots tab's
        menu has "tangent", and the menu button now has an accessible name ("Plot kind").
      - The point can use constants, so a slider moves it; dragging through a point with no
        tangent (a cone's tip) skips it, like a range that refuses.
      - Tests: `mathcore/tests/tangent.rs` (printing, refusals, the function, plots, and a
        property: the plane touches 5 surfaces at random points with second-order contact),
        `document/tests/tangent.rs` (commands, sliders, `show`, edit, remove, save), both
        command properties (parse/print, save/open), render meshes (patch on the plane,
        the dot, outside the box, nothing in 2D), UI tests (the row's equation, the menu),
        a GPU test (the dot drawn where the point lands), stress cases.

- [x] **M3. Dragging, points, tangent lines, hiding** (2026-11-21; the user's design: points
      show where they lie, 3D drags slide level with the wheel for height, curves get
      tangent lines now, and plots get an explicit hide/show toggle).
      - **Picking is pure** (`render::picking`): `ray_at` (the line of sight under the
        cursor, both projections), `dot_at` (the plot whose dot is under it, within 8
        points, only where the dot is drawn), `drag_to` (what a drag to the cursor does: a
        `Move`), `dragged_point` (a ray meeting a surface: step through the box, then
        bisect; else the level plane through the point), `along_curve` (the curve's point
        nearest the cursor on screen: sample, then golden-section), `lifted` (the wheel),
        `round_for_view` (about a thousandth of the box or view). Every loop is bounded.
      - **The viewport holds one handle at a time**: a press on a dot (where the button
        went down: egui starts a drag only after a few pixels, which a UI test caught)
        grabs it for the drag, as one undo step (the slider's gesture); the camera stays
        put, the cursor is a hand, and in 3D the wheel lifts a held point instead of
        zooming.
      - **Moving rewrites what was typed** (`move_coordinates`, shared): a coordinate
        written as a number gets the new number, one written as a defined constant slides
        it (its slider follows), anything else (`2*a`) refuses with a message. Refused
        moves (a cone's tip) are skipped mid-drag.
      - **Points**: a list with no `t` and no range is `PlotKind::Point` (the same list,
        `Parametric::fixed_point`): a dot in 3D inside the box, and in a 2D view only if it
        lies in that plane (`point_shown`), so `(1, 2)` shows in xy. `move_point`; a point
        typed with two coordinates stays in the xy plane.
      - **Tangent lines**: `Tangent` now holds 1 or 2 inputs; `tangent y = x^2 at 1` (or
        `at (1)`) draws the line across the box in 3D and across the view where its curve
        shows, with its dot. A line's point keeps the way it was written when moved.
      - **Hiding**: `Entry::hidden` (bookkeeping like the id: an edit keeps it),
        `visible_plots()`, `hide`/`unhide` commands matched like `remove`, saved as a
        `hide <kind> <text>` line after the plot. Hidden plots aren't drawn, read out or
        grabbed. The row's color dot is the toggle: filled when drawn, a ring when hidden.
      - Tests: mathcore (fixed points, tangent lines, splitting), document (points,
        moving with numbers/constants/expressions, hiding, both command properties), render
        (rays through points in both projections, dots, surface hits, the level fallback,
        lines along curves, point visibility, meshes), UI tests (dragging a tangent plane's
        dot, a point in xy, lifting with the wheel, a tangent line along its curve, the dot
        toggle; one shown to fail without the feature), and a GPU test (dots drawn where the
        points land, a hidden plot not drawn at all).

- [x] **M4. Gradient fields** (2026-11-21; the user's choices: arrows scaled to |∇f| with a
      `normed` option for all one length, and on the box's floor in 3D).
      - `gradient z = x^2 + y^2 [normed]`: `PlotKind::Gradient { normed }`, any 2-input
        equation `diff` can differentiate (`Equation::gradient()`, one compiled partial per
        input; `min`/`max` are refused). Typing it again for the same equation switches
        `normed` instead of adding another, like `contour … every`.
      - Drawn on a 15×15 grid (`GRADIENT_SAMPLES`), each arrow's tail at its cell's center,
        pointing uphill: scaled so the steepest is 0.9 of a grid space, or all 0.8 when
        normed, with a two-stroke head; none where ∇f is undefined or zero. Flat in the 2D
        view of the inputs (across what's visible, redrawn when panned), on the box's floor
        below the output axis in 3D. No name label at an "end".
      - The 2D readout shows `gradient z = …:  ∇ = (12, 4)` at the cursor (keyed on the
        label, so a surface of the same equation still shows its value). The row has a
        "normed" checkbox; the Plots tab's menu has "gradient".
      - Tests: `Equation::gradient`, the command (switching, saving, refusals, both command
        properties), arrows parallel to (x, y) and pointing outward for x² + y² (so across
        its circular contours), lengths scaled and normed, the floor in 3D, undefined
        points, the readout, the checkbox, and a GPU test (contours with their gradient in
        2D, normed in 3D).
- [x] **M5. The second derivative test: `hessdet`** (2026-11-22), det of the Hessian,
      f_xx·f_yy − f_xy², plotted beside f's contours so saddles and extrema show. Built
      after R1, as an operation applied to f. U1: it's det(J(∇f)). The design is below
      ("M5 design"); how it landed:
      - **mathcore**: `hessian_det(f, a, b)` in `calculus.rs` (three `diff`s, simplified;
        `a == b` refused, the result bounded by `MAX_DEPTH`/`MAX_SIZE`); the parser writes
        `hessdet(f, x, y)` out with it (a calculus word, like `tangent`); `hessdet.rs`:
        `Hessdet { text, surface, d, f_aa }` from `parse_hessdet_with` (D is an `Equation`
        over the surface's two inputs, made by the crate-private `equation_over`, so a
        constant D still has them) and `verdict(point) → Verdict` (saddle / min / max if
        critical, test fails).
      - **document**: `PlotKind::Hessdet { interval }` with `Source::Hessdet` (boxed, as a
        tangent's); `Plot::hessdet`; the `hessdet <surface> [every n]` command (typed again,
        it changes the interval, like `contour`; `set_contour_interval` sets either); the
        indented line `hessdet [every n]` (`Style::Hessdet`); `Subplot::Hessdet` in the
        "+" menu (the reader decides: surfaces only); `hessdet` reserved and in `HELP`.
      - **render**: `hessdet_mesh`: D's levels flat in the 2D view, on the box's floor in 3D
        with every level (not just those within the box's height); D = 0 at `BOLD` (2.5)
        line widths. `LineVertex` got a `width` (the line shader reads it; the grid's stay
        1). The 2D label is `hessdet z = …`. The readout: `hessdet z = …:  D = -4,  saddle
        if critical` (or `undefined`).
      - **The editor** shows D under the line in grey, as a tangent shows its plane.
      - **Not as designed:** D prints as the light simplifier leaves it, so `show
        hessdet(x^3 - 3x*y^2, x, y)` gives nested products like `-(3*(2*x))*…`, not the
        `-36*x^2 - 36*y^2` the design showed; the values are right. Collecting terms is
        Track C's first item ("canonical forms"). And an `every n` chosen for a small 2D
        window can be dense on the 3D box's floor, which is larger (at most 50 levels).
      - Tests: `mathcore/tests/hessdet.rs` (9, with a property: D matches a
        finite-difference Hessian of random smooth f; shown to fail with D's sign flipped),
        a stress case (the deepest shapes in x and y, on a 1 MB stack),
        `document/tests/hessdet.rs` (8), the command property and the save/open `PIECES`,
        render meshes (the bold line is D = 0, on the floor in 3D, a constant D draws
        nothing) and the readout's verdicts, and a GPU test (`hessdet_beside_the_contours`:
        the monkey saddle in 2D, a bold zero line, the floor in 3D), looked at.

#### M5 design (written 2026-11-22, for the user's review)

**The idea in one line:** `hessdet(f, x, y)` is an *operation* (it gives a function, shape
(2, 1)), written out while parsing like `tangent(…)`; and an indented `hessdet` line, from
a row's "+", applies it to the row's formula and plots the result as contours with the
D = 0 curve bold.

**The user's choices** (2026-11-22, each from a short list):

1. **Both forms**: the function, usable in any formula, and the indented line from the "+"
   (which follows the row's edits with no name needed, like `tangent at` and `gradient`).
2. **An indented `hessdet` draws D's contours, with D = 0 bold** (chosen over shading by
   sign and over a surface): D = 0 is the border between where a critical point would be a
   saddle (D < 0) and where it would be a max or min (D > 0).
3. **The variables are written in the call**: `hessdet(f, x, y)`; `hessdet(f)` alone is an
   error (chosen over "always x and y").

```text
 1   z = x^3 - 3x*y^2           a monkey saddle
 2 ●     contour
 3 ●     hessdet                 D = -36x² - 36y², its contours, D = 0 bold
 4   z = hessdet(x^2 - y^2, x, y)
 5 ●     plot                    the plane z = -4
> show hessdet(x^3 - 3x*y^2, x, y)
-36*x^2 - 36*y^2
```

**The parts:**

- **mathcore `hessian_det(f, a, b) → Result<Expr>`** (in `calculus.rs`, beside `diff`):
  f_aa·f_bb − f_ab², from `diff` twice, simplified. Pure, both variables explicit; refuses
  `a == b` ("hessdet needs two different variables"), and anything `diff` refuses
  (`min`, `max`). The parser writes `hessdet(f, x, y)` out with it while parsing, as it does
  `tangent(f, a, b)`, so the compiler, `diff` and the plots never see a call: `diff` of a
  `hessdet(…)` just works. Wrong arguments: "hessdet() is written hessdet(f, x, y)". The
  result is bounded like every tree (`MAX_DEPTH`); a deep f that would overflow is a
  `MathError`.
- **`hessdet` joins `RESERVED_NAMES`**, so it can't be defined as a name.
- **The indented line `hessdet` (or `hessdet every 5`)**: a new `Style::Hessdet { interval }`
  in `reading.rs`. It applies `hessian_det` to the row's formula, **in the row's two
  inputs** (a row says them: `z = …` has inputs x and y, `x = y*z` has y and z), so nothing
  is guessed, and plots D as a contour. Only a surface row (two inputs) can have one, so
  the "+" offers it only there (`Subplot::Hessdet`; the reader decides, as for the others).
  A curve's or a parametric row's `hessdet` is ⚠ "hessdet needs a surface (two inputs)".
  The shorthand row `hessdet z = … [every n]` works too, like `contour z = …`.
- **Its own plot kind, like a tangent** (changed while building, the user's choice: a
  first version made the bold zero a contour option, but the plot also has to sit on the
  floor and keep f for the readout's verdict): `PlotKind::Hessdet { interval }`, holding a
  mathcore `Hessdet { text, surface: f, d: D }` (`Source::Hessdet`, boxed), as
  `PlotKind::Tangent` holds a `Tangent`. Drawn as D's contours; level 0 is always one of
  the levels when D changes sign (levels are multiples of the interval). R3 can fold it
  into the shapes later.
- **Drawing a wider line**: lines are drawn as quads with one `line_width` for the whole
  frame (`shaders.wgsl`); `LineVertex` gets a `width` (a multiple of it: 1, or 2.5 for
  the bold zero). The only GPU change.
- **Where D's contours go** (proposed, see the open points): in the 2D view of the inputs,
  flat, like a contour; in 3D, **on the 3D box's floor**, like the gradient's arrows, since
  D's values aren't heights on f's graph (a contour floating at height c would put D = 40
  far above the bowl it's about).
- **The readout** (2D hover) shows `hessdet of z = …:  D = -3.2`, and what it says there:
  "saddle if critical" (D < 0), "min if critical" (D > 0, f_aa > 0), "max if critical"
  (D > 0, f_aa < 0), "test fails" (D = 0).
- **The label** is `hessdet z = x^3 - 3x*y^2` (the row's formula), not D's long expression;
  D's expression is shown under the line in grey, as a tangent shows its plane.

**Tests:** mathcore `hessian_det` (the classic cases: x² + y² → 4, x² − y² → −4, the monkey
saddle, xy → −1; `a == b` refused; `min` refused), a property (D matches a
finite-difference Hessian at random points for random smooth f), stress (the deepest f
accepted, on a 1 MB stack); parsing `hessdet(…)` (written out, `diff` of it, bad
arguments, the reserved name); reading (the indented line follows the row's edits and a
slider, refused under a curve, `every`), the "+" offering it only for surfaces; render (D's
contours flat in 2D and on the floor in 3D, the zero level bold, the readout's verdicts);
saving (the line round-trips: `PIECES`); a GPU screenshot (the monkey saddle's contours
with its hessdet), looked at against the editor shot.

**The review (the user, 2026-11-22): the recommended option on every open point**: D's
contours on the box's floor in 3D; the readout's verdicts, yes; critical points wait for
`solve`; and the indented line takes its row's inputs (no `in x, y` to write).

**Open points, as they were put to the user:**

- **3D placement**: D's contours on the box's floor (proposed), or not drawn in 3D at all
  (only in the 2D view, where the second derivative test is usually read)?
- **The readout's verdicts** ("saddle if critical", …): wanted, or just D's value?
- **Critical points themselves** (where ∇f = 0, classified by D) need `solve` (Step 7), so
  they wait; this step shows *regions*, not points. Later, a `critical` line could put a
  labelled dot at each one.

### M6: polish (started 2026-11-22)

The rest of the multivariable todos, in the user's order (each from a short list, the
recommended option every time): **M6a** colour by height, **M6b** contour level labels,
**M6c** 3D axis labels and ticks, **M6d** one plot's own domain. Critical points wait for
`solve` (Step 7).

- [x] **M6a. Colour by height** (2026-11-22): a `colormap` word on a surface's plot line
      (`plot colormap` indented, `plot z = … colormap` as a row), off by default so surfaces
      stay one colour. One perceptual ramp, viridis-like: dark blue at the bottom of the
      box's height, yellow at the top; lit as now. Only surfaces: on a curve it's an error.
      How it landed:
      - `PlotKind::Surface { colormap }` (only a surface can carry it), `Style::Plot {
        colormap }`, `Command::Plot { colormap, .. }` (`plot <eq> [colormap] [color …]`),
        `actions::add_colormap`; the rule lives in `reading::draw` ("colormap colours a
        surface by height; 'y = x^2' is a curve"). `colormap` is reserved and in `HELP`.
      - render: `height_color(t)` (five viridis stops, brighter all the way up, clamped),
        and `triangles` takes a `Paint` (one colour, or by height along an axis over the
        box's range), so the tangent patch is unchanged. The gutter dot keeps the line's
        colour.
      - Tests: `document/tests/colormap.rs` (5), the command property with `colormap`,
        render (the ramp's ends and rising brightness; every vertex of `z = x + 0y` coloured
        by its height), and a GPU test (`a_surface_coloured_by_height`: yellowish and
        bluish pixels), looked at.
- [x] **M6b. Contour level labels** (2026-11-22): in the 2D view, each level's value written
      once on its curve, at a spot on screen and not crowded, in the plot's colour (as maps
      do); not in 3D (the ticks show heights there). When the 50-level cap widens the
      interval, a grey note under the line says so ("every 5 is too fine here: drawn every
      20 (at most 50 levels)"; no arrow: egui's fonts have no →, which a GPU test caught as
      a crash). How it landed:
      - render `level_labels`: for each level, the segment midpoint nearest the view's
        middle, at least an eighth of the view from labels placed so far and 6% in from the
        edges; none if there's no room. At most 400 candidates a level, so it's bounded.
        `Place::OnLine` (the overlay draws the number over a patch of the background, so
        the line breaks around it). Contours and hessdets both (D = 0 shows "0").
      - The note: `Mesh::note` (`widened`: the levels drawn are over 1.5× further apart than
        asked). The mesh cache keeps each plot's note; `Viewport::notes()` hands them to
        `Editor::show`, which shows them grey under the line (from the last frame drawn).
      - Known gaps: labels of two different plots can land on each other (each plot places
        its own; avoiding that needs a pass over the whole frame), and parallel straight
        levels get their labels in a row through the view's middle.
      - **Panning got slow** (the user noticed): measured in the app, panning a 2D view
        with two contours took ~130 ms a frame in a debug build (~12 ms in release); the
        labels were ~10% of it, the rest was re-sampling every contour on every panned
        frame, as before M6b. **The fix (the user's choice, over faster debug builds or
        running `--release`): a sampling window.** `frame::sample_window(previous, view)`
        is the view with a margin (`WINDOW_MARGIN`, 1.5×), kept while the view stays
        inside it and isn't more than 2× smaller; `frame_with_window` samples contours and
        hessdets over it (everything else over the view), and `Frame::window` hands it back
        for the viewport to keep, as it keeps the camera. Their signatures don't change
        while panning inside, so the cache reuses their meshes. After: ~5.5 ms a frame in
        debug over a 600 px pan (two rebuilds of ~150 ms as it crossed the window's edge),
        ~0.65 ms in release (the slowest frame 12 ms). Contours get ~80 samples across the
        view instead of 120; they look the same. Labels are placed within the window's
        middle 60% (the view it was made around, 5% in), a twelfth of the window apart.
        Tests: `render/tests/frame.rs` (a new window, kept while inside, replaced when out,
        zoomed out or in a lot, or on another plane; panning keeps contour and hessdet
        signatures but not a curve's; none in 3D).
      - Tests: render (labels on their own curves, each level once, inside, an eighth
        apart; none in 3D; hessdet's "0"; the note for a widened interval, none for auto),
        and a GPU test (`contour_levels_are_labelled`: the picture, and the editor's note
        for line 2 but not line 1), looked at.
- [x] **M6c. 3D axis labels and ticks** (2026-11-22): x, y, z at the axes' ends, and about 5
      tick numbers with small tick marks along the box's edges nearest the viewer (one
      bottom edge per horizontal axis, one vertical edge for z), so they don't hide behind
      plots. How it landed:
      - render: `near_walls(bounds, eye) → NearWalls { x_high, y_high }` (the walls on the
        eye's side of the box's middle), part of `Signature::Axes`, so orbiting rebuilds
        the axes only when a wall flips. `axes_mesh(bounds, near)`: x ticks along the
        bottom edge on the near y wall, y along the bottom edge on the near x wall, z up
        the side edge at the near x wall and the far y wall (a side of the picture, not
        its front). Tick marks 2.5% of the box out, numbers 8% out (`Place::Center`,
        grey); names 6% past each + end (`Place::Name`, 15 pt, the axis colour lightened
        to read on the dark background).
      - `ticks(range)`: `nice_spacing` multiples (at most 12), each written with enough
        significant digits to tell neighbours apart. A test caught the first version
        writing every z tick of a box at 1 000 000 as "1e+06".
      - Tests: render (the near walls, ticks on the right edges and moving with the
        camera, names at the ends, tidy and distinct ticks for odd boxes (shown to fail
        with the old formatting), a frame test that orbiting 180° flips the walls and 5°
        doesn't), and a GPU test (`the_3d_box_has_ticks_on_the_walls_facing_the_camera`:
        front and behind), looked at.
- [x] **M6d. One plot's own region** (2026-11-22; design below). How it landed:
      `mathcore::restrict` (`split_restrictions`, `parse_restrictions` → `Restriction`,
      compiled to m = max g); `Plot` carries a `Restriction` (reading.rs splits the `{…}`
      off a drawing line or shorthand row; refusals for formula rows, constants, tangents,
      parametric curves, unknown variables and `=`); render `region_test` + `restricted`
      (segments cut, triangles clipped along m = 0, arrows kept by their tail),
      `outline_mesh` (m's zero contour, floor in 3D, flat in 2D), `integral::integral_note`
      (`Key::Integral`, shown through the note path). Tests: `mathcore/tests/restrict.rs`
      (with the inside-iff-every-comparison property), stress cases,
      `document/tests/regions.rs`, render meshes/frame/readout/integral (the textbook
      values below, a triangle exact at its corners), and a GPU test
      (`plots_restricted_to_regions`), looked at: the clean half-disk edge, the outline,
      `∫∫ = 0` and `∫ = 5.333` (egui's font has ∫). Known cost: a surface's ∫∫ takes about
      75 ms in a debug build, so dragging a slider that moves a restricted surface stutters;
      worth moving off the frame (or coarsening while dragging) if it bothers.

#### M6d design (written and decided 2026-11-22; built as written)

**The idea in one line:** a drawing line can end with Desmos-style restrictions in braces,
`plot {x^2 + y^2 <= 1}{x >= 0}`; the plot is drawn only over that region, its outline is
drawn too, and the integral over it shows under the line.

```text
 1   y = x^2
 2 ●     plot {0 <= x <= 2}                      the curve's piece
           ∫ = 2.6667
 3   z = x*y
 4 ●     plot {0 <= x <= 1}{x^2 <= y <= x}       the surface over R, R's outline on the floor
           ∫∫ = 0.041667
 5 ●     contour every 0.5 {y >= 0}              contours only where y >= 0
           ∫∫ = 0 (inside the box)               (y >= 0 is unbounded: the box's part)
> plot z = x*y {x^2 + y^2 <= 1}                  a shorthand row takes them too
```

**The user's choices** (2026-11-22): regions by **any inequalities** (chosen over
rectangles only, and over rectangles plus curved bounds); **written on the drawing line**
(each drawing of a row can have its own region); **in Desmos's syntax** (the user: "I am a
fan of the desmos syntax for defining intervals"): braces after the rest of the line,
each `{…}` one condition, several meaning "and", chains allowed (`{0 <= x <= 1}`);
**every drawing of a function** can be restricted (curves, surfaces, contours, gradient
arrows, hessdet; not tangents, which have a point, nor parametric curves, which have a t
range); the plot shows **its piece and the region's outline**; **the integral's value is
shown** under the line, and for a region reaching the box's walls it's **the part inside
the box, marked "(inside the box)"**.

**The parts:**

- **mathcore `restrict.rs`**: `parse_restrictions(text, defs) → Restriction`: the `{…}`
  groups at the end of a text; each is a chain of `<`, `<=`, `>`, `>=` (`=` refused: "a
  restriction compares with <, <=, > or >="); `<` and `<=` mean the same when drawn. Each
  comparison becomes g(inputs) ≤ 0 (`a <= b` is a − b ≤ 0), and the region is m ≤ 0 with
  **m = max of the g's** (one function whose zero contour is the outline: U3, implicit =
  contours). Defined constants are allowed (a slider moves the region); other variables
  are refused. Bounded like every tree; at most 8 groups.
- **The plot keeps its restriction** (`Plot` gets a `Restriction`, empty by default), so
  every kind that draws a function can use it, and editing the row moves the piece.
- **document**: a drawing line or shorthand row may end with `{…}` groups; they're split
  off before the rest is read, so `contour every 5 {y >= 0}` and `contour z = x*y every 5
  {y >= 0}` both work. Saved as written. `Subplot` choices are unchanged (a region is
  typed).
- **render, the piece**: a surface's triangles are clipped where m crosses 0 (m is
  linear across each triangle for this), so the edge is clean, not jagged; a curve's
  segments are cut at the crossing; contour, hessdet and arrow segments likewise (an arrow
  is kept if its tail is inside).
- **render, the outline**: the zero contour of m over the plot's inputs, in the plot's
  colour: on the box's floor in 3D (like gradient arrows) and flat in the 2D view; for a
  curve, short ticks at the ends of its piece.
- **The integral** (pure, render): a curve's ∫ f dx over the piece, by Gauss–Legendre
  between the crossings (found by sampling m, then bisection); a surface's ∫∫ f dA over
  the region inside the box, on a fine grid whose cells cut by the outline count the part
  inside (m linear in a cell), about 5 significant digits. Worked out when the plot's mesh
  is, and shown grey under the line (the M6b note path); "(inside the box)" when the
  region touches a wall. Not for contours, arrows or hessdet (their note would be the same
  ∫∫ of f; only `plot` lines show it). If egui's font lacks ∫, the note says "integral".

**Steps**, each tested and looked at: **M6d-1** mathcore restrictions (parse, m, a property:
a point is inside iff every comparison holds); **M6d-2** the lines and the plot carry them;
**M6d-3** pieces and outlines; **M6d-4** the integrals (tests against known values: ∫∫ over
the unit disk of 1 is π, of x² + y² is π/2; ∫₀² x² dx = 8/3; the type I region above gives
1/24).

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

### R1 decisions (the implementation discussion, 2026-11-22)

The user's choices (a first round of questions, then revised the same day after their
examples; the revision is what's below):

- **Any formula can have subplots, named or not.** A row's formula (`z = f(x, y) + g(x, y)`,
  `z = x^2 + y^2`) is a function; its *subplots* (graph, contour, gradient, tangent) all
  plot that function, so editing the formula, or a definition or slider it uses, moves them
  all. No name is needed: subplots are added with the row's "+" menu. (This replaced a
  first choice, "a second plot needs a name first".)
- **Typing a formula always makes an independent row.** `contour z = x^2 + y^2` typed in
  the command bar is a new row with its own copy of the formula (a group with one
  subplot), even if the same formula is already plotted: edit one and the other stays put.
  Every plot that exists today is such a row, so old behavior and files are unchanged.
  `z = f(x, y)` typed with `f` defined is independent too; it follows `f`'s edits through
  the call, and removing `f` is refused while it uses it, as today.
- **Files write subplots as indented lines** under their row (chosen over `+` lines and
  over braces):

  ```text
  z = f(x, y) + g(x, y)
      contour every 5
      tangent at (1, 2)
      gradient normed
  ```

  Indenting is also how a hand-written file makes a plot a subplot: `contour z = f(x, y)`
  indented under `z = f(x, y)` belongs to that row instead of standing alone (the user's
  example). An indented line that writes a formula is allowed but marked with a warning
  (settled in the E1 design, decision 4); `to_script` writes the short form.
- **Removing a row takes its subplots**, as one undo step, and the log lists what went
  (chosen over refusing and over a confirm dialog). Removing a definition a formula uses is
  still refused ("Can't remove f: used by …").
- **The Plots tab is a grouped tree.** Each row: its editable formula, a "+" menu (graph /
  contour / gradient / tangent), ×; its subplots indented under it, each with its own hide
  toggle, options (contour interval, `normed`, the tangent's point) and ×. A row with a
  single subplot is drawn the same way (formula, then the one subplot).
- **Later, optional: `plot f` / `contour f`** as a shortcut for a row `z = f(x, y)` with
  that subplot, when `f`'s parameters are axis names (first round's "by name only" choice;
  R1a's `graph_of` is ready for it). Not needed to link plots any more, so not in R1.

- **Typed calls keep working, with any arguments** (the user, 2026-11-22). With
  `f(a, b) = a - b`, `z = f(x, y)`, `z = f(y, x)`, `y = f(x, z)` (the call says which axis
  goes in for each parameter, whatever they're named), `z = f(x, b)*y` with `b` defined (a
  surface: the axes left in it decide the shape), and `y = f(x, 2)` (a curve, drawn in the
  xy view) all plot, and follow changes to `f` and to `b`. This already worked (calls are
  written out while parsing, and plots re-read when a definition changes); tests now pin
  it: `document/tests/definitions.rs` (`a_function_is_plotted_along_whatever_axes_the_call_gives`,
  `a_function_called_with_constants_and_numbers_plots_by_the_axes_left`) and
  `render/tests/meshes.rs` (`a_function_called_with_a_number_is_drawn_in_2d`).

### The editor (decided 2026-11-22)

The user's redesign of the sidebar, to make subplots and actions on functions natural: the
Plots tab becomes **an editor, like writing a program**: lines with line numbers, holding
the definitions, plots (with their subplots indented under them) and simulations. A
separate **Interactive** space holds the live controls (sliders, simulation parameters).
Both the command bar at the bottom and the add-a-plot bar at the top of the editor stay.

```text
┌ Plots (editor) ───────────────────────┐
│ [ add a plot…                       ] │
│  1 ● a = 2                            │
│  2 ● f(x, y) = x^2 + a*y^2            │
│  3   z = f(x, y)                      │  ← a function: draws nothing itself
│  4 ○     plot                         │  ← hidden: still defined, mesh kept
│  5 ●     contour every 5              │  ← indent 1: a subplot of line 3
│  6   # notes for problem 3            │  ← a comment
│  7 ⚠ z = f(x, q)    unknown variable q│
│  8 ● add lorenz                       │
├ Interactive ──────────────────────────┤
│ a  ──●──────────  2                   │
│ lorenz rho ────●──  28                │
└───────────────────────────────────────┘
 > command bar
```

Decisions (each from a short list with a recommended option):

- **The editor is a list of lines** (chosen over one multi-line text buffer). Each line is a
  document entry: an id, its text, an indent level, a color and a hidden flag. It types
  like a code editor: Enter makes a line, Backspace at the start joins two, Tab /
  Shift+Tab indents and outdents (making a line a subplot or not), ↑/↓ move between lines.
  The scene is a pure function of the lines (`lines → scene`), the same idea as today's
  "the UI reads the document every frame".
- **Color and hidden are states of the line, shown in the gutter, not written in the
  text.** The dot shows the color; click hides, right-click picks a color. They follow the
  line by its id when lines move, so colors never shift. **Hidden is not a comment** (the
  user's point): a hidden line stays fully alive. Its function is still defined, its
  subplots and anything built on it still work, and its mesh stays cached on the GPU so
  unhiding is instant (today's cache frees what isn't drawn; it will keep hidden plots).
  A `#` comment is only a comment.
- **Files are loaded and saved, never live** (the user's worry, answered): Open reads a
  `.calc` file into the editor once; editing changes only the copy in memory; Save writes
  it. Unsaved-changes prompts stay. The file is the same lines as text, with `color #…`
  and hiding written the way they are now, comments and indentation kept; opening reads
  the styles back into the gutter, so the editor shows only the math.
- **The editor holds the math**: definitions, plots, subplots, simulations. The view,
  ranges and 3D box stay in the View tab (so orbiting or zooming never edits the program);
  files still save them.
- **A bad line is marked and draws nothing** (chosen over keeping its last good plot): ⚠ in
  the gutter with its message, every other line keeps working, so the scene always matches
  the text.
- Sliders and dragging rewrite one line's text (dragging already rewrites typed
  coordinates); the command bar and the add bar append a line; commands that don't make
  anything (`show`, `view`, `undo`, `save`) work as now.

The open points (the output log's place, pasting several lines, selecting across lines,
how undo groups typing) were settled in the E3 design.

Still waiting (not R1): named points (R2; a tangent keeps its point inline for now),
typed results and how they're named (R3, with Step 9), vector-field plotting options
beyond M4's (they stay as they are).

### R1 plan

- [x] **R1a. A named function as a graph** (mathcore, 2026-11-22). `graph_of(name, &defs)`
      in `equation.rs`, beside `parse_equation_with` (both make an `Equation`), using a
      crate-private `Definitions::function(name)` (parameters + written-out body).
      - **The parameters are the inputs**, matched to axes by name, sorted into x, y, z
        order like every `Equation`; the output is the axis left over (`infer_output`, the
        typed rule). A parameter the body ignores is still an input: `f(x, y) = x` is a
        surface flat in y, not the curve z = x.
      - Refusals: "There's no function named q", "a is a constant, not a function", "To
        plot f, its parameters must be axes (x, y, z), like f(x, y); a, b aren't", "f has 3
        inputs; a graph can have at most 2".
      - `text` is `z = f(x, y)`, a label only: typing it back can give a different equation
        (see the bullet above), so `plot f` must rebuild with `graph_of`, never from text.
      - Tests: `mathcore/tests/graph.rs` (6), a property (the graph of `f(x, y) = e` and of
        `f(y, x) = e` evaluates like e; shown to fail with the input sort removed), and a
        stress case (the deepest accepted bodies, graphed on a 1 MB stack).
  (R1a was planned for `plot f`; with the revised decisions it waits for that optional
  shortcut, and costs nothing meanwhile.)
With the editor decided, the rest of R1 *is* the editor: indentation in the editor makes
subplots. (The earlier R1b–R1d, "rows with subplots", then files, then a tree widget, are
replaced by these.) Each step starts with its own short design write-up for the user.

- [x] **E1. The document as lines** (2026-11-22, on the `Editor` branch; the design is
      below). How it landed:
      - **mathcore `Definitions::resolve_each`** (`Definitions::new` is unchanged, and still
        gives the command bar its messages): every definition that works resolves; each
        other one gets a `Problem` (duplicate, parameter that's defined, cycle with its
        path, bad body, uses a broken one, too many). A broken name still reads as a name:
        `2k` with a broken `k` is "uses k, which has an error", and `broken_names_in` finds
        them in a line. Tests: `mathcore/tests/resolve_each.rs` (10), a property (random
        lists with cycles, duplicates and bad bodies: every definition accounted for, and
        agreement with `new` when nothing's wrong), stress (200-long chain from a broken
        root, a 200-long cycle).
      - **`document/src/reading.rs`**: `Line { indent, text, color, hidden, slider }` (the
        id stays beside it in `Entry`, as before), `read(&[Line]) → Reading`, `Item`,
        `LineReading { item, warning }`, as designed. The shorthand rows are read by
        `commands::parse`, so a row reads exactly as typing it does. One forward pass finds
        every indented line's row (`rows`), shared by reading and removing. Indented
        comments belong to the block (removing the row takes them).
      - **`Document`** holds `entries: Vec<Entry { id, line }>` and the reading, set
        together by `with_entries` only. Its object-level methods (`plots`,
        `visible_plots`, `plot`, `lorenz`, `definitions` (now a `Vec` of views),
        `definition_named`, `resolved`, …) read the reading, so **render, picking, the
        viewport and the app didn't change**. `SceneObject` is gone; `add_definition`,
        `replace_definition`, `remove_definition` check the command bar's rules: the
        working definitions through `Definitions::new` (a line still being typed doesn't
        block a command), and `unless_broken` (no working line may stop working).
      - **Actions write lines**: the command bar appends the shorthand (`plot y = x^2`,
        `contour … every 2`, `lorenz rho 20`); a contour's interval, a gradient's `normed`
        and a tangent's point rewrite their own line; editing or dragging a formula
        rewrites the line that holds it (the row above an indented `plot`, so the block
        follows); removing a row takes its block ("Removed z = x*y (surface), with contour
        z = x*y"). New for the editor, quiet and never refused: `set_line_text`,
        `insert_line`, `remove_line`, `set_indent` (at most 1), `set_color`;
        `Document::push_lines` adds many lines with one read (for E2's loading and E3's
        paste).
      - **Every message is unchanged**: all the existing document tests, parity included,
        pass untouched apart from three that named `SceneObject`.
      - **Until E2, saving is as before**: each plot is written as the command that makes
        it on its own (an indented `contour 5` saves as `contour <formula> every 5`), and
        formula rows, comments and lines with errors aren't saved.
      - Speed: reading 100 lines takes under 1 ms, 1 000 about 6 ms, 10 000 about 75 ms
        (release). Fine for typing; if it ever isn't, a line's reading can be kept while its
        text and the definitions don't change.
      - Tests: `document/tests/reading.rs` (22 + a property: any lines read one to one),
        `document/tests/lines.rs` (15 + a property: random edits keep lines, readings and
        unique ids in step), `document/tests/stress.rs` (new: 10 000 lines in one block,
        past the limit, hostile line texts at every indent, removing a 2 000-line block).
        All tests, clippy and the 15 GPU screenshot tests pass; the images look as before.

#### E1 design (written 2026-11-22, for the user's review)

**The idea in one line:** the document stores *lines* (what the user wrote, plus each
line's style), and everything else (definitions, plots, errors) is *read* from them by one
pure function, kept beside them and recomputed whenever they change.

```text
Document
├── lines: Vec<Line>          what the user wrote: the source of truth
├── reading: Reading          read from lines; only `with_lines` sets either, so they agree
├── view: ViewState           unchanged (the View tab)
└── next_id: u64              unchanged: ids are never reused

Line                          one row of the editor
├── id: ObjectId              stable for the line's life: edits, moves, hiding keep it
├── indent: u8                0 = a row, 1 = a subplot of the row above
├── text: String              exactly as typed: "contour every 5", "a = 2", "# notes"
├── color: Color              shown as the gutter dot; given from the palette when made
├── hidden: bool              not drawn, read out or dragged; still defined, mesh kept
└── slider: Option<Slider>    a numeric constant's slider range (the `slider` command)

Reading                       what the lines mean, one entry per line, in the same order
├── resolved: Definitions     every definition line that works, resolved as now
└── lines: Vec<LineReading>

LineReading
├── item: Item                what the line is
└── warning: Option<String>   drawn anyway, but marked (a yellow mark, not ⚠): see decision 4

enum Item                     what one line is
├── Blank
├── Comment                   "# …"
├── Definition(Definition)    "a = 2", "f(x, y) = …"
├── Function(Source)          a bare formula row: "z = x^2", "(cos(t), sin(t))", "(1, 2)";
│                             draws nothing itself (decision 5)
├── Plot(Plot)                a drawing line: a shorthand row ("plot z = x^2", "contour z = … every 5",
│                             "tangent z = … at (1, 2)") or an indented one ("plot", "contour 5",
│                             "tangent at (1, 2)"): either way, one Plot exactly like today's
├── Simulation(LorenzAttractor)   "lorenz" or "lorenz rho 20"
└── Error(String)             what's wrong, for the ⚠ in the gutter
```

**Reading the lines** (`read(&[Line]) -> Reading`, pure, in `document/src/reading.rs`):

1. Each line is classified by its text (and indent): blank, comment, definition, plot row,
   subplot, simulation. A view command (`view xy`, `range …`) in a line is an Error ("view
   settings go in the View tab"): the editor holds the math.
2. Definitions resolve across all lines, in any order, as now, **except that a bad one no
   longer stops the rest**: it becomes an Error on its own line, and so does a line that
   uses it ("uses a, which has an error on line 3"). A duplicate name is an Error on the
   later line ("a is already defined on line 2"); a cycle marks each line in it. This needs
   one new mathcore function, `Definitions::resolve_each` (resolve what works, report each
   failure by index), test-first.
3. Plot rows are read against those definitions: the `Plot` types and parsers that exist
   (equation, contour, tangent, gradient, parametric, point).
4. A subplot (indent 1) takes its row's formula and its own style: `plot`,
   `contour [every] n` / `contour`, `tangent at (a, b)`, `gradient [normed]`. Its `Plot` is built exactly as typing
   `contour <row's formula> every n` builds one today. An indented line that writes a
   formula of its own is drawn with a warning (decision 4). Errors: no row above ("an indented
   line belongs under a plot"), a row with an error ("its plot on line 3 has an error"), a
   row that's a definition, simulation or parametric curve (not in R1), indent 2 or more.
5. Bounded like everything else: at most `MAX_LINES` lines (the script limit, 10 000).

**What stays the same, on purpose:**

- **`Plot`, `PlotKind`, meshes, render, picking, the viewport**: a plotted line is still
  one `Plot` with an `ObjectId`. `doc.plots()` and `doc.visible_plots()` keep their
  signatures (now: the lines whose item is a `Plot`), so render and the viewport don't
  change in E1. Dragging a point rewrites the text of the line that owns it (row or
  subplot), as `move_coordinates` already does.
- **The command bar's commands and messages.** `Command`, `parse` and the messages stay;
  the actions behind them are rewritten to change lines: `add_plot` appends a line,
  `edit_plot` sets a line's text, `define` changes the line that defines that name or
  appends one, `slide` rewrites `a = 2` to `a = 2.5`, `remove a` removes that line. The
  parity test should pass unchanged; anything that can't is listed in
  `KNOWN_DIFFERENCES` and below.
- **Session, undo and gestures.** The document is still one value. Typing in one line will
  be one gesture (E3), like dragging a slider: one undo step per line edited, not per key.

**What's new** (pure actions on lines, `fn(&Document, …) -> Outcome`, for the editor):
`set_line_text(id, text)`, `insert_line(after, text, indent) -> id`, `remove_line(id)`
(takes its subplots, the lines under it with more indent), `set_indent(id, indent)`,
`set_color(id, color)`, `set_hidden(id, hidden)` (it exists; it now works on any plotted
line).

**What goes away:** `Entry`, `SceneObject`, `DefinitionEntry` (their fields move into
`Line`; the slider range is a line's), and the document's `add`/`replace`/`remove`/
`*_definition` methods (replaced by line edits plus `with_lines`). Simulations become a
line: `lorenz` or `lorenz rho 20` (old files' `add lorenz` + `set lorenz rho 20` load into
one line).

**Decisions** (the user's, 2026-11-22; 1–3 as recommended):

1. **Edits in the editor are never refused; commands keep refusing.** Typing a line that
   breaks another (deleting `a = 2` while `y = a*x` uses it) just marks the other line ⚠,
   as in a program you're editing. Commands from the bar keep today's refusals and
   messages ("Can't remove a: used by y = a*x", "already plotted"), which keeps the parity
   test meaningful. (Chosen over refusing everywhere and over never refusing.)
2. **Duplicates are allowed in the editor** (two identical lines are two independent
   rows: the "typed formulas are independent" decision); the command bar keeps saying
   "already plotted", and `contour <same formula> every 2` from the bar still changes that
   contour's interval.
3. **One line per simulation**: `lorenz rho 20`, its parameters edited in the Interactive
   panel (which rewrites the line). (Chosen over indented settings lines.)
4. **The subplot words**: `plot`, `contour [every] n` (`contour 5` and `contour every 5`
   are the same; files write `every`), `tangent at (a, b)`, `gradient [normed]`. **An indented line that writes a formula is allowed, with a
   warning** (the user's answer, chosen over "short form only" and "an error"):
   - the same formula as its row (by `meaning`): drawn as the row's subplot, warning
     "repeats line 3's formula; `contour every 5` says the same";
   - a different formula: drawn from its own formula, warning "plots its own formula,
     not line 3's, so it won't follow edits to line 3".
   The app writes the short form. This replaces the "different formula is an error"
   reading in the R1 decisions.
5. **Drawing is explicit** (the user's design, given when asked about hiding). A bare
   formula row (`z = x^2`) is a function and draws nothing; its indented lines draw it:

   ```text
   z = x^2                ← a function
       plot               ← the surface
       contour 5          ← contours every 5
       tangent at (1, 2)
   plot z = x^2           ← also accepted: a row that draws itself (the shorthand)
       contour 5
       plot               ← warning: "line 6 already plots it"
   ```

   - The shorthand rows are today's typed forms (`plot z = …`, `contour z = … every 5`,
     `tangent z = … at (1, 2)`, `gradient z = …`), so old files open unchanged.
   - An indented line that draws exactly what its row's shorthand already draws (same kind
     and options) gets a warning; a different one (`contour 2` under
     `contour z = … every 5`) is a second plot, no warning.
   - **The command bar keeps plotting**: typing `z = x^2` there appends `plot z = x^2`, with
     the message as now ("Plotted …"), so the parity test holds.
   - Parametric curves and points follow the same rule: `(cos(t), sin(t))` is a function;
     `plot` under it, or `plot (cos(t), sin(t))`, draws it.
   - **Hiding is per drawing line**, so every gutter dot is exactly one thing on screen; a
     function row has no dot. (This answers "does hiding a row hide its subplots".)
6. **A new subplot gets the next palette color** (chosen over the row's color), like a
   newly typed plot.
7. **Opening a file keeps a bad line as a ⚠ line** (chosen over dropping it, as opening
   does today), so it can be fixed in place and saving writes it back. This is E2's;
   until E2, opening works as now.
8. **The `Editor` branch** isn't what keeps mathcore pure (its lack of dependencies, the
   clippy bans and the property tests do, on any branch); it keeps `main` a working
   calculator while E1–E3 rebuild the document and sidebar. Merge after E3.

**Tests first:** `mathcore` `resolve_each` (bad, duplicate and circular definitions,
dependents of a bad one); `document/tests/reading.rs` (each kind of line, subplots and
their errors, definitions in any order, a bad line not stopping the rest, hidden lines
still defining); the line actions (insert, remove with subplots, indent, color, hidden,
ids kept across edits); the existing suites unchanged (actions, commands, definitions,
script, session, parity), plus a property: random line edits never panic, and the reading
always has one item per line.

**Size and order:** document crate mostly (`document.rs`, `actions.rs`, a new
`reading.rs`; `script.rs` keeps the current file format until E2), one mathcore function,
and small app changes where it names `Entry`/`SceneObject`. The app's look doesn't change
until E3.

- [x] **E2. Files** (2026-11-22, on the `Editor` branch; the design is below). How it
      landed, in `document/src/script.rs`:
      - `to_script` writes the header, every line (4 spaces per indent level, the text as
        it is, then ` color #rrggbb` and ` hidden` on a line that *draws*: decided by how
        it's written (`Shape::Row`/`Indented`), so a line with an error keeps its style),
        then `# ---- settings ----`, `slider` lines and the view.
      - `load_script` splits at the last marker, turns everything before it into lines in
        one read (`push_lines`; a line written without a color takes the palette's next),
        runs only `view`, `range` (and `range auto`) and `slider` after it (anything else:
        "line N: only view, range and slider settings go after the settings line"), and
        reports the lines with errors by their number in the file ("2 lines have errors:
        1, 3."). Indent: leading whitespace, a level per 4 spaces rounded up, a tab is 4.
        The style comes off the end in either order; comments keep every word.
      - `hidden` is a reserved name. `script_commands`, the `Lost` warning and its kinds
        are gone.
      - "Unsaved changes" is exact now (it compares file texts): a comment counts.
      - Tests: `document/tests/script.rs` rewritten (29: the example both ways, every kind
        of line, style rules, indentation, the marker, settings errors, bad lines kept, and
        two round-trip properties, typed commands and editor edits, now *exact*: the same
        lines and the same file; the edits one was shown to fail when ` hidden` wasn't
        written), stress (a 10 000-line file, hostile suffixes), and the tests that wrote
        old-style files (`y = x` meaning a plot) now write `plot y = x`. The app test about
        the old warning became "a hand-written file keeps its comments and bad lines".
      - README's "Saving" describes the new files.

#### E2 design (written 2026-11-22; decisions made the same day, at the end)

**The idea in one line:** a file *is* the editor's lines, written out as text, then a
marked section of the settings that aren't lines (the view, slider ranges). Saving writes
every line exactly as it stands (comments, blank lines and lines with errors included);
opening reads them back.

```text
# The Calcutorium, format 1
a = 2
z = x^2 + a*y^2
    plot color #5c9efa
    contour 5 color #fa7361 hidden
# problem 3: the tangent at (1, 2)
    tangent at (1, 2) color #66d980
plot y = sin(x) color #fac74d
z = f(x, q)
lorenz rho 20
# ---- settings ----
slider a 0 5 step 0.1
view xy
range x -5 5
```

**Writing** (`to_script`, pure):

1. The header, then every line in order: 4 spaces per indent level, then its text exactly
   as typed, then its style (below). Blank lines and comments as they are. A line with an
   error is written as it is, so nothing typed is ever lost (decision 7 of E1).
2. **A line's style is a suffix after its text**: ` color #rrggbb` on every line that
   draws (as format 1 already writes), and ` hidden` on a hidden one. Not on definitions,
   formula rows, comments or simulations, which have no dot.
3. **Then the settings section**: the marker line `# ---- settings ----`, a `slider` line
   per constant with a range set (by name; names are unique), then the view (`view …`,
   `range …`), written as today. Always written, even when empty of settings but the view.

**Opening** (`load_script`, pure):

1. The **last** line that is exactly the marker starts the settings section (so an
   earlier comment with the same text is just a comment). Every line before it is a line of
   the editor, in order; every line after it is a setting: `view`, `range` or `slider`,
   run as the command, anything else reported as an error with its line number and
   skipped. A file with no marker is all lines. (A settings line typed *in the editor*
   stays an error, as now: the editor holds only the math.)
2. A line's indent is its leading whitespace: none is 0, anything else is
   1 per 4 spaces, rounded up (a tab counts as 4), so a hand-written 2-space indent works.
3. The style suffix is taken off the end of a line (` hidden`, ` color #rrggbb`, in either
   order) into the line's style; the editor shows the rest. `hidden` becomes a reserved
   word so a formula can't end in it by accident. Comments are never touched.
4. Nothing is refused line by line: a bad line opens as a ⚠ line. The log says how many
   lines have errors ("3 lines have errors: 4, 9, 12"), instead of today's "won't be kept"
   warning, which goes away.
5. Whole-file refusals stay: a newer format, more than `MAX_LINES` lines.
6. Loading builds the lines first and reads them once (`Document::push_lines`).

**Files saved before E2** aren't specially supported (the user: the format is two days old
and only they have used it). They still open, with this loader: their plot and definition
lines (with `color #…`) work as they are; their `view`/`range`/`slider` lines (no marker)
and `add lorenz` / `set lorenz …` / `hide …` lines open as ⚠ lines to fix or delete by hand.
The header stays `format 1`.

**What becomes simpler:** "unsaved changes" already means "the file text would differ"
(`Session::has_unsaved_changes`), so it's now exact, comments and blank lines included. The
`Lost` warning and its kinds go away. `script_commands` goes away (the file is no longer a
list of commands); `Command` stays for the command bar.

**Tests first:** the example above both ways; every kind of line round-trips exactly
(text, indent, color, hidden, slider, view); bad lines survive a save; indentation rules
(tabs, 2 spaces, 8 spaces = indent 2 = ⚠); suffix rules (either order, comments untouched,
`hidden` reserved); the settings marker (last one wins, junk after it reported, no
marker = all lines); a newer format refused. **The round-trip property gets stronger:** random line edits → save → open →
the same lines (ids aside) and `to_script` unchanged, the first time it's exact rather than
"the same content". Stress: a 10 000-line file, hostile suffixes.

**Decisions** (the user's, 2026-11-22):

1. **Settings go in a marked section** at the end (chosen over "settings lines anywhere"):
   the marker is `# ---- settings ----`, the last one counts.
2. **The style suffix is trailing words**, ` color #rrggbb` and ` hidden` (as recommended;
   chosen over a bracket).
3. **The header stays `format 1`** (the user: nobody else uses the files, so don't fret).
4. **No special loading for older files** (the user: "it'll be fine dead"): see above.

- [x] **E3. The editor UI** (2026-11-22, on the `Editor` branch; the design is below). How
      it landed:
      - **Document actions for the keys** (pure, in `actions.rs`, tested in
        `document/tests/lines.rs`): `split_line` (Enter: the rest of the line becomes a new
        line with the same indent), `join_with_previous` (Backspace at the start: only that
        line goes, so its block then belongs to the line above, as in a text editor),
        `paste` (several lines become lines, indented like a file's: one shared
        `indent_of`, which the file loader now uses too), on `Document::splice` and
        `delete_line`.
      - **`app/src/editor_keys.rs`**: `edit_for(key, lines, caret) → Option<Edit>`, pure, 5
        unit tests. One refinement of the design: Backspace at the start of an *indented*
        line outdents it first (as code editors do); at the start of an unindented one it
        joins.
      - **`app/src/editor.rs`**: rows read from a snapshot of the document each frame; the
        gutter (number, dot: click hides, right click picks a color, as one undo step per
        pick; a painted ⚠, since egui's fonts have no ⚠ glyph and the tests caught the
        crash); the text box filled from the document every frame (typing applies live, as
        a gesture per line: one undo step); messages under the line: the error (red), the
        warning (yellow), a tangent's plane (grey). The editor's keys are taken before the
        text box sees them; a paste of several lines too. The empty slot after the last
        line becomes a line at its first character. Ctrl+Z / Ctrl+Y are the document's
        while the editor has focus.
      - **`app/src/interactive.rs`**: the sliders (from the old Definitions tab) and the
        Lorenz settings (from the old Simulations tab), each drag one undo step; the
        panel shows only when there's something to slide.
      - **The layout**: tabs Editor and View; the sidebar resizable (380 points to begin
        with, 240–900); the bottom panel is the command bar with the log under it, as tall
        as the bar until its top edge is dragged up. Gone: `plot_list.rs`,
        `definitions_panel.rs`, the Plots and Simulations panels, `layout.rs`, the add bar.
      - **The GPU cache** keeps the meshes of hidden plots (`MeshCache::end(keep)`).
      - Tests: the UI tests for the old panels became editor tests (typing in the empty
        line, Enter + Tab writing a formula and its drawing lines, Backspace removing an
        empty line, a live edit as one undo step (shown to fail with a new undo step per
        keystroke), errors under lines, a command showing up in its line, pasting, the
        dot, sliders, the Lorenz settings rewriting their line, the log hidden until the
        bar is pulled up); the tour has an editor screenshot (`tour_editor`) with every
        kind of mark. All tests, clippy and the 15 GPU screenshot tests pass; the images
        were looked at.
      - Known: a line longer than the sidebar is cut off at its edge (the sidebar widens,
        and the text box scrolls while you're in it).

#### E3 design (written 2026-11-22, for the user's review)

**The idea in one line:** the sidebar becomes the editor (the document's lines, one row
each) with the Interactive panel under it; the Plots, Definitions and Simulations tabs go,
since everything they showed is now a line or an interactive control.

```text
┌ [Editor] [View] ───────────────────────┐
│  1 ● a = 2                             │  (no add bar: type in the empty last line)
│  2   z = x^2 + a*y^2                   │  a formula row: no dot
│  3 ○     plot                          │  indented: drawn with padding, not spaces
│  4 ●     contour 5                     │
│  5 ⚠ z = f(x, q)                       │
│        uses q, which isn't defined     │  (decision 2)
│  6 ● lorenz rho 20                     │
│  7                                     │  the empty last line: type to add one
├ Interactive ───────────────────────────┤
│ a  ──────●─────────  2      [0 to 3]   │  a slider per numeric constant
│ lorenz  rho ──●── 20  sigma ─●─ 10 …   │  the simulation's settings
└────────────────────────────────────────┘
```

**The parts (crate `rusty-calc`; the pure parts tested without a window):**

- **`editor.rs`**, replacing `plot_list.rs` and `definitions_panel.rs`. One row per line:
  - the gutter: the line number; the dot for a line that draws (click: hide/show; right
    click: a color picker), ⚠ for an error, a yellow mark for a warning; nothing for
    definitions, formula rows, comments, blanks.
  - the line's text box, indented by padding (the indent is the line's, not spaces in
    its text).
  - after the last line, an empty slot to type into; typing in it adds a line.
  - Like today's rows, a row keeps only what's being typed, and the text it last read
    from the document, so changes made elsewhere (a command, undo, a drag) show up.
- **Keys** (a pure `editor_keys` function: key + line + cursor → an edit, unit-tested):
  Enter splits the line at the cursor into a new line below with the same indent;
  Backspace at the start of a line joins it onto the one above (an empty line is just
  removed); Delete at the end joins the next one on; Tab / Shift+Tab indent and outdent;
  ↑/↓ move to the line above/below. **Paste** of several lines inserts them as lines
  (their indentation read like a file's). Selecting across lines: not at first.
- **Undo** (`Session`): Ctrl+Z / Ctrl+Y are always the document's undo, also while typing
  in a line, and **editing one line is one undo step**: a gesture from the first keystroke
  until the line loses focus, Enter, or another change (the slider's gesture, reused).
  egui's own per-box undo is off in the editor, so there's only one undo.
- **`interactive.rs`**: today's Definitions-tab sliders (dragging is one gesture, as now)
  and the Simulations tab's settings, for the Lorenz line (they rewrite its line). Shown
  under the editor; hidden when there's nothing interactive.
- **No add bar** (the user): new lines are typed in the empty last line (or with Enter).
  The plot-kind menu goes with it: the word is typed (`contour z = …`), and E4's "+" covers
  adding a way to draw a row.
- **The View tab** stays as it is.
- **The GPU cache keeps hidden plots' meshes** (today it frees what isn't drawn), so
  showing one again is instant; meshes of removed lines are still freed.
- **The sidebar is growable** (the user): its edge drags to make it wider, 380 points by
  default, since lines are longer than the old rows.
- **The command bar stays under the viewport**, as now, and **the output log is under the
  command bar, minimized by default** (the user): the bottom panel normally shows just the
  bar; pulling its top edge up (dragging the panel taller) reveals the log beneath the bar,
  scrolled to the newest message. Its height is remembered while the app runs.

**Tests:** `editor_keys` unit tests (every key at the start, middle and end of a line, at the
first and last line, indent limits); UI tests (kittest): typing a line plots it, Enter /
Backspace / Tab, paste, the dot hides and recolors, ⚠ and its message show, one undo per
line edited, a command's change shows up in the line, sliders as today, typing in the
empty last line; and GPU screenshots of the editor (errors, warnings, hidden lines, the
Interactive panel) at 1× and 1.5×, looked at.

**Decisions** (the user's, 2026-11-22):

1. **No add bar; the sidebar is growable; the command bar stays under the viewport, with the
   log minimized under it**, opened by pulling the bar up (the user's answers).
2. **An error's message shows in small text under its line**, always (as recommended;
   chosen over a tooltip on the ⚠). A warning's the same, in yellow.
3. **Typing takes effect as you type**, every keystroke (as recommended; chosen over "on
   Enter or leaving the line").
4. **The Interactive panel is under the editor**, in the same tab, hidden when there's
   nothing interactive (as recommended; chosen over a tab of its own).

- [x] **E4. Subplots from the editor** (2026-11-22, on `main`). Sliders and drags already
      rewrote lines (E1), so E4 is the row's "+". The user's choices: **the "+" shows on
      hover or while the cursor is in the row** (chosen over always), and **a tangent
      starts at the origin with its point selected**, so typing replaces it (chosen over an
      empty point showing ⚠). How it landed:
      - **`actions::Subplot`** (plot, contour, gradient, tangent), **`subplot_choices(doc,
        row)`** and **`add_subplot(doc, row, way)`**, pure. Whether a way fits is decided
        by the reader itself: its line is tried at the end of the row's block and fits if
        it reads as a plot with no warning, so the rules stay in `reading.rs` (a surface
        gets all four, a curve plot and tangent, a parametric curve or point plot only; a
        shorthand row's own way warns, so it isn't offered). One rule of its own: `plot`
        isn't offered when a `plot` line is already under the row. A tangent tries
        `at (0, 0)`, `at 0`, then `at (1, 1)`, `at 1` (for `ln(x)`). Only working formula
        rows at indent 0 have choices. Adding is quiet, like the other line actions.
      - **The editor**: a formula row's text box leaves room for the "+" at its right; the
        menu (`egui::Popup::menu`) works out the choices only while it's open. The new
        line gets the cursor, with a tangent's point selected (`point_of`); the editor's
        "where the cursor goes next" now carries a selection (`Focus`). The "+" is painted
        over its spot with `ui.interact`, not laid out as a `Button`: the button came out
        wider than its spot, the sidebar grew to fit the row, and the next frame's row
        filled the new width, so the sidebar crept over the view while the "+" showed (the
        user found it; `hovering_a_row_with_a_plus_doesnt_widen_the_sidebar` pins it, and
        failed before the fix). The first E4 screenshot already showed the wider sidebar:
        compare the sidebar's edge with `tour_editor`'s when looking at these images.
      - Tests: `document/tests/subplots.rs` (11; the "plot already below" rule shown to
        fail with it removed), three UI tests (the "+" on focus and on hover, the menu, the sidebar not drifting, the
        tangent's point typed over), and a tour screenshot with the menu open
        (`tour_editor_plus`), looked at, at 1× and 1.5×.
- [ ] Then M5 (`hessdet`) as the first new subplot style.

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

## Track C: a homemade CAS (alongside everything else)

mathcore already has a small computer algebra system's core: an expression tree, symbolic
`diff`, `simplify`, `substitute`, user functions inlined while parsing, `linearize`. This track
grows it for the fun of it: pick up an item whenever it's interesting. Nothing else waits on
it, and none of it is required to be complete ("haphazard" is fine), but each item still
follows the rules (tests first, properties, bounded loops).

### Track C decisions (the CAS discussion, 2026-11-22; the user accepted all three)

1. **Domain policy: simplify freely, but remember what was cancelled.** The canonical form
   cancels like a textbook (x/x → 1), and the result carries **guards**: the pieces of the
   input that disappeared and must still be defined (x ≠ 0). Printed results say
   "for x ≠ 0"; a computed result that gets plotted (a derivative, hessdet's D) keeps its
   holes because the compiled function is NaN wherever a guard fails. This replaces the
   current rule-by-rule care ("no x/x → 1"), which three existing rules already break:
   `0·(1/x) → 0`, `(1/x)^0 → 1` and `(1/x) − (1/x) → 0` each lose the hole at x = 0.
2. **Exact numbers everywhere** (revised the same day, after comparing with Mathematica,
   Maple, SymPy and Maxima, which all split numbers into exact and approximate):
   `Expr::Num` holds a `Number`, either exact (a rational) or approximate (an f64), and
   exact combined with approximate gives approximate. Rationals only inside the CAS were
   rejected: integers past 2⁵³ (C2's expanded coefficients) would round on the way out,
   and numeric results (integrals, roots) would pass for exact. **Typed decimals are
   exact** (the user's choice: 0.5 means one half, as in Desmos; Mathematica and SymPy
   read 0.1 as approximate instead), and **`approx(…)` marks something approximate**
   (chosen over a `~0.1` prefix: it works on any expression, `approx(1/3)`).
3. **Start with C1 and the random-point oracle.** Readable printing (hessdet's D,
   `show diff(…)`) comes immediately, and every later item builds on the canonical form.

**The random-point oracle** (the tests' judge for every CAS item). Whether an expression is
zero can't be decided in general (Richardson's theorem), but evaluating it at random points
is overwhelming evidence: a nonzero polynomial of degree d vanishes at a random point with
probability at most d/|S| (Schwartz–Zippel). So every rewrite is tested by comparing values
at seeded random points, and an answer that should be zero (`diff(F) − f` for an integral)
is checked the same way. It is a *test* and a *check*, never a definition of equality:
`x/x` and `1` agree at every random point, yet are different plots.

Items, in order:

- [x] **C1. Exact numbers and canonical forms** (design below; done 2026-11-23). `Number` (exact or
      approximate) in `Expr`, `approx(…)`; then flatten sums and products, collect like
      terms (x + x → 2x, x·x → x²), a fixed term order, guards.
      `simplify` becomes "into the canonical form and back"; `meaning` starts treating
      `x + 1` and `1 + x` as the same plot.
- [x] **C2. Polynomials** (design below, decided 2026-11-23; done 2026-11-24). Expand in `Canon`
      ((x + 1)² → x² + 2x + 1); a dense one-variable `Poly` with exact coefficients; factor
      the easy cases over the rationals: content and primitive part, rational roots
      (rational root theorem); square-free factorization by gcd(p, p′) (polynomial
      Euclid); `simplify` cancels common factors; `meaning` compares expanded forms;
      partial fractions `apart` (for C3).
- [ ] **C3. Symbolic integration of basic forms**, as Moses's SIN did: linearity and a table;
      derivative-divides (automatic u-substitution: for a subexpression u, if f/u′ has no x
      outside u, integrate in u); integration by parts for polynomial × exp/sin/cos/ln
      (tabular); partial fractions for rational functions. Every answer is checked by
      differentiating it (the oracle); otherwise the numeric integral that exists is used.
- [ ] **C4. Solving.** Degree ≤ 2 polynomials by formula; one occurrence of the unknown by
      undoing the outermost operation step by step; linear systems by Gaussian elimination
      (with Step 9's matrices). `solve` (Step 7c) keeps numeric root finding for the rest.
- [ ] **C5. Trig identities by polynomial reduction.** Replace sin u, cos u by s, c and
      reduce modulo s² + c² − 1 (a first taste of Gröbner bases), or go through Euler's
      formula and back.
- [ ] **Later, if ever: e-graphs** (the `egg` paper). Greedy rewriting can get stuck: the
      best answer sometimes needs a step that first makes the expression bigger
      (x(y+1) − xy needs distributing before it collapses to x). An e-graph keeps every
      form shown equal at once (an e-class is a set of equal expressions; children point
      at classes, so forms are shared, not copied), applies every rule everywhere until
      nothing new appears, then picks the smallest. Rule order stops mattering. The
      canonical form gets most of the benefit far more cheaply, so this waits.

#### C1 design (written 2026-11-22, for the user's review)

**The idea in one line:** numbers in `Expr` become exact unless marked approximate; then
`Expr` stays what you type and what gets printed, and a new pure module `canon.rs` turns an
`Expr` into a `Canon`, a form where most simplification happens just by building it, and
back. `simplify(e)` becomes `to_expr(canon(e))`, plus guards.

**Numbers:**

- **`Rational`** (new, `rational.rs`): an `i128` numerator and a positive denominator,
  always in lowest terms, so equal numbers are equal values (`derive(PartialEq, Eq, Ord)`
  works). Arithmetic returns `Option`: `None` on overflow. Only `rational.rs` knows what's
  inside, so bignums later (our own, or a dependency, asked first) change that one file.
- **`Number`** (new): `enum Number { Exact(Rational), Approx(f64) }`, and
  `Expr::Num(Number)`. Exact combined with approximate gives approximate. An exact
  operation that overflows `i128` gives approximate, so a result is never silently wrong,
  only marked approximate. A power that would overflow (2^1000) stays unfolded instead:
  as written, it's still exact. Division by zero stays unfolded (undefined), as now.
- **Where numbers come from:**
  - typed literals are read **straight from their digits** into an exact rational (`0.1`
    is 1/10; `0.1234567890123456789` keeps all its digits). A literal too large or too
    small for `i128` (`1e300`) is approximate, so it still works as it does today;
  - **`approx(e)`** makes every number in `e` approximate and folds what's constant:
    `approx(1/3)` is the approximate 0.333…, `approx(x/3)` is x · approx(0.333…). It
    reads like any function, but isn't a `Func`: it's applied while parsing, like a
    user function, so the tree holds only `Number`s;
  - slider values and dragged coordinates are exact: the decimal they're displayed as
    (an f64 turns into the rational of its shortest decimal, which Rust's printing gives);
  - numeric results (a numeric integral, a root from `solve`, later) are approximate.
- **Printing:** an exact rational whose denominator has only 2s and 5s prints as a decimal
  (0.5, 2.5); any other as p/q (1/3). An approximate number prints as
  `approx(<shortest decimal>)`, which reads back as the same f64. (Editor lines keep the
  user's text; this printing is for results: `show`, derivatives, hessdet's D.)
- **Plotting** is unchanged in speed: `compile` turns each number into an f64 once.
- **Equality:** exact 1/10 and approx(0.1) are different numbers, so `y = 0.1x` and
  `y = approx(0.1)*x` are different plots. An approximate coefficient that comes out near
  zero stays (only an exact 0 vanishes), as in Mathematica.

**The canonical form:**

- **`Canon`** (plain owned data, `BTreeMap`s, an `Ord` on everything):
  - a **sum** is a `Number` constant plus a map term → nonzero `Number` coefficient
    (3x + 2y − x + 5 is {5; x ↦ 2, y ↦ 2});
  - a **product** is a map base → nonzero integer exponent (x·y·x⁻¹ is {y ↦ 1}), with its
    coefficient kept by the sum it sits in;
  - **no subtraction or division inside**: a − b is a + (−1)·b, a/b is a·b⁻¹;
  - **opaque atoms**: a variable, a function call with its argument canonicalized
    (`sin(x + x)` is `sin(2x)`), `diff`, `integrate`, and a power whose exponent isn't an
    exact integer (`x^(1/3)`, `x^y`).
  Like terms meet because equal terms are equal map keys: x − x is gone, x·x is x².
- **Only integer exponents combine** (x²·x⁻¹ → x; (x²)³ → x⁶). Non-integer powers stay
  opaque in C1, since combining them changes where things are defined for negative
  bases (x^(1/3)·x^(2/3) is NaN for x < 0 but x isn't), and (x²)^(1/2) is |x|, not x.
- **Guards**, the domain policy: `Simplified { expr: Expr, guards: Vec<Guard> }`, where
  `Guard::NonZero(e)` comes from a denominator that cancelled away and `Guard::Defined(e)`
  from any other piece that disappeared (ln(x) − ln(x) → 0 keeps "ln(x) defined").
  The rule is one comparison: the denominators and opaque calls of the input, minus those
  of the output. Guards print as "for x ≠ 0"; for a computed result that is drawn,
  `compile` gets the guards and returns NaN wherever one fails.
- **Printing order:** variables alphabetically, higher degree first, the constant last
  (x² + 2x + 1, not 1 + 2x + x²); a negative coefficient prints as subtraction; x·y⁻¹
  prints as x/y.
- **`meaning` compares (canonical form, guards)**: `x + 1` and `1 + x` become the same plot,
  `x/x` and `1` stay different. `meaning.rs`'s doc comment changes to say so.

**Bounded:** canonicalizing recurses on the tree (already ≤ `MAX_DEPTH`) and only merges
maps; it never expands (C2's job), so its result is never bigger than its input plus the
guards. Stress cases: the deepest sums and products, 5 000-term sums, coefficients that
overflow i128.

**Tests first** (mathcore):
- `Rational`: field laws and lowest terms as properties; overflow gives `None`.
- `Number`: exact stays exact, anything touching approximate is approximate; overflow
  turns approximate; parsing and printing round-trip (exact and approximate, as a
  property); `0.1 + 0.2` folds to exactly 0.3; `1e300` still reads and plots.
- canon: idempotence (canon of the printed result is the same canon); order independence
  (permuting a sum or product's terms gives the same canon); x − x, x·x, x/x (with a guard),
  0.1x + 0.2x − 0.3x → 0 exactly.
- The oracle, in both directions: `simplify_keeps_the_value` stays, and a new property says
  holes stay holes (where the input is NaN, the guarded result is too).
- **Parity:** printed derivatives and `show` results change text (better order, collected
  terms). Each changed case goes in `KNOWN_DIFFERENCES`, is checked by the oracle, and gets
  a line in "Deliberate differences": one entry for the whole change, not one per case.

**Plan:**
- [x] C1a `Rational`, with its properties (done 2026-11-22). `rational.rs`, exported as
      `mathcore::Rational`; nothing uses it yet. As designed, plus what building it
      settled: arithmetic is `checked_add`/`checked_sub`/`checked_mul`/`checked_div`
      (Rust's name for "None on overflow"; clippy refuses `add` returning `Option`), and
      `None` can also mean a *step* overflowed though the answer would fit (the steps
      cancel common factors first, so this is rare). Ordering is by value without
      cross-multiplying (compares continued fractions: Euclid's steps, bounded).
      `from_decimal` reads the tokenizer's literal forms digit for digit; `from_f64` reads
      the f64's shortest decimal; `to_f64` is the nearest float (exact division when both
      parts are below 2^53, otherwise a 40-digit decimal through Rust's correctly rounded
      parse); `to_decimal` gives terminating decimals only (denominators of 2s and 5s).
      Tests: `tests/rational.rs` (15 examples), 10 properties in `properties.rs` (field
      laws, order by value, nearest float checked exactly against the neighbouring floats'
      exact values, round trips; 20 000 cases each), a stress case (100 000-digit literals,
      the worst-case Euclid comparison). Shown to fail on two planted bugs (a wrong step in
      the comparison; `to_f64` without its final digit).
- [x] C1b `Number` in `Expr` (done 2026-11-22). `number.rs` (`Number`, `fold`, printing);
      `Expr::Num(Number)`, `Expr::int(n)`; the tokenizer reads literals with
      `Number::literal`; `compile` takes `to_f64()`; today's `simplify` folds with
      `Number::fold` (identities like x + 0 only for an *exact* 0 or 1). What building it
      settled, beyond the design above:
      - **pi and e are symbols** (the user's choice, 2026-11-22, over approximate
        numbers): a new variant `Expr::Const(Constant)`, printed by name, exact,
        compiled to its f64. `diff(sin(pi*x))` prints `pi*cos(pi*x)`; constants count
        as numbers for "constants first" (`pi*cos(…)`). `show` of an expression with no
        variables still prints its value (`show 2*pi` → 6.283185307), unless it is a
        single number (`show 1/3` → `1/3`).
      - **An exact integer over an exact integer reads as one number** (`1/3`, `6/3` is 2,
        `-1/3`), as in Mathematica and SymPy, and as `-3` already reads as the number −3:
        that's what lets the fraction 1/3 print as `1/3` and read back as itself. Only an
        integer over an integer, grouped by precedence: `2^1/3`, `x/3`, `0.5/2`, `1/0`
        stay divisions. A consequence: `y = 0.5x` and `y = 1/2 x` are now the same plot.
      - **Printing:** an exact negative number or fraction gets parentheses where unary
        minus would (`x^(-1/3)`, `x/(1/3)`); terminating decimals use scientific notation
        from 10^16 up and below 10^-5 (`1e20`, `1.5e-20`), like f64's printing; an
        approximate number prints as `approx(…)` and never needs parentheses.
      - **`approx(e)`** is worked out while parsing (in `CALCULUS`, so it's a reserved
        name): every number and constant approximate, each node whose parts are all
        numbers worked out (bottom up, once per node). `approx(x/3)` is `x/approx(3)`
        (the design said x·approx(0.333…); dividing is as accurate and keeps the tree).
      - **A defined constant** is exact when `simplify` gives it a single number
        (`a = 1/3`, `a = 0.1 + 0.2`), otherwise approximate (`a = sqrt(2)`, `a = 2*pi`).
        `Definitions::value` returns a `Number`.
      - **A tangent's numbers** (evaluated f64s and the point) go in as the decimals they
        print as (`Number::from_f64`), not as approximate, so tangent text reads exactly as
        before (`z = 2 + 2*(x - 1) + (y - 2)`). Strictly they're numeric results: marking
        them approximate is a later choice if C1's canonical forms make it matter.
      - `meaning`'s worked-out range ends are approximate (so `2pi` and
        `6.283185307179586` still match). A literal like `1e-400` is approximate 0.
      - `Rational` made `Expr` larger (two i128s, 16-byte aligned), which pushed
        `document`'s `Item::Plot` past clippy's enum-size limit: it's `Box<Plot>` now.
      Tests: `tests/number.rs` (9 examples); properties: the generator makes exact
      integers, decimals and fractions, approximate numbers and constants (and, like
      Neg(Num), never an integer over an integer); new: folding agrees with f64 and
      approximate in means approximate out, literals read as their value (exact exactly
      when they fit), `approx` keeps the value and leaves nothing exact, `simplify` keeps
      exact numbers exact; 20 000 cases each. A planted printing bug (fractions not
      wrapped under `*`) is caught by `printing_numbers` and, at 20 000 cases, by
      `printing_round_trips`. Document parity: one entry (`show 1/3`); mathcore's
      132 parity cases are unchanged. Screenshots unchanged.
- [x] C1c `Canon` (done 2026-11-23). `canon.rs`: `Canon::of(&Expr) -> Option<Canon>` and
      `to_expr() -> Option<Expr>`, exported as `mathcore::Canon`; nothing else uses it
      yet (C1d does). As designed, plus what building it settled:
      - **Shape:** a `Canon` is a sum (constant + `BTreeMap<Product, Number>`); a
        `Product` is `BTreeMap<Atom, i64>`. Atoms: a number whose power doesn't work out
        (`2^1000`, `0^-1`: holes stay written), `pi`/`e`, variables, calls, non-integer
        powers, `diff`/`integrate`, and a **group** (a sum used as a factor). `Number`
        got a total order (exact by value, then approximate; −0 = 0) to be a key.
      - **Order is the print order:** `Product`'s `Ord` compares the first atom where two
        products differ, higher power first, so the map is already `x^2 + 2*x + 1`;
        the constant prints last (`1/x + 1`, `-x + 1`), as in textbooks rather than
        Mathematica's 1 + 2x + x². Factors: numbers, constants, variables, the rest.
      - **Groups and distributing:** nothing is multiplied out, but a number times a
        lone sum is (`2(x + 1)` is `2x + 2`, so `x + 1 − (x + 1)` cancels), and a group's
        leading coefficient is taken out (`y(2x + 2)` is `2y(x + 1)`, so `(1 − x)²` and
        `(x − 1)²` meet). Both only when exactly undoable: an exact number times exact
        coefficients with no overflow, or a sign. Otherwise the number stays outside
        (`approx(0.5)*(x + 1)`, `3*(x + approx(0.1))`, `1e20*(x + 1e20)`), and a group
        with an approximate lead is only sign-normalized. Found by the read-back
        property: floats don't undo (3·0.1/3 ≠ 0.1), and the form must be a fixed point.
      - **Printing details** found the same way: a negative power of 0 is always `0^-1`
        (`1/0^2` reads back as `1/0`); with a number atom in a term, each denominator
        divides on its own (`-1/0/pi`, `0.5/0`), since `1/(0*pi)` reads back as `1/0`.
      - **`None`** from `of` only when an approximate number leaves f64's range or a power
        leaves i64's; from `to_expr` when the result would be deeper than `MAX_DEPTH`
        (5 000 terms). Depth is counted while building, never measured afterwards.
      - **Stack:** the first version took 7 KB per level in a debug build (`of`) and
        12.7 KB (printing), so the deepest trees overflowed 1 MB. Now the recursion is
        in small frames and the work in non-recursive helpers (`combine`, `sum_of`,
        `Atom::assemble`): 0.66 KB and 1.7 KB per level.
      - **Fixed in C1b's code, found by the new properties:** a decimal over a power of 10
        past i128 (1/2^40 is 5^40/10^40) now reads, by cancelling 2s and 5s first; and an
        exact number prints as a decimal only when that reads back exactly (1/2^126 has 89
        digits: it prints as a fraction).
      Tests: `tests/canon.rs` (12 examples); properties (`algebraic_expr`: + − × ÷,
      integer and 1/n powers, atan, exp, exact and approximate numbers): the oracle
      `canon_keeps_the_value` (at points where every part of the input is finite: atan(1/0)
      is a finite ±π/2 at a hole; sin and ln left out, since sin(10^15) and ln(rounding
      error) are noise in f64), `canon_reads_back_as_itself` (every kind of node),
      `canon_ignores_order`, `canon_ignores_grouping` (exact only: float addition isn't
      associative), `canon_cancels_exactly`; 200 000 cases each. Four planted bugs were
      each caught. Stress: the deepest shapes (and e − e for each, comparing the deepest
      atoms), 5 000-term sums and products, overflowing coefficients and powers.
- [x] C1d `simplify` through `Canon`, with guards (done 2026-11-23). `simplify.rs`:
      `simplify(&Expr) -> Simplified { expr, guards: Vec<Guard> }`, exported with
      `Guard` (`NonZero(Expr)`, `Defined(Expr)`); the old rule-by-rule simplify is gone.
      What building it settled:
      - **Guards** are the pieces of the input that must be defined, minus the result's:
        `Canon::of_noting` lists them while building (`canon::Piece`): each denominator's
        factors must be ≠ 0 (x·y ≠ 0 is x ≠ 0 and y ≠ 0; 2x + 2 ≠ 0 is x + 1 ≠ 0), and a
        call that's only partly defined (`Func::is_total` says which), a power that isn't
        whole, `polygamma` and `integrate` must be defined. Pieces with no variables that
        hold are dropped (`sqrt(2) - sqrt(2)` is `0`); a defined guard is dropped when a
        nonzero one says it; what the result's pieces imply counts as kept (ln(u) means
        u ≠ 0, so `diff(x^x)` is `x^x*(ln(x) + 1)` with no guard).
      - **Printing** (the user's choice, 2026-11-23): Desmos braces after the result,
        `1 {x ≠ 0}{y ≠ 0}`; a defined guard as the comparison it means where there's a
        simple one (`{x > 0}` for ln, `{x ≥ 0}` for sqrt and x^(1/3), `{-1 ≤ x ≤ 1}`
        for asin), otherwise `{tan(x) defined}`. The UI font has ≠, ≤ and ≥.
      - **Holes in plots** (the user's choice: guards beside the tree, not a new `Expr`
        node): `diff` and `hessian_det` give the simplified tree when it has no guards,
        and otherwise the tree as differentiated, which has every hole on its own
        (`simplify_keeping_holes`). So `compile`, `substitute` and a `hessdet(…)` worked
        out while parsing need no guards, and none can be dropped on the way; `show`
        simplifies again and finds the same guards. `Hessdet::d_shown` is D's text for
        the editor's note.
      - **The derivative table** had to stop inventing holes the old simplify hid by
        folding 0·anything to 0: d/dx f^0 is 0 (the power rule's 0·f^(−1)·f′ is undefined
        where f = 0), and the power rule writes n − 1 worked out (f^(1 − 1) differentiated
        again gave 0·0^(−1)). Found by `diff_matches_finite_differences` and
        `mixed_partials_commute`.
      - **Fixed in C1c's canonical form**, found by the new idempotence property: a sum
        could keep a term 1·(group) after adding (3G − 2G) or dividing out a lead; it
        printed as a plain sum and read back as a different form. `settle` multiplies such
        terms out, for each node's result and each group as it's made. And `1^8589934592`
        (an exponent past i32) now folds to 1, as do 0 and −1 to any power
        (`pi^((-8)^11)` didn't read back as itself).
      - **Printing:** a coefficient that clears the fractions in its group goes back
        inside: `(2*x*exp(2*x) - exp(2*x))/x^2`, not `2*(x*exp(2*x) - exp(2*x)/2)/x^2`.
        `show tangent(f, a, b)` now prints collected (`2*x + 4*y - 5`); tangent rows keep
        their point-slope text.
      Tests: `tests/simplify.rs` (8 examples), `show_prints_guards` (document); properties
      `simplify_keeps_holes` and `guards_hold_where_the_input_is_defined` (at points
      where holes are: 0, ±1, …; a generator with sqrt, ln, asin, acosh) and
      `simplify_is_idempotent`; 200 000 cases each, fresh seeds, several runs. Three
      planted bugs (denominators not noted, nothing subtracted, every call noted as ≠ 0)
      each caught; the third only after the guard properties got partial functions.
      `simplify_keeps_the_value` and `diff_matches_finite_differences` now skip points
      where a part is past 10^4 (sin of e^18 turns last-bit rounding into the 9th digit).
      Stress: nested divisions, x/x/x/…, ln(ln(…)), approximate groups in groups.
      Parity: see "Deliberate differences". Screenshots unchanged apart from the D text.
- [x] C1e `meaning` by canonical form (done 2026-11-23). `Meaning::Equation` and
      `Meaning::Parametric` hold `Simplified` (the canonical form and its guards) in place
      of the parsed tree; a range end with names is simplified too, one without stays an
      approximate number. What building it settled:
      - **The output is inferred from the text as written**, not the simplified one, so
        `x*y - y*x + x` is still a `z =` plot (simplified, it would read as `y = x`).
      - **Equal guards are the same plot:** `x/x` and `x^2/x^2` are both `1 {x ≠ 0}`;
        `x/x` and `1` stay apart, as do `ln(x) - ln(x)` and `0`.
      - **What it doesn't reach stays apart:** `(x + 1)^2` and `x^2 + 2x + 1` (no
        expanding until C2), and exact `0.1x` and `approx(0.1)*x`.
      - Seen in the app: `remove`, "already plotted", `contour … every 5`, refusing an
        edit into a copy, and the editor's "repeats line n's formula" warning all follow,
        since they all go through `meaning`: with `y = x + 1` plotted, `plot 1 + x` says
        it's already plotted.
      Tests: `tests/meaning.rs` (two new examples tests; `x + 1` vs `1 + x` moved from
      "different" to "the same"); `remove_by_meaning` (document) likewise, its "different"
      case is now `x/x` vs `1`; properties `meaning_is_the_simplified_form` (the printed
      result is the same plot exactly when there are no guards) and `meaning_ignores_order`,
      200 000 cases, fresh seeds three times; a planted bug (guards dropped) was caught.
      Stress: `meaning` on every deepest shape. Parity tests unchanged; screenshots
      unaffected (nothing drawn changes).

#### C2 design (written 2026-11-23; the user took every recommendation the same day)

**The idea in one line:** a `Canon` is already a polynomial: a sum of number × product of
atoms, with like terms collected. So **expanding is done in `Canon`** (a group raised to a
positive whole power stops being an atom and gets multiplied out), and only the algorithms
that *divide* polynomials (gcd, roots, factoring, partial fractions) get a new type: a
**dense polynomial in one variable with exact coefficients**, `Poly`. This replaces the
item's "sparse polynomial type (monomial → rational)": `Canon` is that sparse many-variable
form already, and every division algorithm here is about one variable, where a plain list of
coefficients is the easiest thing to picture.

**What the user sees:** three new functions, worked out while parsing like `approx` and
`hessdet` (so they work in `show`, in formulas that plot, and inside other formulas):

```text
show expand((x + 1)^3)          x^3 + 3*x^2 + 3*x + 1
show factor(2*x^3 - 2*x)        2*x*(x - 1)*(x + 1)
show factor(4*x^2 - 4*x + 1)    (2*x - 1)^2
show factor(x^2 - y^2)          (x - y)*(x + y)
show apart(1/(x^2 - 1))         1/(2*(x - 1)) - 1/(2*(x + 1))
show factor(x^2 - 2)            x^2 - 2              (over the rationals: √2 is solve's)
show (x^2 - 1)/(x - 1)          x + 1 {x ≠ 1}
y = expand((x - 2)^4)           plots the expanded quartic
```

**C2a: expanding** (in `canon.rs`, plus a public `expand(&Expr) -> Result<Expr>`):

- A product's groups with positive whole powers are multiplied out, term by term; a power
  (G)^n by repeated multiplication. It reaches everywhere: inside calls (`sin((x+1)^2)` is
  `sin(x^2 + 2*x + 1)`), inside numerators. **Denominators stay as written**
  (`1/(x + 1)^2` stays: expanding a denominator only makes it harder to read; that's
  Mathematica's `Expand` too).
- Approximate coefficients are fine (they multiply like any `Number`). A coefficient that
  overflows i128 turns approximate, C1's rule: (x + 1)^130's middle terms are past 10^38.
- **Bounded:** before each multiplication, |a| · |b| terms is checked against a limit
  (5 000, the same as the longest sum `to_expr` prints) and the power against the same
  count, so `expand((x + y + z)^100)` (5 151 terms) is a `MathError` ("expanding gives
  more than 5 000 terms") at once, never a long wait.

**Printing factored results**, a change to C1's canonical form that factoring needs:

- A whole expression that is a number times one sum stays a product: `2*(x + 1)` is no
  longer rewritten to `2*x + 2` (else `factor` could never print its content). Inside a
  bigger sum it is still distributed, which is what made `x + 1 − (x + 1)` cancel.
- Each group prints with whole coefficients, sharing out the term's number: canonically
  (2x − 1)(3x + 1) is 6·(x − 1/2)·(x + 1/3); it prints as `(2*x - 1)*(3*x + 1)`, with what's
  left of the 6 (here 1) in front. Today only a lone group gets this (`clearing`). The same
  in denominators: `1/(2*x + 1)`, not `1/(2*(x + 1/2))`.
- Consequence (parity): a derivative that is a number times a sum prints factored
  (`diff((x + 1)^2)` is `2*(x + 1)` where it was `2*x + 2`). One `KNOWN_DIFFERENCES` entry.

**C2b: `Poly`** (new `poly.rs`; nothing visible):

- `Poly { coeffs: Vec<Rational> }`, lowest power first, no trailing zeros (so the zero
  polynomial is empty and equal polynomials are equal values). `Poly::of(&Canon, var)`:
  `None` unless every term is an exact number times a whole, non-negative power of `var`
  (anything else, another variable, `sin(x)`, an approximate coefficient, isn't a
  polynomial in `var` with exact coefficients). `to_canon` goes back.
- Operations: add, multiply, `div_rem` (exact: rationals divide), derivative, evaluate,
  **content and primitive part** (the rational c with p = c · q, q having whole coprime
  coefficients and a positive lead), **`gcd`** (Euclid, made primitive at each step so
  the numbers stay small), and **square-free factoring** (Yun's algorithm: gcd(p, p′)
  splits p into s₁ · s₂² · s₃³ ⋯ with every sᵢ having no repeated roots).
- Every arithmetic step is checked (`Rational::checked_*`); an overflow gives `None`, and
  each caller says what that means (for `factor`: that part stays unfactored).
- **Bounded:** degree at most 1 000 (`of` refuses past it); Euclid takes at most deg p
  steps; Yun at most deg p gcds.

**C2c: `factor`** (`factor.rs`):

1. **Common factor**, any number of variables: the content of the coefficients and the
   lowest power of each atom (`6*x^2*y + 4*x*y` → `2*x*y*(3*x + 2)`).
2. If what's left is a polynomial in **one variable**: square-free parts (C2b), then each
   part's **rational roots** by the rational root theorem: a root p/q has p dividing the
   constant term and q the lead (of the primitive polynomial, whole coefficients), so the
   candidates are finite; each found root r = p/q divides out (q·x − p) by synthetic
   division. Divisors come from trial division, so it's **bounded**: a coefficient past
   10^12 (trial division past 10^6) only tries ±1 and the divisors found below 10^6.
3. A **quadratic** left over: rational roots were already found, so it's irreducible over
   the rationals, and **stays** (decision 1: `factor` works over the rationals only).
4. Degree ≥ 3 with no rational root stays as it is: `x^3 + x + 1`; also `x^4 + 4` stays,
   though it is (x² + 2x + 2)(x² − 2x + 2) (finding quadratic factors of a quartic is
   Kronecker's method or Hensel lifting: later, if ever).
5. **Two variables, homogeneous** (every term the same total degree, like x² − y²,
   x³ + y³, x² + 2xy + y²): set y = 1, factor in x, put y back into each factor. Cheap and
   covers the textbook cases. Other many-variable polynomials (x² + xy + x + y =
   (x + 1)(x + y)) only get step 1.

`factor` never fails on a polynomial: whatever can't be done stays unfactored, and the
answer is always equal to the input. Anything that isn't a polynomial is factored as a
fraction, numerator and denominator separately (`factor((x^2 - 1)/(x^2 + 2*x + 1))` is
`(x - 1)*(x + 1)/(x + 1)^2`; cancelling is simplify's job, C2d). Approximate
coefficients: a `MathError` ("factor needs exact numbers").

**C2d: cancelling and matching** (decisions 2 and 3):

- `simplify` cancels the gcd of a numerator and denominator that are polynomials in one
  variable (or homogeneous in two): `(x^2 - 1)/(x - 1)` is `x + 1 {x ≠ 1}`, the guard
  coming from the cancelled factor as C1d's guards already do. Bounded by `Poly`'s limits;
  past them, nothing cancels.
- `meaning` compares **expanded** canonical forms: `(x + 1)^2` and `x^2 + 2x + 1` are the
  same plot, and so are `sin(2(x + 1))` and `sin(2x + 2)` (needed now that `2(x + 1)` stays
  a product). If expanding passes the term limit, it compares the unexpanded forms (two
  huge equal formulas are then just different plots: harmless).

**C2e: partial fractions** (`apart`, decision 4):

- `apart(f)` when f has one variable, `apart(f, x)` otherwise (like `diff`); the other
  names must not appear (no parameters, in C2).
- Steps: f = p/q with exact coefficients; divide (quotient + r/q, deg r < deg q); factor q
  (C2c) into linear and quadratic factors with multiplicities; if any factor of degree ≥ 3
  is left, a `MathError` ("can't split: x^3 + x + 1 doesn't factor here"). Then the
  numerators: one unknown per coefficient (A/(x − a)ᵏ, (Bx + C)/(x² + bx + c)ᵏ), matched
  by solving a **linear system over the rationals**, Gaussian elimination, exact. One
  method for every case (cover-up only does distinct linear factors), and C4 needs the
  same solver (it goes in `linear.rs`, ready for Step 9's matrices).
- Bounded: deg q ≤ 30 (a 30 × 30 system).

**Tests first** (mathcore):

- The oracle at random points for `expand`, `factor`, `apart`: same value.
- **Exact checks, stronger than the oracle:** expanding is a decision procedure for
  polynomial identities, so `expand(factor(p)) == expand(p)` exactly, and `apart`'s
  answer put over one denominator equals the input exactly.
- Properties with planted answers: build p as a product of random (a·x − b)^k and a random
  irreducible quadratic, expand it, factor it: every planted root is found with its
  multiplicity. gcd(p·r, q·r) is a multiple of r; gcd divides both; square-free parts
  have gcd(s, s′) = 1; `expand` and `factor` are idempotent; `div_rem` gives
  a = b·q + r with deg r < deg b.
- Stress: `(x + 1)^1000`, `(x + y + z)^100` (refused fast), coefficients near i128's
  edge (overflow leaves things unfactored, never wrong), a constant term of 10^30
  (the divisor bound), degree-1 000 gcds, `apart` with deg q = 30.
- Plant bugs (one per algorithm) and check they're caught at 200 000 cases with fresh seeds.

**Plan:**

- [x] C2a `expand`, and the two printing changes to `Canon` (a number times one sum stays;
      groups print with whole coefficients). **Done 2026-11-23**; see "C2a as built" below.
- [x] C2b `Poly`: arithmetic, `div_rem`, content, gcd, square-free. **Done 2026-11-23**;
      see "C2b as built" below.
- [x] C2c `factor`: common factor, rational roots, quadratics, homogeneous two-variable.
      **Done 2026-11-23**; see "C2c as built" below.
- [x] C2c′ the domain in the tree (decision 11): design first (the node, its printing and
      reading `{…}` inside a formula, compile, diff, Canon, simplify, meaning), for the
      user's review; then `expand` and `factor` return it when Canon cancelled something.
      **Done 2026-11-24**; see "C2c′ as built" below.
- [x] C2d `simplify` cancels gcds and keeps the expanded form when strictly smaller,
      except when `show`'s line is a `factor`/`expand` (decision 12).
      (`meaning` by expanded form was done early, in C2a.) **Done 2026-11-24**; see
      "C2d as built" below.
- [x] C2e `apart` and the exact linear solver. **Done 2026-11-24**; see "C2e as built" below.
      **C2 is complete.**

**C2a as built** (2026-11-23). As designed, except where the design was wrong about the
code, or a test found something:

- **Limits.** The design said 5 000 terms is "the longest sum `to_expr` prints"; it isn't:
  `MAX_DEPTH` is 100, so a printed sum holds about 100 terms (`(x + 1)^97` is the biggest
  binomial that prints). So: 5 000 terms is the limit while expanding (checked before each
  multiplication of two sums), plus a **work limit of 20 000 pairs of terms** for the
  whole expansion, and `expand` returns an error when the result is too long to write
  out. The work limit is needed because `meaning` expands every plot it compares: with
  2 000 000, `(x + 1)^1000` took 6 s in a debug build; now every hostile case takes under
  0.1 s. 20 000 is twice what the costliest printable expansion needs.
- **Overflow.** `(x + 1)^130` was the planned test, but its biggest coefficient (about
  9.5·10^37) fits an i128, and 131 terms don't print. The test is `(x + 10^20)^2`, which
  prints `x^2 + 2e20*x + approx(1e40)`: only the overflowed coefficient is marked. An
  exact power past i128 written as one, like `10^200`, is kept as a power atom (C1), so
  `expand((x + 10^200)^2)` is exact: `10^400 + 2*10^200*x + x^2`.
- **Denominators** are left entirely alone, insides included (`1/((x + 1)^2 + 1)`
  stays). Everywhere else expanding reaches inside calls, powers, `diff` and `integrate`.
  A whole-number power past i64 of a sum is refused (too many terms), not left silently
  unexpanded.
- **When a number times one sum stays a product** (decision 5), exactly: c·(group) stays
  when c isn't ±1 and c/m isn't ±1, where m is the group's whole multiplier (the lcm of
  its denominators). So `2*(x + 1)` stays, `(2*x + 1)*1` and `(x + 1/2)^1` are sums.
  Consequences: `(4*x + 4)/2` prints `2*(x + 1)`, and `(2*x + 2)*y/y` simplifies to
  `2*(x + 1) {y ≠ 0}` (both are products). A group's printed number is shared out only
  while it and the multipliers stay below 10^12, so reading the print back never nears
  i128's edge (`1e20*(x + 1/3)` prints as it is).
- **Decision 5 makes the canonical form depend on grouping, in one case** (found by the
  200 000-case runs; **the user accepted it**, 2026-11-23, over backing decision 5 out or
  re-factoring every sum): a sum that cancels back down to a number times one sum.
  `2(x + 1) + (y − y)` is `2*(x + 1)`, but `(2(x + 1) + y) − y` is `2*x + 2`, since the
  group was multiplied out inside the bigger sum. Plots are unaffected (`meaning`
  compares expanded forms); only printed results differ. `canon_ignores_grouping`
  allows exactly this: equal expanded, and one side a product.
- **`meaning` by expanded form** (C2d's item) was done here, since without it `2(x + 1)`
  and `2x + 2` stopped being the same plot. A form too big to expand (or print) is
  compared unexpanded.
- **No parity entry was needed**: no fixture case is a number times one sum.
- **Found, not fixed (C1, before C2):** for an exact number a past i128, `a*a` turns
  approximate (the product rule) while `a^2` stays an exact power atom, so the canonical
  form gives the same value two forms. The 200 000-case runs found it through
  `expand_follows_the_algebra`, which now skips results with numbers past i128.
- **For C2c:** with the ±1 rule, `factor(1 - x)` built through `Canon` prints `-x + 1`
  (−1 times a group distributes); `factor` will need its own result printing for a lone
  negated factor if it should show `-(x - 1)`.

**C2b as built** (2026-11-23). `poly.rs`, as designed, except:

- **The variable is a canonical atom, not a name** (C2 decision 8 came after the design):
  `Poly::of(&canon, &x)` and `to_canon(&x)` take x as a `Canon` that is one atom alone
  (`x`, `pi`, `sin(x)`), and `None` otherwise. `Atom` stays private to `canon.rs`, which
  gets the small bridge (`coefficients_in`, `from_coefficients`); `Poly` itself only knows
  coefficient lists. C2c will need "the one atom that appears" from `Canon`: not built yet.
- **Every way of making a `Poly` keeps the degree at most 1 000**, not only `of`: `new`
  refuses past it and `checked_mul` returns `None` (so the limit is an invariant of the type).
- **Public API:** `Poly::{new, zero, constant, of, to_canon, coeffs, degree, lead, is_zero,
  checked_add, checked_sub, checked_mul, checked_scale, div_rem, derivative, eval,
  primitive, gcd, square_free}`, `Neg`, `Poly::MAX_DEGREE`, and `SquareFree { content,
  parts }` (p = content · s₁ · s₂² ⋯; a multiplicity no root has is the part 1; the last
  part is never 1). Public, not crate-private, so the tests in `tests/` can reach it, as
  `Canon` is.
- **Content** is gcd(numerators)/lcm(denominators), sign of the lead: no numerator is
  multiplied up, so only the lcm can overflow.
- **Tests:** `tests/poly.rs` (examples), eight properties in `properties.rs` (values,
  `div_rem`, primitive parts, gcd with a planted common factor, square-free parts multiply
  back and are square-free and coprime, planted multiplicities are found, round trip
  through `Canon`, wide coefficients give `None` never a wrong answer), clean at 200 000
  cases. Stress: degree-1 000 products, divisions, gcds and a thousand-round Yun, and
  Fibonacci polynomials (Euclid with growing coefficients) until they overflow: 0.6 s in a
  debug build. Six planted bugs (one each in `div_rem`, `derivative`, `primitive`, `gcd`,
  Yun, `to_canon`): every one caught by the examples and by the properties.
- **Found on the way (a C2a test, not the code):** fresh seeds failed
  `expand_keeps_the_value` on `atan(((pi − approx(3.8158))^3)^3)`: expanding inside the
  atan gives terms near 4·10^5 that cancel to −0.03, so floats lose about 9 digits. The
  expansion is right; the test's allowance (`magnitude`) only looked at the top level. It
  now follows lost digits through `atan` (one to one) and `exp` (a factor 1 + δ), the two
  functions `algebraic_expr` uses. Clean at 200 000 cases.

**C2c as built** (2026-11-23). `factor.rs`, `factor(f)` worked out while parsing like
`expand`, and `Poly::factor` → `PolyFactors { content, factors: Vec<(Poly, u32)> }`. As
designed, except:

- **A sign on one factor alone stays a sum** (the user's choice, 2026-11-23, over making
  Canon keep `-(x - 1)`): `factor(1 - x)` shows `-x + 1`, `factor(2 - x^2)` shows
  `-x^2 + 2`. With anything else in the product, the sign goes out front as decision 9
  says: `-(x - 1)*(x + 1)`, `-2*(x - 1)`, `-(x - 1)^2`. Canon is unchanged.
- **Factors print in Canon's order**, not by degree: `(x^2 + 1)*(x - 1)*(x + 1)`,
  `(x^2 - x*y + y^2)*(x + y)`, `sin((x + 1)^2)*(x + 1)`.
- **Only the top is expanded** before factoring (`Canon::expanded_on_top`): what's inside
  an atom is left alone, so `factor(sin(x^2 - 1))` is itself and
  `factor(sin((x + 1)^2)*x + sin((x + 1)^2))` keeps `sin((x + 1)^2)` whole.
- **Over one denominator, term by term:** each term is multiplied by the common
  denominator *before* anything is multiplied out, so 1/(x + 1) meets its own (x + 1)
  and cancels (done the other way, the x + 1 was spread into terms and never met).
  `1/(x + 1) + 1/(x - 1)` is `2*x/((x - 1)*(x + 1))`.
- **Nothing cancels between numerator and denominator:** when a factor is both above and
  below, the two halves print apart (`(x - 1)*(x + 1)/(x + 1)^2`); otherwise one product.
  `show` then simplifies: `x - 1 {x + 1 ≠ 0}`.
- **The rational-root search has a work limit** besides the divisor bound: 100 000 units,
  one per candidate looked at and deg + 1 per candidate evaluated, plus a cheap test first
  (q − p divides p(1), q + p divides p(−1)). A lead and constant with 6 720 divisors each
  at degree 1 000 finish in a fraction of a second.
- **When the square-free parts overflow** (a gcd with p′ multiplies big coefficients),
  the roots are looked for in p itself, each divided out as often as it goes:
  (x − 3)(x² + 10^30) still finds x − 3.
- **A number kept as written (2^1000, approx(1e300)^2) is no variable:** factoring only
  reads a polynomial in real atoms, so `x^2 - 2^1000` stays.
- **Too long to print is an error**, like `expand`: `factor(x^1000 - 1)` gives
  (x − 1)(x + 1) and a 500-term factor.
- **Bridge in canon.rs:** `term_views` (each term as coefficient + (factor, power), a group
  given as the sum inside), `Canon::product`, `Canon::sum`, `is_polynomial_atom`,
  `expanded_on_top`. `Atom` stays private.
- **Tests:** `tests/factor.rs` (examples), seven properties (Poly factors multiply back
  and are primitive and distinct; planted roots found with multiplicity; wide coefficients
  never wrong; the value kept; expand(factor(p)) == expand(p) exactly; idempotent;
  planted linear forms in x and y come back linear), stress (degree 1 000, thousands of
  divisors, i128's edge, the deepest fractions; `everything` now runs expand and factor
  on every hostile shape). Five planted bugs (multiplicity off by one, the p(1) test with
  q + p, homogeneous powers swapped, no clearing of denominators, lowest powers ignoring
  terms without the atom): each caught by the examples and, separately, by the
  properties. The examples caught a real one of these (the last) on the first run.

**Found while building C2c, not fixed (for the user):**

- **Holes Canon cancels are lost by `factor` and `expand`.** Both read their input
  through `Canon::of`, which makes x/x 1 without a guard (C1d's guards come from
  `simplify`, not `Canon::of`). So `y = expand(x^2/x)` or `y = factor(x^2/x)` plots x
  with no hole at 0, though `y = x^2/x` has one; and `factor(factor(f))` cancels the two
  halves that `factor(f)` kept apart. Pre-existing in `expand` (C2a). Fix options: keep
  the input unchanged when guards would appear (as `diff` does), or multiply the lost
  factors back in as `p/p`.
- **C2d's decision 6 would undo `factor` in `show`:** `simplify` keeping the expanded
  form when strictly smaller turns `(x - 1)*(x + 1)` (7 nodes) back into `x^2 - 1`
  (5 nodes), so `show factor(x^2 - 1)` would print `x^2 - 1`. Decide before C2d: e.g.
  `show` prints an explicit `factor`/`expand` as given, or decision 6 only applies when
  no factoring was asked for.
  (Both decided: C2 decisions 11 and 12 below.)

#### C2c′ design: the domain in the tree (written 2026-11-23, for the user's review)

**The idea in one line:** a guard is a condition on the domain of the *whole* expression,
since the domain of f + g, f·g or sin(f) is where every part is defined. So guards never
need to sit deep inside a tree: they can always go to the top. The node is then just
`Simplified` (an expression and its guards, C1d) made into part of the tree, and
**guards live only at the top** of an expression, as `show` already prints them.

```text
expand(x^2/x)              x {x ≠ 0}
factor(x^3/x - x)          x*(x - 1) {x ≠ 0}
expand(x^2/x) + 1          x + 1 {x ≠ 0}                 lifted to the top
sin(expand(x^2/x))         sin(x) {x ≠ 0}
diff(expand(x^2/x))        1 {x ≠ 0}                     a derivative keeps its domain
y = expand(x^2/x)          plots y = x with the hole at 0 (NaN there, like y = x^2/x)
```

**The node:** `Expr::Guarded(Box<Expr>, Vec<Condition>)`, never with an empty list, and
by construction never inside another node except `integrate`'s body (below). A
`Condition` is what a guard prints as, so reading the printed text back gives the same
tree:

- `NonZero(e)`: `{e ≠ 0}` (a cancelled denominator).
- `Compare(chain)`: `{x > 0}`, `{-1 ≤ x ≤ 1}`, `{x ≥ 1}`: what ln, sqrt, asin, acosh,
  atanh and fractional powers need. The same chain M6d's restrictions read (<, <=, >, >=).
- `Defined(e)`: `{tan(x) defined}`, for a piece with no simple comparison.

`simplify`'s `Guard` becomes this `Condition` (one type, not two), and C1d's `Piece`s
are read from it: `{x > 0}` is the piece "ln(x) defined" in canonical form, so `simplify`
of a guarded expression finds the guard still needed and keeps it (`simplify(x {x ≠ 0})`
is `x {x ≠ 0}`: idempotent).

**Where it's made:** `expand` and `factor` (and later anything else worked out while
parsing) run `simplify`'s bookkeeping on their input: whatever piece the input needed and
the result lost becomes a condition on the result. Nothing lost, no node: `expand((x + 1)^2)`
is plain `x^2 + 2*x + 1`, as today.

**Lifting:** building a node with a guarded child moves the child's conditions up:
`(f {g}) + h` is `(f + h) {g}`; `(f {g}) {h}` is `f {g}{h}`, duplicates dropped. Done in
the parser's builder and in every function that builds trees from parts (`diff`,
`substitute`, `Canon::to_expr`), through one helper, `Expr::guarded(e, conditions)`.
The exception is `integrate(f {g}, t, a, b)` when g uses t: then the guard says where
the integrand is defined, and stays inside (the integral of something undefined on a
set of points is the same integral; at compile time it's skipped there, so no change in
value).

**Each layer:**

- **compile:** the value is NaN where any condition fails, the value otherwise (one test
  per condition, as cheap as the comparisons M6d already compiles).
- **diff:** d/dx (f {g}) = f′ {g}, conditions kept as they are (a derivative is defined at
  most where the function is).
- **Canon:** `Canon::of` reads a guarded tree as its value; the conditions are noted as
  pieces (`of_noting`), so `simplify` keeps them as guards. `meaning` compares the value
  *and* the conditions: `y = x` and `y = x {x ≠ 0}` are different plots.
- **printing:** the conditions after the value, in braces, with no space between them
  (`x {x ≠ 0}{y ≠ 0}`), as `Simplified` prints today. Since they're always at the top,
  no parentheses are ever needed.
- **reading `{…}` in a formula:** the user can type it too (`y = x {x ≠ 0}`), the same
  braces as M6d. See question 2: the line's trailing braces are M6d's region today.

**`factor` and `expand` with conditions:** Canon reads `x^3/x - x` as x² − x, losing
x ≠ 0, so `factor` gives `x*(x - 1) {x ≠ 0}`. `factor`'s own fractions keep their holes
already (the two halves, `(x - 1)*(x + 1)/(x + 1)`), so nothing changes there, and
`factor(factor(f))` now keeps the hole the first call kept apart, as a condition.

**Tests first:** the oracle (same value, and NaN at exactly the same places as the input,
for random partial expressions at hole points: `hole_point()` already exists); printing
round-trips with guards; lifting never changes a value; `simplify` idempotent on guarded
trees; diff of a guarded tree keeps its guards; stress: a guard on each of 100 nested
levels lifts in linear time.

**Questions for the user** (in a menu):

1. Lifting: guards always at the top (recommended; one place, printed once), or kept
   where they arose (`sin(x {x ≠ 0}) + 1`)?
2. A drawing line's trailing braces: M6d made `{…}` at the end of a drawing line a
   *region* (outline, ∫/∫∫ note). A guard at the end (`y = x {x ≠ 0}`) is a condition
   too. Unify them (recommended): one condition language; inequalities still make a
   region with outline and ∫, while `≠` and `defined` only make holes (no outline,
   nothing to integrate differently). Or keep them apart: guards only inside formulas,
   regions only on drawing lines, with `≠` refused in a region.
3. Can the user type guards (`y = x {x ≠ 0}`)? Recommended yes, so printed results
   read back as themselves (`printing_round_trips` is an invariant today). Otherwise the
   node is produced and printed but never read.

**Answers** (2026-11-24, in a menu; the user took the recommendation on each):
(1) guards always at the top; (2) one condition language: a drawing line's trailing
braces and a formula's guards are the same thing, inequalities still make an M6d region
(outline, ∫), `≠` and `defined` only make holes; (3) guards can be typed, so every
printed result reads back as itself.

**Plan:** C2c′a `Condition` (from `Guard`) and the node, printing, reading, lifting;
C2c′b compile, diff, Canon, simplify, meaning; C2c′c `expand` and `factor` return it;
then C2d.

**C2c′ as built** (2026-11-24). As designed, except:

- **Lifting is one pass, `lift_guards`, at the end of parsing**, not in every tree
  builder: simpler to picture, and every layer handles a condition anywhere anyway
  (compile, Canon, diff), so a tree mid-way through parsing needs no care. A parsed tree
  has conditions only at the top (or on an integral's body when they use its variable).
- **`Expr::Guarded(Box<Expr>, Vec<Condition>)`** with `Condition::{NonZero, Compare {
  sides, ops }, Defined}` and `Rel::{Less, LessEq, Greater, GreaterEq}`, in expr.rs.
  `simplify`'s `Guard` is gone: `Simplified.guards` are `Condition`s, and
  `Simplified::to_expr()` is the result as one guarded tree. Defined pieces with a simple
  comparison become one (`ln(x)` defined is `{x > 0}`), so printed guards read back.
- **Reading:** braces after any whole expression (top, parentheses, arguments, bars);
  `≠`/`!=`, `<`, `<=`/`≤`, `>`, `>=`/`≥` and the word `defined` are tokens; `{a ≠ b}` is
  `{a - b ≠ 0}`. At most 32 conditions on one expression, 8 comparisons in one chain.
  Duplicates are dropped (`x {x ≠ 0}{x ≠ 0}` is `x {x ≠ 0}`).
- **Canon** reads a guarded node as its value, its conditions noted as pieces (a new
  `Piece::Holds` for comparison chains), so `simplify` gives them back as guards and
  `meaning` tells `y = x` from `y = x {x ≠ 0}` (and matches it with `y = x^2/x`).
- **`diff` now returns the simplified derivative with its guards** (`diff(x^2/x)` is
  `1 {x ≠ 0}`) instead of the unsimplified tree whenever something cancelled: the tree
  carries the hole now. No parity fixture was affected.
- **Pieces are compared in lowest terms** (`normalized` in simplify.rs): a nonzero piece
  split into its irreducible factors (`factor::factors_of`), others multiplied out.
  Without it, `expand` and `factor` added guards that always hold (`{(x + 1)^2 ≥ 0}`) or
  repeat a kept hole in other words. **Visible:** guards print in lowest terms:
  `simplify((x^2 - 1)/(x^2 - 1))` is `1 {x - 1 ≠ 0}{x + 1 ≠ 0}`, not `{x^2 - 1 ≠ 0}`.
  A condition with no variables that fails is dropped when the result has no value
  anywhere already (`1/0` needs no `{0 ≠ 0}`). A defined piece with a simple comparison
  is that comparison (ln(u) defined is the piece u > 0), so it meets the same condition
  written in braces (found by fresh seeds: `expand` wasn't idempotent, giving the same
  guards in another order); one already said by a nonzero piece is dropped first.
- **Drawing lines (decision 2 of the C2c′ answers):** M6d's restriction reading accepts
  `≤`/`≥`, and a group with `≠`, `!=` or `defined` is a *hole* (`Restriction::holes`),
  read by the formula parser: m is +∞ where one fails, but `has_region()` is false for
  holes alone, so no outline and no ∫ note (render's frame.rs and integral.rs ask
  `has_region`; clipping still asks `is_empty`). `split_restrictions` now takes only the
  trailing braces outside parentheses (`y = sin(x {x ≠ 0})` is a formula). **On a formula
  row or a definition, trailing braces are the formula's own conditions** (they were an
  error): `f(x) = x^2/x {x > 1}` defines f on x > 1, and a plot of f has no value below.
- **Tests:** `tests/guards.rs` (examples), the general `expr()` generator now makes
  guarded trees too (so printing, Canon and meaning properties cover them), plus
  `lifting_keeps_the_value` (nested conditions, values and printing),
  `expand_and_factor_keep_holes` (at hole points, judged by every part being finite, as
  `simplify_keeps_holes` is: ln(0) is −∞ in floats, so −1/ln(x) comes out 0 there) and
  `factoring_a_fraction_adds_no_conditions` (conditions ⊆ simplify's guards);
  `tests/restrict.rs` and `document/tests/regions.rs` for the braces on lines. Six planted
  bugs (compile ignoring checks, lifting dropping conditions, expand/factor dropping the
  domain, pieces compared as written, diff dropping conditions): all caught by the
  examples; the properties caught each after `factoring_a_fraction_adds_no_conditions`
  was added for the fourth. Clean at 200 000 cases. Fresh seeds at 200 000 found three test problems, none a wrong answer: a value read back after lifting differs by a signed zero (`0/(-1)` folds to an exact 0: C1, dropped from that property, `printing_round_trips` covers printing); `expand_keeps_the_value`'s allowance now follows lost digits through powers (`(((pi - 3)^3)^3)^0.5`); and the fraction property allows the conditions `expand` finds (factor expands, simplify doesn't yet).
- **Stack:** the parser's new `expression()` frame (one per nesting level) pushed the
  deepest `sin(sin(…))` past the 1 MB stress stack. Fixed by moving the condition reading,
  `build_call`, writing out defined functions and the too-deep error out of the recursive
  frames. **Found, not fixed:** parsing the deepest `sin(…)` needs about 900 KB in a debug
  build (measured; it did before C2c′ too), and `meaning` of it about the same, though
  `MAX_DEPTH`'s comment promised 1.5× to spare on 1 MB. About 9 KB per level, across the
  parser's eight small functions per nesting level. A parser restructure (fewer frames
  per level) would restore the margin; for the user to decide.

**Decisions** (2026-11-23; the user took the recommendation on each):

1. **`factor` works over the rationals only.** `factor(x^2 - 2)` stays `x^2 - 2`, as in
   Mathematica, SymPy and Maple, so `factor` has one clear meaning (no step invents
   numbers that weren't there). Roots like √2 come from C4's `solve`. (The original C2
   item planned the quadratic formula; dropped.)
2. **`simplify` cancels common polynomial factors**, keeping the hole as a guard:
   `(x^2 - 1)/(x - 1)` is `x + 1 {x ≠ 1}`. Track C decision 1 carried one step further.
3. **`meaning` compares expanded forms:** `(x + 1)^2` and `x^2 + 2x + 1` are the same plot
   ("already plotted", `remove`). C1e left this for C2.
4. **Partial fractions are `apart`** (Mathematica's and SymPy's name), over `partfrac`.

More decisions, the same day (made in a menu; the user took every recommendation):

5. **A number times one sum, as the whole expression, stays a product:** `2*(x + 1)` is no
   longer rewritten to `2*x + 2`, so `factor` can show its content. Inside a bigger sum
   it is still distributed (`x + 1 − (x + 1)` still cancels). Derivatives print factored
   where this applies (`diff((x + 1)^2)` is `2*(x + 1)`): one parity entry.
6. **`simplify` tries the expanded form and keeps it only when it is strictly smaller**
   (fewer nodes): `x*(y + 1) - x*y` → `x`, `(x + 1)^2 - x^2` → `2*x + 1`, while
   `(x + 1)^2` stays itself. Expanding is bounded by C2a's term limit; past it, the
   unexpanded form is kept. The user asked, and it holds: **typed lines never change**;
   this only reaches printed results (`show`, derivative text, D), guards, and which
   lines are the same plot. Goes in C2d.
7. **`expand` splits fractions into terms**, as Mathematica's `Expand`: a denominator is a
   factor like any other, so `expand((x + 1)^2/x)` is `x + 2 + 1/x` and
   `expand((x + 1)/(x + 2))` is `x/(x + 2) + 1/(x + 2)`. No special case.
8. **`factor` works in any single atom**, not only a variable: the polynomial is read in
   the one atom that appears, so `factor(sin(x)^2 - 1)` is `(sin(x) - 1)*(sin(x) + 1)`.
   Steps 2–4 of C2c say "one atom" for "one variable"; the homogeneous trick (step 5)
   likewise works in two atoms.
9. **Signs go out front:** every factor starts with a positive term, so
   `factor(1 - x^2)` is `-(x - 1)*(x + 1)` (Mathematica's choice, and how `Canon`
   already makes a group's lead positive).
10. **An expanded coefficient past i128 turns approximate**, C1's rule, on the user's
    condition that it is **explicitly marked**: every such coefficient prints as
    `approx(…)`, so an inexact result can never pass for exact. A test pins it
    (`expand((x + 1)^130)` prints `approx(` on exactly the overflowed coefficients and
    reads back as the same form).
**C2d as built** (2026-11-24). `simplify.rs`, as designed, except:

- **Cancelling is per term, per atom, by the gcd** (`cancelled`): in each term the
  factors above and below the bar that are polynomials in the same one atom are multiplied
  out, and `Poly::gcd` divides both. Only the common part goes; the rest keeps its written
  form: `(x^3 - x)/(x^2 - 2*x + 1)` is `(x^2 + x)/(x - 1)`, not factored. Works in any
  atom (`(sin(y)^2 - 1)/(sin(y) - 1)` is `sin(y) + 1 {sin(y) - 1 ≠ 0}`) and term by term
  in a sum. Not inside calls or powers (only the top-level terms), and the homogeneous
  two-variable case (in the design) isn't built: x² − y² over x − y stays.
- **Guards came for free:** the cancelled factor's nonzero piece is missing from the
  result, so C2c′'s `lost` reports it (`(x^2 - 1)/(x - 1)` is `x + 1 {x - 1 ≠ 0}`). When a
  guard is too long to print (x^500 − 1's 498-degree factor), the input stays as it is
  rather than lose its hole.
- **The smaller form** (decision 6) compares `size` of the canonical form printed and of
  its full expansion; ties keep the canonical form (`x*(x + 1)` stays).
- **`show` (decision 12):** `simplify_keeping_form` skips decision 6, used when the whole
  line is one `factor(…)` or `expand(…)` call (`asks_for_a_form` in actions.rs).
  `factor(x^2 - 1) + 1` is simplified as usual (`x^2`).
- **No parity entry was needed**, and no screenshot changed (hessdet's D reads as before).
- **Found, not fixed: `Poly::gcd` overflows early.** Euclid's coefficients grow even made
  primitive each step: two degree 7 and 8 polynomials with fractions like 1219/18 already
  pass i128, so nothing cancels there (by C2b's design: `None`, never a wrong answer). A
  modular gcd (work mod primes, rebuild by the Chinese remainder theorem) would fix it;
  for the user to decide. The planted-factor property skips cases whose gcd overflows.
- **Tests:** examples in `tests/simplify.rs` and `document/tests/actions.rs`
  (`show_keeps_the_form_asked_for`), properties `a_planted_common_factor_cancels` (the
  factor multiplied into both, else Canon cancels it alone), `the_smaller_form_is_never_bigger`,
  `simplify_keeps_the_value_of_fractions`; stress `cancelling_is_bounded`. Three planted
  bugs (nothing cancels, the bottom not divided, ties expanded): all caught by the
  examples, the first two by the planted-factor property. Clean at 200 000 cases.


**C2e as built** (2026-11-24). `apart.rs` and `linear.rs`, as designed, except:

- **Canon prints in textbook order** (the user's choice, 2026-11-24, asked when `apart`'s
  first results came out `-1/(2*(x + 1)) + 1/(2*(x - 1))`): terms with no denominator
  first, as before; then terms with one, by the denominator's atoms in order, a lower
  power of the same one first; a shared denominator by the numerator. So
  `apart(1/(x^2*(x + 1)))` is `-1/x + 1/x^2 + 1/(x + 1)`. `Product::cmp` decides "has a
  denominator" first and then walks the atoms **once** (a first version walked twice,
  once per part, which doubles at every level of nesting: the deepest stress trees timed
  out). No other test, parity fixture or screenshot changed.
- **`apart(f)` / `apart(f, x)`** is worked out while parsing like `factor`; any other
  variable is refused ("would be a parameter"); `show apart(…)` keeps its form (decision
  12 extended). What Canon cancelled reading the input stays a condition (C2c′):
  `apart(x/(x*(x - 1)))` is `1/(x - 1) {x ≠ 0}`. Reading the fraction reuses factor's
  `over_one_denominator`.
- **The solver** is Gauss–Jordan over `Rational` (`solve_linear`, at most `MAX_UNKNOWNS`
  = 64 unknowns): `None` when singular or on overflow, never a wrong answer.
- **Found, not fixed: the system overflows early.** 15 distinct linear factors already
  pass i128 in the elimination (q/(x − k) has coefficients near 15!), so `apart` says
  "the numbers got too big", though the design's limit is degree 30. Repeated factors
  ((x + 1)^30) are fine. The cover-up rule (A = r(a)/q′(a) for a simple root a) would
  avoid it for distinct roots; the design chose one method for every case, so it's for
  the user to decide (with `Poly::gcd`'s early overflow, C2d: both are i128 limits).
- **Tests:** `tests/apart.rs`, `tests/linear.rs`, `show_keeps_the_form_asked_for`;
  properties `partial_fractions_add_back_up` (planted denominators: each part times q
  written as its factors, multiplied out, adds back to p exactly; strict: no error
  allowed) and `linear_systems_give_back_a_planted_solution` (any solution solves; a
  diagonally dominant system, also with its rows reversed so swaps are needed, must give
  the planted one); stress `partial_fractions_are_bounded`. Four planted bugs (no row
  swaps, a quadratic's numerator swapped, powers off by one, no elimination above the
  pivot): all caught by the examples and the properties (the first only after the
  reversed rows and the strict property were added). Clean at 200 000 cases.

After C2c (2026-11-23, in a menu; the user took the recommendation on each):

11. **The domain travels in the tree** (the hole question from "C2c as built"). The user
    asked first why we can't simplify and keep the hole in the domain, and how other CASes
    handle it: Mathematica, SymPy and Maple simplify *generically* (x/x is 1, holes
    dropped silently); Mathematica's `ConditionalExpression` and SymPy's `Piecewise` carry
    conditions only out of solvers and integrals; proof assistants (Lean, Isabelle)
    demand x ≠ 0 before cancelling. Chosen: a **new `Expr` node, an expression where
    guards hold**, printed Desmos-style (`expand(x^2/x)` is `x {x ≠ 0}`), compiled to NaN
    where a guard fails so plots keep holes, carried by `diff` and `simplify`. Applies to
    `expand`, `factor` and anything else worked out while parsing. Stricter than the
    mainstream CASes on purpose. Needs a design (step C2c′ below) before C2d.
12. **`show` prints `factor(…)` and `expand(…)` as asked:** when the line shown is one of
    them, decision 6 (keep the expanded form when smaller) is skipped, so
    `show factor(x^2 - 1)` stays `(x - 1)*(x + 1)`. Guards are still found. Elsewhere
    decision 6 applies as decided (`show x*(y + 1) - x*y` is `x`). Goes in C2d.

The hard parts real CASes spend years on (one "simplest form", general integration, general
solving) are out of scope. Reading, when wanted: *Structure and Interpretation of Computer
Programs* §2.3.2 (a symbolic differentiator about mathcore's size); Joel Cohen, *Computer
Algebra and Symbolic Computation* (building one from scratch); the `egg` paper on e-graphs
(rewriting without getting stuck on rule order).

## Unifying ideas (to build on; recorded 2026-11-21)

Each is the same kind of move as "a type is a shape (n, m)": find the one thing several
features secretly are, and build that once. None is scheduled on its own; each says which
step it belongs to, to be weighed when that step is designed.

- **U1. The Jacobian is the one derivative** (for R3, with Step 9's matrices). For a map
  ℝⁿ → ℝᵐ, J is the m×n matrix of partials, and its size *is* the shape. Most of
  multivariable calculus is J plus a little linear algebra: ∇f is J of a one-output map
  (transposed); the tangent line or plane is f(p) + J(p)(x − p) (what `linearize` does);
  the directional derivative is J·u; divergence is J's trace; curl comes from J − Jᵀ; the
  Hessian is J of ∇f, so `hessdet` is det(J(∇f)). Five operations become one, plus matrix
  arithmetic.
- **U2. Dual numbers: exact derivatives for free** (for Step 8's generic evaluator). Evaluate
  with a + bε, where ε² = 0: f(x + ε) = f(x) + f′(x)ε, so one evaluation gives the value and
  the exact derivative, with no symbolic `diff` and no growing expressions. The same
  `Scalar` trait as Step 8's complex numbers, implemented by f64, `Complex` and `Dual`.
  Gradient fields and Jacobians get faster, and can't fail where `diff` does (`min`, `max`).
- **U3. Implicit equations are contours** (for R1/R3, and Step 7). `x^2 + y^2 = 1` is the
  level-0 contour of x² + y² − 1, so implicit curves come from the marching squares that
  exist. In 3D, an implicit surface (x² + y² + z² = 1) is the same one dimension up
  (marching cubes): an isosurface of a (3, 1) map.
- **U4. A graph is a parametric surface** (for R3, and rendering). z = f(x, y) is the map
  (x, y) → (x, y, f(x, y)), so graphs (2, 1) and parametric surfaces (2, 3) can share one
  surface renderer, and curves (1, 1) and (1, 3) one curve renderer.
- **U5. Evaluating at a point is composition** (for R2/R3). A point is a map with no inputs,
  (0, n), so f(P) is f after P. One operation, composition (with its shapes checked:
  n outputs into n inputs), covers evaluation, substitution and chains like f(g(t)).
- **U6. An ODE is a vector field** (for Step 5). y′ = F(x, y) is the field (1, F(x, y)), shape
  (2, 2), so a slope field is "plot a vector field as arrows" (M4, normed), and a system
  x′ = F(x) is a vector field whose solution curves are its flow.
- **U7. Interval arithmetic: honest bounds** (for Step 7's `solve`, U3's implicit plots, and
  curve breaking). Evaluate f over an interval to get guaranteed bounds on its values there:
  "can this cell contain a zero?" (reliable implicit plots and root finding), "is there an
  asymptote here?" (curve breaking that a sampled midpoint can't fool).

## Step 5: ODE systems (Python roadmap Step 5)

Planned in the Python ROADMAP.md (Step 5): general ODE systems in mathcore, simulations as
scene objects, Lorenz as a preset, slope fields and phase portraits. See U6: a slope field is
a vector field plotted as arrows (M4).

## Step 6: Special functions

Each follows "New one-argument math function" in CLAUDE.md (a `Func` variant, then
`derivative_of` and `apply`), or a `Func2` for two arguments. mathcore has no dependencies,
so each is written here (Lanczos for gamma, a rational approximation for erf), with
accuracy checked against known values.

- [x] **6a. `gamma`, `lgamma`, `digamma`, and `polygamma(n, x)`.** Γ′ = Γ·ψ, so digamma
      comes with it.
      - **`mathcore::special`**: plain `f64` functions. Γ by Lanczos (g = 7, 9 terms),
        lgamma = ln|Γ| (finite where Γ overflows), ψ and ψ⁽ⁿ⁾ by stepping x up then an
        asymptotic series (B₂ … B₂₀). Below x = ½ each uses a reflection formula, with
        sin(πx) and tan(πx) taken of x reduced first (exact; π·x lost 1e-10 near the poles
        at x ≈ −7000, found by the recurrence property). The derivatives of cot(πx) that
        polygamma's reflection needs come from a polynomial recurrence. No loop runs more
        than 20 + n steps. Poles are NaN, so curves break there.
      - **`polygamma` is a `Func2`** so `diff` never runs out: ψ′ = ψ⁽¹⁾, ψ⁽ⁿ⁾′ = ψ⁽ⁿ⁺¹⁾,
        so `diff` of gamma works to any order. n must be a whole number from 0 to 50
        (`MAX_POLYGAMMA_ORDER`), else NaN, and `diff` refuses an n that depends on the
        variable. It counts as 300 nodes toward plot cost (its measured worst case), so
        a plot of it inside integrals is refused instead of hanging.
      - Accuracy: about 1e-13 relative (Γ to 1e-12 near x ≈ 170, where it overflows).
      - Tests: `mathcore/tests/special.rs` (15): known values (factorials, √π, ζ(3), π²/6,
        lgamma(10⁶)), poles and edges, derivatives through `diff`, and properties
        (recurrences for Γ, ψ, ψ⁽ⁿ⁾ down to x = −10 000; lgamma = ln|Γ|; each is the
        derivative of the last), 20 000 cases each. Finite-difference derivative cases,
        a mesh test (y = gamma(x) breaks at every pole), stress cases.
- [x] **6b. `x!`** as a postfix operator meaning `gamma(x + 1)`.
      - **A `Func::Factorial` variant**, not rewritten to `gamma(x + 1)` while parsing, so
        `show` prints what was typed (`show diff(x!, x)` → `x!*digamma(x + 1)`) and the
        compiler and `diff` treat it like any function. `factorial(x)` reads the same.
      - **Binds tighter than anything:** `2^3!` is 2^(3!), `-3!` is −(3!), `2x!` is 2·x!,
        `3!x` is 3!·x (a `!` can end an implicit product). The printer adds parentheses
        around anything but a single term: `(x + 1)!`, `(-3)!`.
      - **`x!!` is refused** (it usually means the double factorial); `(x!)!` works and
        prints that way. Each `!` counts toward `MAX_DEPTH`.
      - **Whole numbers are exact:** Γ(n) for whole n from 1 to 171 is the product
        (n − 1)! instead of Lanczos, so `5!` is 120, not 120.00000000000018.
      - Tests in `mathcore/tests/special.rs` (precedence, printing as typed, `!!`, the
        derivative, nesting and the depth limit); the printing round-trip property now
        builds factorials too (20 000 cases); finite-difference and stress cases.
- [ ] **6c. `erf`, `erfc`** (erf′ = 2/√π·e^(−x²)). **`beta(a, b)`** as a `Func2`.
- [ ] **6d. `besselj(n, x)`** (vibrating drums in the ODE course), if a course asks for it.
- [x] **6e. The rest of the trig family** (added 2026-11-21): `asec acsc acot`,
      `sech csch coth`, `asech acsch acoth`. `acot` uses the (0, π) convention (Stewart's):
      continuous, `acot(0) = π/2`, rather than `atan(1/x)`, which jumps at 0. Derivatives use
      |u| where the sign matters (asec, acsc, acsch). Tests: `mathcore/tests/trig.rs`
      (known values, domains and poles, longest-name matching, properties: each inverse
      undoes its function, tanh² + sech² = 1, coth² − csch² = 1), and a finite-difference
      case for every derivative on both sides of 0.

## Step 7: Analysis tools

- [ ] **7a. `sum(f, n, a, b)` and `product(f, n, a, b)`** for the Analysis course (partial
      sums, convergence). `Expr` variants with a bound variable, like `Integrate`: whole-number
      bounds, a fixed maximum term count (a cost like `integrate`'s), `diff` goes inside
      the sum. Plotting `y = sum(x^n/n!, n, 0, 10)` beside `e^x` shows convergence.
- [ ] **7b. `taylor(f, x, a, n)`**: the degree-n Taylor polynomial of f about a, worked
      out with `diff` while parsing (like a definition, so the compiler never sees it). Plot
      it beside f; a slider on n shows the approximation improving.
- [ ] **7c. `solve`**: roots of f(x) = 0 in a range (sign changes, then bisection and
      Newton), and intersections of two curves. A command that prints the roots; later,
      dots on the plot. See U7: interval arithmetic makes "no root in here" a guarantee.
- [ ] **7d. `piecewise(cond, a, b)`** and comparisons (`x < 0`), for analysis
      counterexamples (|x|-like corners, jump discontinuities). Curves already break at
      jumps; `diff` works piece by piece.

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

## Step 9: Vectors and matrices

For linear algebra (DESIGN.md: vectors, matrices as transformations of the grid,
eigenvectors). Values that aren't numbers touch the parser, the compiler and plots, so this
starts with its own design write-up, like Step 8. It includes Revision R's stage R3 (typed
results: vector fields, vectors and points as values, plotted by their type).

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
  `polygamma`, `factorial`, `tangent` (and the reserved `at`, `point`, `hide`, `unhide`, `gradient`, `normed`), and the trig family's `asec acsc acot sech csch coth asech
  acsch acoth`. A file defining `gamma = 2` no longer opens cleanly, and `acot(x)` with a
  constant `a` defined is now arccot, where Python read it as `a*cot(x)` (as `asin` already
  worked in both).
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
- **Simplifying goes through the canonical form, with guards** (Track C, C1d,
  2026-11-23): derivatives and `show` collect like terms and print in a fixed order
  (`2*x*cos(x^2) - cos(x)`, not `cos(x^2)*(2*x) - cos(x)`; `12*x^2`, not `4*(3*x^2)`),
  and what cancels is kept as guards (`show x/x` is `1 {x ≠ 0}`, where Python printed
  `x/x`). Mathcore parity: 23 `KNOWN_DIFFERENCES` entries, each checked equal to
  Python's answer on a grid of points (`known_differences_mean_the_same`).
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
