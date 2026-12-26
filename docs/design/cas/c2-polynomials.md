# C2: polynomials

Status: built (C2a–C2e; O4b, O4c) · Front: C · Touches: mathcore (canon.rs, poly.rs, factor.rs, simplify.rs, apart.rs, linear.rs, modular.rs)
Dates: designed 2026-11-23, built 2026-11-23 to 2026-11-24; O4b, O4c 2026-11-24
Checked by: `mathcore/tests/expand.rs` (C2a), `poly.rs` (C2b), `factor.rs` (C2c), `apart.rs` and `linear.rs` (C2e); `properties.rs` (`expand_keeps_the_value`, `expand_is_idempotent`, `expand_follows_the_algebra`, planted roots and partial fractions); `stress.rs` (huge inputs); unit tests in `mathcore/src/cas/modular.rs`, `mpoly.rs`.

The C2 design and plan with C2a–C2c as built, then (moved here from where they sat after C2c′) decisions 1–12, C2d and C2e as built. C2c′, the domain in the tree, is in domain.md. Poly::gcd overflowing around degree 8 (C2d as built) and the solver overflowing with about 15 distinct roots (C2e as built) were fixed by O4b and O4c (at the end). Moved from ROADMAP.md word for word.

#### C2 design (written 2026-11-23; the user took every recommendation the same day)

**The idea in one line:** a `Canon` is already a polynomial: a sum of number × product of
atoms, with like terms collected. So **expanding is done in `Canon`** (a group raised to a
positive whole power stops being an atom and gets multiplied out), and only the algorithms
that *divide* polynomials (gcd, roots, factoring, partial fractions) get a new type: a
**dense polynomial in one variable with exact coefficients**, `Poly`. This replaces the
item's "sparse polynomial type (monomial → rational)": `Canon` is that sparse many-variable
form already, and every division algorithm here is about one variable, where a plain list of
coefficients is the easiest thing to picture.

**What the user sees:** three new functions, worked out while parsing like `approx` and
`hessdet` (so they work in `show`, in formulas that plot, and inside other formulas):

```text
show expand((x + 1)^3)          x^3 + 3*x^2 + 3*x + 1
show factor(2*x^3 - 2*x)        2*x*(x - 1)*(x + 1)
show factor(4*x^2 - 4*x + 1)    (2*x - 1)^2
show factor(x^2 - y^2)          (x - y)*(x + y)
show apart(1/(x^2 - 1))         1/(2*(x - 1)) - 1/(2*(x + 1))
show factor(x^2 - 2)            x^2 - 2              (over the rationals: √2 is solve's)
show (x^2 - 1)/(x - 1)          x + 1 {x ≠ 1}
y = expand((x - 2)^4)           plots the expanded quartic
```

**C2a: expanding** (in `canon.rs`, plus a public `expand(&Expr) -> Result<Expr>`):

- A product's groups with positive whole powers are multiplied out, term by term; a power
  (G)^n by repeated multiplication. It reaches everywhere: inside calls (`sin((x+1)^2)` is
  `sin(x^2 + 2*x + 1)`), inside numerators. **Denominators stay as written**
  (`1/(x + 1)^2` stays: expanding a denominator only makes it harder to read; that's
  Mathematica's `Expand` too).
- Approximate coefficients are fine (they multiply like any `Number`). A coefficient that
  overflows i128 turns approximate, C1's rule: (x + 1)^130's middle terms are past 10^38.
- **Bounded:** before each multiplication, |a| · |b| terms is checked against a limit
  (5 000, the same as the longest sum `to_expr` prints) and the power against the same
  count, so `expand((x + y + z)^100)` (5 151 terms) is a `MathError` ("expanding gives
  more than 5 000 terms") at once, never a long wait.

**Printing factored results**, a change to C1's canonical form that factoring needs:

- A whole expression that is a number times one sum stays a product: `2*(x + 1)` is no
  longer rewritten to `2*x + 2` (else `factor` could never print its content). Inside a
  bigger sum it is still distributed, which is what made `x + 1 − (x + 1)` cancel.
- Each group prints with whole coefficients, sharing out the term's number: canonically
  (2x − 1)(3x + 1) is 6·(x − 1/2)·(x + 1/3); it prints as `(2*x - 1)*(3*x + 1)`, with what's
  left of the 6 (here 1) in front. Today only a lone group gets this (`clearing`). The same
  in denominators: `1/(2*x + 1)`, not `1/(2*(x + 1/2))`.
- Consequence (parity): a derivative that is a number times a sum prints factored
  (`diff((x + 1)^2)` is `2*(x + 1)` where it was `2*x + 2`). One `KNOWN_DIFFERENCES` entry.

**C2b: `Poly`** (new `poly.rs`; nothing visible):

- `Poly { coeffs: Vec<Rational> }`, lowest power first, no trailing zeros (so the zero
  polynomial is empty and equal polynomials are equal values). `Poly::of(&Canon, var)`:
  `None` unless every term is an exact number times a whole, non-negative power of `var`
  (anything else, another variable, `sin(x)`, an approximate coefficient, isn't a
  polynomial in `var` with exact coefficients). `to_canon` goes back.
- Operations: add, multiply, `div_rem` (exact: rationals divide), derivative, evaluate,
  **content and primitive part** (the rational c with p = c · q, q having whole coprime
  coefficients and a positive lead), **`gcd`** (Euclid, made primitive at each step so
  the numbers stay small), and **square-free factoring** (Yun's algorithm: gcd(p, p′)
  splits p into s₁ · s₂² · s₃³ ⋯ with every sᵢ having no repeated roots).
- Every arithmetic step is checked (`Rational::checked_*`); an overflow gives `None`, and
  each caller says what that means (for `factor`: that part stays unfactored).
- **Bounded:** degree at most 1 000 (`of` refuses past it); Euclid takes at most deg p
  steps; Yun at most deg p gcds.

**C2c: `factor`** (`factor.rs`):

1. **Common factor**, any number of variables: the content of the coefficients and the
   lowest power of each atom (`6*x^2*y + 4*x*y` → `2*x*y*(3*x + 2)`).
2. If what's left is a polynomial in **one variable**: square-free parts (C2b), then each
   part's **rational roots** by the rational root theorem: a root p/q has p dividing the
   constant term and q the lead (of the primitive polynomial, whole coefficients), so the
   candidates are finite; each found root r = p/q divides out (q·x − p) by synthetic
   division. Divisors come from trial division, so it's **bounded**: a coefficient past
   10^12 (trial division past 10^6) only tries ±1 and the divisors found below 10^6.
3. A **quadratic** left over: rational roots were already found, so it's irreducible over
   the rationals, and **stays** (decision 1: `factor` works over the rationals only).
4. Degree ≥ 3 with no rational root stays as it is: `x^3 + x + 1`; also `x^4 + 4` stays,
   though it is (x² + 2x + 2)(x² − 2x + 2) (finding quadratic factors of a quartic is
   Kronecker's method or Hensel lifting: later, if ever). *Changed by C4a (2026-11-25):
   quadratic factors are found by Kronecker's method, so `x^4 + 4` splits; cubics and up
   still aren't (`c4-solving.md`, "C4a as built").*
5. **Two variables, homogeneous** (every term the same total degree, like x² − y²,
   x³ + y³, x² + 2xy + y²): set y = 1, factor in x, put y back into each factor. Cheap and
   covers the textbook cases. Other many-variable polynomials (x² + xy + x + y =
   (x + 1)(x + y)) only get step 1.

`factor` never fails on a polynomial: whatever can't be done stays unfactored, and the
answer is always equal to the input. Anything that isn't a polynomial is factored as a
fraction, numerator and denominator separately (`factor((x^2 - 1)/(x^2 + 2*x + 1))` is
`(x - 1)*(x + 1)/(x + 1)^2`; cancelling is simplify's job, C2d). Approximate
coefficients: a `MathError` ("factor needs exact numbers").

**C2d: cancelling and matching** (decisions 2 and 3):

- `simplify` cancels the gcd of a numerator and denominator that are polynomials in one
  variable (or homogeneous in two): `(x^2 - 1)/(x - 1)` is `x + 1 {x ≠ 1}`, the guard
  coming from the cancelled factor as C1d's guards already do. Bounded by `Poly`'s limits;
  past them, nothing cancels.
- `meaning` compares **expanded** canonical forms: `(x + 1)^2` and `x^2 + 2x + 1` are the
  same plot, and so are `sin(2(x + 1))` and `sin(2x + 2)` (needed now that `2(x + 1)` stays
  a product). If expanding passes the term limit, it compares the unexpanded forms (two
  huge equal formulas are then just different plots: harmless).

**C2e: partial fractions** (`apart`, decision 4):

- `apart(f)` when f has one variable, `apart(f, x)` otherwise (like `diff`); the other
  names must not appear (no parameters, in C2).
- Steps: f = p/q with exact coefficients; divide (quotient + r/q, deg r < deg q); factor q
  (C2c) into linear and quadratic factors with multiplicities; if any factor of degree ≥ 3
  is left, a `MathError` ("can't split: x^3 + x + 1 doesn't factor here"). Then the
  numerators: one unknown per coefficient (A/(x − a)ᵏ, (Bx + C)/(x² + bx + c)ᵏ), matched
  by solving a **linear system over the rationals**, Gaussian elimination, exact. One
  method for every case (cover-up only does distinct linear factors), and C4 needs the
  same solver (it goes in `linear.rs`, ready for Step 9's matrices).
- Bounded: deg q ≤ 30 (a 30 × 30 system).

**Tests first** (mathcore):

- The oracle at random points for `expand`, `factor`, `apart`: same value.
- **Exact checks, stronger than the oracle:** expanding is a decision procedure for
  polynomial identities, so `expand(factor(p)) == expand(p)` exactly, and `apart`'s
  answer put over one denominator equals the input exactly.
- Properties with planted answers: build p as a product of random (a·x − b)^k and a random
  irreducible quadratic, expand it, factor it: every planted root is found with its
  multiplicity. gcd(p·r, q·r) is a multiple of r; gcd divides both; square-free parts
  have gcd(s, s′) = 1; `expand` and `factor` are idempotent; `div_rem` gives
  a = b·q + r with deg r < deg b.
- Stress: `(x + 1)^1000`, `(x + y + z)^100` (refused fast), coefficients near i128's
  edge (overflow leaves things unfactored, never wrong), a constant term of 10^30
  (the divisor bound), degree-1 000 gcds, `apart` with deg q = 30.
- Plant bugs (one per algorithm) and check they're caught at 200 000 cases with fresh seeds.

**Plan:**

- [x] C2a `expand`, and the two printing changes to `Canon` (a number times one sum stays;
      groups print with whole coefficients). **Done 2026-11-23**; see "C2a as built" below.
- [x] C2b `Poly`: arithmetic, `div_rem`, content, gcd, square-free. **Done 2026-11-23**;
      see "C2b as built" below.
- [x] C2c `factor`: common factor, rational roots, quadratics, homogeneous two-variable.
      **Done 2026-11-23**; see "C2c as built" below.
- [x] C2c′ the domain in the tree (decision 11): design first (the node, its printing and
      reading `{…}` inside a formula, compile, diff, Canon, simplify, meaning), for the
      user's review; then `expand` and `factor` return it when Canon cancelled something.
      **Done 2026-11-24**; see "C2c′ as built" below.
- [x] C2d `simplify` cancels gcds and keeps the expanded form when strictly smaller,
      except when `show`'s line is a `factor`/`expand` (decision 12).
      (`meaning` by expanded form was done early, in C2a.) **Done 2026-11-24**; see
      "C2d as built" below.
- [x] C2e `apart` and the exact linear solver. **Done 2026-11-24**; see "C2e as built" below.
      **C2 is complete.**

**C2a as built** (2026-11-23). As designed, except where the design was wrong about the
code, or a test found something:

- **Limits.** The design said 5 000 terms is "the longest sum `to_expr` prints"; it isn't:
  `MAX_DEPTH` is 100, so a printed sum holds about 100 terms (`(x + 1)^97` is the biggest
  binomial that prints). So: 5 000 terms is the limit while expanding (checked before each
  multiplication of two sums), plus a **work limit of 20 000 pairs of terms** for the
  whole expansion, and `expand` returns an error when the result is too long to write
  out. The work limit is needed because `meaning` expands every plot it compares: with
  2 000 000, `(x + 1)^1000` took 6 s in a debug build; now every hostile case takes under
  0.1 s. 20 000 is twice what the costliest printable expansion needs.
- **Overflow.** `(x + 1)^130` was the planned test, but its biggest coefficient (about
  9.5·10^37) fits an i128, and 131 terms don't print. The test is `(x + 10^20)^2`, which
  prints `x^2 + 2e20*x + approx(1e40)`: only the overflowed coefficient is marked. An
  exact power past i128 written as one, like `10^200`, is kept as a power atom (C1), so
  `expand((x + 10^200)^2)` is exact: `10^400 + 2*10^200*x + x^2`.
- **Denominators** are left entirely alone, insides included (`1/((x + 1)^2 + 1)`
  stays). Everywhere else expanding reaches inside calls, powers, `diff` and `integrate`.
  A whole-number power past i64 of a sum is refused (too many terms), not left silently
  unexpanded.
- **When a number times one sum stays a product** (decision 5), exactly: c·(group) stays
  when c isn't ±1 and c/m isn't ±1, where m is the group's whole multiplier (the lcm of
  its denominators). So `2*(x + 1)` stays, `(2*x + 1)*1` and `(x + 1/2)^1` are sums.
  Consequences: `(4*x + 4)/2` prints `2*(x + 1)`, and `(2*x + 2)*y/y` simplifies to
  `2*(x + 1) {y ≠ 0}` (both are products). A group's printed number is shared out only
  while it and the multipliers stay below 10^12, so reading the print back never nears
  i128's edge (`1e20*(x + 1/3)` prints as it is).
- **Decision 5 makes the canonical form depend on grouping, in one case** (found by the
  200 000-case runs; **the user accepted it**, 2026-11-23, over backing decision 5 out or
  re-factoring every sum): a sum that cancels back down to a number times one sum.
  `2(x + 1) + (y − y)` is `2*(x + 1)`, but `(2(x + 1) + y) − y` is `2*x + 2`, since the
  group was multiplied out inside the bigger sum. Plots are unaffected (`meaning`
  compares expanded forms); only printed results differ. `canon_ignores_grouping`
  allows exactly this: equal expanded, and one side a product.
- **`meaning` by expanded form** (C2d's item) was done here, since without it `2(x + 1)`
  and `2x + 2` stopped being the same plot. A form too big to expand (or print) is
  compared unexpanded.
- **No parity entry was needed**: no fixture case is a number times one sum.
- **Found, not fixed (C1, before C2):** for an exact number a past i128, `a*a` turns
  approximate (the product rule) while `a^2` stays an exact power atom, so the canonical
  form gives the same value two forms. The 200 000-case runs found it through
  `expand_follows_the_algebra`, which now skips results with numbers past i128.
- **For C2c:** with the ±1 rule, `factor(1 - x)` built through `Canon` prints `-x + 1`
  (−1 times a group distributes); `factor` will need its own result printing for a lone
  negated factor if it should show `-(x - 1)`.

**C2b as built** (2026-11-23). `poly.rs`, as designed, except:

- **The variable is a canonical atom, not a name** (C2 decision 8 came after the design):
  `Poly::of(&canon, &x)` and `to_canon(&x)` take x as a `Canon` that is one atom alone
  (`x`, `pi`, `sin(x)`), and `None` otherwise. `Atom` stays private to `canon.rs`, which
  gets the small bridge (`coefficients_in`, `from_coefficients`); `Poly` itself only knows
  coefficient lists. C2c will need "the one atom that appears" from `Canon`: not built yet.
- **Every way of making a `Poly` keeps the degree at most 1 000**, not only `of`: `new`
  refuses past it and `checked_mul` returns `None` (so the limit is an invariant of the type).
- **Public API:** `Poly::{new, zero, constant, of, to_canon, coeffs, degree, lead, is_zero,
  checked_add, checked_sub, checked_mul, checked_scale, div_rem, derivative, eval,
  primitive, gcd, square_free}`, `Neg`, `Poly::MAX_DEGREE`, and `SquareFree { content,
  parts }` (p = content · s₁ · s₂² ⋯; a multiplicity no root has is the part 1; the last
  part is never 1). Public, not crate-private, so the tests in `tests/` can reach it, as
  `Canon` is.
- **Content** is gcd(numerators)/lcm(denominators), sign of the lead: no numerator is
  multiplied up, so only the lcm can overflow.
- **Tests:** `tests/poly.rs` (examples), eight properties in `properties.rs` (values,
  `div_rem`, primitive parts, gcd with a planted common factor, square-free parts multiply
  back and are square-free and coprime, planted multiplicities are found, round trip
  through `Canon`, wide coefficients give `None` never a wrong answer), clean at 200 000
  cases. Stress: degree-1 000 products, divisions, gcds and a thousand-round Yun, and
  Fibonacci polynomials (Euclid with growing coefficients) until they overflow: 0.6 s in a
  debug build. Six planted bugs (one each in `div_rem`, `derivative`, `primitive`, `gcd`,
  Yun, `to_canon`): every one caught by the examples and by the properties.
- **Found on the way (a C2a test, not the code):** fresh seeds failed
  `expand_keeps_the_value` on `atan(((pi − approx(3.8158))^3)^3)`: expanding inside the
  atan gives terms near 4·10^5 that cancel to −0.03, so floats lose about 9 digits. The
  expansion is right; the test's allowance (`magnitude`) only looked at the top level. It
  now follows lost digits through `atan` (one to one) and `exp` (a factor 1 + δ), the two
  functions `algebraic_expr` uses. Clean at 200 000 cases.

**C2c as built** (2026-11-23). `factor.rs`, `factor(f)` worked out while parsing like
`expand`, and `Poly::factor` → `PolyFactors { content, factors: Vec<(Poly, u32)> }`. As
designed, except:

- **A sign on one factor alone stays a sum** (the user's choice, 2026-11-23, over making
  Canon keep `-(x - 1)`): `factor(1 - x)` shows `-x + 1`, `factor(2 - x^2)` shows
  `-x^2 + 2`. With anything else in the product, the sign goes out front as decision 9
  says: `-(x - 1)*(x + 1)`, `-2*(x - 1)`, `-(x - 1)^2`. Canon is unchanged.
- **Factors print in Canon's order**, not by degree: `(x^2 + 1)*(x - 1)*(x + 1)`,
  `(x^2 - x*y + y^2)*(x + y)`, `sin((x + 1)^2)*(x + 1)`.
- **Only the top is expanded** before factoring (`Canon::expanded_on_top`): what's inside
  an atom is left alone, so `factor(sin(x^2 - 1))` is itself and
  `factor(sin((x + 1)^2)*x + sin((x + 1)^2))` keeps `sin((x + 1)^2)` whole.
- **Over one denominator, term by term:** each term is multiplied by the common
  denominator *before* anything is multiplied out, so 1/(x + 1) meets its own (x + 1)
  and cancels (done the other way, the x + 1 was spread into terms and never met).
  `1/(x + 1) + 1/(x - 1)` is `2*x/((x - 1)*(x + 1))`.
- **Nothing cancels between numerator and denominator:** when a factor is both above and
  below, the two halves print apart (`(x - 1)*(x + 1)/(x + 1)^2`); otherwise one product.
  `show` then simplifies: `x - 1 {x + 1 ≠ 0}`.
- **The rational-root search has a work limit** besides the divisor bound: 100 000 units,
  one per candidate looked at and deg + 1 per candidate evaluated, plus a cheap test first
  (q − p divides p(1), q + p divides p(−1)). A lead and constant with 6 720 divisors each
  at degree 1 000 finish in a fraction of a second.
- **When the square-free parts overflow** (a gcd with p′ multiplies big coefficients),
  the roots are looked for in p itself, each divided out as often as it goes:
  (x − 3)(x² + 10^30) still finds x − 3.
- **A number kept as written (2^1000, approx(1e300)^2) is no variable:** factoring only
  reads a polynomial in real atoms, so `x^2 - 2^1000` stays.
- **Too long to print is an error**, like `expand`: `factor(x^1000 - 1)` gives
  (x − 1)(x + 1) and a 500-term factor.
- **Bridge in canon.rs:** `term_views` (each term as coefficient + (factor, power), a group
  given as the sum inside), `Canon::product`, `Canon::sum`, `is_polynomial_atom`,
  `expanded_on_top`. `Atom` stays private.
- **Tests:** `tests/factor.rs` (examples), seven properties (Poly factors multiply back
  and are primitive and distinct; planted roots found with multiplicity; wide coefficients
  never wrong; the value kept; expand(factor(p)) == expand(p) exactly; idempotent;
  planted linear forms in x and y come back linear), stress (degree 1 000, thousands of
  divisors, i128's edge, the deepest fractions; `everything` now runs expand and factor
  on every hostile shape). Five planted bugs (multiplicity off by one, the p(1) test with
  q + p, homogeneous powers swapped, no clearing of denominators, lowest powers ignoring
  terms without the atom): each caught by the examples and, separately, by the
  properties. The examples caught a real one of these (the last) on the first run.

**Found while building C2c, not fixed (for the user):**

- **Holes Canon cancels are lost by `factor` and `expand`.** Both read their input
  through `Canon::of`, which makes x/x 1 without a guard (C1d's guards come from
  `simplify`, not `Canon::of`). So `y = expand(x^2/x)` or `y = factor(x^2/x)` plots x
  with no hole at 0, though `y = x^2/x` has one; and `factor(factor(f))` cancels the two
  halves that `factor(f)` kept apart. Pre-existing in `expand` (C2a). Fix options: keep
  the input unchanged when guards would appear (as `diff` does), or multiply the lost
  factors back in as `p/p`.
- **C2d's decision 6 would undo `factor` in `show`:** `simplify` keeping the expanded
  form when strictly smaller turns `(x - 1)*(x + 1)` (7 nodes) back into `x^2 - 1`
  (5 nodes), so `show factor(x^2 - 1)` would print `x^2 - 1`. Decide before C2d: e.g.
  `show` prints an explicit `factor`/`expand` as given, or decision 6 only applies when
  no factoring was asked for.
  (Both decided: C2 decisions 11 and 12 below.)

**Decisions** (2026-11-23; the user took the recommendation on each):

1. **`factor` works over the rationals only.** `factor(x^2 - 2)` stays `x^2 - 2`, as in
   Mathematica, SymPy and Maple, so `factor` has one clear meaning (no step invents
   numbers that weren't there). Roots like √2 come from C4's `solve`. (The original C2
   item planned the quadratic formula; dropped.)
2. **`simplify` cancels common polynomial factors**, keeping the hole as a guard:
   `(x^2 - 1)/(x - 1)` is `x + 1 {x ≠ 1}`. Track C decision 1 carried one step further.
3. **`meaning` compares expanded forms:** `(x + 1)^2` and `x^2 + 2x + 1` are the same plot
   ("already plotted", `remove`). C1e left this for C2.
4. **Partial fractions are `apart`** (Mathematica's and SymPy's name), over `partfrac`.

More decisions, the same day (made in a menu; the user took every recommendation):

5. **A number times one sum, as the whole expression, stays a product:** `2*(x + 1)` is no
   longer rewritten to `2*x + 2`, so `factor` can show its content. Inside a bigger sum
   it is still distributed (`x + 1 − (x + 1)` still cancels). Derivatives print factored
   where this applies (`diff((x + 1)^2)` is `2*(x + 1)`): one parity entry.
6. **`simplify` tries the expanded form and keeps it only when it is strictly smaller**
   (fewer nodes): `x*(y + 1) - x*y` → `x`, `(x + 1)^2 - x^2` → `2*x + 1`, while
   `(x + 1)^2` stays itself. Expanding is bounded by C2a's term limit; past it, the
   unexpanded form is kept. The user asked, and it holds: **typed lines never change**;
   this only reaches printed results (`show`, derivative text, D), guards, and which
   lines are the same plot. Goes in C2d.
7. **`expand` splits fractions into terms**, as Mathematica's `Expand`: a denominator is a
   factor like any other, so `expand((x + 1)^2/x)` is `x + 2 + 1/x` and
   `expand((x + 1)/(x + 2))` is `x/(x + 2) + 1/(x + 2)`. No special case.
8. **`factor` works in any single atom**, not only a variable: the polynomial is read in
   the one atom that appears, so `factor(sin(x)^2 - 1)` is `(sin(x) - 1)*(sin(x) + 1)`.
   Steps 2–4 of C2c say "one atom" for "one variable"; the homogeneous trick (step 5)
   likewise works in two atoms.
9. **Signs go out front:** every factor starts with a positive term, so
   `factor(1 - x^2)` is `-(x - 1)*(x + 1)` (Mathematica's choice, and how `Canon`
   already makes a group's lead positive).
10. **An expanded coefficient past i128 turns approximate**, C1's rule, on the user's
    condition that it is **explicitly marked**: every such coefficient prints as
    `approx(…)`, so an inexact result can never pass for exact. A test pins it
    (`expand((x + 1)^130)` prints `approx(` on exactly the overflowed coefficients and
    reads back as the same form).
**C2d as built** (2026-11-24). `simplify.rs`, as designed, except:

- **Cancelling is per term, per atom, by the gcd** (`cancelled`): in each term the
  factors above and below the bar that are polynomials in the same one atom are multiplied
  out, and `Poly::gcd` divides both. Only the common part goes; the rest keeps its written
  form: `(x^3 - x)/(x^2 - 2*x + 1)` is `(x^2 + x)/(x - 1)`, not factored. Works in any
  atom (`(sin(y)^2 - 1)/(sin(y) - 1)` is `sin(y) + 1 {sin(y) - 1 ≠ 0}`) and term by term
  in a sum. Not inside calls or powers (only the top-level terms), and the homogeneous
  two-variable case (in the design) isn't built: x² − y² over x − y stays.
- **Guards came for free:** the cancelled factor's nonzero piece is missing from the
  result, so C2c′'s `lost` reports it (`(x^2 - 1)/(x - 1)` is `x + 1 {x - 1 ≠ 0}`). When a
  guard is too long to print (x^500 − 1's 498-degree factor), the input stays as it is
  rather than lose its hole.
- **The smaller form** (decision 6) compares `size` of the canonical form printed and of
  its full expansion; ties keep the canonical form (`x*(x + 1)` stays).
- **`show` (decision 12):** `simplify_keeping_form` skips decision 6, used when the whole
  line is one `factor(…)` or `expand(…)` call (`asks_for_a_form` in actions.rs).
  `factor(x^2 - 1) + 1` is simplified as usual (`x^2`).
- **No parity entry was needed**, and no screenshot changed (hessdet's D reads as before).
- **Found, not fixed: `Poly::gcd` overflows early.** Euclid's coefficients grow even made
  primitive each step: two degree 7 and 8 polynomials with fractions like 1219/18 already
  pass i128, so nothing cancels there (by C2b's design: `None`, never a wrong answer). A
  modular gcd (work mod primes, rebuild by the Chinese remainder theorem) would fix it;
  for the user to decide. The planted-factor property skips cases whose gcd overflows.
- **Tests:** examples in `tests/simplify.rs` and `document/tests/actions.rs`
  (`show_keeps_the_form_asked_for`), properties `a_planted_common_factor_cancels` (the
  factor multiplied into both, else Canon cancels it alone), `the_smaller_form_is_never_bigger`,
  `simplify_keeps_the_value_of_fractions`; stress `cancelling_is_bounded`. Three planted
  bugs (nothing cancels, the bottom not divided, ties expanded): all caught by the
  examples, the first two by the planted-factor property. Clean at 200 000 cases.


**C2e as built** (2026-11-24). `apart.rs` and `linear.rs`, as designed, except:

- **Canon prints in textbook order** (the user's choice, 2026-11-24, asked when `apart`'s
  first results came out `-1/(2*(x + 1)) + 1/(2*(x - 1))`): terms with no denominator
  first, as before; then terms with one, by the denominator's atoms in order, a lower
  power of the same one first; a shared denominator by the numerator. So
  `apart(1/(x^2*(x + 1)))` is `-1/x + 1/x^2 + 1/(x + 1)`. `Product::cmp` decides "has a
  denominator" first and then walks the atoms **once** (a first version walked twice,
  once per part, which doubles at every level of nesting: the deepest stress trees timed
  out). No other test, parity fixture or screenshot changed.
- **`apart(f)` / `apart(f, x)`** is worked out while parsing like `factor`; any other
  variable is refused ("would be a parameter"); `show apart(…)` keeps its form (decision
  12 extended). What Canon cancelled reading the input stays a condition (C2c′):
  `apart(x/(x*(x - 1)))` is `1/(x - 1) {x ≠ 0}`. Reading the fraction reuses factor's
  `over_one_denominator`.
- **The solver** is Gauss–Jordan over `Rational` (`solve_linear`, at most `MAX_UNKNOWNS`
  = 64 unknowns): `None` when singular or on overflow, never a wrong answer.
- **Found, not fixed: the system overflows early.** 15 distinct linear factors already
  pass i128 in the elimination (q/(x − k) has coefficients near 15!), so `apart` says
  "the numbers got too big", though the design's limit is degree 30. Repeated factors
  ((x + 1)^30) are fine. The cover-up rule (A = r(a)/q′(a) for a simple root a) would
  avoid it for distinct roots; the design chose one method for every case, so it's for
  the user to decide (with `Poly::gcd`'s early overflow, C2d: both are i128 limits).
- **Tests:** `tests/apart.rs`, `tests/linear.rs`, `show_keeps_the_form_asked_for`;
  properties `partial_fractions_add_back_up` (planted denominators: each part times q
  written as its factors, multiplied out, adds back to p exactly; strict: no error
  allowed) and `linear_systems_give_back_a_planted_solution` (any solution solves; a
  diagonally dominant system, also with its rows reversed so swaps are needed, must give
  the planted one); stress `partial_fractions_are_bounded`. Four planted bugs (no row
  swaps, a quadratic's numerator swapped, powers off by one, no elimination above the
  pivot): all caught by the examples and the properties (the first only after the
  reversed rows and the strict property were added). Clean at 200 000 cases.

After C2c (2026-11-23, in a menu; the user took the recommendation on each):

11. **The domain travels in the tree** (the hole question from "C2c as built"). The user
    asked first why we can't simplify and keep the hole in the domain, and how other CASes
    handle it: Mathematica, SymPy and Maple simplify *generically* (x/x is 1, holes
    dropped silently); Mathematica's `ConditionalExpression` and SymPy's `Piecewise` carry
    conditions only out of solvers and integrals; proof assistants (Lean, Isabelle)
    demand x ≠ 0 before cancelling. Chosen: a **new `Expr` node, an expression where
    guards hold**, printed Desmos-style (`expand(x^2/x)` is `x {x ≠ 0}`), compiled to NaN
    where a guard fails so plots keep holes, carried by `diff` and `simplify`. Applies to
    `expand`, `factor` and anything else worked out while parsing. Stricter than the
    mainstream CASes on purpose. Needs a design (step C2c′ below) before C2d.
12. **`show` prints `factor(…)` and `expand(…)` as asked:** when the line shown is one of
    them, decision 6 (keep the expanded form when smaller) is skipped, so
    `show factor(x^2 - 1)` stays `(x - 1)*(x + 1)`. Guards are still found. Elsewhere
    decision 6 applies as decided (`show x*(y + 1) - x*y` is `x`). Goes in C2d.

**Found after C2 (2026-11-24, by O4a's 200 000-case property run): `simplify` isn't
idempotent with an approximate zero.** `simplify_is_idempotent` fails on
`((pi + approx(0))/(-2) + pi^2)*pi`: simplifying once gives
`pi*(pi^2 - pi/2 + approx(0))`, simplifying that gives `pi*(2*pi^2 - (pi + approx(0)))/2`.
Not caused by O4a: the same seed fails on 733eada, the commit before it. Proptest's seed:
`cc 9e00b2644b30dd6f98e5fdfaf6efd396fed56f7c685fee3b517e29e3c9679f68` (kept out of
`properties.proptest-regressions` until the fix, so `cargo test` stays green; the fix adds
it back). The user chose to commit O4a first, then fix this as its own step.

**Fixed (2026-11-24).** The cause was C2a's `sharing` (printing a group with whole
coefficients). In pi·(pi² − ½·(pi + approx(0))) the inner group stays a term, since ½
can't go into an approximate number exactly (`distribute`). Sharing doubles the outer
group to print it with whole coefficients, which makes that term −1·(pi + approx(0)); and
reading spreads out a sign times a group (`settle`), so the printed text read back as a
different canonical form. It slipped past `whole_multiplier`'s "approximate coefficients
print as they are" because the outer group's own coefficients (1, −½) are exact; the
approximate number sits one group down. The fix: sharing scales a group only when the
scaled group is already settled (reading it back changes nothing); otherwise it prints as
it is: `pi*(pi^2 - (pi + approx(0))/2)`, stable when simplified again. Exact groups share
as before. Test: `simplifying_twice_changes_nothing_with_an_approximate_zero` in
`tests/simplify.rs` (fails without the fix), and the seed is back in
`properties.proptest-regressions`.

**O4b and O4c as built** (2026-11-24; planned in `numbers.md`). They fix the two limits
found in C2d and C2e, both by **working modulo primes**: a new `modular.rs` (primes below
2³¹ by Miller–Rabin with bases 2, 7, 61, exact below 4.7·10⁹; residues; Chinese
remainders into an `Integer`; rational reconstruction by Wang's algorithm). Modulo a
prime every number is below p, so nothing grows on the way; the answer is rebuilt from a
few primes and **checked exactly against the input**, so an unlucky prime can make an
answer slower or `None`, never wrong. `modular.rs` only uses `Integer`'s methods, so a
move to bigints still changes `exact/` alone (and the four-prime ceiling rises with it).

Two places where the plan was changed, without asking (the user asked for a step with
no decisions for them; both are recorded here to be undone if wanted):

- **O4b: modulo primes, not the primitive remainder sequence.** `Poly::gcd` already made
  each remainder primitive (that is the primitive PRS, except that the remainder was taken
  over fractions); the overflow happens inside each division. Pseudo-remainders (PRS or
  subresultant) multiply by lc^(δ+1) before dividing, roughly squaring the numbers on
  the way, which on i128 moves the limit only a little. Brown's modular algorithm is what
  Maple, Mathematica and FLINT use, and C2d's note named it: the numbers on the way are
  the answer's size. How it works is in `Poly::gcd_by_primes`'s comment (the leads' gcd γ
  fixes the scaling; the lowest degree seen wins, a higher one is an unlucky prime; each
  candidate is checked by dividing). **Euclid over fractions is gone, not kept as a
  fallback**: every caller (`simplify`'s cancelling, `square_free`) divides by the gcd
  right after, so when the check's division overflows the caller would too; and with one
  algorithm a bug shows in the tests instead of hiding behind the other.
- **O4c: modulo primes, not Bareiss.** Bareiss keeps every entry whole, but each is a
  minor of the matrix and the last pivot is the determinant. `apart`'s system for distinct
  roots a₁…aₙ has determinant ±∏(aᵢ − aⱼ), about 10⁶⁵ for the roots 1…15 (∏ k! for
  k ≤ 14), so Bareiss can't pass O4c's own test on i128. The answer is small (Aₖ =
  1/∏(aₖ − aⱼ), denominators near 14!), so `solve_linear` now solves modulo primes,
  rebuilds each unknown as a fraction (|a|, b ≤ √(m/2), so about 2⁶² with four primes), and
  keeps it if it solves the system exactly. **Gauss–Jordan over fractions stays as the
  fallback**: modulo a prime a system can only *look* singular (after 2 singular primes it
  falls through), and Gauss–Jordan can still answer with fractions past 2⁶². FLINT
  (`fmpq_mat_solve`) and Maple solve exact systems this way for the same reason.

Found while building:

- **One prime gives a wrong-looking candidate**: reconstruction from a single prime
  returns *some* small fraction with the right residue (−8578/27591 for
  −987654321/1000000007), which is why every candidate is checked (a unit test in
  `modular.rs` says so).
- **19! printed as `1.21645100408832e17`**: exact, but in e-notation (C1's printing of big
  integers), so `apart`'s 20-root parts read that way. In full since 2026-12-25 (numbers.md).

Results: gcds of degree-14 cofactors with a planted factor come out exact (degree 8 had
overflowed 4 times in 10); `apart(1/((x − 1)⋯(x − 20)))` splits (15 had overflowed);
`solve_linear([[1, b], [b, 1]], [b, 1])` for b = i128::MAX/2 gives (0, 1) where it gave
`None`; the Fibonacci-polynomial stress test now requires every gcd to answer.
Timings unchanged (the stress tests take 20 s as before). Clean at 200 000 cases (270 s, release).

**Tests:** `tests/poly.rs` (`gcds_past_euclids_reach_come_out_exact`,
`an_unlucky_prime_never_makes_a_gcd_wrong`: x − 1 and x − 1 − (2³¹ − 1) are equal modulo
the first prime), `tests/linear.rs` (`huge_entries_with_a_small_answer_are_solved`,
`an_unlucky_prime_never_makes_a_solution_wrong`, `twenty_distinct_roots_partial_fraction_system`;
`too_many_unknowns_or_too_big_is_none` now uses an answer past i128, since its old system
has the answer (0, 1)), `tests/apart.rs` (`many_distinct_linear_factors`), unit tests in
`modular.rs` (Miller–Rabin against trial division, Chinese remainders, reconstruction).
Properties: `gcd_is_the_greatest_common_divisor` and `a_planted_common_factor_cancels`
no longer skip a gcd that gives up (small inputs must answer); new `gcd_agrees_with_euclid`
(the old algorithm, kept in the tests as the oracle, also on wide inputs) and
`many_distinct_roots_solve_by_the_cover_up_rule` (12–17 distinct roots in −10…10).
**Planted bugs:** no check of the solution, the modular solver off, no lead scaling in
the gcd: each caught by several tests. No check of the gcd: caught only by the
unlucky-prime example (random small inputs never meet an unlucky prime). Dropping the
"degree 0 means 1" shortcut is caught by nothing, rightly: it only saves time.

## Rational sums as built (2026-12-23)

`cas/rational.rs`, called by `simplify` (`weighed`, `Form::Smallest` only). Before,
`x/(x - 1) - 1/(x - 1)` stayed as written, and `A*inverse(A)` of symbols wasn't I.

- **What it does.** Each denominator of a sum is split into irreducible factors with their
  powers (`factor::irreducible_powers`); the terms go over their lowest common multiple
  (`factor::cleared`, what `over_one_denominator` uses); the numerator is divided by each
  factor as often as it goes in (`MPoly::div_exact` over the atoms as independent symbols,
  `fraction_free`'s reading). So no multivariate gcd: a factor that `factor` can't split
  further is cancelled whole or not at all.
- **Only when something cancels** (and only when the result is smaller, as decision 6):
  `1/(x - 1) - 1/(x + 1)`, `1/x + 1/y` and `apart`'s output stay as they are.
- **The domain** is `simplify`'s guards as before: the cancelled factor's `≠ 0` is missing
  from the result, so it's printed; a factor still below the bar needs no guard.
- **Where it reaches.** The sum that is the whole, and the sums its terms are products of,
  one level down (`y + y*(x/(x - 1) - 1/(x - 1))` is `2*y {x - 1 ≠ 0}`). Not nested
  fractions (below), not approximate coefficients, not a single fraction in several
  variables (`(x^2 - y^2)/(x - y)` is one term, not a sum: below).
- **Bounds.** 32 terms, 12 denominator factors (with powers), 500 numerator terms; past them
  the sum stays. Stress `rational_sums_are_bounded`, property `a_rational_sum_keeps_its_value`.

## One fraction in several variables, and nested fractions, as built (2026-12-23)

Both in `cas/rational.rs`, called by `simplify`.

```text
(x^2 - y^2)/(x - y)   →  x + y           {x - y ≠ 0}
x*y/(x*y + y^2)       →  x/(x + y)       {y ≠ 0}
1/(1 + 1/x)           →  x/(x + 1)       {x ≠ 0}
(1/x + 1/y)/(x + y)   →  1/(x*y)         {x + y ≠ 0}
```

- **Several variables** (`common_cancelled`, after the one-atom `Poly` path in
  `cancelled_term`): `MPoly::gcd` of one factor above the bar and one below, the atoms as
  independent symbols, until no pair shares anything. Only a pair whose denominator is a
  sum and that has two atoms or more. Factors with nothing in common keep their written
  form; u^a/d^b with g = gcd(u, d) is g^(a − b)·(u/g)^a/(d/g)^b.
- **Bounds.** 32 tries a term, 64 terms a side, (degree + 1) over the variables at most
  4096; past them nothing cancels.
- **Nested fractions** (`unnested`): a sum with a denominator inside it, below the bar (or
  above a bar that has something under it), goes over one denominator, which moves to the
  other side; inner fractions first, 8 deep at most. The bounds of a rational sum apply.
  Only in an expression of at most 60 nodes (`MAX_UNNEST_NODES`): unfolding multiplies
  out, and without the bound the integrator, which simplifies a deep nest many times over,
  went from 4 s to 87 s on one of `towers_at_their_limits_stop_quickly`'s.
- **Only when it's no bigger** (the user's rule that simplifying never gives something
  bigger than the written form, `the_smaller_form_is_never_bigger`):
  `1/(1/x + 1/y + 1/z)` stays, since `x*y*z/(x*y + x*z + y*z)` is longer. Not for
  `factor(…)` and `expand(…)` lines (`unnested`; the gcd applies there too).
- **The domain** is `simplify`'s guards as before. A factor still below the bar needs no
  guard: `1/(1 + 1/x)` says `{x ≠ 0}` only, since x/(x + 1) has no value at −1 anyway.
- **Seen elsewhere:** ∫ 1/(x·ln³x + x·ln x + x) is now found by u = ln x (x cancels
  against du), so its rootsum is z³ + z + 1's.
