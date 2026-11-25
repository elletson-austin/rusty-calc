# C4: solving

Status: decided; C4a built · Front: C · Touches: mathcore (cas/solve.rs, solve.rs, cas/canon.rs, cas/factor.rs, exact/integer.rs, lang/ for `i` and ℤ), document (the `solve` command, help)
Dates: discussed and decided 2026-11-25

Track C's fourth item (`decisions.md`): exact solving. Settles the ROADMAP collision over
who owns `solve` (Track C vs Step 7c) and adds number sets (ℤ, ℝ, ℂ) to the CAS.

## Where it starts

There is no `solve`. What it builds on: `Poly` and `Poly::factor` (rational roots,
square-free parts; C2), `solve_linear` (exact, modulo primes; O4c), guards in the tree
(`Condition`, `domain.md`), Canon's exact √r (C3), and `show` printing exact results.
`=` isn't part of the expression language: plot lines split at it (`equation.rs`).

## Decisions (2026-11-25, the user's, in menus and their own words)

1. **One `solve`, exact first.** Track C owns it. It tries exact methods; where none applies
   it says so. Step 7c later adds numeric roots *inside the same `solve`*, marked
   approximate (`Number::Approx`), as Mathematica's Solve and NSolve meet in one place.
   Weighed: two names (`solve` exact, `nsolve` numeric), as Mathematica and SymPy split them.
2. **A command's printed answer.** `solve(…)` is typed in the command bar and prints its
   roots in the log; it is not an `Expr`. Roots as values (dots on plots, `r = solve(…)`)
   wait for O3's lists. So nothing in C4 collides with O3, R3 or Step 9.
3. **Typed like `integrate`:** `solve(x^2 = 2, x)`, equation first, the unknown named (never
   guessed); systems `solve(x + y = 3, x - y = 1, x, y)`. Weighed: `solve x^2 = 2 for x`
   (a command form that couldn't become a value later).
4. **Periodic answers are families, and number sets are part of the CAS.** In the user's
   words: all solutions with n "would be inputs over the field of the integers and a real
   output, so I think we should include all these different fields and take them into
   consideration in the CAS." So sin(x) = 1/2 gives
   `x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n {n ∈ ℤ}`: a ℤ → ℝ value. (ℤ is a ring, not a
   field: it has no division. O3's "field" becomes **number set**, ℤ ⊂ ℝ ⊂ ℂ; see values.md
   decision 19.) Weighed: principal values only (Maxima), or the finite set in a range.
5. **ℤ is a condition in braces**, `{n ∈ ℤ}` (typed `{n in Z}` too), a new guard kind next
   to `{x ≠ 0}` and `{x > 0}`. What `solve` prints reads back to the same tree, and Canon
   reads n's set from the guard: sin(πn) = 0, cos(πn) = (−1)ⁿ, sin(x + 2πn) = sin(x).
   Weighed: integer variables only introduced by operations (solve's n, later sum's index),
   never typed: closer to O3 decision 8, but the output wouldn't read back.
6. **The unknown ranges over ℝ, with ℂ roots noted.** O3 decision 8 (ℝ unless something
   says otherwise) holds, and the complex roots are still shown:
   `solve(x^2 + 1 = 0, x)` → `no real solutions; in ℂ: x = -i or x = i`;
   `solve(x^3 = 1, x)` → `x = 1; in ℂ also: x = -1/2 - (sqrt(3)/2)*i or …`.
   Weighed: ℂ always (Mathematica, SymPy's solveset), ℝ unless asked.
7. **Scope:** factor first (x³ − 2x = 0 → 0, ±√2: any polynomial whose irreducible factors
   have degree ≤ 2), complex roots (so `i` comes to Canon now, the `Expr` part of Step 8),
   and linear systems now (with `solve_linear`, not waiting for Step 9's matrices).

## The design (to refine when building)

**Where it lives.** `cas/solve.rs`: the solver on `Expr`s (`solve(eq: &Expr, x) ->
Result<Solutions>` with eq = lhs − rhs; `solve_system`). Top level `solve.rs`: reads the
text inside `solve(…)` (top-level commas, one `=` per equation, `parse_with` for each
side) and calls it. `document`: `Command::Solve(String)` for a line starting `solve(`,
printing `Solutions`' text in the log.

**`Solutions`:** the real roots (each an exact `Expr`, no repeats, sorted by value), the
non-real ones, families (an `Expr` in a new variable n with `{n ∈ ℤ}`), `Everything`
(0 = 0, minus guards), and what couldn't be solved exactly ("x^5 - x - 1 = 0: degree 5,
no formula"; 7c's numeric roots go here later). A root that breaks the equation's guards
is dropped: `solve(x^2/x = 0, x)` has no solutions, since x ≠ 0.

**Checked in tests, never at run time** (as C3): every root substituted back gives 0
(exactly through Canon where it can, at random points of n for families); random
polynomials built from planted roots give back exactly those roots.

## Sub-steps

- [x] **C4a. Polynomials over ℝ.** **Done 2026-11-25**; see "C4a as built" below. The command, `Solutions`, polynomials with rational
      coefficients: move to one side, simplify (keeping guards), `Poly::factor`, degree 1
      and 2 by formula with exact radicals (√8 = 2√2); a factor of degree ≥ 3 left is
      reported unsolved. Non-real quadratics are reported as "no real roots" until C4b.
- [ ] **C4b. `i` and ℂ roots.** `Constant::I` (`i` is no longer a variable name, as
      complex.md decided), Canon's i² = −1, exact a + b·i; the real compiler refuses `i`
      with a message until Step 8's ⚠. Non-real quadratic roots printed as decision 6.
- [ ] **C4c. ℤ in the CAS.** `Condition::Integer(var)` printing `{n ∈ ℤ}` (check egui's
      fonts have ∈ and ℤ; else print `{n in Z}` until front U's math font), read from
      either spelling; compiled as NaN unless n is a whole number; Canon's rules for
      sin, cos, tan at multiples of π·n and (−1)ⁿ.
- [ ] **C4d. One occurrence of the unknown.** Undo the outermost operation step by step:
      + c, · c, xᵏ (odd: one root; even: ± with rhs ≥ 0), sqrt (rhs ≥ 0, square), eᵘ and
      aᵘ (rhs > 0, ln), ln (exp), sin, cos, tan (families in n ∈ ℤ, |rhs| ≤ 1 for sin and
      cos), asin and the other inverses (rhs in their range). Later: polynomials in one
      function (e^(2x) − 3e^x + 2 = 0 as a quadratic in e^x).
- [ ] **C4e. Linear systems.** Several equations, several unknowns, each linear with
      rational coefficients: `solve_linear`; "no solution" and "infinitely many" (the
      free unknowns as parameters) reported.
- Later: symbolic coefficients (`solve(a*x = b, x)` → `x = b/a {a ≠ 0}`); Step 7c's
  numeric roots for what's left.

## C4a as built (2026-11-25)

`solve(x^2 = 2, x)` in the command bar prints `solve(x^2 = 2, x): x = -sqrt(2) or x = sqrt(2)`
in the log. `cas/solve.rs` (`solve_equation`, `Solutions`), top-level `solve.rs`
(`solve_with`: reads the call, inlines definitions; no `=` means `= 0`), `document`:
`Command::Solve` (a line starting `solve(`, any case, checked before definitions since it
has an `=`), `actions::solve`, help, a reserved name.

**How it solves:** lhs − rhs; its domain (`simplify::domain`: every piece it needs, as
guards); Canon over one denominator; the top as a `Poly` (else "can't solve … exactly
yet"); `Poly::factor`; linear factors give rational roots, quadratic ones the formula,
higher ones are listed as "not solved exactly". Each root is checked against the domain:
a condition that fails drops it (`x^2/x = 0` has no solutions), one that can't be decided
stays on it in braces. Everything solves → `every x {x ≠ 0}`. Roots print as a textbook
writes them, `(3 - sqrt(5))/2`, built directly (Canon would print `-sqrt(5)/2 + 1.5`) and
ordered by an f64 value (printing only). A number prints as everywhere else: 1/2 is `0.5`.

**Differs from the design / found while building:**

- **Canon didn't know radicals**: `sqrt(4)` stayed `sqrt(4)` and (√2)² stayed (√2)², so a
  root couldn't be checked. Canon now makes √q exact for an exact q > 0 (`radical`): the
  square part comes out and the denominator is cleared, as SymPy writes it (√8 = 2√2,
  √(1/2) = √2/2, 1/√2 = √2/2), and powers of √m reduce in every product (√2·√2 = 2,
  √2³ = 2√2). Different radicals stay apart (√2·√3, not √6); √x is untouched. A shown
  form changed (`1/sqrt(2)` now prints `sqrt(2)/2`): my choice, following SymPy, not
  asked; easy to undo (Mathematica keeps 1/√2).
- **Exact signs of a + b√m** (`quadratic_irrational_sign`): compare a² with b²m. So guards
  like x − 2 ≠ 0 at (3 ± √5)/2 are decided rather than printed. A first step toward the
  "intervals with rational ends" item, for quadratic irrationals only.
- **`Integer::square_part`** (n = k²m, trial division to 10⁶): the one home for it.
- **Quadratic factors by Kronecker's method** (`split_off_quadratics` in factor.rs): the
  planted-roots property found x⁴ + 3x³ − 3x² + 6x − 10 = (x² + 2)(x² + 3x − 5) unsolved,
  though decision 7 says any polynomial whose factors have degree ≤ 2 solves. A quadratic
  factor q has q(0) | p(0), q(±1) | p(±1); each choice of divisors is one candidate,
  sharing `factor`'s work limit. `factor(x^4 + 4)` now splits (C2's "stays" is superseded);
  x¹⁰⁰⁰ − 1 now also gives x² + 1. Cubics and up are still not split (Hensel, if ever).
- Exactness is required: `approx(2)` is refused ("solve needs exact numbers"), for Step
  7c's numeric roots later. Other variables are refused as parameters (symbolic
  coefficients are later).

**Tests:** `tests/solve.rs` (every root substituted back and expanded is exactly 0),
`simplify.rs` (`square_roots_of_fractions_are_exact`), `factor.rs`
(`quadratic_factors_are_found`), `document/tests/actions.rs` (the command, with
definitions), parse round trip. Properties: `solve_finds_planted_roots` (rational roots,
an extra real quadratic, `planted_poly`'s irreducible one counted as 2 non-real: every root
exact, in order, none missing or extra), `square_roots_square_back`. Planted bugs caught:
roots unsorted, both quadratic roots with the same sign; and the Kronecker gap above was
found by the property. Stress: `solving_is_bounded` (deepest shapes, degree 900, a
discriminant near 2¹²⁸, a quartic with no quadratic factor, (x + 1)⁶⁰ − 3): ~5 s debug.
Full tier: 945 workspace tests, 72 properties at 20,000 cases.
