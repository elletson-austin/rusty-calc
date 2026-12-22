# Equilibria of a system

Status: decided (2026-12-11, 2026-12-21); being built (round 21) · Front: S (ODEs, with R) · Touches: mathcore (the top: `equilibria.rs`, reusing `cas/stationary.rs`, `numeric/find_critical.rs`, `jacobian.rs`, `eigen.rs`, `exact_points.rs`), document (the `equilibria` line and its deeper lines, the `equilibria(…)` command, help), render (dots, labels, eigenvector lines, separatrices), app (the row's "+" menu, the display column)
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

(Filled in stage by stage below.)
