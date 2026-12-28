# Roadmap

The map of The Calcutorium: what's next on each front, and where the details live. It says
only what's current; it is rewritten freely. Designs, decisions and "as built" notes live in
`docs/design/` (one file per topic, indexed in `docs/design/README.md`); how the project got
here is `docs/history.md`. Todos.md is the feature checklist.

## Start here (as of 2026-12-28)

Most recent (2026-12-28, round 35; `docs/design/round-35.md`): trig of inverse trig as roots,
one root per index, angles at π/12, more sums; integrals of |x|, min, max and cases; intervals
in `solve`; slow tails only when proven to converge; inverses to 8×8; a legend and values in
3D, `dots` under a solve row.
What each front offers next, alphabetically (details under "Fronts"):

- **C, the CAS:** most recent, trig of inverse trig, one root per index, sums, intervals in
  `solve`, `FieldMatrix<K>` (35; no quartic: the user's call, 2026-12-24). Next: what they leave (Todos).
- **V, confidence** (opened 2026-12-23) → `confidence.md`: every answer checked, every
  non-answer giving a true reason. Most recent, a domain's edge in the plane (35).
  Next: three variables.
- **D, derivatives:** most recent, derivatives of shaped values (28). Next: none planned.
- **G, GPU compute:** most recent, a map's picture (31). Next: candidates (surfaces,
  contours, M6d's ∫∫ on the GPU), measured first.
- **O, organization:** O7/O8/O9 done; O8j tests of render's gaps (35). Next: O9b's weak areas.
- **I, integration:** most recent, integrals by cases, slow tails proven by Dirichlet's
  test (35). Next: what they leave (Todos), if wanted.
- **R, the model:** most recent, matrix functions, shape from the call site (21). Next: none.
- **S, course steps** (before next semester): most recent, the 3D legend and every
  surface's value at the cursor (35). Next: none planned.
- **U, polish:** most recent, `dots` under a solve row (35). Next: none planned.

How the project got here, including earlier versions of this section:
`docs/history.md`.

## Fronts

Each front, alphabetically: what's done, what's next, the crates it touches, and where its
details are.

**C: The homemade CAS** (for fun; nothing waits on it) → `docs/design/cas/`
- Done: C1 exact numbers and the canonical form (`c1-canon.md`); C2 polynomials: expand,
  `Poly`, factor, cancelling, `apart` (`c2-polynomials.md`); C2c′ the domain in the tree
  (`domain.md`). Decisions every step builds on: `decisions.md`.
- Done 2026-11-25: C3, symbolic integration, now its own front: **I** below.
- Now: C4, solving (`c4-solving.md`, decided 2026-11-25). Done 2026-11-25: C4a, polynomials
  over ℝ (factor first, then the formula; Canon's exact √q; quadratic factors by
  Kronecker). Done 2026-12-03: C4b, `i` and ℂ roots (`Constant::I`, Canon's exact
  a + b·i, non-real roots listed; "C4b as built"). Done 2026-12-03: C4c, ℤ in the CAS
  (`{n in Z}` guards, read as `{n ∈ ℤ}` too; Canon's (−1)ⁿ and trig at r + π·n; "C4c as
  built"). Done 2026-12-03: C4d, one occurrence of the unknown undone step by step
  (`cas/isolate.rs`; trig gives families in n; "C4d as built"). Done 2026-12-03: C4e, linear systems (`cas/system.rs`: `solve_linear`,
  then `linear::reduce`; free unknowns as parameters; "C4e as built"). Done 2026-12-04:
  C4f, symbolic coefficients (`solve(a*x = b, x)` → `x = b/a {a ≠ 0}`; quadratics with
  `{D ≥ 0}`, no ℂ roots for a symbolic D, the user's call; "C4f as built"). Done
  2026-12-04: C4g, parameters in linear systems (`cas/fraction_free.rs`: Bareiss
  elimination over Canon through `MPoly`, the one home 9d reuses; guards: the
  determinant's factors ≠ 0; "C4g as built"). Done 2026-12-05: C4h, degree 3 and up with
  parameters (`cas/solve_parameters.rs`: the gcd in x of the parameters' monomial groups
  solved over ℚ, the rest by C4f's formulas or listed unsolved; "C4h as built"). Done
  2026-12-23, round 26: C4l, roots in x that depend on parameters (`cas/mfactor.rs`,
  Kronecker's method over the parameters, factors of degree 1 and 2 in x, each proven by
  exact division; "C4l as built"); its factors of degree 3 and up done 2026-12-23, round 27
  (the sample split into its irreducibles mod a prime — distinct-degree then equal-degree
  factoring in `cas/modular.rs` — and Lagrange interpolation through the sample points;
  `MAX_FACTOR_DEGREE` 6, a scope cap. Such a factor joins `rest` unsolved: the cubic
  formula is only for rational coefficients). Done 2026-12-25, round 29: C4m, the cubic formula
  (`cas/cubic.rs`: Cardano for one real root and its ℂ pair, cosines for three), and C4n, a
  polynomial in e^x, sin, cos or a square root (`cas/one_function.rs`), both at the end of
  `c4-solving.md`. Done 2026-12-25, round 30: what C4n left (bases of one number, tan and ln,
  multiples of one angle, a·sin + b·cos = c, products, polynomials in x^k;
  `cas/one_function/`, `factored.rs`, `composed.rs`, `join.rs`); `eigen` of a matrix of
  fractions takes cubics, its vectors found modulo the factor (`matrix/eigen/vectors.rs`,
  `vectors-matrices.md`); decimals beside long exact points, and a family's dots found
  from the box (`critical-points.md`). Done 2026-12-27, round 32: a range cuts exact answers,
  quadratics with complex numbers, logs gathered into one, |u| split by sign, a monotone
  sum's one root ("Round 32's solve, as built"). Done 2026-12-27, round 33: `x^(1/2)` and
  `sqrt(x)` are one atom, trig at multiples of π/6 and π/4 is exact (`c1-canon.md`);
  families not linear in n are cut to a range, x^k = c with a complex c up to k = 8,
  `a*x*ln(x) = 0` (`c4-solving.md`). Done 2026-12-27, round 34: (b^u)^v = b^(uv) for b known
  positive, one base for perfect powers, inverse trig at textbook values (`c1-canon.md`);
  `(-2)^x = 4`, `a*2^x = 0` keeps its case a = 0 (`c4-solving.md`). Done 2026-12-28, round 35: trig of
  inverse trig, one root per index, trig at π/12 (`c1-canon.md`); a quotient of sines and
  cosines cancels (`c5-trig-identities.md`); P(k)·rᵏ and telescoping sums (`analysis.md`);
  whole intervals of solutions, `(-1)^x = 1` (`c4-solving.md`); `FieldMatrix<K>`
  (`vectors-matrices.md`).
  Next:
  a second level of cases (C4i done 2026-12-05, round 15: `cas/solve_cases.rs`, one level,
  at most 8 cases; equality guards are its cases; "C4i as built"). Done 2026-12-11, round
  17: C4j, cases nest (3 levels, 8 in all), several-parameter guards are cases, a leftover
  equation among the parameters is its own case; a cube's two non-real roots listed
  ("C4j as built"; "Listed for k = 3"). Done 2026-12-11, round 18: C4k, a root whose
  guard is decided false dropped, a parameter in a system's denominator cleared (its
  value a case), systems' cases nest as equations' do ("C4k as built").
- Done 2026-12-20, round 20: guards with no variables decided by intervals with rational
  ends (sin(1) ≠ 0, π − 3 > 0; `exact/interval.rs`, `cas/enclose.rs`, tried at 64/128/256
  bits after `Canon::exact_sign`), so fewer are kept; `solve(x - x = e)` is no solutions.
- Done 2026-11-24, planned by O4 (`numbers.md`): O4b `Poly::gcd` and O4c `solve_linear`
  modulo primes (`modular.rs`), so the gcd no longer overflows near degree 8 and `apart`
  splits 20 distinct roots (15 overflowed). Not Bareiss, which can't reach that on i128; see
  "O4b and O4c as built" in `c2-polynomials.md`. The parser's stack margin moved to O2.
- Done 2026-12-25: closed forms for sums (round 28; `analysis.md`); small numbers skip the
  heap in `gcd` (`numbers.md`, "Small numbers take a short way"; Karatsuba measured and not
  built) and Canon's maps are sorted lists (`c1-canon.md`), a quarter of the memory.
- Touches: mathcore only.

**D: Derivatives** (U1 and U2 from `docs/ideas.md`) → `docs/design/derivatives.md`
- Done 2026-11-25: D1, dual numbers: derivatives' values at points (gradient arrows,
  tangent slopes) from the evaluator, one direction per pass (`eval_jvp`, `gradient_at`);
  `diff` stays for formulas and is where every rule lives; no derivative at a kink, in
  both paths; gradients of `min`/`max` now draw ("D1 as built").
- D2: done 2026-12-05 (round 11): `jacobian(F)`, a Direct and a Jacobian path for every
  derivative operation, chosen by `derivative_paths::path` from the benchmark (formulas
  Direct; values at points by duals up to 512 points); rerun each round ("D2 as built").
- Done 2026-12-23 (the user's call), the symbolic gaps, found by probing `diff` against
  cases that ought to work ("D3, D4, D5 as built"):
  - **D3**: a jump has no derivative in the symbolic path either. `diff(floor(x))` was a
    bare 0, claiming one at every whole number, while the duals gave NaN there; decision 5
    had recorded the cause ("'x is not a whole number' has no condition yet"). The gap was
    in `Condition`, not the calculus: `Condition::NotInteger` (printed `{x not in Z}`,
    typeset `x ∉ ℤ`, read back from `not in` and `∉`) reached 14 sites, each found by the
    compiler. Two regression answers changed on purpose.
  - **D4**: min and max differentiate to a piecewise, which `diff` could already build —
    `{x < x^2: 1, x^2 < x: 2*x}`, with no value where the sides meet unless both change
    alike. `hessdet(max(x, y))` and `taylor` of a min now work. Two gaps that surfaced with
    it, fixed: a piecewise whose conditions hold no variables is decided
    (`simplify::decided_pieces`), and min/max of two exact numbers fold.
  - **D5**: implicit differentiation, `implicitdiff(F, x, y)` = −F_x/F_y guarded by
    F_y ≠ 0 (the implicit function theorem's own condition), written out while parsing like
    `hessdet`; `derivatives/implicit.rs`, `tests/implicit.rs`.
- Done 2026-12-23, round 27: **D6**, a root sum whose polynomial moves. Done 2026-12-25,
  round 28: **D7**, derivatives of shaped values (d/dθ of R(θ), entrywise; Jacobi's formula).
- Not second-order duals (the user's call, 2026-12-23): off this front's path for now. Open:
  `Dual<Interval>` for V1 and the layering it raises (`confidence.md` §5).
- Touches: mathcore (numeric/, cas/calculus.rs, lang/condition.rs, derivatives/), render
  (arrows, readout), typeset (`∉ ℤ`), app (the editor's colouring).

**F: Special functions** → `docs/design/special-functions.md`
- Done: all of Step 6. 6a gamma family, 6b `x!`, 6e the trig family, 6c `erf`/`erfc`
  and `beta` (Γ extension), 6d `besselJ(n, x)` for whole n (Desmos spelling), the last
  two on 2026-11-24. Later, if a course asks: `besselY`, `besselI`, `besselK` in the same
  style. Leaf functions in mathcore: safe filler between big steps. Watch: `derivative`'s
  1 MB stack margin is thin (6c's "Found"): a new arm there should not add a `?`.

**G: GPU compute** (opened 2026-11-25) → `docs/design/gpu-compute.md`
- What the GPU computes and hands back, not only draws; what every GPU computation shares.
  The features built on it stay on their own fronts (Step 5e's particles are S's). Its
  rules: mathcore writes WGSL text, never GPU types; every GPU computation has a CPU
  reference and a test comparing them; naga checks every text; f32, with helpers where
  WGSL is undefined.
- Done 2026-11-25: G1, a system's rates as WGSL (`OdeSystem::wgsl_rates`, built as 5e1);
  G2, the compute pipeline (`GpuFlow`, flow.wgsl; the GPU's stepping tested against
  `step_all`; built with 5e2).
- Done 2026-11-26: G3, the budget measured (with 5e4): stepping cheap at every bound,
  drawing what costs, shaders slow to compile when long; no per-frame limit needed.
- Done 2026-11-28: G4, constants as inputs: the particles' WGSL reads every defined
  constant from a buffer (`rc_constants`), so a slider drag changes numbers, not the
  shader (a tick was 8 ms for Lorenz, seconds for long rates).
- Done 2026-12-25, round 31: G5, a map's picture: a run at each point of a grid, in rounds
  of bounded work, colored by its count ("G5 as built").
- Next, candidates to measure first: surfaces and contours sampled on the GPU, M6d's
  restricted ∫∫. Not measured: a very long rate with 1,000,000 particles on a weak GPU
  (flows have no bound on their work, as pictures do).
- Touches: mathcore (numeric/wgsl.rs), app (viewport/gpu.rs), the app's tests (naga).

**I: Integration** (from Track C's C3, made its own front 2026-11-25) → `docs/design/cas/c3-integration.md`
- Done 2026-11-25: I1 (C3), antiderivatives: `integrate(f, x)` by SIN's methods (table,
  u-substitution, parts, partial fractions; ~96% of random integrands with an elementary
  antiderivative), exact definite integrals where f and the answer are defined everywhere,
  steps recorded ("C3 as built").
- Done 2026-11-30: I2, trig powers (`i2-trig-powers.md`, "I2 as built"): reduction
  formulas for sinᵐcosⁿ, tanᵐsecⁿ, cotᵐcscⁿ, odd powers too, tried after u-substitution;
  product-to-sum for two angles (`cas/trig_integrals.rs`). Not the hyperbolic mirror.
- Done 2026-12-03: 1/(ax² + bx + c)ⁿ by the reduction formula (n ≤ 16,
  `cas/quadratic_power.rs`); `steps integrate(f, x)` (`document/src/steps.rs`).
- Done 2026-12-20, round 20: exact definite integrals where f is undefined only outside
  [a, b] (∫₁² 1/x = ln 2), by the interval decider (c3-integration.md). Next (round 21):
  ∫₀¹ 1/(1 + x²)² = π/8 + 1/4, still numeric.
- Then: I3, the Risch algorithm (`i3-risch.md`, decided 2026-11-29): the fallback after
  SIN that finds the antiderivative or proves there's none, for rational functions and
  towers of exp and ln (scope revised 2026-11-29: no tan, no roots, where every system but
  FriCAS stops); log parts as ln/atan, else a `RootSum`. Done 2026-11-29: I3a homemade
  bigints (exact numbers up to 2^32768; "I3a as built"). Done 2026-11-30: I3b, `Poly<K>` over
  a `Field` (`Rational`, `ModP`), subresultants and resultants ("I3b as built"). Done
  2026-12-01: I3c1, rational functions with ln/atan log parts (`cas/risch/`, "I3c1 as
  built"), and I3c2, `rootsum` ("I3c2 as built"): the rational case complete (a decision
  procedure). Done 2026-12-01: I3d, the tower (structure theorems, ℚ constants only;
  "may have none" says why when outside the scope; "I3d as built"). Done 2026-12-02: I3e1,
  one ln or atan over ℚ(x) decided ("I3e1 as built"), and I3e2, any tower of ln and atan
  ("I3e2 as built"); I3f1, one exp over ℚ(x) ("I3f1 as built"). Done 2026-12-03: I3f2, exps
  anywhere in a tower ("I3f2 as built"). That is the whole plan
  (tan and roots out of scope). After it: I3g, e^(atan x) a monomial (round 17); I3h,
  residues of degree 3+ over a tower a rootsum over K(c) (round 18, "I3h as built").
  Done 2026-12-20, round 20: I3i, those rootsums evaluate (`numeric/root_sum.rs`: atoms,
  one generator; several only where the branch is shown continuous; "I3i as built").
- Done 2026-12-25, round 28: same-base powers merge in Canon; cbrt's antiderivatives keep
  x < 0; no division by a scale of 1 (`c3-integration.md`).
- Done 2026-12-25, round 29: trig substitution (`cas/integrate/trig_substitution.rs`):
  rational R(x) times an odd power of √quadratic, all three forms; asinh and acosh by parts;
  definite ones exact at textbook angles (`c3-integration.md`).
- Done 2026-12-25, round 30: rational functions of sin and cos of one angle (Bioche's
  rules), asin², sin(ln x), P·e^(ax)·sin bx, roots of a quotient of lines, a second
  quadratic below a root (`c3-integration.md`, "A second course's integrals").
- Done 2026-12-25, round 31: definite integrals improper at an end are exact, or proven to
  diverge, by the limit of the antiderivative (`cas/integrate/ends.rs`; "Improper at an
  end"); an integrand that divides by zero everywhere is an error.
- Done 2026-12-27, round 32: a definite integral is split at the singularities and jumps
  inside it (∫₋₁¹ 1/t diverges, ∫₋₁² |t| = 5/2), nothing is substituted where u′ = 0, and
  `inf` / `-inf` are bounds, exact or proven to diverge (`c3-integration.md`, "Infinite
  bounds, as built"). A numeric integral knows its error: `show` prints the digits it
  supports, or "can't tell" (`analysis.md`, "Numeric integrals that know their error").
- Done 2026-12-27, round 33: the split's cost cut, "no value on a whole part", e^x and b^x
  times powers of sines, P·asin^k, Dirichlet and Fresnel to `inf` (`c3-integration.md`);
  slow alternating tails summed, and constants, points and matrix entries keep their
  integral's error (`analysis.md`).
- Done 2026-12-27, round 34: split points only where a zero can be (1.5 s to 5 ms); Laplace,
  Gauss, gamma, linear Fresnel and sin²(t)/t² to `inf`; a constant part with no real value is an
  error (`c3-integration.md`); `solve`, critical points, extrema, equilibria and formulas with
  letters print only the digits their errors support (`analysis.md`).
- Done 2026-12-28, round 35: |u|, sign, min, max and cases integrated stretch by stretch
  (`c3-integration.md`, "By cases"); a slow tail gets a value only when Dirichlet's test
  proves that it converges (`analysis.md`, "Slow tails").
- Touches: mathcore (cas/integrate.rs, cas/trig_integrals.rs, work_out.rs, cas/canon.rs; I3: exact/, cas/poly.rs,
  a new cas/risch/, lang/expr.rs).

**M: The multivariable pass** → `docs/design/multivariable.md`
- Done: M1–M6 (the 3D box, tangents, dragging and points, gradient fields, `hessdet`,
  polish and regions).
- Critical points: done 2026-12-04 (round 6): `critical(f)` and the `critical points`
  line (Newton from a seed grid in the view, the second derivative test;
  `critical-points.md`, "As built"). Exact ones (round 14) and Lagrange multipliers, numeric (round 14) and
  exact (round 15, `constrained-extrema.md`), done.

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
- Open, from a code review on 2026-12-02 (a graphify graph of the repo, `graphify-out/`;
  none designed yet; the findings and the user's decisions: organization.md, "O7 and O8"):
  - O7a: CLAUDE.md's architecture block is growing into a changelog (the Risch files one
    by one), as ROADMAP.md did twice. It loads every session: move the detail to
    `cas/i3-risch.md`, keep one line per concern. Done 2026-12-05 (round 11): the block
    124 → 50 lines, its budget 136 → 60; maps in organization.md ("O7a as built") and
    `cas/i3-risch.md` ("The files").
  - O7b: the top of mathcore has no layers of its own. Cycles between its files:
    `definitions ↔ work_out`, `tangent ↔ work_out`, `lib.rs ↔ work_out`,
    `definitions ↔ equation`; in `numeric/`, `compile ↔ dual` and `compile ↔ root_sum`.
    `tests/layers.rs` checks folders only. `work_out` is becoming the hub everything knows.
    Done 2026-12-04: both exemption lists in `layers.rs` empty (`defined.rs`, `axis.rs`,
    `linearization.rs`, `numeric/scalar.rs`; "O7b as built").
  - O7c: big files with weak inner links: `cas/canon.rs` (1,416 lines), `actions.rs`
    (1,238), `render/meshes.rs` (1,133), `plot.rs` (853). `actions.rs` matters most: every
    new command passes through it.
  - O7d: `Expr`'s reach (270 edges, 38 communities): each new variant touches canon,
    calculus, compile, dual, integrate and wgsl. Exhaustive matches keep it safe; the cost
    grows with every variant.
  - O7e: the Risch scope, the user's question: is front I serving the course steps (S),
    or competing with them for the time before next semester?
  - O7f: audit the 146 `_ =>` arms in `src/` against the rule (no wildcard on our own
    enums); the ones sampled match egui events and tuples, which is allowed.
  - O7g: done 2026-12-03, I3f committed (c8445e9).
- Proposed, same review (fixes for O7 and more). Done 2026-12-03: O8a, O8b–O8d, O8e, O8g.
  - Ratchets, so the next bad thing fails a test:
    - O8a: done 2026-12-03: `document/tests/doc_budget.rs` caps CLAUDE.md (310 lines),
      its architecture block (136) and "Start here" (36); raising one is the user's call
      ("O8a as built").
    - O8b–O8d: done 2026-12-03: `document/tests/file_length.rs` (800 lines; 5 files
      listed), `wildcard_arms.rs` (151 `_ =>`, per file), ranks in `mathcore/tests/
      layers.rs` (6 exempt edges; found `parametric ↔ sampling` and `compile → root_sum →
      complex → compile`). Numbers may only fall; a fall passes without editing the list
      (the user's call). "O8b–O8d as built".
  - Types:
    - O8e: done 2026-12-03 (03db1f2): clippy's `must_use_candidate` and
      `return_self_not_must_use` for the workspace, the app opting out; ~380 attributes on
      the pure crates' functions (not on the types: `double_must_use` would object); no
      dropped results found ("O8e as built").
    - O8f, done 2026-12-05 (round 12; "O8f as built"): a `Var` type for variable names, made only by a checking constructor, in place
      of `String` (`Expr::Var`, `Diff`, `Integrate`, `RootSum`). Low priority: no bug of
      this kind is known.
    - O8g: nested work limits, checked by a test, not a parameter (the user's call,
      2026-12-03: no `&mut Budget` threaded through the work-bounded functions; the ~40
      separate limits stay, each saying what failed). A stress test in
      `mathcore/tests/stress.rs` drives integrands where limits nest (SIN's search running
      the rational Risch case per attempt, then `decide` on the tower) and holds each to a
      time bound. Done 2026-12-03 with the Risch fix (a24f501):
      `log_parts_over_big_denominators_stop_quickly`, seven cases in 1.2 s in debug; the
      worst, `x^2*ln(x)*e^x*(…)/(e^(12x) - …)`, went from 104 s debug / 20 s release to
      0.16 s / 0.03 s (the residue criterion at points first; `cas/i3-risch.md`, "Found
      by the code review").
    - O8h: done 2026-12-03: five passes through `children()` / `with_children()`; those
      that treat variants differently stay ("O8h as built").
  - Process:
    - O8i: done 2026-12-04: the parity tests are `tests/regression.rs` holding today's
      answers; `KNOWN_DIFFERENCES` and the Python scripts gone ("O8i as built").
    - O8j: done as a command 2026-12-05 (round 12): `cargo mutants-all` (aliases in
      `.cargo/config.toml`; 7,761 mutants, ~2–3 days at -j 3; gaps in
      `target/mutants/mutants.out/missed.txt`; `cargo mutants-again` after adding tests). Run
      in full 2026-12-20 (whole workspace); mathcore's and document's gaps tested ("O8j as
      built"); render, typeset and app's not yet.
    - O8k: done 2026-12-03: a "Checked by" line in 19 design files (not c4-solving,
      c3-integration, i2-trig-powers, editor, analysis' tests yet; no test that the named
      files exist).
  - Also done 2026-12-03: O7f (22 `_ =>` arms named; 7 on `Tok` and `Func` kept), O7c
    for `render/src/meshes/` (7 files).
- O9, architecture for the long horizon (2026-12-06; organization.md, "O9"): accepted,
  not designed: O9a one answer type `Verdict<T>`, O9b completeness measured, O9c
  mathcore's top level, O9d one module per command. Decided 2026-12-10: O9e `Expr`
  stays a scalar (other types beside it); O9f `Condition` in its own file (done), binding
  in one home with a no-capture property (next), "none found" goes to `Verdict` (with O9a).
  Done 2026-12-22, round 23: O9a with O9f A
  (`verdict.md`: `lang/verdict.rs`, solve's words in `cas/words.rs`), O9b (a report each
  run, the user's choice: `tests/completeness.rs`), O9c (folders per feature, the user's
  choice; "O9c as built"), O9d (`commands/`), O9f C (`lang/binding.rs`).
- Touches: the docs, the Cargo workspace, tests.

**R: The model, operations vs plotting** (the user's design) → `docs/design/the-model.md`
- Done: R1, one function, many plots: the editor (`editor.md`, `file-format.md`).
- Next: R3 typed results, with Step 9. Done 2026-12-04 with 9c: R2 named points (a
  point's `dot` line is dragged and its definition rewritten; `vectors-matrices.md`).
- Done 2026-12-03: the `plot f` / `contour f` shortcut, as the row `z = f(x, y)`, refused
  when f ignores a parameter (the user's choice; `editor.md`, "as built").
- R3 (`r3-typed-results.md`): R3a–R3d2 done 2026-12-10/11; round 17 (2026-12-11): R3d3 a
  tangent drawn whole (guards on its line), R3d4 the audit (the user's answers: no floor
  outline or ∫∫ note, arrows on z = 0, "+" writes a search's guards, contours stay
  automatic), R3e ODEs (time from the text, a named field is a system, range 0 to 10).
  Round 19: R3d5 (those answers built), R3f parametric surfaces (u, v), R3h type captions
  and `types on|off`. Round 20: R3g, so **R3 is done**: `R(θ) : ℝ → ℝ^(2×2)` evaluated,
  not drawn; `f(A) = det(A)` typed ℝ^(n×n) → ℝ by its call; named `S(u, v)` surfaces;
  and round 19's answers (region extras back, a constant row is ℝ, "+" search guards from
  the showing view). Next: none planned; open questions in Todos.md.
- Touches: every crate.

**S: Course steps** (deadline: next semester's linear algebra, ODE and analysis courses)
- Step 5 ODE systems → `docs/design/odes.md` (done 2026-11-26): prime
  notation lines (`x' = y, y' = -x`) drawn by indented `from (1, 0)`, `arrows`, `slopes`;
  RK4 (Euler on request); second order; later particles, and the Lorenz demo with its own
  panel. Done 2026-11-25: 5a, systems and stepping in mathcore (`parse_ode_with`,
  Euler/RK2/RK4, many states at once); 5b, solution curves (`from (1, 0) [for t from a
  to b] [method euler] [step h]` under a system, in 2D and 3D); 5c, the field in the
  plane as `slopes` and `arrows [normed]` (and the row's "+" menu offers them); 5d, the
  phase plane, `phase` at the end of a `from`, `arrows` or `slopes` line (decision 5).
  Next: 5e, particles on the GPU (decided 2026-11-25: mathcore writes the rates as WGSL;
  a `particles [n] [speed] [trails]` line under any system; the Lorenz panel is one flow),
  in parts 5e1–5e4, the GPU side of them front G's. Done 2026-11-25: 5e1, the rates as
  WGSL (`OdeSystem::wgsl_rates`, checked by naga; G1), the seeded generator (`Random`)
  and `seed_points`; 5e2, the `lorenz` line drawn by the GPU flow (G2): RK4, stepped only
  inside the 3D box (the user's: the range never changes by itself, a note says how to
  fit it), Play/Pause and Restart; 5e3, `particles [n] [speed] [trails [k]]` under any
  system (t allowed; one equation and `phase` in the plane), in 3D and the xy view; 5e5,
  Lorenz as a preset (decision 9: `lorenz` writes sliders, the system, its particles,
  and fits the box; the special `lorenz` line and its panel are gone; old files convert).
  5e4 (2026-11-26), performance measured on both GPUs (G3); the limits stay.
- Step 7 analysis tools, Step 9 vectors and matrices: below.
- Done 2026-12-25, round 31: Step 8's 8a, 8b, 8c and 8f (`docs/design/complex.md`: the
  complex evaluator, complex constants, a slider each for Re and Im); iterated maps as rows
  (`docs/design/maps.md`, Z1–Z5: orbits, `grid(a, b, n)`, Mandelbrot and Julia pictures, the
  `mandelbrot` preset).
- Done 2026-12-27, round 32: the bifurcation diagram (`from 0.5 steps 1000 skip 500` over a
  real grid) and a grid's fit-to-view button (`maps.md`); 8d, domain coloring of a value over
  a grid (`complex.md`).
- Done 2026-12-27, round 33: 8e, the surface |w| over the plane, coloured by w's angle
  (`plot colormap` in a 3D view; `complex.md`); a full diagram's slider tick 53 → 10 ms and
  the f32 bound of a map's count (`maps.md`).
- Done 2026-12-27, round 34: that surface's hue key and its value at the cursor.
- Done 2026-12-28, round 35: a legend row for every surface in 3D, and each one's value at the
  cursor's point (`complex.md`).
- Touches: every crate.

**U: UI polish**
- Done (round 7, 2026-12-04): the `typeset` crate (`Math`, Syntax/Expr → Math, layout
  with injected metrics); `vec`, `ihat`, `jhat`, `khat` as display marks; STIX Two Math and
  JetBrains Mono bundled; syntax coloring; readable messages; a parse error's position as
  data (`LineReading::error_at`); the 2D grid (three grey levels) and legend panel with
  values at the cursor (`display.md`, `view-2d.md`, "as built").
- Done (round 8, 2026-12-04): the display column (document's `Display`, made with the
  reading; the app's one painter `typeset_paint.rs`; the sidebar 700 pt wide, the user
  kept it) and the legend's formulas typeset (`display.md`, `view-2d.md`, "as built").
- Done (round 9): vectors as columns (with 9c); `|F|` as ‖F⃗‖ (already, via round 8's
  `rewrite_fields`; a test); `taylor`'s exact fractions print `x^2/2`, not `0.5*x^2`.
- Done (round 15): typed Greek characters, 2D equal scales (`range equal|stretch`),
  #151617, focus on parametric curves (`view-2d.md`, `display.md`).
- Done (round 18): a solution's legend entry spaced before "from"; focus for ODE
  solutions and contours (a contour's level lines; `view-2d.md`); a plot refused for a
  sum with moving bounds says so. Next: `view-2d.md`'s "Still open".
- Done 2026-12-27, round 33: names of points and equilibria keep off the axes' numbers and
  the dots (`equilibria.md`, "Where the names go").
- Done 2026-12-27, round 34: a hovered curve's marks are placed with the names.
- Done 2026-12-28, round 35: `dots` under a solve row; a listed point's numbers known to fewer
  digits than their units print `1.2e+02` (`display.md`).
- Open: the `plot f` shortcut (front R); a restricted
  surface's ∫∫ takes ~75 ms in a debug build, so slider drags stutter (`multivariable.md`,
  M6d; front G may take it).

**Ideas to weigh when their steps are designed:** `docs/ideas.md` (U3–U7: implicit =
contours, graphs as parametric surfaces, …; U1 and U2 were taken up as front D).

## Collisions

Parallel in planning, serial in shared changes: **only one front at a time changes `Expr`,
`Number` or the file format.** Known collisions:
- **`solve`**: settled 2026-11-25 (C4 decision 1): Track C owns it, exact first; Step 7c
  adds numeric roots inside the same `solve`. Critical points (M) need it.
- **`i` and ℤ in `Expr`**: C4b and C4c add `Constant::I` and the `{n ∈ ℤ}` guard, the
  `Expr` part of Step 8; front C holds `Expr` while they're built.
- **Complex vs exact numbers**: Step 8's design predates C1's `Number = Exact | Approx`.
- **Values with a shape**: Steps 5, 8 and 9 and R3 all ask whether a result is a scalar
  `Expr` or a value of shape (n, m): O3.
- **The RK formulas have two homes** (5e decision 6): `numeric/ode.rs` (S) and the WGSL
  stepping template (G). A change to a method changes both, and G's tests compare them.
- **A new `Func` or `Node` kind reaches the GPU**: `numeric/wgsl.rs` matches exhaustively,
  so the compiler points there; it is written for the GPU or refused (G1).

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

### Step 7: Analysis tools

Done 2026-12-04 (round 5): `docs/design/analysis.md`, its "as built" notes (the entries
below are the old sketch; the design file wins: piecewise in Desmos's braces, sum bounds
may be the plot variable). Open: the plot doesn't yet say why a sum past 100,000 terms has
no value; numeric roots as dots; closed forms for sums; antiderivatives of piecewise.

- [x] **7a. `sum(f, n, a, b)` and `product(f, n, a, b)`** for the Analysis course (partial
      sums, convergence). `Expr` variants with a bound variable, like `Integrate`: whole-number
      bounds, a fixed maximum term count (a cost like `integrate`'s), `diff` goes inside
      the sum. Plotting `y = sum(x^n/n!, n, 0, 10)` beside `e^x` shows convergence.
- [x] **7b. `taylor(f, x, a, n)`**: the degree-n Taylor polynomial of f about a, worked
      out with `diff` while parsing (like a definition, so the compiler never sees it). Plot
      it beside f; a slider on n shows the approximation improving.
- [x] **7c. `solve`**: roots of f(x) = 0 in a range (sign changes, then bisection and
      Newton), and intersections of two curves. A command that prints the roots; later,
      dots on the plot. See U7: interval arithmetic makes "no root in here" a guarantee.
- [x] **7d. `piecewise(cond, a, b)`** and comparisons (`x < 0`), for analysis
      counterexamples (|x|-like corners, jump discontinuities). Curves already break at
      jumps; `diff` works piece by piece.

### Step 9: Vectors and matrices

For linear algebra (DESIGN.md: vectors, matrices as transformations of the grid,
eigenvectors). First slice, 9a, decided 2026-12-03: vector fields `F(x, y, z) = (x, y, z)`,
their values and arrows (`docs/design/vectors.md`), done 2026-12-04 (round 5). 9b field
operations (`field-operations.md`): done 2026-12-04 (round 6), div, curl, grad/`nabla`,
norm/`|F|`, dot, cross, results defined like 9a. Values that aren't numbers touch the parser, the compiler and plots, so this
starts with its own design write-up, like Step 8. It includes Revision R's stage R3 (typed
results: vector fields, vectors and points as values, plotted by their type). That
write-up is `vectors-matrices.md` (decided 2026-12-04): slices 9c–9f, then D2. 9c done
2026-12-04 (round 9): points and vectors as values (`shaped.rs`), `dot`/`arrow [from Q]`
lines, dragging a named point ("9c as built"). 9d done 2026-12-05 (round 10): matrices
as values (`matrix.rs`; `[[1, 2], [3, 4]]` or `[1, 2; 3, 4]`, at most 8×8; `A*B`, `A*v`,
`det`, `inverse`, `transpose`, `rref`, `rank`, `A[i, j]`; "9d as built"). Next: 9e.

**V: Confidence in an answer** (opened 2026-12-23, the user) → `docs/design/confidence.md`
- What it is: every answer the program gives is one it has checked, and every question it
  cannot answer comes back with a true, specific reason. Extends O9a's `Verdict` from "says
  which kind it is" to "has been checked" and "is telling the truth about why". Formal
  methods only where they are cheap; the scope fence is `confidence.md` §6 (no proof
  kernel, no CAD past two variables, no verifying mathcore itself).
- Three legs: **soundness**, re-checking an answer against its input with simpler code than
  produced it (`diff` checks Risch's antiderivative, factors multiply back, substitution
  checks roots, critical points, Lagrange points and equilibria — the catalogue is §3, and
  `cas/modular.rs` already practises it for unlucky primes); **completeness**, V1 (one
  variable done, round 29) turning numeric roots from "found some" into `Coverage::All` (§5, mostly
  built already: `enclose.rs` evaluates over intervals, `calculus.rs` gives f′, Sturm gives
  an independent count); **honesty**, auditing O9a's reasons for coverage and truthfulness
  (§4, half built; O9b's report is the metric).
- The answer type itself: `verdict-structure.md` (four defects, and where reasons die on
  the way out). Measured 2026-12-23: `Reason::Undecidable`/`Unknown` are never constructed,
  so a Richardson-class question is told "not built here (yet)", which is false; 79 refusals
  carry a free-text `detail: String`; 41 `Option`-returning answer paths in `cas/`.
- Done 2026-12-23: `Undecidable`/`Unknown` reachable. `CantTell::cannot_decide_zero` picks
  a zero test's reason from what the number is built from (Richardson's class; Schanuel for
  exp/ln or π with e; decidable-but-unbuilt for the algebraic, π alone and e alone), used by
  `stationary.rs`'s three "can't be decided" sites. Before it a Richardson-class question
  was told "decidable, but not built here (yet)", every word of which was false
  ("4.4 as built"). Gap left: Γ, erf, Bessel, floor, inverse trig have no procedure and no
  theorem, so they keep `OutsideScope`.
- Done 2026-12-23, round 27: the refusals file (§7), the net and the metric. Done
  2026-12-25, round 28: `Rigour` (§4.1). Done 2026-12-25, round 29: V1 for one variable
  (`cas/certify.rs`: a numeric search proven complete says "all the roots in …" or "no roots
  in …", §5 "V1 as built"); `eigen` answers with a `Verdict` (`verdict-structure.md` §5.1).
  Done 2026-12-25, round 30: V1 where a domain ends inside the range (`sqrt(x) = cos(x)`
  over −10..10; `cas/enclose/inside.rs`), and cbrt, floor, ceil and sign enclosed; and
  `Cause` (`lang/cause.rs`): a refusal's cause is a type, its reason and words follow from it
  (`verdict-structure.md`, "4.2 as built"). Open there: §4.3 `Checked`, §5.2, §6.
  Done 2026-12-25, round 31: V2, critical points and equilibria in the plane proven to be
  all of them (`cas/certify/plane.rs`, `critical/proven.rs`; "V2 as built").
  Done 2026-12-27, round 33: roots on a domain's edge, and x·ln x at 0 (`certify/edge.rs`;
  "A root on the edge"). Done 2026-12-27, round 34: roots at corners of |u| and ∛u
  (`certify/corner.rs`), an edge no halving ends at carved at once. Done 2026-12-28, round 35: in
  the plane, a box cut to its domain's signs ("Known signs clip"). Next: three variables.
- Open (the user's call): checks at runtime or in the suite only; a failed check panics or
  degrades to `CantTell`; whether `simplify` is refuting-only forever (Richardson).
- Touches: mathcore (every module that answers), document (the rows that show reasons).
