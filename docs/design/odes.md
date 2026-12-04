# Step 5: ODE systems

Status: built (5a–5e5) · Front: S (5e's GPU side: G, `gpu-compute.md`) · Touches: mathcore (ode.rs, numeric/ode.rs, numeric/wgsl.rs, numeric/random.rs), document (reading, styles), render (curves, arrows, slopes), app (Lorenz panel, GPU flows)
Dates: discussed and decided 2026-11-25; 5e (particles on the GPU) decided 2026-11-25
Checked by: `mathcore/tests/ode.rs` (5a), `flow.rs` (5e1); `app/tests/wgsl.rs` (5e1) and `flows.rs` (5e2); `render/tests/flow.rs` (5e3, 5e5), `meshes.rs`; `app/tests/screens.rs` (ODE solutions, slope fields, arrows, particles, run with `--ignored`).

Differential equations written as text, stepped by pure functions in mathcore, and drawn as
solution curves, slope fields and arrows; later, thousands of particles. From the Python
roadmap's Step 5 (planned there, never built), revised by O3 (`values.md`, decision 5:
an ODE is a vector field, and its solutions are a way to draw it, not values) and by the
editor (E1: a line is a value, indented lines under it draw it).

## Where it starts

There's no ODE code. `lorenz` is an editor line (`lorenz rho 20`) with an Interactive panel
of its parameters, but nothing draws it (the viewport says it returns with Step 5). The
pieces to build on: compiled expressions (`compile`, inputs by name), parametric curves
(polylines in 2D and 3D), M4's gradient arrows, M3's draggable points, the editor's
indented style lines (`tangent at …`, `hessdet`).

## Decisions (2026-11-25, the user's, in a menu and their own words)

1. **Prime notation, one line per system.** `x' = y, y' = -x` is a line: the system, a
   vector field (ℝ² → ℝ², O3). Indented lines under it draw it:

   ```text
   x' = y, y' = -x
       arrows
       from (1, 0) for t from 0 to 10
       from (0, 2)

   y' = x - y
       slopes
       from (0, 1)
   ```

   Course notation. When Step 9 brings named vector fields (`F(x, y) = (y, -x)`), they are
   drawn the same ways, and the prime line stays as a shortcut (O3 decision 13's rule).
   Weighed: fields first (`flow F from P`), which would wait for Step 9's tuples.
2. **The first version draws** solution curves from a point, slope fields and arrows, and
   second-order equations (y'' = … made into a system). **Thousands of particles at once,
   eventually** (the user's words): the design leaves room (the stepper steps many states
   at once; time lives in the app, not the document), built after the rest.
3. **RK4, with Euler on request.** Fixed-step classical RK4 by default; `method euler` (or
   `rk2`) on a drawing line uses that method instead, to see a method's error beside RK4,
   as ODE courses teach. Weighed: adaptive RK45 (SciPy's `solve_ivp`, MATLAB's `ode45`),
   RK4 only.
4. **Lorenz stays a demo with its own panel** (revised by decision 9: it becomes a preset). In the user's words: "it's more of a
   demonstration, so give it its own panel. It is to show other people how it isn't
   Desmos." So the `lorenz` line and its panel stay (Python's "Lorenz becomes a preset"
   is dropped). What changes: it's drawn, by the particle flow, with its equations stepped
   by the same mathcore code as every typed system (one home for the stepping), not
   hardcoded in shaders as Python had it.
5. **`phase` is a word on each line** (2026-11-25, the user's, in a menu, building 5d):
   `from (0, 2, 0) phase`, `arrows phase`, `slopes phase` draw that line in a second-order
   equation's (y, y′) plane; each line says where it draws and no line changes another.
   Weighed: one `phase` line switching its whole block (the first time an indented line
   would change others), a ready-made portrait (`phase` alone: arrows and a spread of
   solutions, curves not chosen), and not building it (`y' = v, v' = -y` is already a
   phase plane).
6. **Particles step on the GPU** (2026-11-25, the user's, in a menu, designing 5e).
   Measured first: `step_all` on the Lorenz system, 5 RK4 steps (one frame), took 75 ms
   for 10,000 particles and 930 ms for 100,000 in a debug build (390 ms in release),
   against 16 ms for a frame at 60 fps. So mathcore writes the system's rates as WGSL
   text (pure, from the `Expr`), and a compute shader steps them, 100,000+ like Python.
   This revises decision 4's "one home for the stepping": the Euler/RK2/RK4 formulas now
   have a second home, in WGSL, kept in step with `numeric/ode.rs` by tests that compare
   the two. Weighed: a batched CPU evaluator (~10× faster, one home, ~10–20k particles in
   debug), and plain `step_all` with ~1–2k particles.
7. **Any system flows, not only Lorenz.** An indented `particles` line under a 2- or
   3-variable system (or one equation, or second order in `phase`) seeds particles and lets
   them move with time. The Lorenz panel is one such flow, with its own settings
   (decision 4 holds: its line and panel stay). Weighed: Lorenz only, for now.
8. **How particles look is up to each line, with three options** (the user: "I want these
   as options for plotting, all of them"): plain dots by default, `speed` colors them by
   speed, `trails` draws each one's last positions fading behind it. They combine.

9. **Lorenz becomes a preset** (2026-11-25, the user's, after 5e2 was built; revises
   decision 4). In their words: "I want to mark lorenz as a preset script. It doesn't act
   as one command its a few." Chosen in a menu:
   - **What it writes:** ordinary lines, constants with sliders, the system, and its
     particles, then the settings that show it:

     ```text
     sigma = 10
     rho = 28
     b = 8/3                    (b: `beta` is a built-in function)
     x' = sigma*(y - x), y' = x*(rho - z) - y, z' = x*y - b*z
         particles 100000
     then: view 3d, range x -30 30, range y -30 30, range z 0 60
     ```

     The Interactive panel's ordinary sliders are its controls; its own panel goes.
     Weighed: the numbers written into the system, no sliders.
   - **It replaces the special line:** `LorenzAttractor`, the `lorenz` line kind, its panel
     and `add lorenz` go; typing `lorenz` (or `preset lorenz`) runs the preset. An old
     file's `lorenz rho 20` line opens as the preset's lines with ρ = 20. Weighed: keeping
     both.
   - **Order:** 5e3 (the `particles` line) first, then the preset (5e5), since it writes a
     `particles` line. 5e2's GPU flow carries over: a preset's flow is a typed system's.
   - **The box:** before the preset was chosen, the user asked for the box to fit Lorenz by
     itself; that was built and taken out again, since the preset's `range` commands now
     do it, once, when it runs. The range still never changes by itself afterwards.
   Python's roadmap had "Lorenz becomes a preset"; decision 4 had dropped it.

## The design (to refine when building)

**Reading a system** (mathcore, top level `ode.rs`, like `equation.rs`): `x' = f, y' = g[,
z' = h]`, split at top-level commas, each `name' = rhs`. The names are the state, in the
order written; at most 3 (they're drawn on the axes). Definitions inline as everywhere.
The right sides may use the state, the independent variable and constants.

- **A system** (two or three equations) is in t: x' = f(t, x, y, …).
- **One equation in y** is in x, as in a course's y' = f(x, y): its solutions are graphs
  y(x) in the xy plane, and its field is the slope field (U6: the field (1, f)).
- **Higher order** (decision 2): `y'' = -y - 0.5*y'` is the system (y, y′) with y′′ = …;
  `y'` on a right side is the state variable for y′. Solutions are graphs y(x), the
  initial condition `from (x0, y0, y0')`; the phase plane (y, y′) is a drawing style.

`OdeSystem { state: Vec<String>, independent: String, rates: Vec<Expr>, compiled }`: the
first shaped value in the code (n outputs), narrow, until R3/Step 9 generalize it.

**Stepping** (`numeric/ode.rs`, pure): `Method { Euler, Rk2, Rk4 }`; `step(system, method,
t, states, dt)` steps **many states at once** (decision 2's particles); `trajectory(system,
method, start, t0, t1, steps)` gives the points, bounded by `MAX_STEPS` and stopping where
a value stops being finite (a blow-up like y' = y² ends the curve there).

**Drawing styles** (indented lines; a system line alone draws its default):

| line | draws | default for |
|---|---|---|
| `from (x0, y0[, z0])` `[for t from a to b]` `[method euler\|rk2\|rk4]` `[steps n]` | the solution through that point at t = 0 (both directions when a < 0), a curve in 2D or 3D | — |
| `arrows [normed]` | the field as arrows on a grid of the view (M4's) | a 2-variable system |
| `slopes` | short segments of slope f(x, y) on a grid | one equation y' = f(x, y) |
| `… phase` (5d, decision 5) | for y'' = …: a `from`, `arrows` or `slopes` line drawn in the (y, y′) plane | — |

For one equation, `from (x0, y0)` draws the solution across the view's x range, both ways
from x0. Starting points are draggable later (M3's dots).

**Lorenz** (decision 4): the `lorenz` line and its panel stay; the panel's parameters feed
the Lorenz system, drawn as particles moving in the 3D box. Time is the one thing that
changes by itself, so it lives in the app (the viewport holds each flow's particle states
and steps them per frame); the document stays a value. The stepping is on the GPU
(decision 6); "CPU first, measure" was done while designing 5e and settled that.

## 5e, particles (decided 2026-11-25; the rest of this section to refine when building)

**The line** (decisions 7 and 8), under a system like `from`:

```text
x' = y, y' = -x - 0.3*y
    particles 20000 speed trails
    arrows

lorenz rho 20 speed
```

`particles [n] [speed] [trails [k]] [method …] [step h] [seed s]`, the options in any order
and case, each once (as `field_words` reads them). n is 10,000 unless given; `trails` keeps
k = 16 positions unless given; `step h` is the time each frame moves (0.01); `method` is
RK4 unless given. For a second-order equation, `particles … phase` flows in the (y, y′)
plane; without `phase` it's refused (a graph y(x) doesn't flow). The `lorenz` line takes
`speed` and `trails` the same way, and its panel gets two checkboxes for them.

**mathcore** (pure, text only, no GPU types):
- `numeric/wgsl.rs`: `wgsl_rates(&Rates) -> Result<String>`, a WGSL function computing
  the rates from (t, state) in f32. A function WGSL doesn't have (gamma, erf, besselJ, …)
  is refused with a message naming it (no GPU flow for that system; its curves and fields
  still draw). A guard (`Expr::Guarded`) becomes a `select` giving NaN, as `compile` does.
- `numeric/random.rs`: a seeded generator (SplitMix64) and normal samples (Box–Muller),
  the one home for randomness: the seed is passed in, as the determinism rule says.
  `seed_points(seed, n, kind)` gives the starting cloud: Lorenz's is Python's (normal,
  σ = 8, about the origin); a typed system's is uniform over the box it's drawn in.
- `OdeSystem::flow_shader()` puts these together for the app.

**app** (the only GPU code, `viewport/gpu.rs` and a new `viewport/flows.rs` for the CPU
side of it): one flow per `particles` line and per `lorenz` line, keyed by its `ObjectId`.
The WGSL template (Euler, RK2 as Heun's, RK4) is a `.wgsl` file in the app, with the
generated rates pasted in; the pipeline is rebuilt when the rates' text changes. Each
frame runs the compute pass `steps` times, then draws points (and, with `trails`, a ring
buffer of k positions per particle, drawn as fading line strips).
- **Live or restart** (Python's split): a change to the system's numbers that keeps its
  shape (Lorenz's σ, ρ, β, dt, steps; a typed system's constants) rebuilds the rates and
  keeps the particles where they are, so dragging ρ morphs the attractor. A change to the
  count, the seed, the state variables or the view's box (for a typed system's seeding)
  restarts from the seed.
- **Lost particles**: one whose state stops being finite, or leaves 4× its box, is
  reseeded (from the same generator, the next draw), so the count holds.
- **Play, pause, restart**: buttons in the Interactive panel per flow; time doesn't go in
  the file.
- **Bounds**: n ≤ `MAX_PARTICLES` (1,000,000), k ≤ 64, n × k ≤ 16M positions, and per frame
  n × steps × stages × the rates' cost ≤ a GPU budget (measured in 5e4). Refused when read,
  with a message.

**Precision**: the GPU steps in f32 (WGSL has no f64 on every adapter), so a flow drifts
from a `from` curve of the same start after long times; chaos (Lorenz) shows it soonest.
That's fine for a picture of the flow; `from` curves stay f64 on the CPU.

**Tests:**
- mathcore: the WGSL text for small systems (a fixed expected text); each refused
  function; the seeded generator's first values for a seed (fixed); the normal samples'
  mean and spread; every WGSL text the generator writes passes `naga`'s validator, a
  property test over random expressions (naga is a dev-dependency of the app, where it
  comes with wgpu, so this test lives in the app's tests: mathcore stays dependency-free).
  The user approved the dependency on 2026-11-25: `naga = "30.0.2"` (`wgsl-in`) in the
  app's dev-dependencies, the version wgpu already locks, so no second copy is built.
- app, GPU (ignored like the screenshots): the oscillator's particles, 1000 RK4 steps on
  the GPU against `step_all` (f32 tolerance); Lorenz's first steps likewise; Euler's and
  RK2's too (the second home checked against the first, decision 6).
- document: reading the `particles` line, its options and refusals, `PIECES`.
- screenshots: Lorenz at ρ = 28 (the two lobes), a damped spiral's particles with
  `speed`, the same with `trails`; at 1× and 1.5×.
- Performance: frame time with 100,000 Lorenz particles in a debug build (the user's), and
  with 1,000,000; recorded here.

## Sub-steps

- [x] **5a. Systems and stepping** (mathcore). **Done 2026-11-25**; see "5a as built" below. reading prime notation (systems, one
      equation, higher order), `OdeSystem`, Euler/RK2/RK4 on many states, `trajectory`.
      Tests: y' = −y against e^(−t), RK4 error ~dt⁴ (halving dt divides it by ~16, Euler
      by ~2), the harmonic oscillator's energy over 10 periods, Lorenz's first step by hand.
- [x] **5b. Solution curves**. **Done 2026-11-25**; see "5b as built" below. the editor
      reads system lines and `from` lines; curves in 2D and 3D; `method`, `step`, `for t
      from a to b`.
- [x] **5c. Slope fields and arrows.** **Done 2026-11-25**; see "5c as built" below.
- [x] **5d. Second-order equations** and the `phase` style. **Done 2026-11-25**; see "5d as built" below.
- [ ] **5e. Particles and Lorenz** (decisions 6–8; "5e, particles" above), in four parts:
  - [x] **5e1.** mathcore: `wgsl_rates`, the seeded generator and `seed_points`. **Done
        2026-11-25**; see "5e1 as built" below.
  - [x] **5e2.** **Done 2026-11-25**; see "5e2 as built" below. The `lorenz` line drawn: the GPU flow, live and restart, play/pause/restart
        in its panel (the viewport's "isn't drawn yet" message goes).
  - [x] **5e3.** **Done 2026-11-25**; see "5e3 as built" below. The `particles` line under any system, with `speed` and `trails` (and on
        `lorenz`); the row's "+" menu offers `particles`.
  - [x] **5e4.** **Done 2026-11-26**; see "5e4 as built" below. Performance at 100,000 and 1,000,000 in debug; the per-frame budget set
        from it.
  - [x] **5e5.** **Done 2026-11-25**; see "5e5 as built" below. The Lorenz preset (decision 9): `lorenz` writes sliders, the system and a
        `particles` line, and fits the box; `LorenzAttractor` and its panel go; old files'
        `lorenz …` lines open as the preset's.
- Later: draggable starting points; exact solutions of linear equations with constant
  coefficients (Track C: the characteristic polynomial's roots, by C4's `solve`).

## 5a as built (2026-11-25)

mathcore only; nothing draws yet. `ode.rs` (top level): `is_ode`, `parse_ode_with`,
`OdeSystem` (`state()`, `independent()`, `rates()`, `trajectory`, `step_all`),
`MAX_STATE = 3`. `numeric/ode.rs`: `Method` (`euler`, `rk2`, `rk4`, by name in any case),
`Rates` (the compiled right sides, inputs (t, s₁, …, sₙ)), `step_all` (many states laid out
one after another, scratch space allocated once per call), `trajectory`, `MAX_STEPS =
100,000`, and a work limit (steps × stages × cost ≤ `MAX_COST`).

**Differs from the design / found:**

- **`y'` is a variable to the tokenizer**: a single-letter variable at the end of a run of
  letters takes the primes after it (`xy'` is x·y′). Printing gives `y'` back. `pi'` and
  `sin'(x)` are errors, as before. Desmos's `f'(x)` (a derivative) is not taken up.
- **RK2 is Heun's method** ("improved Euler", the average of the slopes at both ends), the
  one ODE courses teach under that name; the midpoint method is the other common RK2.
- **Rules settled while reading:** one equation must be in y (in x); two or three are a
  system in t, where t can't be a state; a state variable can't be a defined name; any
  other variable on a right side is an error naming what the system uses. Each equation
  of order k gives k state variables, at most 3 in all, so `x'' = -x, y'' = -y` (4) is
  refused for now.
- **A blow-up ends the curve a few steps past it**: y′ = y² from y(0) = 1 has no sharp
  numerical edge at x = 1, so the curve stops where the numbers overflow (x < 1.05 at
  dt = 0.001). Breaking curves at asymptotes properly is U7's (interval bounds).
- `beta` is a built-in function (F 6c), so a Lorenz system typed by hand names β
  something else (`b = 8/3`); the Lorenz panel keeps its own parameter names.

**Tests:** `tests/ode.rs` (reading; refusals; Lorenz's first Euler step by hand; e^(−x)
forwards and backwards; each method's order by halving dt, 2, 4 and 16 within 15%; the
oscillator's energy over ten periods, and y″ = −y to π; many states step like one; a
blow-up ends), `parser.rs` (`primes_make_a_variable`), stress
(`stepping_odes_is_bounded`: deepest right sides, `MAX_STEPS`, a blow-up). Planted bug:
an RK4 weight of 1 for k₃ fails four tests. Full tier: 956 workspace tests, 72 properties
at 20,000 cases.

## 5b as built (2026-11-25)

A system is a formula row in the editor (`reading.rs`: `is_ode` before `is_definition`,
since `x' = y` has a name left of an `=`); the row is checked by reading the system and
draws nothing itself. Each indented `from …` line under it is a `PlotKind::Solution`
(document `plot.rs`, `Source::Solution`), holding mathcore's `Solution`
(`parse_solution_with`: the point, the range, the method, the step). render's
`solution_mesh` joins the points step to step.

**Differs from the design / found:**

- **`step h`, not `steps n`**: the h of "Euler with h = 0.1", as courses write it, and it
  stays the same however the view moves. Each stretch takes ⌈length/h⌉ equal steps, so it
  ends exactly at its end. Default h = 0.01.
- **A system runs from t = a to b** (0 to 10 unless given), starting at the point at
  t = a; b < a goes backwards. The design's "both directions when a < 0" is dropped: the
  point is the state at the range's start, as an initial value problem says.
- **One equation runs both ways from x0 across the view's x range** (or `for x from a to
  b`), at most `VIEW_STEPS` = 20,000 steps each way, so zoomed far out it stops 200 units
  from its start at h = 0.01. Its range variable is x (`for t …` there is an error
  naming x).
- **Where it's drawn**: in 3D always; in xy for one equation or a 2-variable system; never
  in xz or yz (a 3-variable solution isn't flat).
- **A system row alone draws nothing yet**: the design's defaults (arrows, slopes) come
  with 5c.
- **Cost**: `Plot::solution` refuses a solution whose steps × the method's stages × the
  rates' cost passes `MAX_PLOT_COST`; a range of its own past `MAX_STEPS` is refused when
  read.
- **Shared helpers**: parametric.rs's `range_texts` became `range_texts_in(rest, var,
  whose)` and its bound reader `number_in(text, defs, what)`, used by `from` lines for
  their ranges, points and steps; `split_tuple` reads the point. No copies.
- **The command bar refuses a system** and says it goes in the editor, with a `from`
  line under it. `solution` is a reserved name (a kind name).
- **Labels**: every solution is labelled with its system's text (the row it draws), so two
  solutions of one system share a label, and the label sits at the curve's end, which can
  be off screen. Fine for now; revisit with draggable starting points.

**Tests:** mathcore `tests/ode.rs` (`a_system_starts_at_its_point`,
`one_equation_crosses_the_view`, `what_a_from_line_refuses`), document `reading.rs` (a
system drawn by its `from` lines; what systems and `from` lines refuse; definitions),
`actions.rs` (the command bar points at the editor), the script round trip's `PIECES`,
render `meshes.rs` (the oscillator on the unit circle, in 3D and xy only; one equation
spanning the view), and the screenshot `ode_solutions_from_their_points` (RK4's circle,
Euler's outward spiral, y′ = x − y from (0, 3) with its minimum at (ln 4, ln 4) as the
exact y = x − 1 + 4e^(−x) has it; a helix in 3D, absent in xz). Full tier: 965 workspace
tests, 72 properties at 20,000 cases.

## 5c as built (2026-11-25)

`arrows [normed]` and `slopes` are indented lines under a system, like `from`. mathcore's
`plane_field(&system)` gives a `PlaneField`, the field F(x, y) on the xy plane: (1, f) for
one equation y′ = f(x, y), (f, g) for a 2-variable system. Only systems whose field is one
picture in the plane have one, so every `PlaneField` can be drawn. document has two kinds,
`PlotKind::Arrows { normed }` and `PlotKind::Slopes`, on one `Source::Field`. render's
`field_mesh` draws them on a `FIELD_SAMPLES`² (20²) grid of cell centers.

**Differs from the design / found:**

- **A system row alone still draws nothing**, so the design's "default for" column is
  dropped. The editor's decision 5 (a bare formula row draws nothing; its indented lines
  draw it) holds for systems as for every formula, and the row's "+" menu offers what
  fits: `from`, `arrows`, `slopes` for a system in the plane, only `from` otherwise.
  `from` is tried as `from (0, 1)`, then `from (0, 1, 0)` (y(0) = 1, y′(0) = 0 for second
  order).
- **Arrows and slopes both work for both kinds of system**: F is (1, f) for one equation,
  so its arrows point rightward along the slopes; a system's slopes are its direction
  field (directions without heads or lengths).
- **What has no field in the plane is refused**, with a message saying why: 3 variables;
  second order (y″'s field over (y, y′) also depends on x; the phase plane is 5d); a
  system that uses t (its field changes with time, so arrows at one t would mislead).
  One equation may use x, which is a coordinate there.
- **Where it's drawn**: in the xy view, and at z = 0 in 3D, where the solutions lie (not
  on the box's floor like a gradient's arrows: a field and its solutions belong together).
- **Slopes are one length in grid spaces**: each segment is `SLOPE_LENGTH` (0.7)
  grid spaces long measured in grid cells, so a steep segment isn't shorter when x's range
  is wider than y's; its direction is F's exactly. Where F is zero (an equilibrium) or not
  finite, nothing is drawn there.
- **Arrow drawing has one home**: `arrows(tails, vectors, normed, spacing, place)` and
  `cell_centers(n, ranges)` in render's `meshes/fields.rs`, used by the gradient (M4) and by ODE
  fields. The gradient's picture is unchanged.
- **The hover readout** shows the field at the cursor in xy: `y' = -1` for one equation,
  `(x', y') = (3, -2)` for a system, once per system however many fields it draws.
- **Not yet**: a field can't be restricted (`slopes {x > 0}` says so); fields aren't
  labelled at an end in 2D, like a gradient's arrows. `arrows` and `slopes` are reserved
  names (kind names).

**Tests:** mathcore `tests/ode.rs` (a system's field is its rates; one equation's is
(1, f); what has no field in the plane; cost), document `reading.rs` (each line; each
refusal, a restriction among them), `subplots.rs` (the "+" menu per kind of system, and
the `from` it adds), the script round trip's `PIECES`, render `meshes.rs` (a rotation's
arrows perpendicular and counterclockwise; slopes centered, of slope x − y, one length in
grid spaces; z = 0 in 3D, none in xz, none where f is undefined), `readout.rs`, render
stress (every ODE line at every hostile range; a too-slow field refused), and the
screenshot `slope_fields_and_arrows` (y′ = x − y's slopes with the solutions from (0, 3)
and (0, −1), the latter the straight line y = x − 1; a damped oscillator's arrows and its
clockwise spiral, in xy and 3D). Full tier: 977 workspace tests, 72 properties at 20,000
cases.

## 5d as built (2026-11-25)

Second-order equations were already read (5a) and drawn as graphs y(x) by `from (x0, y0,
y0')` (5b). 5d adds the phase plane, by decision 5: the word `phase` at the end of a line.

```text
y'' = -sin(y)
    slopes phase              the field (y′, y″) over (y, y′)
    from (0, 2, 0) phase      the solution as (y, y′): a closed swing
    from (0, 1, 0)            the same kind of line without phase: the graph y(x)
```

mathcore: `Solution` has a `phase` flag (`is_phase()`), read as one more option word
beside `method` and `step`; its points are (y, y′, 0). `plane_field(&system, phase)` gives
a `PlaneField` whose private `FieldOf` says which field it is (slopes (1, f), a system's
(f, g), or a phase plane's (y′, y″)). document: `Style::Arrows { normed, phase }` and
`Style::Slopes { phase }` (`field_words` reads the options in any order and case, each
once); the plot kinds are unchanged, since the field carries the phase. The row's "+" menu
tries `arrows`, then `arrows phase` (and the same for slopes), so a second-order row offers
them too.

**Differs from the design / found:**

- **A phase solution's range isn't the view's.** One equation's `from` runs across the
  view's x range, but in a phase plane the screen's x axis is y, so x runs from x0 to
  x0 + 10 unless `for x from a to b` is given (both ways from x0 then, as for a graph).
- **A phase field needs an equation that doesn't use x** (y″ = f(y, y′)): otherwise the
  field changes along the solution, the same rule as a system that uses t. Its solutions
  still draw with `from … phase`.
- **`phase` is refused on anything but second order** (one first-order equation, a
  system, third order), with a message saying what it's for; a second-order `arrows`
  without `phase` says to write `arrows phase`.
- **The axes keep their names.** In a phase plane the view's x axis shows y and its y axis
  shows y′, but the axes are still labelled x and y; the readout says `(y', y'') = (1,
  -2.5)`. A graph y(x) and a phase curve can share one view (they're different pictures on
  the same axes): each line says which it is. Naming the axes by what's drawn would need
  the view to know, which is R3's (typed results).
- **`phase` isn't a reserved name**: the lines that take it read it as a word, never as
  part of an expression, and it has no command-bar form (`normed` is reserved for the
  command bar's `gradient … normed`). So `phase = 2` can be defined and used.

**Tests:** mathcore `tests/ode.rs` (a phase solution is the circle of radius 2 for y″ = −y;
its own range; refusals; the phase field (y′, y″) for the damped oscillator and the
pendulum; a field that uses x; second-order `arrows` points at `phase`), document
`reading.rs` (each line, options in any order and case, labels; each refusal),
`subplots.rs` (a second-order row offers `arrows phase`), the script round trip's
`PIECES`, render `meshes.rs` (the circle in (y, y′); the phase field turning clockwise),
`readout.rs` (`(y', y'')`), render stress (phase lines at every hostile range), and the
screenshot `a_pendulums_phase_plane` (a closed swing to y = ±2 with y′ = ±1.68; one over
the top from (−π, 2.2) with y′ peaking at 2.97, as energy says; and a graph y(x) beside
them). Full tier: 984 workspace tests, 72 properties at 20,000 cases.

## 5e1 as built (2026-11-25)

mathcore only; nothing draws yet. `numeric/wgsl.rs`: `wgsl_rates(&Rates)`, reached as
`OdeSystem::wgsl_rates()`, and `MAX_WGSL_NODES` (10,000). `numeric/random.rs`: `Random`
(SplitMix64: `next_u64`, `uniform` in [0, 1), `normal` by Box–Muller). `ode.rs` (top):
`Cloud` (`Normal { dimension, sigma }`, `Uniform(ranges)`), `seed_points(seed, count,
&cloud)`, `MAX_PARTICLES` (1,000,000).

```text
y' = x - y                      fn rates(t: f32, s: vec3<f32>) -> vec3<f32> {
                                    let v0 = t - s.x;
                                    return vec3<f32>(v0, 0.0f, 0.0f);
                                }
```

**Differs from the design / found:**

- **One interface for every system**: `fn rates(t: f32, s: vec3<f32>) -> vec3<f32>`, t the
  independent variable (x for one equation), the state padded with zeros, so the app's
  stepping template is one text for 1, 2 or 3 variables. The design's `flow_shader()` is
  `wgsl_rates()`: the seeds are uploaded from the CPU, not part of the shader.
- **It writes the compiled tree**, not the `Expr`: `compile.rs`'s `Node` became
  `pub(crate)` (and `Compiled::root`, `Rates::compiled`), so `diff`s are worked out and
  definitions inlined once, by the same code the evaluator uses. One `let` per node; no
  common subexpressions are shared yet (`sin(s.x)` can appear twice), which can come if
  5e4 finds the GPU slow.
- **Where WGSL differs from f64, helpers make it agree**: log, sqrt, asin, acos, acosh,
  atanh and cbrt answer NaN (or ±∞) outside their domain, as `apply` does, where WGSL
  leaves them undefined; min and max answer NaN for a NaN; a guard is a `select` giving
  NaN. NaN and infinity are tested on the bits (`rc_isnan`, `rc_finite`), since a GPU
  compiler may assume floats are never NaN and fold an `x != x` away.
- **Powers**: a whole exponent from −4 to 4 multiplies (`y^2` is `s.x * s.x`), exact and
  defined below 0; any other goes through `rc_pow`, which handles a negative base (NaN
  for a fractional exponent, the sign for an odd whole one), since WGSL's `pow` is
  undefined there.
- **Literals**: f32, written as Rust prints them shortest (`0.25f`, `3.1415927f`); a
  constant beyond f32's range is `rc_inf()`, since naga refuses `1e41f`. NaN and ∞ come
  from helpers that read a `var`, so no backend sees a NaN constant expression (naga itself
  accepts one, tested; others may not).
- **Refused** with a message naming the function ("particles can't use gamma: the GPU
  doesn't have it (curves, arrows and slopes can)"): gamma, lgamma, digamma, factorial,
  erf, erfc, polygamma, beta, besselJ, and an integral that stays one.
- **How long a text can be**: the longest rate there is comes from definitions written
  out (MAX_SIZE, 20,000 nodes): `g(u) = sin(u)·cos(u) + tan(u)·exp(u)` six deep is 9,555
  lets, under `MAX_WGSL_NODES`; two such rates are refused as too long. naga accepts the
  9,555-let text.
- **`seed_points` lives at the top** (`ode.rs`), beside `MAX_STATE`, which bounds its
  dimension; the generator it draws from is `numeric/random.rs`, the one home for random
  numbers (there was none: only a test's LCG in `tests/poly.rs`).
- **The naga check covers every function, not random expressions**: the design's property
  test over random trees would need proptest in the app; instead every `Func` and `Func2`
  is written and validated (the refused ones listed exactly), with systems of 1–3
  variables, second order, t, every power case, every guard, ±∞ constants and the longest
  rate. A planted text (`1e41f`, an unknown function) shows the check can fail.
- **Open for 5e2: reseeding a lost particle.** "From the same generator, the next draw"
  needs random numbers on the GPU (a second home for them) or reading the particles back.
  The plan: each particle goes back to its own starting point, kept in a second buffer:
  deterministic, no randomness on the GPU.

**Tests:** mathcore `tests/flow.rs` (the rotation's text exactly; slots t then s.x–s.z
and padding; literals and ∞; powers; each domain helper; guards; each refusal; the
longest rate fits and two don't; SplitMix64's published first outputs for seed 0;
uniform and normal samples' mean and spread; a seed's cloud repeats and another seed's
differs, Lorenz's spread is 8; a uniform cloud fills its box; each refusal of a cloud),
stress (`writing_wgsl_is_bounded`: the deepest rates on the 1 MB stack, the longest rate,
the largest cloud). App `tests/wgsl.rs` (naga validates every function, the systems and
cases above, the longest rate; refuses planted bad text). naga 30.0.2 in the app's
dev-dependencies (approved 2026-11-25). Full tier: 1002 workspace tests, 72 properties at
20,000 cases.

## 5e2 as built (2026-11-25)

The `lorenz` line is drawn: its particles (100,000 by default) stepped by RK4 on the GPU,
`steps` steps of `dt` a frame (5 of 0.001), drawn as squares of 1.5 points in the line's
color. Its system is `LorenzAttractor::system_text()` (`x' = 10*(y - x), …`), read by
`parse_ode_with` and written as WGSL like any typed system (decision 4: one home for the
rates). The GPU side is front G's G2 (`gpu-compute.md`).

```text
render/flow.rs        document → Flow { system, method, dt, steps, color, seeds } (pure)
app viewport/flows.rs which flows run; restart, new rates, play/pause (the CPU side)
app viewport/gpu.rs   GpuFlow: states, starts, the compute pipeline; render steps, draws
app viewport/flow.wgsl the stepping template: Euler, RK2, RK4, the box
```

**The box (the user's, 2026-11-25, in their words):** "particles are cut off, there is a
note to the user to change the dimensions of the box. the range doesn't change
automatically. particles are only simulated inside of the box (this might be changed
later)." Weighed in a menu: Lorenz scaled into the box (recommended), true coordinates not
cut off, `add lorenz` setting the range. So:

- **Particles sit at their true (x, y, z)**, cut off at the box like every plot.
- **Only particles inside the box are stepped.** One that leaves it, or stops being finite,
  goes back to its own starting point (5e1's open question, settled: kept in a second
  buffer; no random numbers on the GPU), and moves again next frame.
- **They start inside the box**: `Cloud` now carries its box (`Normal { sigma, within }`,
  `Uniform(within)`). A normal point outside it is drawn again, up to 32 times, then
  placed uniformly in it, so a box far from the origin still fills. The box is part of a
  flow's seeds: a new `range` starts it again.
- **A note** under the 3D view while the box cuts the attractor off: "The box cuts the
  Lorenz attractor off: particles that leave it start again. To see it all: range x -30
  30, range y -30 30, range z 0 60". `lorenz_reach` estimates the reach from ρ (x and y
  within ±(|ρ| + 2), z from 0 to 2|ρ| + 4, rounded up to tens); a test checks it holds the
  solutions at ρ = 10, 28, 50 and 100. The range never changes by itself.

**Differs from the design / found:**

- **What restarts a flow** (decision 6's design, as Python split it): σ, ρ, β change the
  system's text, so new rates are compiled and the particles stay where they are
  (dragging ρ morphs the cloud); dt and steps only change the frame's parameters; the
  count, the seed, the box and the panel's Restart start it again at time 0. A hidden line
  drops its flow (and its GPU buffers); showing it again starts it again. In a 2D view
  flows wait: not stepped, not drawn, kept.
- **One compute pass a frame**, each particle looping `steps` times inside it (not a pass
  per step), stopping early when it starts again.
- **Play/Pause and Restart** are buttons under the Lorenz settings. They change no line and
  add no undo step: time isn't in the document (decision 4).
- **Bounds:** `num_points` from 0 to `MAX_PARTICLES` (1,000,000; it was u32::MAX), `steps`
  from 0 to `MAX_FLOW_STEPS` (1000, provisional until G3 measures). The message says the
  range: "num_points must be a whole number from 0 to 1000000, not 1000001" (it was "≥ 0",
  and printed the value to 6 digits, so 1000001 showed as 1e+06).
- **A running flow repaints every frame**, so the test harness's `run()` never settles
  while one plays. GPU tests pause it (`toggle_lorenz` in screens.rs) before typing a
  command or taking a shot, and step frames with `Harness::step` while it plays; the tour
  test, which has a `lorenz` line, pauses it too.
- **Superseded later the same day:** the `lorenz` line and its panel become a preset
  (decision 9, 5e5); the GPU flow stays.
- **Not yet:** how fast it is (5e4/G3: 100,000 and 1,000,000 particles in a debug build,
  and compiling new rates on each tick of a ρ drag); `speed` and `trails` (5e3).
- **Seen in the screenshots** (not this step's): the 3D box's tick labels at 60 read
  `6e+01`; front U.

**Tests:** render `tests/flow.rs` (the `lorenz` line is a flow, RK4, the line's color, the
cloud in the box; hidden isn't; what restarts and what doesn't; the reach holds the
solutions; the note), document (`system_text` read by mathcore, its first Euler step by
hand; the bounds and their messages), mathcore `tests/flow.rs` (a normal cloud stays in
its box; a far box fills), app GPU `tests/flows.rs` (each method on the GPU against
`step_all`, 1000 oscillators within 1e-4; t on a right side; one equation, padded; Lorenz
for 500 RK4 steps within 1e-3; a particle leaving the box, and one blowing up, start
again; a planted RK4 weight fails two of them), `tests/wgsl.rs` (the template with rates
and the viewport's shaders pass naga), `tests/ui.rs` (Play/Pause and Restart change no
line), and the screenshot `lorenz_particles_on_the_gpu` (the attractor in a box that holds
it; particles in both halves of the view; the default box filled by particles starting
again, the note, the range unchanged). Full tier: 1010 workspace tests, 72 properties at
20,000 cases; the 24 screenshot tests and 3 GPU flow tests pass.

## 5e3 as built (2026-11-25)

`particles [n] [speed] [trails [k]] [method euler|rk2|rk4] [step h] [seed s] [phase]` is an
indented line under a system, like `from`, `arrows` and `slopes`; the row's "+" menu
offers it (`particles`, then `particles phase`).

```text
x' = y, y' = -x - 0.3*y
    particles 3000 speed trails       spirals in, dim where slow, with fading trails
x' = y, y' = z, z' = -x - 0.5*y - z
    particles 5000 trails 24          in the 3D box
```

```text
mathcore ode.rs       ParticleFlow, particle_flow(&system, phase): what a particle is, and
                      its WGSL, written when the line is read
document plot.rs      ParticleOptions (read, words), Particles, PlotKind::Particles
render flow.rs        Space (the 3D box, or a 2D view's sampling window); Flow carries
                      the WGSL, its box (within), speed and trails
app flow.wgsl         a particle's speed in its w; the trail ring
app shaders.wgsl      speed's colors; vs_trail/fs_trail, a quad per trail segment
```

**Differs from the design / found:**

- **What a particle is** (mathcore's `FlowOf`): a system's state, 2 or 3 numbers, stepped
  in t; one equation y′ = f(x, y) as (x, y) moving by (1, f), so each particle has its own
  x (`wgsl_slope_rates`, the rates' slots named `s.x`, `s.y` instead of `t`, `s.x`); a
  second-order equation's (y, y′) with `phase`. Unlike `arrows` and `slopes`, **a system
  that uses t flows**: every particle shares the time, so its picture at each moment is
  right. Refused: second order without `phase` ("particles phase"), a phase plane that
  uses x, order 3, and rates the GPU can't run.
- **The WGSL is written when the line is read**, so "particles can't use gamma" is an
  error on the line, and a system that uses definitions (`a = 2`) works: the flow carries
  the document's WGSL. 5e2's viewport read the Lorenz text again without definitions;
  that's gone.
- **`step h` is the time a frame moves**, one step of that size per frame (0.01 unless
  given). There's no steps-per-frame word.
- **Where they run**: a 3-variable flow in 3D only; a flow in the plane in the xy view and
  at z = 0 in 3D (where its solutions lie); never in xz or yz. In 3D the box is the 3D box
  (z kept within (−1, 1) for one in the plane); in the xy view it's the window contours
  are sampled over (`SampleWindow`: wider than the view, kept while panning stays inside
  it), so a small pan doesn't start the flow again; a bigger one does, since the box is
  part of the seeds. Particles start uniformly in the box.
- **`speed`**: the compute pass writes each particle's speed |rates| in its w (one more
  evaluation per frame, only with `speed`); the particle is drawn from dim (35% of its
  color) to bright (toward white), on a log scale around a typical speed, the box's
  diagonal over 10 per unit of time.
- **`trails`**: a ring of k positions per particle (16 unless given; 2 to 64); the frame's
  slot is the frame count modulo k, kept by the viewport. A particle that starts again
  fills its whole ring with its start, so no segment jumps across the box. Drawn as thin
  quads (half the line width), fading to the background with age, before the particles.
- **Bounds**: n ≤ 1,000,000; n × k ≤ 4,000,000 positions (64 MB; the design's 16,000,000
  would pass wgpu's 128 MB default for one storage buffer).
- **What restarts a flow** now includes a new trail length (the ring is a buffer of that
  size). New rates keep the particles, as in 5e2.
- **`particles` is a reserved name** (a kind name); `speed`, `trails` and `phase` are
  words of the line only.
- **The `lorenz` line doesn't take `speed` and `trails`**: it becomes a preset (decision
  9, 5e5) whose `particles` line will.

**Tests:** mathcore `tests/flow.rs` (a system flows by its own rates, t included; one
equation's WGSL moves x itself; the phase plane; what a flow refuses), document
`reading.rs` (each option, defaults, the label; each refusal: too many, a trail too short
or long, too many trail positions, a word twice, step 0, an unknown method, a restriction,
second order without phase, gamma, under a non-ODE), `subplots.rs` (the "+" menu offers
particles, also for a system with t or three variables; `particles phase` for second
order), the script round trip's `PIECES`, render `tests/flow.rs` (a particles line is a
flow with the document's WGSL, a = 2 inlined; its box in 3D and in the xy view; where each
kind runs; hidden isn't run), app GPU `tests/flows.rs` (`speed_and_trails`: w is the speed
on circles of radius 3 and 0.5; the ring fills in order; starting again collapses it),
`tests/wgsl.rs` (the new template and shaders pass naga), and the screenshot
`particles_under_any_system` (plain particles in xy in the line's color; with speed and
trails, a different picture; a 3-variable flow in 3D). Full tier: 1018 workspace tests, 72
properties at 20,000 cases; 25 screenshot tests, 4 GPU flow tests.

## 5e5 as built (2026-11-25)

Lorenz is a preset (decision 9): `lorenz` (or `preset lorenz`, or `add lorenz`) in the
command bar writes ordinary lines and settings, in one undo step:

```text
sigma = 10                                                 sliders 0..30
rho = 28                                                           0..100
b = 2.667                                                          0..10
x' = sigma*(y - x), y' = x*(rho - z) - y, z' = x*y - b*z
    particles 100000 step 0.005
then: view 3d, range x -30 30, range y -30 30, range z 0 60
```

`document/src/presets.rs`: `Preset` (`lorenz`), `LorenzSettings` (its numbers, `lines`,
`reach`, `from_old_line`), `LORENZ_SYSTEM`. Actions `add_preset` and `remove_preset`. Gone:
`LorenzAttractor`, `Simulation`, `MAX_FLOW_STEPS`, the `lorenz` line kind
(`Item::Simulation`), `Document::lorenz`, `set lorenz …`, the Lorenz settings panel, the
Lorenz flow and its note (render), and 5e2's `steps per frame` (a preset's particles take
one step a frame, like every `particles` line).

**Differs from the design / found:**

- **`b = 2.667`, not `8/3`**: only a constant set to a plain number has a slider (`8/3`
  is an expression), and a slider drag rewrites the value as a decimal anyway. Numbers are
  written as plain decimals (`step 0.005`, not `5e-3`): lines a person reads.
- **Its controls**: the Interactive panel's sliders for σ, ρ and b, and a new **Particles**
  section: Play/Pause and Restart for every `particles` line (5e2's buttons were the Lorenz
  panel's; now any flow has them). Dragging ρ changes the rates and keeps the particles.
- **Where its particles start**: uniformly in the box, like any `particles` line, not
  Python's normal cloud (`Cloud::Normal` stays in mathcore, unused by the app for now).
- **Already there**: the preset is found by its system row's text; running it again says
  "The Lorenz attractor is already running." If `sigma`, `rho` or `b` is defined (and the
  preset isn't there), it refuses and names them. `remove lorenz` removes the row with its
  indented lines and the three constants, and leaves the view.
- **Messages match Python's**: "Added the Lorenz attractor.", "already running",
  "Removed …", "No Lorenz attractor in the scene." So the parity test needed no new
  `KNOWN_DIFFERENCES`.
- **In the editor a `lorenz` line is an error** saying to type it in the command bar: the
  editor applies each keystroke (`set_line_text` in a gesture), so expanding it as typed
  would fire halfway through `lorenz rho 20`. Expanding on Enter could come later.
- **Old files**: a `lorenz rho 20 …` line opens as the preset's lines with its settings
  (σ, ρ, β → b, dt × steps → step, num_points, seed); the view stays the file's.
- **The box**: the preset fits it once (`LorenzSettings::reach`); nothing changes it
  afterwards. A box set smaller later cuts the attractor off, with no note now (5e2's note
  was the `lorenz` line's).
- **Found on the way**: a find-and-replace of `b = 8/3` across the crates also changed an
  unrelated mathcore test (`definitions_inline`, Lorenz typed by hand); restored.

**Tests:** document `tests/actions.rs` (the preset's lines, sliders, particles, 3D view and
box; once, out again, other lines kept; refuses a defined name; its system steps as by
hand), `commands.rs` (`lorenz`, `preset lorenz`, `add lorenz` in any case; `set lorenz`
and `preset waves` say what to do), `parse.rs` (the commands and their printing),
`reading.rs` (a `lorenz` line points to the command bar), `script.rs` (an old `lorenz`
line opens as the preset with its settings; `add lorenz` round trips), `lines.rs`, the
parity test unchanged; render `tests/flow.rs` (the preset's particles are a flow; a ρ
slider keeps the seeds; the reach holds solutions at ρ = 10 to 100); app `tests/ui.rs`
(sliders for σ, ρ, b; one undo; the particle buttons change no line), and the screenshot
`the_lorenz_preset_on_the_gpu` (the box fitted, two lobes). Full tier: 1016 workspace
tests, 72 properties at 20,000 cases; 25 screenshot tests, 4 GPU flow tests.

**After 5e5, the same day: no particle sits still.** The user saw some of the Lorenz
preset's particles not moving. They were particles whose start the flow leaves within one
frame (near the floor, the ceiling and the walls, where it's fast): back at their own start
each time (5e2's rule), they left again every frame and were drawn there, frozen. Measured
on the CPU with the preset's numbers and 100,000 starts uniform in the box: 2,716 (2.7%)
at `step 0.005`, 7.2% at `step 0.05`. Fixed (the user's pick of two): a particle that
leaves starts again at **another particle's start**, a different one each frame
(flow.wgsl's `other_start`: index i + 1 + shift mod (n − 1), the shift `frame × 7919`), so
a bad start holds a particle for one frame at most. Deterministic, no randomness on the
GPU. Weighed: handing out only starts that survive their first frame (a CPU pass per
restart, stale after a slider drag). Tests: `a_start_the_flow_leaves_at_once_doesnt_hold
_a_particle_still` and the updated `a_particle_leaving_the_box_starts_again` (both fail with
the old rule, tried).

## 5e4 as built (2026-11-26)

Measured, in a debug build (the user's), by `crates/app/tests/perf.rs` (ignored; prints
tables; `--nocapture`). On the laptop's NVIDIA RTX 5070 (what the app gets: eframe asks
for high performance) and its Intel integrated GPU (`WGPU_POWER_PREF=low`).

| what (ms) | RTX 5070 | Intel |
|---|---|---|
| step Lorenz, RK4, 100,000 particles, 1 step | 0.23 | 0.74 |
| step 1,000,000, 5 steps | 0.41 | 1.52 |
| step 1,000,000, 50 steps | 0.66 | 4.0 |
| draw 100,000 (1350 × 1160 px, 4× MSAA) | 0.65 | 3.3 |
| draw 1,000,000 | 2.0 | 20.6 |
| step + draw 100,000 with speed and trails of 16 | 4.1 | 42 |
| step + draw 1,000,000 with speed and trails of 4 | 7.5 | 63 |
| a new shader, Lorenz (a slider tick) | 8.1 | 7.4 |
| a new shader, the longest rates (9,556 lets) | 4,900 | 5,600 |
| a whole app frame (CPU side, 1280 × 800) | 3.5 | |
| `seed_points`, 1,000,000 uniform (CPU, each restart) | 241 | |

Rates of growing length (g nested 1–6 deep): **stepping hardly cares** (9,556 lets step
1,000,000 particles in 2.9 ms; the GPU's compiler shares the repeated pieces), but
**compiling grows much faster than the text**: about 0.1 s at 600 lets, 0.7–1 s at 2,400,
5–8 s at 9,556 (each with ~80–150 ms of fixed setup).

**Decided from these (the user's, 2026-11-26, in a menu):**

- **The limits stay**: `MAX_PARTICLES` 1,000,000, `MAX_TRAIL_POSITIONS` 4,000,000,
  `MAX_WGSL_NODES` 10,000. The defaults (10,000 particles; the Lorenz preset's 100,000) are
  smooth on both GPUs; 1,000,000 is about 50 fps drawing on the Intel one. The user kept
  10,000 lets, knowing the longest rates freeze the app for 5–8 s when typed, and on every
  slider tick (weighed: 1,000 lets, compiles under ~0.4 s; 2,500).
- **No per-frame work limit is needed**: a frame's stepping is at most a few ms at every
  bound (one step a frame since 5e5); drawing is what costs, and it's bounded by the counts.
- **Slider drags recompile the shader** (8 ms a tick for Lorenz, much more for long
  rates): fixed later by **G4, constants as uniforms** (front G), not here. Done
  2026-11-28: a drag writes the constants to a buffer, the shader stays
  (`gpu-compute.md`, "G4 as built").

**Found:**

- **egui_kittest renders on a software rasterizer by default** (Windows' "Microsoft Basic
  Render Driver"): it prefers CPU adapters so snapshots match everywhere. So every
  screenshot test so far ran on the CPU, which is fine for checking pictures; but the
  first measurements (drawing 100,000 particles: 36 ms; 1,000,000: 312 ms) were the CPU
  drawing. `perf.rs` builds its harness with eframe's own setup instead
  (`WgpuSetupCreateNew::without_display_handle`, high performance).
- A first version waited for the GPU by reading every particle back, 16 MB at 1,000,000,
  which hid the stepping's cost; `FlowBench::wait` now only polls.
- The particle shader's corner arrays became arithmetic (tried while the CPU was drawing;
  no difference there, kept as it reads as well).

**Hooks:** `viewport::FlowBench` (a flow to step, draw, wait on and re-rate), `Gpu::wait_idle`.
