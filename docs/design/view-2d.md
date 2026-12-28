# The 2D view's look: grid and legend

Status: decided in part; grid and legend built (plain-text formulas); the rest open · Front: U · Touches: render (the grid's lines and tick labels, `meshes/axes.rs` and `frame.rs`; the legend's draw items), app (painting the legend panel; the mono font), typeset (the legend's formulas, once `display.md`'s crate exists)
Dates: discussed and decided 2026-12-04

The 2D view looked "very uniform and borderline unusable" (the user, 2026-12-04): the
lines at ±5 were as bright as the axes, every grid line had one weight, there were three
tiny tick numbers on the bottom edge, curves were thin, and the hover readout and the
curves' names were separate small texts. The options were mocked up on a design canvas
(https://claude.ai/artifact/QBaYz6SX4MdQnWJwcSvYoR), each on the same scene (2 sin x,
x²/4, tan x, the contour x² + y² = 25).

## Decisions (2026-12-04, the user's, from the canvas)

1. **The grid is grey graph paper, three levels** (picked from eight graph-paper
   variants, then eight variants of grey; "grey, as picked" on the canvas). On the view's
   dark background (#151617), white lines at:
   - every 0.2 units: 4% opacity, 1 px;
   - every 1 unit: 9%, 1 px;
   - every 5 units: 19%, 1 px;
   - the axes: 60%, 1.5 px.
   No tint. (Offered: blue, green, blueprint, amber, light paper; and on grey: softer,
   stronger, dotted fine lines, two levels, halves, thick majors, charcoal.) The steps
   0.2 / 1 / 5 are for this zoom; as the view zooms, they scale with the tick spacing
   (`nice_spacing`, 1-2-5) the view already uses, so the three levels keep their ratio.
2. **The legend is a panel in the top-right corner, with the values at the cursor**: the
   legend and the hover readout become one panel. A header line `x = 1.60`, then one row
   per plot: a short line in its color, its formula, its value at the cursor
   right-aligned (`—` for an equation, which has no one y there). (Offered: a panel
   without values, top-left; labels beside the curves.)
3. **The legend's formulas are typeset, in the editor's mono font**: italic variables,
   upright `sin` and `tan`, real superscripts, a stacked fraction for `x^2/4`, `sin x`
   without parentheses, but set in JetBrains Mono, not STIX Two ("I like the fact that
   they are typeset better but I like the actual font of the plain panels better").
   (Offered: plain text as typed; typeset in STIX Two; typeset in Inter.)

## Still open (mocked up, not chosen)

Nothing: curve width, axis numbers, hover focus and filled contours are all built (below).

## The design (to refine when building)

- **Grid.** One mesh per level, drawn back to front (fine, unit, major, axes) so the
  brighter lines are never covered; opacities are constants beside the existing grid
  code. Lines that coincide with a higher level are drawn only at the higher one.
- **Legend.** Built in `render` as data (rows: color, formula, value), painted by the
  app. The formula is a plot's display text; typesetting it needs `display.md`'s
  `typeset` crate (round 7), laid out with the mono font's metrics. Until then the panel
  can ship with plain text, the same rows. A plot with no value at the cursor shows `—`.
- **Font.** JetBrains Mono (SIL Open Font License) bundled for the legend, as STIX Two
  is for the display column; its italic is used for variables.

## Later

A light theme (light paper was offered and set aside); a polar grid for polar plots.

## Grid and legend as built (round 7, step C)

- **Grid** (`render/src/meshes/grid.rs`). `GridLevel` (Fine, Unit, Major, Axis) holds the
  opacities (4 / 9 / 19 / 60%) and widths (1, 1, 1, 1.5), the constants beside the code.
  `GridVertex` is now `position, color (white), alpha, width` (was `is_major`); the shader draws
  each line at its own alpha and width. One mesh, its lines sorted by level, so the instance
  order is the draw order (back to front, no depth test); each line appears once, at its highest
  level (the line through zero is only an Axis). The unit step is `nice_spacing(shorter side,
  20)` (1 on a 20-unit view), fine = unit / 5, major = 5 units, so they keep their ratio under
  1-2-5 zooming. An axis whose range needs more than `MAX_GRID_LINES` unit lines gets its own
  unit; one that would need more than that fine lines drops the fine level. `grid_mesh` lost its
  `major_every` argument. The numbers on the edges are now on the major lines (every 5 units at
  the default zoom: five along ±10, not three). The grid parity case now holds the Rust numbers
  (python-differences.md).
- **Legend** (`render/src/legend.rs`, painted by `app/src/viewport/legend.rs`).
  `legend(plots, plane, cursor)` gives `Legend { header, rows }`, each row `{ color, formula,
  value, marker }`. The formula is `Plot::label()` as plain text, laid out by `formula_galley`
  in the app: the one seam for the `typeset` crate. The header is `x = 1.60`, with `y = ..`
  added only when a visible plot's value reads the cursor's vertical coordinate (a surface, a
  contour, `x = y^2`). The value is the number (`0.64`; `∇ = (a, b)` for a gradient); `—` where
  there is none (an equation, a parametric curve, undefined, outside a restriction). **Cursor
  off the view**: no header and no values, the rows show formulas only. More than 12 plots end
  in a row `… and n more`. The hover readout (`readout`, still tested against the Python
  version) is no longer shown; both are made from one `Reading` per plot. The curve names at
  the end of 2D curves (the `AboveLeft` labels) are gone: they are the legend's rows. The dots
  on curves at the cursor stay (a row's `marker`).
- **Not built**: everything under "Still open". (The background was 0.1 grey, not #151617, until the U bundle below.)

## Typeset legend formulas as built (round 8)

Decision 3 is built, through `formula_galley`'s seam, which is gone: `viewport/legend.rs` lays
each row's formula out with `Typeface::mono()` (`app/src/typeset_paint.rs`, the same painter
the display column uses; JetBrains Mono for upright text, its italic for variables, STIX Two
Math for the symbols the mono font lacks) at 13 points. The label (`Plot::label()`) becomes math
in `display_math::label_math`: a kind's word (`contour`, `gradient`, `tangent`, `hessdet`,
`critical`) upright, then the formula read against the document's definitions
(`Document::display_of_text`, the display column's reader) and set as the column sets it. A
side the reader refuses (`… from (1, 0)`, `… and 3 more`) stays as the text it was. Row
height follows the formula and the value text on a shared baseline (a stacked fraction makes
its row taller; 2 points between rows); the swatch sits at the height of lower-case letters.
Round 7's behaviors are untouched: the header's `, y = …` only where a plot needs y, no curve-end
name labels, tick numbers on 5-unit lines. Test: `screens.rs` `the_legends_formulas_are_typeset`
(`legend_typeset_*.png`), and `label_math`'s unit tests.

## Curve width and axis numbers as built (2026-12-05, the user's choices from the mockups)

- **Curve width 2.5 points.** `CURVE_WIDTH_2D` = 1.25 line widths (the view draws a width
  of 1 as 2 points, times the pixel ratio, so it scales at 1.5x). Curves, parametric curves
  and ODE solutions in a 2D region; 3D and contours are unchanged.
- **Numbers on the axes, with a halo.** `grid_mesh` takes the view's size in points
  (`Signature::Grid` has it). Numbers sit at every unit step (the grid's unit: 1 on a
  20-unit view) on the axis lines (`Place::AxisH`, `AxisV`, anchored on the axis; they
  replace `BottomEdge`/`LeftEdge`). The app puts them just below / left of the axis, and
  keeps them in the view when the axis is off it (on the edge; flipped to the other side
  of the axis near an edge). Zero is written once, by the vertical axis. **Density
  rule** (`label_values`): when a number plus 8 points is wider than the room between
  neighbours (6.5 points a digit; 20 points a number along the vertical axis), step to
  every 5th unit (the major lines), then 10th, 50th, 100th ... so numbers are always on
  grid lines and never overlap; at most 100. The halo is the text drawn 8 times 1.5
  points around in the background colour (alpha 230), then the number.
- Tests: `render/tests/meshes.rs` (`grid_numbers_*`, `crowded_numbers_*`,
  `curves_are_wider_in_2d`), `screens.rs` `the_axes_are_numbered_at_every_whole_number`
  (`2d_ticks_*.png`, `2d_ticks_xz_*.png`). The regression test's grid label counts changed
  on purpose (numbers now on every unit line, on the axes).

## Focus on hover as built (board C)

- **Which curve** (`render/src/focus.rs`, `curve_under_cursor`): the plain curve (kind
  Curve, one input, unrestricted, evaluation cost at most `COST_LIMIT` = 2000) whose
  perpendicular distance to the cursor is least and within `HOVER_REACH` = 8 points; the
  slope comes from `Equation::gradient_at`, so steep parts are caught from the side.
  ODE solutions and contours: see "Solutions and contours take focus" below.
- **Drawn** as one more draw item (`Key::Focus`, `Signature::Focus`, `Frame::with_focus`,
  appended last): `focus_mesh` is the plot's own mesh with colour moved 45% to white and
  width x1.7 (`FOCUS_WIDTH_FACTOR`), no labels.
- **Marks** (`focus_marks`): zeros (`find_roots` of f), maxima and minima (`find_roots` of
  `diff(f)`, classified by f at x ± 1e-4 of the range, so inflections are dropped),
  crossings with each other visible plain curve in the same direction and output (roots of
  f - g; a copy of f, or a g that coincides with f, gives none). Over the visible range
  only, points inside the view only, each kind capped at `MAX_MARKS_PER_KIND` = 8, at most
  `MAX_CROSSING_CURVES` = 8 other curves; so at most (2 + 8) searches of 4001 evaluations.
  A curve in y (`x = f(y)`) has its marks with the axes swapped; crossings between curves
  of different directions are not found. The app (`viewport/focus.rs`) recomputes when the
  hovered plot, the plane, the ranges or any visible plot changes, not every frame. A
  zero is a white dot, an extremum a dot in the curve's colour, a crossing a ring; each
  has a haloed label `(1.57, 0)`, `max (1.57, 3)`.
- Tests: `render/tests/focus.rs`; `screens.rs` `the_hovered_curve_is_focused_and_marked`
  (`focus_*.png`: off, on, the other curve, a sideways curve).

## Filled contours: built (board D, round 14), then removed (2026-12-11)

Round 14 drew a 2D contour as filled bands in a colour map (viridis), with white labelled
index lines and a colorbar. That style was picked *for* the user from the mockups, not by
them; on 2026-12-11 they turned it down ("that sort of heatmap I don't like"; it also sampled
the grid three times per window: bands, lines, colorbar). Removed: `meshes/bands.rs`,
`colormap.rs`, the app's `viewport/colorbar.rs`, the `ContourLines` draw item, and the
bands-under-the-grid ordering in `frame`.

A contour in a 2D view is again what it is in 3D, flattened: `contour_mesh`'s level lines in
the plot's colour, the `bold` level bold, each level labelled where there's room
(`level_labels`), over the sampling window. One sampling (`sample_contours`) per window.
Tests: `render/tests/meshes.rs` (flat, labelled, restricted), `screens.rs`
`a_contour_is_level_lines_in_2d` (`contour_2d_*.png`: the background shows between the
lines).

## WASD in 2D (as built)

W/A/S/D pan the flat views: W up, S down, D right, A left on screen, in each plane's own
orientation (`navigate` calls `Camera2D::panned` with the opposite of a drag, so xy, xz and yz
agree with the screen; diagonals work). Speed: `MOVE_SPEED` (0.5) of the visible height per
second, the same constant as 3D, so it feels the same at any zoom; `seconds` is clamped by
`MAX_STEP_SECONDS`. Keys count as taking control (`took_control`), so fixed ranges go back to
the camera. The viewport repaints while a key is held in 2D too. Keys are ignored while a text
box has focus (`collect_input`, unchanged). Tests: `render/tests/navigation.rs`, `wasd_*`.

## U bundle: equal scales, the background, parametric focus (2026-12-05, as built)

**Equal scales (the user's call).** One unit is the same length on both axes in a 2D view.
What was already so: a camera with no fixed ranges (`Camera2D`: visible height `distance`,
width `distance` x aspect). What changed: both ranges fixed (`range x -4 4`, `range y -4 4`)
used to stretch to exactly those ranges, so a circle came out an ellipse in a window of another
shape. Now `render::widened` grows the range of the axis the window is longer on, about its
center (the fixed ranges always stay visible); `Cameras::for_view(view, width, height)` fits
the camera to the widened ranges, and `frame` uses the same ones (grid, sampling, picking,
legend all read the frame's ranges). Pan and zoom start from the camera, which already is the
widened view, so taking control (which clears the fixed ranges, as before) doesn't jump.
- **Off:** `range stretch` (`range equal` is the default). Document state: `ViewState`'s
  `stretch_2d` (so a default document is equal), `Command::EqualScales(bool)`, the action
  `set_equal_scales`; saved after the settings marker as `range stretch` only when it is on
  (an old file opens equal); View tab: the checkbox "Equal scales" under the 2D ranges. It
  decides only what fixed ranges do: with none, nothing is stretched. `range auto` leaves it.
- **Chosen, not asked:** the command is `range equal | stretch` (no new reserved word);
  `Cameras::for_view` takes the window size (its callers: the viewport and the render tests);
  the regression log's `range` usage message gained the new words (on purpose).
- Tests: `render/tests/frame.rs` `fixed_ranges_widen_to_the_windows_shape`,
  `widened_keeps_the_ranges_it_cannot_shape`, `fixed_ranges_are_the_region` (now `range
  stretch`), `navigation.rs` `fixed_ranges_fit_the_camera`; `document/tests/script.rs`
  (round trip, `only_stretching_is_written…`), `parse.rs`; screenshot
  `a_circle_is_round_unless_the_view_stretches` (`equal_scales_*.png`, `stretched_*.png`).

**The background is #151617** in 2D and 3D (one clear colour: `gpu.rs`'s `BACKGROUND`, in
`Rgba8Unorm`, so the bytes over 255). The two other copies of it follow: the particles' fade
target in `shaders.wgsl` and the label patches in `overlay.rs`. Screenshot test
`the_background_is_151617` checks both corners; `drawn_above`'s background value became 22.

**Parametric curves take focus.** `curve_under_cursor` also catches a parametric curve lying
flat in the plane (not restricted, cost at most `COST_LIMIT`): `PARAMETRIC_SAMPLES` = 512
points over its t range, the cursor's distance to the polyline in points (within
`HOVER_REACH`). It is drawn brighter and wider by the same `focus_mesh`. Marks
(`parametric_marks`): where it turns along each axis of the plane (maxima and minima of x(t)
and y(t): roots of the component's derivative, classified by neighbours at t +- 1e-4 of the
range; a closed curve wraps t, so a circle's start is not an end, an open curve's end is no
extremum), labelled `max x (1, 0)`, `min y (0, -1)`; then where it crosses an axis (x(t) = 0,
y(t) = 0), a plain dot; a crossing at the same point as an extremum is that extremum. Inside
the view only; each kind capped at `MAX_MARKS_PER_KIND`; two components x two searches of 4001
evaluations. **Left out:** crossings with other curves (two parametric curves meet at
different t; there is no single search, and a graph against a parametric curve would need one
root-find per component pair); an ODE solution or a contour is still not focusable.
Tests: `render/tests/focus.rs` (circle, an open parabola, the view's edge and a curve out of
the plane, the cursor), screenshot `a_hovered_parametric_curve_is_focused_and_marked`
(`focus_parametric_*.png`).

## Solutions and contours take focus (round 18, as built)

**ODE solutions** are polylines like parametric curves: `curve_under_cursor` measures the
cursor against the solution's own points (`solution.points()`, at most `MAX_STEPS`), only in
the xy view and only for a one-equation or two-variable system (`solution_mesh`'s test). Drawn
by the same `focus_mesh`. No marks (it has no zeros or extrema to find: the points are the
answer).

**Contours**: the focus is the **one level line under the cursor** (the user, 2026-12-11; the
first version lit every level white): `focus_mesh(plot, region, Some(level))` draws that level
alone (`contours::level_mesh`), lightened and widened like a curve, over the sampling window
the lines were drawn from (`Frame::with_focus(doc, id, level)` takes the window's region for a
contour). Hover: `level_lines` (the same `sample_contours` call as the drawn lines) gives each
level's value and segments in the plane's coordinates, and `contour_under_cursor` gives the
contour and the level with a segment within `HOVER_REACH` points. A contour fills the view and
sampling it is `CONTOUR_SAMPLES` squared, so the app keeps the segments between frames
(`viewport/focus.rs`, `ContourHover`: recomputed when a visible contour or the window
changes) and asks only after no curve was found. No marks. Tests: `render/tests/focus.rs`;
screenshot `a_hovered_solution_and_contour_are_focused` (`focus_solution_*.png`,
`focus_contour_*.png`). **Left out:** a solution's or contour's crossings with other curves.

## A solution's value in the legend (round 22, as built)

The legend's row for an ODE solution read "—" beside a drawn curve: a solution has no
`Equation`, so `readout::reading_at` gave nothing. `solution_line` now reads the sampled
polyline at the cursor's x (linear between its two points, as drawn), with the dot on the
curve. Only a graph over the horizontal axis has a value: one equation (first order, or
second order without `phase`) in the xy view. A phase plane and a system's (x(t), y(t))
keep "—", like a parametric curve; so does x outside what was sampled (past the range, or
after a blow-up). The solution is stepped again on each repaint while the cursor is over the
view (at most what drawing it costs, `MAX_PLOT_COST`); nothing is kept. Tests:
`render/tests/legend.rs`; screenshot `the_legend_reads_a_solution_at_the_cursor`
(`legend_solution_*.png`).

## Crossings across orientations and of parametric curves (round 22, as built)

The hovered curve's rings now include where it meets any other visible curve of the plane: a
graph in either direction (y = f(x) with x = g(y)) or a parametric curve, and a hovered
parametric curve has rings too (`render/src/focus/crossings.rs`). The marks look as before.
- **One side a graph** x_out = g(x_in): the other curve is walked by its own parameter s (its
  input, or t) and the crossings are the roots of P_out(s) − g(P_in(s)), composed with
  `substitute` and searched by `find_roots` (so touches count and poles don't). The same two
  graphs of one direction give the old f − g. A composition past 200 000 nodes, `MAX_DEPTH`
  or 4 x `COST_LIMIT` is left out.
- **Two parametric curves** meet at different t: their 512-point polylines' segments are
  intersected (261 000 pairs a curve pair) and each hit refined by Newton's method on
  P(t) = Q(u) (30 steps, central differences); a hit that doesn't reach a common point (the
  chord across a pole) is dropped. More than 50 hits, or equal components, is one curve
  written twice: nothing marked.
- Curves that coincide anywhere (more than 50 roots) are skipped, as before.
- A crossing at a point already marked as a zero or extremum keeps that mark.
- **Left out:** a touch of two parametric curves that don't cross (their chords needn't
  meet); a parametric curve's crossings with itself; ODE solutions and contours.
- Tests: `render/tests/focus.rs`, `stress.rs` `crossings_of_hostile_curves_are_bounded`;
  screenshot `crossings_across_directions_and_of_parametric_curves_are_marked`
  (`crossings_*.png`).

## Marks' labels and 3D's one legend (round 34, as built)

The hovered curve's marks were written up and to the right of their dots whatever was there, so
zeros and extrema close together printed over each other. They're now placed with the view's
other labels (`equilibria.md`, "Where the names go"; screenshot `2d_focus_close_marks_*.png`).
The panel is also 3D's key for a modulus surface (`complex.md`, 8e), and only that.
