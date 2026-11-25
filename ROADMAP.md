# Roadmap

The map of The Calcutorium: what's next on each front, and where the details live. It says
only what's current; it is rewritten freely. Designs, decisions and "as built" notes live in
`docs/design/` (one file per topic, indexed in `docs/design/README.md`); how the project got
here is `docs/history.md`. Todos.md is the feature checklist.

## Start here (as of 2026-11-25)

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

## Fronts

Each front: what's done, what's next, the crates it touches, and where its details are.

**O: Organization and foundations** → `docs/design/organization.md`
- Done: O1 (docs as a map), O3 (what a value is, `values.md`), O4's decisions and O4a
  (one `Integer` type; `numbers.md`), O5 (tiered tests: stress tests behind the
  `slow-tests` feature), O2a (parsing split into reading and working out, a `Syntax`
  tree; "O2a as built"), the CAS's floats made exact ("O2: the CAS's floats"), the
  parser's stack margin (~833 KB → ~320 KB; "O2: the reader's stack margin"): O2; O6,
  `mathcore`'s concerns in folders, one crate ("O6 as built"). All 2026-11-24.
- Done 2026-11-25: `hessdet`'s stack margin: the deepest `sin(…)` took ~897 KB of the 1 MB
  stack, now ~450 KB (`derivative` and `expand_calculus` keep their recursive frames
  small; a stress test holds it to half; derivatives.md, "derivative's stack").
- Touches: the docs, the Cargo workspace, tests.

**C: The homemade CAS** (for fun; nothing waits on it) → `docs/design/cas/`
- Done: C1 exact numbers and the canonical form (`c1-canon.md`); C2 polynomials: expand,
  `Poly`, factor, cancelling, `apart` (`c2-polynomials.md`); C2c′ the domain in the tree
  (`domain.md`). Decisions every step builds on: `decisions.md`.
- Done 2026-11-25: C3, symbolic integration, now its own front: **I** below.
- Next, when wanted: C4, solving.
- Later: deciding guards with no variables by intervals with rational ends (sin(1) ≠ 0,
  π − 3 > 0), so fewer are kept; today they're decided exactly or kept (O2, the user's
  choice; organization.md, "O2: the CAS's floats"). The same bounds would let a definite
  integral be exact where f is undefined only outside [a, b] (∫₁² 1/x = ln 2; C3 decision 5).
- Done 2026-11-24, planned by O4 (`numbers.md`): O4b `Poly::gcd` and O4c `solve_linear`
  modulo primes (`modular.rs`), so the gcd no longer overflows near degree 8 and `apart`
  splits 20 distinct roots (15 overflowed). Not Bareiss, which can't reach that on i128; see
  "O4b and O4c as built" in `c2-polynomials.md`. The parser's stack margin moved to O2.
- Touches: mathcore only.

**R: The model, operations vs plotting** (the user's design) → `docs/design/the-model.md`
- Done: R1, one function, many plots: the editor (`editor.md`, `file-format.md`).
- Next: R3 typed results, designed with Step 9 (O3 first). R2 named points folds into
  O3's named values (`values.md`, decision 9): a point is a named ℝ⁰ → ℝ² value.
- Later, optional: the `plot f` / `contour f` shortcut (`editor.md`, R1 decisions).
- Touches: every crate.

**M: The multivariable pass** → `docs/design/multivariable.md`
- Done: M1–M6 (the 3D box, tangents, dragging and points, gradient fields, `hessdet`,
  polish and regions).
- Open: critical points (where ∇f = 0, classified by `hessdet`'s verdict) need `solve`
  (Step 7c).

**S: Course steps** (deadline: next semester's linear algebra, ODE and analysis courses)
- Step 5 ODE systems, Step 7 analysis tools, Step 9 vectors and matrices: below.
  Step 8 complex numbers: `docs/design/complex.md` (revised by O3, `values.md`).
- Touches: every crate.

**F: Special functions** → `docs/design/special-functions.md`
- Done: all of Step 6. 6a gamma family, 6b `x!`, 6e the trig family, 6c `erf`/`erfc`
  and `beta` (Γ extension), 6d `besselJ(n, x)` for whole n (Desmos spelling), the last
  two on 2026-11-24. Later, if a course asks: `besselY`, `besselI`, `besselK` in the same
  style. Leaf functions in mathcore: safe filler between big steps. Watch: `derivative`'s
  1 MB stack margin is thin (6c's "Found"): a new arm there should not add a `?`.

**I: Integration** (from Track C's C3, made its own front 2026-11-25) → `docs/design/cas/c3-integration.md`
- Done 2026-11-25: I1 (C3), antiderivatives: `integrate(f, x)` by SIN's methods (table,
  u-substitution, parts, partial fractions; ~96% of random integrands with an elementary
  antiderivative), exact definite integrals where f and the answer are defined everywhere,
  steps recorded ("C3 as built").
- Next, when wanted: trig powers (sinᵐ·cosⁿ, tan²); a quadratic to a power (1/(1 + x²)², by
  the reduction formula); a `steps` command showing the recorded steps (decision 4);
  exact definite integrals where f is undefined only outside [a, b] (∫₁² 1/x = ln 2), with
  Track C's interval bounds.
- Touches: mathcore (cas/integrate.rs, work_out.rs, cas/canon.rs).

**D: Derivatives** (U1 and U2 from `docs/ideas.md`) → `docs/design/derivatives.md`
- Done 2026-11-25: D1, dual numbers: derivatives' values at points (gradient arrows,
  tangent slopes) from the evaluator, one direction per pass (`eval_jvp`, `gradient_at`);
  `diff` stays for formulas and is where every rule lives; no derivative at a kink, in
  both paths; gradients of `min`/`max` now draw ("D1 as built").
- Later: D2, the Jacobian as the one derivative (a design; built with Step 9 and R3).
- Touches: mathcore (numeric/, cas/calculus.rs), render (arrows, readout).

**U: UI polish**
- Bundle a math font as egui's fallback, so ℝ, →, ∇, ⚠ show (`values.md`, decision 15;
  needed before types appear in messages). The `plot f` shortcut (front R); a restricted surface's ∫∫ takes ~75 ms in a debug
  build, so slider drags stutter (`multivariable.md`, M6d).

**Ideas to weigh when their steps are designed:** `docs/ideas.md` (U1–U7: the Jacobian as
the one derivative, dual numbers, implicit = contours, …).

## Collisions

Parallel in planning, serial in shared changes: **only one front at a time changes `Expr`,
`Number` or the file format.** Known collisions:
- **`solve`**: Track C's exact solving vs Step 7c's numeric roots; critical points (M) need
  it. Decide who owns it before either builds it.
- **Complex vs exact numbers**: Step 8's design predates C1's `Number = Exact | Approx`.
- **Values with a shape**: Steps 5, 8 and 9 and R3 all ask whether a result is a scalar
  `Expr` or a value of shape (n, m): O3.

## How sessions go

How sessions have gone: the user is asked about design choices that change what they'll
see (a short question with a recommended option), then the work is test-first, verified
(fmt, clippy, the fast test tier and the full one when a step finishes, GPU screenshots when drawing changes, and looking at the images),
and recorded in its design file before it's committed. Commits only when asked, on `main`
(E1–E3 were on an `Editor` branch, merged into `main` on 2026-11-22).

When a step finishes, its details go into its design file (an "as built" note), and its line
here changes to done. A new design gets a new file in `docs/design/`, with the header the
others have (status, front, crates, dates), and a line in `docs/design/README.md`.

## Steps not yet designed

### Step 5: ODE systems (Python roadmap Step 5)

Planned in the Python ROADMAP.md (Step 5): general ODE systems in mathcore, simulations as
scene objects, Lorenz as a preset, slope fields and phase portraits. See U6: a slope field is
a vector field plotted as arrows (M4).

### Step 7: Analysis tools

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

### Step 9: Vectors and matrices

For linear algebra (DESIGN.md: vectors, matrices as transformations of the grid,
eigenvectors). Values that aren't numbers touch the parser, the compiler and plots, so this
starts with its own design write-up, like Step 8. It includes Revision R's stage R3 (typed
results: vector fields, vectors and points as values, plotted by their type).
