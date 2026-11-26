# Step 5: ODE systems

Status: decided; 5a–5d built · Front: S · Touches: mathcore (ode.rs, numeric/ode.rs), document (reading, styles), render (curves, arrows, slopes), app (Lorenz panel, animation)
Dates: discussed and decided 2026-11-25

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
4. **Lorenz stays a demo with its own panel.** In the user's words: "it's more of a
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
the Lorenz system, stepped by `numeric/ode.rs`, drawn as particles moving in the 3D box.
Time is the one thing that changes by itself, so it lives in the app (the viewport holds
each flow's particle states and steps them per frame); the document stays a value, and a
flow restarts from its seed when its settings change. CPU first; measure with thousands of
particles in a debug build (the user runs debug), and move stepping to the GPU only if
that's too slow.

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
- [ ] **5e. Particles and Lorenz**: the stepping of many states per frame in the app,
      the Lorenz panel drawn as a flow; a performance check with thousands of particles.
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
  `cell_centers(n, ranges)` in render's meshes.rs, used by the gradient (M4) and by ODE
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
