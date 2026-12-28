# Designs

One file per topic: the design as written, the decisions (the user's choices marked), and
"as built" notes saying what differs and what was found. Each file starts with a header:
status, front (the letter in ROADMAP.md's "Fronts"), the crates it touches, and dates.
Files are named by topic; step ids (C2c, E3, M6d) are inside them.

| File | What | Front | Status |
|---|---|---|---|
| [the-model.md](the-model.md) | Revision R: operations vs plotting; a type is a shape (n, m); stages R1–R3 | R | decided; R1 built |
| [r3-typed-results.md](r3-typed-results.md) | R3: O3 built: one `Type` per value, styles checked by type, operations as rules on shapes, `PlotKind` as a style, ODE systems as fields, parametric surfaces, types under rows; the rule "a line draws its value in its style, and nothing else" | R | decided 2026-12-10 |
| [editor.md](editor.md) | R1's decisions, the editor, R1 plan, E1 and E3 designs | R | built |
| [file-format.md](file-format.md) | Step 2's command scripts (superseded) and E2: a file is the editor's lines | R | built |
| [frames-cameras.md](frames-cameras.md) | Step 3: frame plan and cameras as data | — | built |
| [definitions.md](definitions.md) | Step 4: definitions, sliders, parametric curves | — | built |
| [multivariable.md](multivariable.md) | M1–M6: 3D box, tangents, dragging, gradients, `hessdet`, polish, regions | M | built |
| [special-functions.md](special-functions.md) | Step 6: gamma family, `x!`, trig family, erf and beta, Bessel J | F | built |
| [odes.md](odes.md) | Step 5: ODE systems in prime notation, RK4 (Euler on request), solution curves, slopes, arrows, second order; particles on the GPU and the Lorenz demo | S | built |
| [gpu-compute.md](gpu-compute.md) | Front G: what the GPU computes (not only draws); its rules (mathcore writes WGSL text, a CPU reference and a test for each, naga checks); G1 rates as WGSL, G2 the compute pipeline, G3 a budget, G4 constants as inputs | G | G1–G5 built (G5, a map's picture, 2026-12-25); next: candidates, measured first |
| [complex.md](complex.md) | Step 8: complex numbers, opt-in | S | 8a, 8b, 8c, 8f built 2026-12-25, 8d and 8e 2026-12-27 (hue key and cursor, round 34; every surface, round 35) |
| [maps.md](maps.md) | Iterated maps: `z -> z^2 + c {\|z\| <= 2}` with `from 0 steps 200 colormap` under it, over points the user makes (`c = grid(corner, corner, n)`); Mandelbrot, Julia, orbits; a run is a GPU flow that stops | S, G | Z1–Z5 built 2026-12-25, the bifurcation diagram 2026-12-27 |
| [numbers.md](numbers.md) | O4: exact integers and fractions; one `Integer` type, better gcd and elimination; bigints (built in I3a) | O, C | built (O4a–O4c, I3a) |
| [derivatives.md](derivatives.md) | D1 dual numbers (derivatives at points, one direction per pass); D2 the Jacobian beside every derivative, chosen by measurement (decision 6) | D | D1 and D2 built |
| [values.md](values.md) | O3: what a value is: a space → a space (field^shape each side); complex in `Expr`, shapes above; naming, styles, type errors | O | decided |
| [organization.md](organization.md) | Track O: docs as a map, split mathcore, values, numbers, tiered tests, mathcore's concerns in folders; O7a map of mathcore's files; O9 (O9c map of the top) | O | O1–O9 done |
| [verdict.md](verdict.md) | O9a: one answer type `Verdict<T>` (found / none / can't tell with its reason); O9f A held integrals; O9b the completeness report | O | done |
| [analysis.md](analysis.md) | Step 7: `sum`/`product` (bounds may be the plot variable), `taylor` in powers of (x − a), piecewise in Desmos's braces, numeric roots in `solve` | S | done |
| [vectors.md](vectors.md) | Step 9a: vector functions `F(x, y, z) = (x, y, z)`, their values, arrows in 2D and 3D (grid, colored by \|F\|, `normed`) | S | done |
| [field-operations.md](field-operations.md) | Step 9b: `div`, `curl` (scalar in 2D), `grad`, `norm`, `dot`, `cross`, and `∇·F`, `∇×F`, `∇f`, `\|F\|`, `F·G`, `F×G`; results defined like 9a | S | built |
| [vectors-matrices.md](vectors-matrices.md) | Step 9, the rest: points `(2, 1)` and vectors `vector(2, 1)`, `ihat`, as values; matrices `[[1, 2], [3, 4]]`; plotting a matrix as the moved grid, `eigen`, `morph t`; slices 9c–9f | S | built (9c–9f) |
| [constrained-extrema.md](constrained-extrema.md) | Lagrange multipliers, numeric: `extrema(f, g = c)` and an `extrema on g = c` subplot (the constraint curve, max/min dots) | S | built |
| [critical-points.md](critical-points.md) | Critical points of z = f(x, y): `critical(f)` exact first (isolation, resultants), else numeric in the view; a `critical points` subplot (dots labelled max/min/saddle) | S | built |
| [display.md](display.md) | The display column: each row typeset as written by hand beside it (written form, then result); symbols typed as names (`nabla`, `theta`, `vec`, `ihat`), vectors with arrows by type, matrices `[[1, 2], [3, 4]]` or `[1, 2; 3, 4]`; the `typeset` crate; math font, syntax coloring, readable messages | U | decided |
| [view-2d.md](view-2d.md) | The 2D view's look: grey three-level graph paper, a top-right legend merged with the readout, axis numbers with a halo, 2.5 pt curves, filled contour bands with a colorbar, focus on hover | U | built |
| [equilibria.md](equilibria.md) | Equilibria of a system: `equilibria(F)` and an `equilibria` line (dots labelled by type, exact then numeric, classified by J's eigenvalues, linear centers "can't tell"); `eigenvectors` and `separatrices` lines one level deeper | S | built (round 21) |
| [cas/decisions.md](cas/decisions.md) | Track C: what it is, its three decisions, reading | C | decided |
| [cas/c1-canon.md](cas/c1-canon.md) | C1: `Rational`, `Number` in `Expr`, `Canon`, `simplify` with guards, `meaning` | C | built |
| [cas/c2-polynomials.md](cas/c2-polynomials.md) | C2: expand, `Poly`, factor, cancelling, `apart`; decisions 1–12 | C | built |
| [cas/c3-integration.md](cas/c3-integration.md) | C3: antiderivatives (`integrate(f, x)`), exact definite integrals where f is defined everywhere, SIN's methods | I (from C) | built |
| [cas/i2-trig-powers.md](cas/i2-trig-powers.md) | I2: trig powers by reduction formulas (sinᵐcosⁿ, tanᵐsecⁿ, cotᵐcscⁿ), product-to-sum; each rule cites Stewart | I | built |
| [cas/i3-risch.md](cas/i3-risch.md) | I3: the Risch algorithm, the fallback that decides (rational functions, exp and ln towers; no tan, no roots); bigints, `Poly<K>`, `RootSum`; stages I3a–I3f | I | decided; I3a–I3f built (bigints, `Poly<K>`, rational functions, the tower, ln and atan, exp) |
| [cas/c5-trig-identities.md](cas/c5-trig-identities.md) | C5: the identities simplify applies (sin² + cos² = 1 by polynomial reduction; logs of exact numbers combine) | C | built (round 22) |
| [cas/c4-solving.md](cas/c4-solving.md) | C4: `solve(x^2 = 2, x)`, exact first; ℂ roots noted; families with `{n ∈ ℤ}`; linear systems; owns `solve` (7c adds numeric roots inside it) | C | decided; C4a–C4d built |
| [cas/domain.md](cas/domain.md) | C2c′: the domain in the tree, `Expr::Guarded` | C | built |
| [cas/what-great-needs.md](cas/what-great-needs.md) | An outside assessment: three meanings of "great"; why no other CAS has `Verdict`; what `Field`'s stopping at fields costs; the gaps by blast radius (factoring first, then limits); a suggested ordering; the thesis "nothing is asserted that was not decided" | C | review — nothing decided |
| [verdict-structure.md](verdict-structure.md) | Is O9a's type carrying enough to make its claim true? Four defects (`Approximate` says nothing about rigour; `detail: String` 79×; `Found` can't say it was checked; `Undecidable`/`Unknown` unreachable, so a false reason is told today) and where reasons die on the way out (`Option` boundaries, reasons don't compose, dispatch as a cascade); the budget reported; refusals as specified test data, first | V | assessed — nothing decided |
| [confidence.md](confidence.md) | Front V (opened 2026-12-23): every answer checked, every non-answer giving a true reason. Soundness by re-checking the answer against the input with simpler code (`diff` checks Risch; factors multiply back; substitution checks roots), completeness by V1 interval Newton/Krawczyk, honesty by O9a's reasons audited; the tiers (certifying vs refuting) and the scope fence | V | V1 and V2 (the plane) built 2026-12-25 |
| [round-35.md](round-35.md) | Round 35, closed specifications for its eight tasks: trig of inverse trig, one root per index, sums; integrals by cases; known signs in V2; intervals in `solve`; `FieldMatrix<K>`; slow tails proven by Dirichlet's test; the 3D legend, `dots` under a solve row; render's tests | C, I, V, S, U, O | built 2026-12-28 |

Elsewhere in `docs/`: [history.md](../history.md) (the port, P0–P6, the old "Start
here"), [ideas.md](../ideas.md) (unifying ideas U1–U7), [python-differences.md](../python-differences.md)
(what the parity tests' `KNOWN_DIFFERENCES` mean).
