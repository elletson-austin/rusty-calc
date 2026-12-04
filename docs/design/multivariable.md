# The multivariable-calculus pass

Status: built (M1–M6); critical points open, needing solve · Front: M · Touches: all crates
Dates: M1 2026-11-21 to M6d 2026-11-22
Checked by: `render/tests/meshes.rs`, `camera.rs`, `navigation.rs`, `picking.rs`, `integral.rs`, `frame.rs`; `mathcore/tests/hessdet.rs`, `tangent.rs`, `restrict.rs`; `document/tests/tangent.rs`, `hessdet.rs`, `points.rs`, `regions.rs`, `colormap.rs`; `app/tests/screens.rs` (the 3D box, the pixels, run with `--ignored`).

M1 the 3D box, M2 tangent planes, M3 dragging and points, M4 gradient fields, M5 hessdet (with its design), M6 polish (with the M6d regions design). Moved from ROADMAP.md word for word.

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
        input; `min`/`max` are refused; since D1, 2026-11-25, `Equation::gradient_at` by
        dual numbers, which takes `min`/`max` too: derivatives.md). Typing it again for the same equation switches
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
