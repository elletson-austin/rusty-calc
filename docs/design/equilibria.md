# Equilibria of a system

Status: decided (2026-12-11, 2026-12-21); being built (round 21) · Front: S (ODEs, with R) · Touches: mathcore (the top: `equilibria.rs`, reusing `cas/stationary.rs`, `numeric/find_critical.rs`, `derivatives/jacobian.rs`, `matrix/eigen.rs`, `exact_points.rs`), document (the `equilibria` line and its deeper lines, the `equilibria(…)` command, help), render (dots, labels, eigenvector lines, separatrices), app (the row's "+" menu, the display column)
Dates: decided by the user 2026-12-11 (written both ways, classification) and 2026-12-21 (linear centers, the mockup's three levels)

The equilibria of a system x′ = f(x, y), y′ = g(x, y): the points where F = (f, g) = 0,
each classified from the eigenvalues of the Jacobian J there, as an ODE course does it.
Built on critical points (`critical-points.md`: the same two-unknown solve, exact then
numeric), D2's Jacobian (`derivatives.md`), 9f's `eigen` (`vectors-matrices.md`) and R3e's
"fields as systems" (`r3-typed-results.md`: a named field is a system).

## Decisions (the user's)

1. **Written both ways** (2026-12-11). An operation in mathcore, `equilibria(F)` (the top
   layer), and an indented `equilibria` line under a system (an ODE system row, or a named
   field, R3e) that draws it, offered by the row's "+" (`actions::Subplot`, as R1 and
   `hessdet`). The command bar's `equilibria(…)` lists them, as `critical(f)` does.
2. **Exact where it can be, else numeric, marked** (2026-12-11). F = 0 is solved exactly
   where `cas/stationary.rs` can (isolation, then resultants: the one home of two equations
   in two unknowns), over the whole plane; else by the numeric search of
   `numeric/find_critical.rs` (Newton from a grid of seeds; its Jacobian is F's), in the
   view, marked approximate. A search says "found", never "all" (decision 4 of
   `cas/decisions.md`).
3. **Classified from J's eigenvalues** (2026-12-11): saddle; node or spiral, each stable or
   unstable; degenerate (an eigenvalue 0). J is `Matrix::jacobian` at the point, its
   eigenvalues `eigen`'s (exact where the point is).
4. **A linear center can't be told** (2026-12-21). Purely imaginary eigenvalues: the label
   is "linear center: can't tell", and the reason is said (the linearization doesn't decide:
   the nonlinear terms make it a center or a spiral). The same for a degenerate point (an
   eigenvalue 0).
5. **Three levels, three lines** (2026-12-21; mockup A, B, C on damped Duffing x′ = y,
   y′ = x − x³ − 0.2y). A bare `equilibria` line draws only the dots and their type labels,
   and lists the points in the display column (the point, its type, its eigenvalues).
   Eigenvector lines and separatrices are their own style lines, indented one level deeper
   under the `equilibria` line (modifiers on it):

   ```text
   x' = y, y' = x - x^3 - 0.2y
       arrows
       equilibria
           eigenvectors
           separatrices
   ```

   `eigenvectors` draws a short line through each point along each real eigenvector
   (unstable direction solid, stable dashed); `separatrices` integrates a saddle's stable
   and unstable manifolds from the saddle along its eigenvectors, in bounded steps.

## The design

- **mathcore** (`equilibria.rs`, top layer). `Equilibria::new(&OdeSystem)` takes a system of
  two variables that doesn't use its time (a system, or one second-order equation in its
  phase plane (y, y′)); others are refused, saying why. `.exact()` solves F = 0 with
  `solve_stationary`, keeps points where F is defined (`exact_points.rs`), and classifies
  each (a family at its first indices, as critical points do). `.find(x, y)` is the numeric
  search over a rectangle. Classifying is by the signs of det J and tr J (decided exactly
  where the CAS can sign them, `exact_points::sign`) and of the discriminant tr² − 4 det;
  the eigenvalues listed are `eigen`'s. `.directions(at)` gives the real eigenvectors as
  numbers, `.separatrices(saddle, x, y)` the four manifold branches as polylines.
- **Bounded.** The exact solve's own caps (`MAX_STATIONARY_POINTS`, …); the search's seeds and
  steps; a separatrix at most `MAX_SEPARATRIX_STEPS` steps, stopped where it leaves the
  window, nears another equilibrium, stalls or stops being finite.
- **Printing.** `equilibria(x' = y, y' = -x)` → `equilibria, exact (isolation):` then
  `(x, y) = (0, 0): linear center: can't tell (eigenvalues purely imaginary: the
  linearization doesn't decide); λ = -i, i`, one line each; the numeric answer has its
  range and `≈`.

## As built

**The operation (mathcore, `equilibria.rs`).** `Equilibria::new(&OdeSystem)` takes a planar
autonomous system: two state variables, or a second-order equation in its phase plane
(`[y, y']`). Three variables (Lorenz) and systems that use t are refused "so far". `exact()`
solves P = Q = 0 with `solve_stationary` (isolation, then resultants), the same as critical
points. Families keep their index names, and `exact_in_window` enumerates them over a range.
`find(x, y)` runs the numeric search (`find_stationary`, Newton from 17×17 seeds) and says
"found". Kinds come from the signs of det J, tr J and tr² − 4 det. A repeated eigenvalue
counts as a node. Purely imaginary eigenvalues are "linear center: can't tell", and det = 0
is "degenerate: can't tell", each with its reason. `directions` and `separatrices` are
there already for the next stages. Separatrices are bounded by `MAX_SEPARATRIX_STEPS` per
branch and `MAX_SEPARATRIX_SADDLES`.

Found while building it: simplify does not reduce `sqrt(u)^2` for a positive radical u
(`sqrt(sqrt(2)+1)^2`). So the exact-zero property asks for exactly 0 only at rational
points, and for rounding elsewhere.

**The line and the command (document, render, app).** `equilibria` is a `Style`, a
`PlotKind`, a `Subplot` and a plot `Source`. It is offered by "+" under any planar
autonomous system or named field (`Drawn::Field`). `equilibria(F)` is a command, as
`critical(f)` is, and it searches over the view's ranges. The display column lists the
points one per row: point, kind and eigenvalues, `=` when exact and `≈` when found. The
search there runs over `DEFAULT_RANGE`, because displays are cached without the view. The
mesh draws a dot per point, colored by kind, with the kind written above it in the line's
color. The colors are saddle #f0954b, stable #4fd1a5, unstable #e8615a, and grey for
can't tell. In 2D the dots cover the sampling window, as critical points do. In 3D they
lie at z = 0.

A named field in other names (`G(p, q)`) draws its equilibria with p across and q up, as
a phase plane does, though `arrows` still asks for a field in x and y (R3e). A family's
kinds are listed as "stable spiral …; or saddle …" without saying which index gives which.
`critical points` does the same.

**Eigenvector lines (indent 2).** A line may now be indented twice (`MAX_INDENT = 2`,
`reading/nested.rs`). A line indented twice adds to the nearest line indented once above
it, and that line must be an `equilibria` line that draws. `eigenvectors` is the one such
line so far. Anywhere else it says where it goes, and a twice-indented `arrows` gives the
usage message. Tab goes up to 2. Removing an `equilibria` line takes its twice-indented
lines with it, as a row takes its block. The row's "+" offers `eigenvectors` when the block
has an `equilibria` line and doesn't draw them yet, and writes the line right under it at
indent 2. The mesh draws a line through each equilibrium with real eigenvalues, along
each eigenvector, a sixth of the view's smaller side each way: unstable solid #f0954b,
stable dashed #5aa8ff (14 pieces, every other one drawn). Spirals and centers have none.
(Those were the mockup's fixed colors; since 2026-12-22 the lines follow their line's color,
see "Three variables" below.) Only the `equilibria` line lists the points; its twice-indented
lines show nothing in the display column.

**Separatrices.** `separatrices`, indented twice under `equilibria`, is the second nested
line. "+" writes it after the lines already under `equilibria`. It traces each saddle's
four branches in the region, at most `MAX_SEPARATRIX_SADDLES` saddles: unstable solid
#f0954b, stable dashed #5aa8ff (6 steps on, 6 off). A system whose separatrices would
cost more than `MAX_PLOT_COST` is refused in `with_kind`, so retyping the system checks
it as well. Found while drawing the damped pendulum: near the saddle the speed is tiny,
and the old cap on a step's time (the window's side) let the first RK4 step jump across
the plane. A step's time is now capped at a fifth of the saddle's fastest time scale
(0.2/max|λ|). A step that still moves more than 10 usual steps ends its branch, so no
straight line the system didn't take is ever drawn. Coming back to the saddle ends a
branch only after it has gone more than 4 steps away. Damped Duffing's stable branches
wind outward over the whole view, as they should (backward in time the damping pumps
energy in), so the view gets busy with dashes.

## As built: three variables (2026-12-22)

**Decided (the user, 2026-12-22):** eigenvector and separatrix lines follow the line's colour
(unstable solid in it, stable dashed and halfway to white), in the plane too, so the legend's
swatch matches. This replaces the fixed orange and blue above. The dots keep their colours by
kind.

**Kinds** (Strogatz; Kuznetsov, "Elements of Applied Bifurcation Theory", §2.2): `stable
node` and `unstable node` (all real parts of one sign, no complex pair), `stable focus-node`
and `unstable focus-node` (with a pair), `saddle (1-D unstable)`, `saddle (2-D unstable)`,
`saddle-focus (1-D unstable)`, `saddle-focus (2-D unstable)` (mixed signs; the number is the
unstable manifold's dimension), and two that can't be told: `degenerate` (an eigenvalue 0)
and `imaginary pair` (two eigenvalues on the imaginary axis).

**Exact first, as in the plane.** F = 0 by `solve_stationary3` (critical-points.md, "Three
variables"). The kind is decided from signs alone (`equilibria/kind.rs`): for
λ³ − T λ² + M λ − D, Routh–Hurwitz counts the positive real parts, a pair is on the axis
exactly when M > 0 and T·M = D, and the discriminant tells a complex pair. So a point is
classified even where its eigenvalues have no exact form: `eigen` leaves an irreducible
cubic unsolved (Lorenz's C±), and then the list gives them as numbers, `λ ≈ …`
(`Eigenvalues::Approximate`), beside the exact point. Lorenz is exact: the origin with
quadratic surds, C± = (±6√2, ±6√2, 27) with numbers.

**Else the search** (`find_in_space`, `numeric/find_space.rs`, shared with critical points in
space): Newton from 9³ seeds in the
3D box, J by dual numbers. It classifies from the eigenvalues as numbers (`eigenvalues3`,
`matrix/eigen.rs`: repeated roots from the derivative's zeros, else bisection for one root
and the quadratic left over).

**Drawn** in the 3D box only (a 2D view shows nothing of a system in space). The display
column's search, when there's no exact answer, is over `DEFAULT_RANGE`, as in the plane; the
`equilibria(…)` command searches the view's box. `separatrices` traces the one-dimensional
manifold of a saddle or saddle-focus (two branches, stable or unstable, whichever is the
curve). The two-dimensional manifold, a surface, isn't traced. For Lorenz at r = 28 that is
the origin's unstable curve (it winds out around C±, which looks like a filled disc there)
and the stable curves of C±.

`equilibria.rs` passed the 800-line cap: the kinds and the exact classification are in
`equilibria/kind.rs`, eigenvectors and tracing in `equilibria/trace.rs`.

## As built: following the view (2026-12-23)

A planar system's equilibria search the range the 2D view shows, a system in space the 3D
box (`document/window.rs`; constrained-extrema.md, the same date). `solve(…)`'s numeric roots
do the same over the x range. The header says the range.

## As built: the exact answer is kept with its plot (2026-12-25)

Exact critical points, extrema and equilibria don't depend on the view, but they were worked
out again for each mesh (a 2D view's sampling window, 1.5 views wide, is left every few dozen
frames of a pan, and by zooming), by the row, and by each line under it, at each of these; and
on every edit of any line. A messy system with `equilibria`, `eigenvectors` and `separatrices`
stopped for 610 ms at each rebuild and 203 ms at each key.

- **`Plot` holds its exact answer** (`document/src/plot/exact.rs`; `exact_critical`,
  `exact_extrema`, `exact_equilibria`). `Document::with_entries` fills it in after reading the
  lines (`reading/answered.rs`): from a line above or the document before where the search is
  the same (`Source` equal: the same equation, constraint or system), else worked out. No
  cache with a state: a plot made without a document works the same answer out when asked.
- **Only the eigenvalues** are worked out for a point (`matrix/eigen.rs`, `eigenvalues`), not
  the eigenvectors, which nobody read and which took ~50 of a point's 52 ms with long
  radicals. `Eigenvalues::Exact` is a list of values. A point whose eigenvectors couldn't be
  found shows exact eigenvalues now, not numbers.
- With the faster square parts (numbers.md), the same system rebuilds in 1.1 ms and a key
  takes 0.8 ms (debug: 3.1 s → 4 ms and 1.05 s → 3.5 ms).
- In space (`critical(f)` in x, y, z) the search still runs each time the 3D box changes; the
  camera doesn't change it.

**Checked:** `a_kept_exact_answer_is_the_one_worked_out_afresh` (after edits that change the
search and that don't); old against new on 45,000 random surfaces and systems and 2,553
points' eigenvalues, all the same.

## As built: decimals beside long equilibria (2026-12-25)

`(x, y) = (2*cos(8*pi/9), 0) ≈ (-1.87939, 0): saddle; λ = -sqrt(…), sqrt(…) ≈ -2.75613,
2.75613`: the point's decimals and each outcome's eigenvalues', by critical-points.md's rule.
`EquilibriaList::Exact` holds them (`about`, one for each point), worked out when the list is
made, so a row set again reads them. A family has none. Its members on screen are chosen from
the view or the box (critical-points.md, the same date).

The list is made again on every edit, as before; the exact answer is still the one kept with
the plot. The decimals aren't kept there: they cost about half a millisecond (release) for
three points.

## Where the names go, as built (2026-12-27, round 33)

Names beside close points already kept off each other (`render/meshes/declutter.rs`, since 2026-12-25);
what was left was names over the grid's numbers and over other points' dots. A name now takes
the first of its dot's four corners clear of the names, the dots and the axis numbers; else one
of four corners a line further out; else a corner over a number (which has a halo), else over a
dot; and is left out only when all four near corners have a name. Where an axis number goes is
now render's (`number_position`), which the view draws by, so the two agree. At most 500 dots
are kept off (an orbit has thousands).

Round 34: a name's width is the view's measure of its text (it was 7 points a character: too
wide for most names, too narrow for one of m's), and names side by side keep 4 points apart. The
hovered curve's marks (`Place::Mark`) are placed by the same rule after the names, so hovering
moves none; a mark stays inside the view where it can, and is left out when its four near
corners have a text. A pan moves every anchor alike, so corners don't change while it lasts
(but where a point crosses the view's edge, or passes a number held on it).

