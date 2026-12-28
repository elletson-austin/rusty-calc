# Round 35: what each agent builds

Status: built · Front: C, I, V, S, U, O · Touches: mathcore, render, document, app
Dates: decided and built 2026-12-28

The full specification of round 35's eight tasks. **It is closed**: what isn't written here
isn't decided, and no agent decides it. "The user" marks the user's own choices
(2026-12-28); the rest was settled by the coordinator from the existing decisions, before
any agent started. "As built" notes go in the topic files named in each section, not here.

## What building it changed

Answers given while it was built, each also in its topic file's "as built" note:

- **C1:** `solve(sin(atan(x)) = 1/2, x)` keeps its family: `solve` can't do u/√(u² + 1) = t.
- **C3:** a prime that also has a power with letters goes into it (`sqrt(6)*2^x` is
  `sqrt(3)*2^(x + 0.5)`): one form for every grouping needs that.
- **I1:** poles are breakpoints too (`abs(1/x)`). Typed cases stay as written where one
  formula serves each. `steps` starts with the split (the user: "yes, start steps with that split line").
- **I2:** 1.35 s became 0.29 s, not 0.1; together with C1 the integral has an answer, -19.079438.
- **S1:** a range's end may be any exact number without letters (`0 ≤ x ≤ pi`).
- **S4:** no words were added: it says "can't solve … exactly yet", as without the range.
- **M1:** `inverse` answers for 7×7 and 8×8 of fractions (the user); a few determinants of
  very large fractions that were "too big" have an answer; the f64 inverse is 0.17 µs slower.
- **Q:** the sign of h′ is also read from its leading term. `sin(t)/(t + cos(t)/9 + 1)` keeps its
  value; the ones that lost theirs are listed in `analysis.md`.
- **P2:** a root with a letter in a condition gets no dot, so `(x - 1)*(a^2 + 1) = 0` draws
  none; a curved family is listed by solving again over the sampled window.

## Rules for every agent

1. **Stop and ask** (the user). Anything visible or shared that this file doesn't settle goes
   to the coordinator: a printed form, a word, a message, what is in scope, a limit's value,
   a public type or signature, a file another agent owns, a regression line that changes for a
   reason not listed here. Commit what is sound, send the question to `main` with the
   options, and go on with another item of your section that doesn't depend on it.
2. **Yours to choose:** private names, how code is laid out inside your own files, and which
   tests to add beyond those listed. Nothing else.
3. **"Out" means out.** An item under "Out" isn't built, even if it looks easy. Suggest it in
   the report.
4. **An example that comes out differently** from this file is a question, not a new example.
   The examples hold the mathematics and the form; if only the order of terms differs because
   the printer already orders them so, keep the printer's order and list it in the report.
5. **This file is wrong somewhere?** A false claim, or a rule that can't be sound: say so and
   stop on that item. Don't repair the design yourself.
6. Existing limits stay as they are. New loops get the limits written here.
7. Every answer keeps decision 4 (`cas/decisions.md`): the answer, "none" only when proven,
   or "can't tell" with its reason. Losing an answer the program gives today is a question,
   except where this file lists it.

Merge order: C, I, V, S, M, Q, P, T.

## C: simplify and sums

Owns `cas/canon.rs`, `cas/canon/`, `cas/identities.rs`, `cas/identities/`, `cas/sums.rs`, and
in `cas/simplify.rs` only the call sites of those. Notes: `c1-canon.md`,
`c5-trig-identities.md`, `analysis.md` ("Closed forms for sums").

### C1. Trig of inverse trig (the user: roots, everywhere)

Always applied, in `canon/rules.rs`, not only when shorter:

| | sin | cos | tan |
|---|---|---|---|
| asin u | `u` | `sqrt(1 - u^2)` | `u/sqrt(1 - u^2)` |
| acos u | `sqrt(1 - u^2)` | `u` | `sqrt(1 - u^2)/u` |
| atan u | `u/sqrt(u^2 + 1)` | `1/sqrt(u^2 + 1)` | `u` |

- **Domain:** `sin(asin(x))` is `x {-1 ≤ x ≤ 1}` and so is `cos(acos(x))`, by the existing
  guard machinery (what disappeared must still be defined). Where the root already says it,
  no guard is written twice. atan needs none.
- **Size:** two of the forms write u twice, so a nest would double at each level. The rule
  applies only when u has at most 40 nodes; above that the call stays as written. A stress
  case nests `sin(atan(…))` 40 deep.
- An argument with `i` in it is left alone.
- **Expected:** `solve(cos(atan(x)) = 0, x)` becomes "no solutions" (it lists a family no n
  meets); `solve(sin(atan(x)) = 1/2, x)` becomes `x = sqrt(3)/3`. If either doesn't follow
  from the rule alone, ask: `solve` is S's.
- **Out:** sec, csc, cot of an inverse; multiples (`sin(2*atan(x))`); the inverse outside
  (`asin(sin(x))`); sinh and its family.

### C2. Angles at π/12 (the user)

`trig_at_textbook_angle` takes every multiple of π/12, for the same six functions:
sin(π/12) = (√6 − √2)/4, cos(π/12) = (√6 + √2)/4, tan(π/12) = 2 − √3, tan(5π/12) = 2 + √3,
sec(π/12) = √6 − √2, csc(π/12) = √6 + √2, and the rest by symmetry. The inverse functions and
`isolate/angles.rs` read the same table, so `atan(2 - sqrt(3))` is `pi/12` and `solve` gives
those angles too: that is wanted.

- **Printed** `(sqrt(6) - sqrt(2))/4`. Today that sum prints as `-(sqrt(2) - sqrt(6))/4`. So:
  a sum of exactly two terms, numbers and roots of numbers only, one positive and one
  negative, is printed with the positive one first and no minus pulled out. No other sum
  changes.
- **Out:** π/8, π/5, π/24 and finer.

### C3. One root per index (the user)

A product of numeric powers with number exponents has one form however it was grouped:

1. Factor each base into primes (`Integer::trial_limit`; a base that doesn't factor fully
   within it stays one opaque factor, as today).
2. Add the exponents of each prime. Take out whole parts, so each is in [0, 1).
3. Primes whose exponents have the same denominator d in lowest terms go under one root:
   N = Π pᵃ, written N^(1/d); d = 2 is `sqrt(N)`.
4. The existing rule for perfect powers then writes 4^(1/3) as `2^(2/3)`, 243^(1/6) as
   `3^(5/6)`.

| in | out |
|---|---|
| `sqrt(2)*sqrt(3)` | `sqrt(6)` |
| `sqrt(6)/sqrt(2)` | `sqrt(3)` |
| `3^(1/3)*sqrt(3)*12^(1/3)`, any grouping | `3*2^(2/3)*3^(1/6)` |
| `10^(1/3)*4^(1/3)` | `2*5^(1/3)` |
| `12^(1/3)`, `18^(1/3)`, `sqrt(6)` | unchanged |

- **Out:** `cbrt(…)` calls (they stay their own function, `cbrt(2)*cbrt(3)` stays); exponents
  with letters (`sqrt(2)*2^x` stays `2^(x + 0.5)`); π and e; sums under a root.

### C4. A quotient of sines and cosines cancels as a whole

`cos(x)^2/(1 - sin(x))` is `sin(x) + 1 {sin(x) ≠ 1}`. For one argument u: write even powers of
one of the pair by the other (both ways round), and if top and bottom then share a polynomial
factor (`Poly`'s gcd), cancel it. All four pairs of `FAMILIES`. Taken only under C5's
decision 2 (shorter, no more terms, no higher degree), with the cancelled factor as a guard.
Likewise `sin(x)^2/(1 + cos(x))` is `1 - cos(x) {cos(x) ≠ -1}`. The guard is printed in
whatever form the existing guard code gives that condition (`{sin(x) - 1 ≠ 0}` is fine).

- **Out:** `sin(x)/(1 - cos(x))` (nothing cancels); several arguments in one quotient.

### C5. Sums

Both as today's closed forms are: `{n < lo: 0, …}` in `floor(n)`, only when a bound has a
free variable, `MAX_NODES` and `MAX_TERMS` unchanged, checked against counting.

- **P(k)·rᵏ**, P a polynomial of degree at most `MAX_POWER`, r free of k: the
  antidifference Q(k)·rᵏ, Q by undetermined coefficients. r = 1 as for the geometric sum
  today. `sum(k*2^k, k, 1, n)` is 2 + (⌊n⌋ − 1)·2^(⌊n⌋ + 1) for n ≥ 1. A denominator power
  counts: `sum(k/2^k, k, 1, n)`.
- **Telescoping rational functions**: the denominator splits over ℚ into distinct linear
  factors (none repeated), and within each class of roots differing by whole numbers the
  partial fractions' coefficients (`apart`) add to 0. Roots at most 32 apart.
  `sum(1/(k*(k + 1)), k, 1, n)` is 1 − 1/(⌊n⌋ + 1); `sum(1/(k*(k + 2)), k, 1, n)` too.
  The lower bound must be an exact number, proven past every root; otherwise it stays a sum.
- What prints is what `simplify` makes of the formula; no print rule is added.
- **Out:** repeated roots (1/k²), logarithms that telescope, Gosper, products.

## I: integrals

Owns `cas/integrate.rs`, `cas/integrate/` except `ends/infinity.rs` (Q), `cas/enclose.rs`,
`cas/enclose/` except `tape.rs` (V). `integrate.rs` has 773 of 800 lines: new code goes in new
files under `integrate/`. Notes: `c3-integration.md`.

### I1. |u|, min, max, sign and cases (the user: always as cases)

Tried **only when today's methods found nothing**, so no answer given today changes.

1. Write the integrand as cases: |u| is −u where u < 0 and u elsewhere; sign u is −1, 1;
   min(a, b) is a where a < b, else b; max(a, b) is b where a < b, else a; cases keep their
   conditions as written.
2. The breakpoints are the exact roots of what decides (u, a − b, the sides of a condition).
   All must be found and put in order, and be at most 8.
3. Each piece is integrated by the existing methods. One piece without an antiderivative:
   the whole has none found, with that piece's reason.
4. **Constants.** The leftmost piece has none. Each next piece gets the constant that makes F
   continuous at the breakpoint. Where F has no finite limit on either side there, or where
   the integrand has no value on a whole stretch between, the next piece starts again with
   none.

| in | out |
|---|---|
| `integrate(abs(x), x)` | `{x < 0: -x^2/2, x^2/2}` |
| `integrate(abs(x - 1), x)` | `{x < 1: x - x^2/2, x^2/2 - x + 1}` |
| `integrate(sign(x), x)` | `{x < 0: -x, x}` |
| `integrate({x < 1: x, x^2}, x)` | `{x < 1: x^2/2, x^3/3 + 1/6}` |
| `integrate(min(x, 1), x)` | `{x < 1: x^2/2, x - 1/2}` |
| `integrate({x < 1: x, x > 2: x^2}, x)` | `{x < 1: x^2/2, x > 2: x^3/3}` |
| `integrate({x < a: x, x^2}, x)` | `{x < a: x^2/2, x^3/3 + a^2/2 - a^3/3}` |

- Never `x*abs(x)/2`: cases, also in the definite form.
- A breakpoint with a letter only when it is the only breakpoint.
- **Definite:** with number bounds, exact, by the pieces between them
  (`integrate(max(x, x^2), x, 0, 2)` is 1/2 + 7/3 = `17/6`). With a letter in a bound, F(b) − F(a)
  when F is shown continuous on all of ℝ: `integrate(abs(x), x, 0, a)` is
  `{a < 0: -a^2/2, a^2/2}`. Otherwise as today.
- **Out:** infinitely many breakpoints (`floor(x)`, `abs(sin(x))`, `min(sin(x), cos(x))`)
  without bounds: refused as today.

### I2. The slow case

`integrate(floor((sin(x) - atan(pi))*abs(exp(pi))), x, 0, 1)` takes 1.3 s in release, and
stays unanswered. Find the cause and remove it; under 0.1 s is the aim. A cutoff that turns
any answered integral into an unanswered one is not allowed. If the cause can't be removed,
report the profile.

### I3. Constants with no real value

`atanh(c)` for |c| ≥ 1, `acosh(c)` for c < 1, and tan, sec, cot, csc at a proven pole
(`pieces.rs`, `at_a_pole`) are errors, as `ln(cos(4))` is, in the existing words: "the
integrand has no real value: atanh(3) has none". `ln` of an
argument that `simplify` makes exactly 0 or negative too (`ln(sin(1)^2 + cos(1)^2 - 1)`), and a
square root of one it makes negative (√0 has a value). An undecided one stays.

## V: proofs in the plane

Owns `cas/certify/plane.rs`, `cas/enclose/tape.rs`, `critical/proven.rs`. Must not touch
`cas/certify.rs`, `cas/stationary.rs`. Note: `confidence.md`, a section after "V2 as built".

**The case:** the critical points of ln x − x²/2 + y² are "can't tell", because 1/x is read on
both sides of 0. The answer is one point, (1, 0), a saddle, and "all".

**The rule: known signs clip.** The function's domain says things like x > 0. Each condition
`u > 0` or `u ≥ 0` of `domain` becomes a fact, and wherever the tape has a node that is u or −u
(same canonical form) its range over a box is cut to that side of 0, closed at 0. A node cut
to nothing means the box has no point of the domain: no zero in it. So 1/x over a box [−1, 2]
is read over [0, 2], and is in [1/2, ∞).

- **Only to exclude.** A clipped range may show that a box holds no zero. Claiming a zero
  (Krawczyk) still needs the function to have a value on the whole box, unclipped, as today.
- `u ≠ 0` gives no fact. Conditions the tape can't hold give no fact.
- Limits (5,000 boxes, 300,000 operations) unchanged. Measure searches without a domain
  before and after: no slower than 5%.
- **Still "can't tell", and tested as such:** ln(x² + y²) − x at the origin, a zero on the
  view's edge, degenerate zeros.
- **Also required:** `sqrt(x)*y - x`, `x*ln(x) + y^2` over ±10: right, or "can't tell"; never
  a wrong "all".
- **Out:** the other items under "What it leaves"; three variables.

## S: solve

Owns `cas/solve*.rs`, `join.rs`, `words.rs`, `factored.rs`, `one_function.rs` and its folder,
`isolate.rs` and its folder, `stationary.rs`, `certify.rs`, `solve_call.rs`; and in
`app/src/solved_math.rs` one match arm for the new `Piece`. Note: `c4-solving.md`.

### S0. First, alone in its commit

Split `isolate.rs` (781 lines) into files under `isolate/`. Nothing else changes.

### S1. Intervals beside roots (the user: the same form everywhere)

`Solutions` gets one public field:

```rust
/// Whole intervals of solutions, left to right, none touching another or holding a root.
pub intervals: Vec<Span>,
pub struct Span { pub lo: Option<End>, pub hi: Option<End> }   // None: no end that way
pub struct End { pub at: Expr, pub included: bool }
```

`everything` stays for a set that isn't a list of intervals.

- **When a set is written as intervals:** its conditions are only comparisons in the unknown,
  each linear in it, with exact number ends and no letters. Then they are intersected into
  one `Span`: `abs(x) = x` is `x ≥ 0`, no longer `every x {x ≥ 0}`; over −2..5 it is
  `0 ≤ x ≤ 5`. This holds in cases too: `for a = 0: x > 0`.
- **Kept as today:** `every x` (all of ℝ), `every x {x ≠ 0}`, and any set with another
  condition or a letter.
- **Joining:** touching or overlapping spans merge; a root inside one is dropped, as is one at
  an included end; a root at an excluded end closes it. A span with equal ends is a root, and
  an empty one is nothing. An order that can't be decided: no claim, refused as today.
- **Printed** by position among the roots, joined with `or`: `0 ≤ x ≤ 1 or x = 3`,
  `x = -2 or x ≥ 0`, `x < 0 or x > 2`. A new `Piece::Span(Condition)` carries the comparison.
- **With families:** an answer that would need both spans and families is refused as today.
- **Readers:** `judge` (a span is something listed), `solve_range` (cuts spans),
  `solve_cases` (a span counts where `everything` does), `stationary` (a span is
  `EveryValueIsRoot`), `words`, `join`.
- Regression lines with `every x {x ≥ 0}` and the like change; list each in the commit.

### S2. Several |u|

The sign split (`solve_methods.rs`, at most 3 different |u|, not nested) may list a sign
choice in which every x solves, as the span where its signs hold, when every u is linear with
exact number coefficients. Otherwise as today.

- `abs(x) + abs(x - 1) = 1` is `0 ≤ x ≤ 1`; `abs(x) + abs(x - 2) = 2` is `0 ≤ x ≤ 2`;
  `(abs(x) + abs(x - 1) - 1)*(x - 3) = 0` is `0 ≤ x ≤ 1 or x = 3`;
  `(abs(x) - x)*(x + 2) = 0` is `x = -2 or x ≥ 0`.

### S3. Base −1

`(-1)^u = 1` is u = 2n, `(-1)^u = -1` is u = 2n + 1, n ∈ ℤ, and any other exact number is "no
real solutions" (domain.md: a negative base needs a whole exponent). So `(-1)^x = 1` is
`x = 2*n {n in Z}` and `(-1)^(2*x) = 1` is `x = n {n in Z}`. If solving u = 2n for x needs a
second whole number, refused as today.

### S4. A letter in a range search

`solve(x^x = a, x, 0, 5)` says "Unknown variable(s): a". It should say what the call without a
range says, with the words that exist for it: `solve can't solve -a + x^x = 0 exactly yet
(numeric roots need values for the parameters)`.

- **Out:** `max` and `min` in `solve`, `sqrt((x - 1)^2) = x - 1`, nested |u|, intervals with
  letters, anything about roots in ℂ. `solve(cos(atan(x)) = 0, x)` is C's.

## M: matrices

Owns `matrix/`, `cas/linear.rs`, `cas/fraction_free.rs`, `cas/system.rs`, `cas/modular.rs`, the
new files below, and in `numeric/measured.rs` only the function `inverse` (P owns the rest).
Reads `cas/cubic.rs`. Note: `vectors-matrices.md`.

### M1. `FieldMatrix<K>` (the user: the full type)

`Matrix` is already the public matrix of expressions, so the new type is
`cas/field_matrix.rs`, `pub(crate) struct FieldMatrix<K: Field>`, not exported. The second real
uses exist: elimination is written four times today.

- **Methods:** `reduced` (reduced echelon form, its pivot columns, the row swaps' sign and the
  pivots), `determinant`, `inverse`, `rank`, `null_space`, `solve`. Only those with a caller
  outside the tests: one that ends up without a caller is left out and named in the report.
- **The pivot is chosen by the caller** (a function from a column's candidates to one of them),
  because the fields differ: first nonzero (fractions, primes), largest size (floats), a
  constant before any other (modulo a polynomial).
- **When an entry can't be divided by**, the result says which entry, so the caller can tell a
  number too big from one without an inverse (`eigen/vectors.rs` splits its factor there).

| K | replaces |
|---|---|
| `Rational` | `linear::reduce`, `nullspace`, and `gauss_jordan` over fractions |
| `ModP` | `gauss_jordan` modulo a prime |
| a new private `Residue` (a `Poly` modulo f) in `matrix/eigen/` | `kernel` in `eigen/vectors.rs` |
| `f64` | `inverse` in `numeric/measured.rs` |

- `impl Field for f64` goes in `numeric/float_field.rs`: a result that isn't finite is `None`,
  its size is 1. `exact/` stays free of floats.
- A matrix whose entries are all exact fractions takes `det`, `inverse`, `rref` and `rank` from
  `FieldMatrix<Rational>`; on overflow, and with any letter or root, from
  `fraction_free::reduce` as today. That stays: Bareiss is what keeps letters small.
- `linear.rs`'s public functions keep their names, signatures and limits, and call the type.
- **No answer changes**: every regression line stands, and random matrices (n ≤ 6, entries
  ±9 and fractions) are compared old against new, with times. Slower by more than 10% on
  any of them is a question.
- **Out:** the 2×2 and 3×3 formulas in `critical/`, `equilibria/` and `eigenvalues3`; D2's
  Jacobian; `MPoly` or `Canon` as K.

### M2. Eigenvectors of a cubic

For a root of the three-cosine formula, an entry with cos²φ is also written with
cos²φ = (1 + cos 2φ)/2, collected. The existing choice of the shortest form then picks; on a
tie, today's form stays. Nothing else about vectors changes. If no matrix in the tests gets a
shorter vector, build nothing and report the numbers.

## Q: slow tails

Owns `numeric/alternating.rs`, `numeric/adaptive.rs`, `numeric/quadrature.rs`,
`numeric/bounded.rs`, `cas/integrate/ends/infinity.rs`, a new `cas/integrate/ends/fades.rs`, and
the one-line `mod` and re-exports needed to reach it from `numeric/`. Note: `analysis.md`,
"Slow tails".

**Decided (the user): can't tell unless proven.** `integrate(sin(t)*(1e-9 + 1/t), t, 1, inf)`
diverges and prints 0.62471 today. The lobes' sum is given only when the integral is **proven
to converge**, by Dirichlet's test:

f(t) = g(t)·sin φ(t) or g(t)·cos φ(t), and beyond some point φ′ > 0, φ → ∞, and h = g/φ′ is
monotone and tends to 0. (Then ∫ f = ∫ h(t(φ)) sin φ dφ converges.)

- φ → ∞ and h → 0 by `infinity.rs`'s `limit`; φ′ > 0 and the sign of h′ beyond a cut by its
  `inside`. A sum of such terms converges when each does.
- **The check is on the expression**, before it is compiled for the rule, and only once the
  adaptive rule has failed and the sum is about to be tried, so ordinary integrals cost
  nothing more. A constant known only to within an error in f: not proven.
- Not proven: "can't tell", with the reason the adaptive rule already gives. No new words.
- The sum's own error bound stays an estimate, as every numeric integral's is.
- **Must keep their values:** from 0 or 1 to inf, sin(t)/(t + √t), cos(t)/ln(t + 2), sin(t²)/(t + 1),
  sin(t)/√t, t·sin(t)/(1 + t²), and `sin(t + 1/t)/(t + 1)`. One of these that can't be proven is a
  question, not a loss to accept.
- **May become "can't tell"** (the user knows): `sin(t)/(t + cos(t)/9 + 1)`, where g isn't
  monotone. List every other case found.
- `falls_far_out` goes, since the proof replaces it.
- **Out:** the adaptive rule itself; tails that aren't slow.

## P: plots and display

Owns `crates/app` except the arm S adds, `crates/document`, `crates/render/src`, and
`numeric/measured.rs` except `inverse`, with `critical/measured.rs`, `constrained/measured.rs`,
`equilibria/measured.rs`. `actions.rs` (798), `display.rs` (781) and `reading.rs` (771) are near
800 lines: new code in new files. Notes: `complex.md`, `display.md`, `view-2d.md`.

### P1. A legend and values in 3D (the user: every surface at that point)

- **The legend** is shown in 3D whenever a surface is drawn, hovering or not: a row each for
  every visible `PlotKind::Surface` (graphs, tangent planes, parametric ones) and every
  modulus surface, in the document's order, its color and formula, `MAX_LEGEND_ROWS` as in 2D.
- **Hovering:** the nearest surface under the cursor gives (x, y). Those found by the cursor
  are the graphs z = f(x, y), tangent planes, and modulus surfaces. A dot marks the point on that
  surface only. The header is 2D's, `x = 1.20,  y = 0.50`, rounded to what a pixel shows.
- **Each z = f(x, y) row** then shows its z at that point, written as the 2D legend writes a
  surface's value; undefined there or outside its restriction: the 2D legend's sign for no
  value. A row of any other kind (x = f(y, z), parametric) shows no value.
- **A modulus row** keeps today's key, and its value line when it is the one hovered.
- Not hovering a surface: no header, no values, no dot.
- Work: `value_under`'s limits (1000 steps, fewer for a slow function, none if too slow).
- The test that says no other plot has a legend in 3D changes on purpose. Screenshots at both
  scales, looked at.
- **Out:** contours, curves and points in the 3D legend; picking parametric surfaces.

### P2. `dots` under a solve row (the user: the solve row itself draws nothing)

A new style line, `dots`, indented under a row that is a `solve(…)` call, offered by that row's
"+" and by nothing else. The solve row still draws nothing. The model is `critical points`:
`Style::Dots`, a `PlotKind::Roots`, `Subplot::Roots`, saved as its word, in `PIECES`.

- **Where:** a dot for each real root r, at (r, the right side's value at r), the left side's
  if the right has none. So `x^2 = 2` has dots at (±√2, 2), and f(x) = 0 on the x axis.
- **In the xy view only**; nothing in 3D or the other planes.
- **Which:** listed roots, a family's members in the view, and a numeric search's roots over the
  view, following it as the row's answer does. At most 100; past that the first 100 from the left,
  and the note "only the first 100 roots are drawn".
- **Looks:** a plain dot in the line's color, no word beside it. The legend row's formula is the
  solve call; no value.
- **Notes on the line:** roots with letters: "roots with letters in them aren't drawn"; no real
  root: "no roots to draw here".
- **Errors:** a system: "dots draws one equation's roots; line N is a system". An unknown that
  isn't x: "dots draws roots in x; line N solves for t". Under anything else: `styles::check`'s
  kind of message, "dots draws the roots of a solve row".
- Any other style under a solve row keeps today's message.
- S's intervals don't exist on this branch: draw nothing for them. The coordinator adds
  the note "intervals of solutions aren't drawn" at the merge.

### P3. Digits short of the units

A listed point's coordinate, value, multiplier or eigenvalue (critical points, extrema,
equilibria) known to two digits prints `1.2e+02`, not `120`, as `show` does. The count comes
from `supported_digits`: the `Option<f64>`s in `Told` become `Option<(f64, usize)>`, and
`document/src/held.rs` writes them.

- **Out this round:** `solve`'s numeric roots and a formula's coefficients (`show a*x`).

## T: tests of render

Owns only new files: `crates/render/tests/mutants_regions.rs`, `mutants_readout.rs`,
`mutants_curves.rs`, `mutants_extrema.rs`. (Typeset, the plan before, was finished on 2026-12-23.)
Note: `organization.md`, after "O8j round 25 as built".

- Tests for `src/readout.rs` and `src/meshes/`'s `regions.rs`, `curves.rs` and `extrema.rs`,
  which the mutation runs never covered. `cargo mutants` isn't installed
  here and must not be installed: read each function and test every branch, bound, sign and
  operator whose change nothing today would notice, against values worked out by hand.
- **No change outside those files.** A test that shows a bug is marked `#[ignore]` with the
  reason, and the bug reported.
- `readout.rs` is also P's to edit: test what 2D shows today, which P doesn't change.
- Report, per file, what is covered, and what was left and why.
