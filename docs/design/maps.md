# Iterated maps: Mandelbrot, Julia, orbits

Status: Z1–Z5 built 2026-12-25 ("As built", at the end); the syntax is the user's · Front: S (the picture's compute: G) · Touches: mathcore, document, render, app
Dates: designed 2026-12-25
Checked by: mathcore `tests/maps.rs`, `tests/grid.rs`; document `tests/maps.rs`, `tests/mandelbrot.rs` and `tests/stress.rs`; render `tests/pictures.rs`; app `tests/pictures.rs` (GPU); the screenshots `2d_map_orbits`, `2d_mandelbrot`, `2d_julia`.

A rule applied again and again, `z -> z^2 + c`, and what becomes of the points it starts from.
The user asked for the Mandelbrot set in the 2D view, with complex numbers, on the GPU.

## What the user decided (2026-12-25)

1. **A map is a row**, in the spirit of the ODE rows: the rule on the row, how it's run on an
   indented line under it. Not a loop, not a call.
2. **As few new keywords as possible.**
3. **`c` is a set of points the user makes**, like numpy's `linspace`: "that way there isn't some
   hidden definition of the points. they are given by the user and go through transformations and
   are then colored in a style". This replaced a first proposal, where a letter with no value
   became the picture's plane.
4. **`grid(corner, corner, count)` makes the points, `->` writes the map.**

```text
c = grid(-2 - 1.5i, 1 + 1.5i, 600)     the points: corner, corner, how many across
z -> z^2 + c {|z| <= 2}                the transformation, and while it goes on
    from 0 steps 200 colormap          the run: where z starts, how often, in what style
```

What's new is `grid` (reserved already, though no line uses it) and the symbol `->` (an error
today, so no old file changes meaning). `from`, `steps` and `colormap` are reserved words, and
braces already restrict a plot.

The same rows, other pictures:

```text
c = -0.8 + 0.156i                      a Julia set: c a number (two sliders),
p = grid(-1.6 - 1i, 1.6 + 1i, 600)     the points are where z starts
z -> z^2 + c {|z| <= 2}
    from p steps 200 colormap

x -> cos(x)                            an orbit, all real: dots at (0, 1), (1, cos 1), …
    from 1 steps 30
```

## The points: `grid(a, b, n)`

- **Real a and b:** n points evenly spaced from a to b, both ends included: `linspace`.
- **Complex a and b:** opposite corners of a rectangle, n points across, and as many up as make
  the cells square: round((n − 1)·height/width) + 1 rows. Corners in any order. A rectangle with
  no width has n points up; with a = b, or n below 2, it's an error.
- Why not two `linspace`s: in numpy, adding `linspace(…)` to `i*linspace(…)` pairs the points
  up, a diagonal and not a rectangle.
- **A value above `Expr`**, as matrices are (values.md): the two corners and the counts, never the
  list of points. The corners may use constants, so a slider can move or shrink the rectangle.
  Caption: `600 × 600 points in ℂ`, or `800 points in ℝ`.
- At most 1,000,000 points (`MAX_PARTICLES`' size); past it an error naming the count.
- Where a number is needed (`y = c*x`), a ⚠ says that c is 360,000 points, not a number.

## The map: `z -> f(z) {condition}`

- The name before `->` belongs to the row, as a function's argument does: `z` here isn't the 3D
  axis. Other names are definitions, inlined as everywhere.
- **The braces say how long it goes on.** They're tested on each value before the next step,
  the start included. The **count** is the number of steps taken while they held: for c = 3 the
  values are 0, 3, … and the count is 1. A value that isn't defined (a division by 0) ends the
  run too. Several braces mean "and", as for plots.
- `|z|` is real, so it can be compared; `{z <= 2}` with a complex z is an error, since ℂ has no
  order.
- Without braces it runs all its steps.
- One grid per row: two different ones in one formula are refused ("which points go together?":
  numpy would pair them). The same grid twice is fine.
- The row draws nothing by itself, like a system of ODEs. Its display is z ↦ z² + c, its type
  ℂ → ℂ.

## The run: `from start steps n [colormap]`

`steps n` counts steps: a map's step has no size, so ODE lines keep `step h`. At most 10,000.

| c and the start are | without `colormap` | with `colormap` |
|---|---|---|
| numbers, real | dots (k, x_k), k = 0 to n | refused: there is one point to color |
| numbers, complex | dots x_k in the plane, Re across, Im up | refused, the same |
| one is a grid in ℂ | refused, saying to add `colormap` | the picture: each point's cell colored by its count |
| one is a grid in ℝ | dots (r, x_k): the bifurcation diagram ("The diagram as built") | refused |

`colormap` needs braces: without them there's no count to color.

**Colors.** The surfaces' colormap, by ln(1 + count)/ln(1 + n). Measured on the picture above
(n = 200): of the points that leave, half do by step 3, 90% by step 8 and 99% by step 41, so
count/n paints nearly everything one purple. By the logarithm the bands show; so they do by rank
(the share of points that left earlier), but then a count's color would change whenever the
rectangle does. The bands stay whole: no smoothing, which needs the map's degree.

**What it claims.** Points whose braces still hold after n steps are black, and the legend says
"still inside after 200 steps", never "in the set": no number of steps proves that. This is the
three kinds of answer (CLAUDE.md): a search that saw nothing leave isn't a proof.

**Legend and cursor.** A bar from 0 to n with the logarithm's marks, and the black. At the cursor:
the cell's point, and "leaves after 12 steps" or "still inside after 200".

## Drawing it

**The view doesn't choose the points**, so the picture depends on the document only: panning and
zooming redraw it and compute nothing. The price is the user's choice in 3: zoomed in, the points
are blocks, until the rectangle is made smaller.

**The CPU is too slow for it, measured.** The picture above takes 13.6 million steps (72 million
if nothing left). With today's evaluator, as two real formulas, in release: 0.75 s, for each move
of a slider. The same loop as compiled Rust: 0.055 s, on one thread. So the GPU draws it, and the
CPU does orbits, the cursor's point and the tests' reference.

**A run is a flow that stops** (gpu-compute.md, G2): `GpuFlow` already keeps `states`, an
`array<vec4<f32>>` stepped in place, with its starts and constants in buffers.

- One state per point: Re z, Im z, the count, and whether it has left. A frame does a fixed number
  of steps (never "as many as fit": no clock), so the picture sharpens over a few frames and no
  dispatch runs long. When the n steps are done it stops asking for frames, unlike particles.
- The map's text comes from mathcore (rule 1), written from the compiled tree with a complex
  value as a `vec2<f32>` and helpers `rc_cmul`, `rc_cdiv`, `rc_cpow`, `rc_cexp`, …. Constants are
  read from the buffer (G4), so a slider's drag restarts the run and compiles nothing.
- The cells are one rectangle in world coordinates; the fragment shader reads the state of the
  cell it's in. Nothing is copied back to the CPU.

**How far f32 goes.** Counts in f32 against f64, on the CPU, 600 × 600 points around
c = −0.7436 + 0.1318i:

| Rectangle's width | Steps | Counts that agree | Columns still apart |
|---|---|---|---|
| 3 | 200 | 99.9% | 600 of 600 |
| 0.3 | 200 | 99.6% | 600 |
| 0.003 | 1000 | 91% | 600 |
| 0.0003 | 1000 | 72% | 600 |
| 0.00003 | 2000 | 54% | 505 |

Near the edge a rounding changes the count, but every count up to 20 agreed at every width. So
the GPU test (rule 2) asks for equal counts up to 20, and for 99% of all of them at width 3. When
neighbouring points are the same f32, the row says so ("the points are closer together than the
GPU's numbers can tell apart") and nothing is drawn: blocks there would look like the user's grid
and be the machine's.

## Steps

What has to come first is Step 8 (complex.md): 8a `Complex`, 8b the evaluator over it, 8c `i` read
as a value, and the constants of 8f (`c = -0.8 + 0.156i` with its two sliders). Z1, and Z2's real grids, need none of it.

- [x] **Z1. Real maps and orbits** (2026-12-25): `->` in the tokenizer, the map row, `from x0 steps n` as dots;
      braces; display and type. `numeric/iterate.rs` is the CPU's home of a run.
- [x] **Z2. `grid(a, b, n)`** as a value: real, then complex; captions, errors, saved as text.
- [x] **Z3. Complex maps and orbits** (after 8a–8c).
- [x] **Z4. The picture:** the complex WGSL writer (naga checks every helper), the run as a flow,
      the cells, the legend, the cursor; the GPU against `iterate.rs`; time per frame measured
      before the steps per frame are fixed.
- [x] **Z5. Julia sets:** the grid as the start; dragging c's two sliders.

Later, if wanted: the bifurcation diagram of `x -> r*x*(1 - x)` over `r = grid(2.5, 4, 800)`
(the first steps left out, so it needs a way to say from which step); maps of the plane,
`x, y -> 1 - 1.4x^2 + y, 0.3x`; Newton's fractals (colored by where a run ends, not when); zooming
past f32 with pairs of f32s.

Tests: properties (a count of k means the braces held at z₀ … z_(k−1) and not at z_k; a grid's
points are inside its rectangle, evenly apart, the corners among them; a real `grid` is
`linspace`); known orbits (c = 0 stays at 0, c = −1 has period 2, c = 1 leaves at 3); hostile rows
in `stress.rs`; lines round-trip through a file; `->` changes the reading of no regression case.

## Decided since, and open

1. **`complex z^2 + 1` loses its keyword** (2026-12-25; it was values.md's decision 16). A grid
   gives the same picture without one: `c = grid(…)`, `w = c^2 + 1`, and `plot colormap` under it
   colors each point by w's angle and size. The points are the user's there too. *Built
   (2026-12-27): `complex.md`, "As built: 8d".*
2. **The picture is drawn in the xy view**, Re along x and Im along y, so curves can be drawn over
   it; not in a view mode of its own (complex.md's 8d). Taken as recommended for round 31: the
   user hasn't said.
3. **Open: a button that writes the view's ranges into the grid's corners**, for zooming: an edit
   of the user's line, undone like any other, so nothing is hidden. *Recommended; accepted and
   built (2026-12-27): below.*

## Z1 as built (2026-12-25)

**What works.** `->` is one token (`Tok::MapsTo`; `x - > 1` is still an error). A map row reads as
ℝ → ℝ, shows as x ↦ cos x and draws nothing. `from <start> steps <n>` under it draws a dot at
(k, x_k). Start and n may use constants, so sliders move them. The editor's line says where a run
ended early (`stops after 14 steps, at 163.84: the condition no longer holds`), and warns when
the braces don't hold at the start. The command bar sends a map to the editor.

**Where it is.** mathcore `maps/map.rs` (`Map`, `parse_map_with`), `maps/run.rs` (`Run`,
`parse_run_with`), `numeric/iterate.rs` (the loop, generic over the value: a second input is what
the caller's closures hold). document `reading/maps.rs`, `plot/orbit.rs`; render `meshes/orbit.rs`.

**What differs from the plan.**
- The braces are a formula's conditions, not a drawing's restriction, so `<` is strict: `{x < 128}`
  stops at 128, `{x <= 128}` goes one further.
- The map's variable is read as a definition's parameter is (`parse_body`), and `work_out` now
  takes a parameter for itself before anything else the name means.
- The dots' kind is named `solution` (the recurrence's), so `orbit` isn't a new reserved word;
  it's `PlotKind::Orbit` in the code.
- The line is the ODE rows' `Style::Solution`: what it reads as depends on the row above it.
- "+" offers `from a steps 30` with the first a of 0.5, 1, 0, −0.5, 2, −2, 10 where the braces
  hold. Braces that hold at none of these get no offer.
- The dots are in the xy view, and at z = 0 in the 3D box (a new scene starts in 3D).
- No readout at the cursor, as for equilibria and critical points; the legend row shows "—".

**Names beside dots** (not part of maps): `render/meshes/declutter.rs` gives each the first of four
corners clear of those before it, by an estimate of its width, or leaves it out. It covers
equilibria, critical points, extrema and named points. The app's overlay calls it.

**Left.** `grid`, complex numbers, `colormap`, maps of the plane (Z2 to Z5).

## Z2 to Z5 as built (2026-12-25)

**What works.** `c = grid(a, b, n)`; maps over complex numbers with their orbits as dots at
(Re z, Im z); a map over a grid with `colormap`, as the Mandelbrot set or a Julia set; its bar
and the cursor's cell in the legend; the preset `mandelbrot` (also `preset mandelbrot`,
`add mandelbrot`, `remove mandelbrot`), which writes the three lines and shows x from −2.2 to
1.2 and y from −1.7 to 1.7 with equal scales.

**Where it is.** mathcore `definitions/grid.rs` (`PointGrid`), `work_out/grid_out.rs` (reading
one), `maps/map.rs` (the rule, real or complex), `maps/run.rs` (`Run`, `MapPicture`: the CPU's
reference and the GPU's text), `numeric/iterate.rs` (`Ending`). render `pictures.rs`,
`legend.rs`. document `presets.rs`, `actions/settings.rs`.

**One meaning of a count.** A count of k means the braces held at z₀ … z_(k−1) and not at z_k,
where a z_k that doesn't exist or isn't finite doesn't hold, and the last value is tested too.
`Ending` says whether a run left or goes on; before, the CPU counted one less where there was
no next value, and didn't test the last one. The note under a real map's line reads as before.

**Constants in the GPU's text.** `Constants::Names` now leaves a complex constant as its name
too, so a Julia set's sliders build no shader. A system's rates, whose constants are `f32`s,
write a complex one back in (`ode.rs`).

**Branch cuts.** W's helpers agree with the complex evaluator at every point of a lattice that
holds the cuts (asin(2) = π/2 − 1.317i on both), so no helper changed; the GPU test now takes
the evaluator as its reference.

**Choices.**
- A run is complex when the rule has `i` (a complex constant is written in), names a grid in ℂ,
  or starts at a number with an imaginary part. A start such as `0i` is 0, a real number.
- A complex map's "+" offers `from 0 steps 200 colormap` where it names a grid, else
  `from 0 steps 30`.
- A grid's caption is its type line, `600 × 600 points in ℂ`.
- `{…}` between what can be complex (the variable, the point, `i`, outside `|…|`) is refused:
  "ℂ has no order: use |z|".
- A picture the GPU can't run (a function it lacks, points too close) is a warning on its line;
  too many points over all pictures, and "the picture is drawn in the xy view", are notes there.
- The cursor follows a point only if steps × the rule's nodes is within `MAX_PLOT_COST`.

**Left.** Maps of the plane, Newton's fractals, zooming
past f32, and a button that writes the view's ranges into a grid's corners.

## The diagram as built (2026-12-27)

```text
r = grid(2.5, 4, 800)
x -> r*x*(1 - x)
    from 0.5 steps 1000 skip 500      400,800 dots (r, x_k), k = 500 … 1000
```

**What works.** A run whose row or start names a grid in ℝ has a run at each of its points,
drawn as dots (point, x_k) in the xy view (at z = 0 in the 3D box). `skip n` leaves a run's
first n steps out, a diagram's or an orbit's (the user's decision); n is a whole number below
`steps`, and may use constants. A run ends early as an orbit does, and the line says how many
did. "+" under such a map offers `from 0.5 steps 1000 skip 500`.

**Where it is.** mathcore `maps/diagram.rs` (`Diagram`: the caps and `walk`), `maps/run.rs`.
render `meshes/orbit.rs` (`Shape::Dots`), `frame.rs`. app `shaders.wgsl` (`vs_dot`).

**Drawing.** A vertex a dot, drawn as a small see-through quad (0.75 line widths, opacity
0.35), so the chaotic parts show where values are dense and a periodic branch, its dots on
top of each other, is solid. The mesh holds every dot whatever the view shows (`frame` gives
it one region), so panning and zooming don't run the map again. Measured (`perf.rs`,
`a_diagrams_dots`, RX 9070 XT, ms a frame), a tick of a slider running the map again, a
panned frame drawing the dots again:

| Points | Steps | Skip | Dots | Tick, debug | Panned, debug | Tick, release | Panned, release |
|---|---|---|---|---|---|---|---|
| 800 | 300 | 150 | 120,800 | 29 | 1.9 | 15 | 1.6 |
| 800 | 1000 | 500 | 400,800 | 91 | 4.9 | 61 | 5.4 |
| 1600 | 1000 | 500 | 801,600 | 179 | 9.5 | 110 | 6.8 |

So the CPU computes it and the GPU only draws it: drawing and dragging the view stay smooth to a
million dots, and a slider on the example steps about 11 times a second (16 in release). The
tick is the map run again, about 70 ns a step. What would make it smoother is in the map's
evaluator (`Compiled::eval` allocates its slots at every call), or a compute shader.

**Caps** (each counted as if no run ended early): points × steps at most 4,000,000
(`MAX_DIAGRAM_WORK`), 1,000,000 dots (`MAX_DIAGRAM_DOTS`), and points × steps × the rule's
nodes within `MAX_PLOT_COST`. Each is per plot, as every drawing's cost is.

**Choices.** A grid in ℝ as the start alone (`from p steps 30`) is a diagram too. No `i`
in the map or the start over real points, and no `colormap` there. `skip` is refused for a
picture. The legend's row has no value at the cursor.

## The button that fits a grid to the view, as built (2026-12-27)

A grid's row has a button where a formula's has its "+" (shown with the mouse over the row or
the cursor in it). It rewrites the line's two corners from what the view shows, keeping the
count (`actions::grid_to_view`, one undo step): a grid in ℂ takes x as Re and y as Im, a grid
in ℝ takes x, the axis a diagram runs along. The ends are rounded to a hundredth of the width's
order of magnitude (`-1.23 - 0.25i`). A corner written with a name (`grid(-a, a, 400)`) becomes
numbers. A count that would make too many points at the new shape is refused, with the grid's
own error. No button in the xz and yz views.

## What f32 can promise of a count, as built (2026-12-27, round 33)

`a_julia_sets_counts_are_f64s` failed on an RX 9070 XT: two pixels of 225,600, mirror images
((303, 35) and (296, 340) of the z² − 0.8 + 0.156i grid), leaving at step 19 where f64 says 18.
f64's |z₁₈| is 2 + 0.000075; the f32 orbit is by then 0.003 away from f64's, the error grown
by every step's |2z|. The driver fuses multiply-adds (the grid point is `fma(i, d, lo)`, the
square's real part `fma(x, x, −y²)` and its imaginary part `fma(2x, y, c)`: emulated so, both
pixels' last values match the GPU's to the bit), which WGSL allows and which only changes which
way such a pixel falls. Not an error in the shader.

So the test (`app/tests/pictures.rs`, `f32_orbit`) follows each f64 orbit with a bound on how
far f32 may be: the grid point's rounding, then each step e′ = (2|z| + e)·e + |Δc| +
4·2⁻²⁴·((|z| + e)² + |c|). For every pixel with a count up to 20, the GPU's last value must be
within it, and the counts must be equal unless at the first test they answer differently
f64's |z| is within it (and the 32·2⁻²⁴ of the GPU's own |z|) of 2. The bound leaves 13 of the
Julia grid's pixels and 71 of the Mandelbrot's open to differ, and still asks 99% of all of
them to be equal.

## A diagram's tick, as built (2026-12-27, round 33)

A rule with no braces that takes one road at every point (arithmetic and functions: no
piecewise, sum, integral or condition) is written out as a list of operations once
(`numeric/lanes.rs`, `Program`), and the grid's runs step sixteen together: each operation is
picked once for sixteen values. Every value is the one `eval` gives, to the bit, and the dots
come out in the order of the runs one at a time (`mathcore/tests/maps.rs` holds both, the
braced rule being the reference). Any other rule runs a point at a time as before, but no
longer allocates the evaluator's working space at every step (`Compiled::eval_in`).

Release, ms a tick (the table above had 15, 61 and 110):

| Points | Steps | Skip | Dots | Tick |
|---|---|---|---|---|
| 800 | 300 | 150 | 120,800 | 4 |
| 800 | 1000 | 500 | 400,800 | 10 |
| 1600 | 1000 | 500 | 801,600 | 18 |

At 400,800 dots the map's runs went from about 45 ms to 2.5; what's left is building the
vertices (about 5) and uploading the 11 MB of them (about 4). With braces the runs take about
16 ms. A debug build's tick went from 91 to 61.
