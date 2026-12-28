# C4: solving

Status: decided; C4a to C4f built · Front: C · Touches: mathcore (cas/solve.rs, cas/isolate.rs, cas/system.rs, cas/linear.rs, solve.rs, cas/canon.rs, cas/factor.rs, exact/integer.rs, lang/ for `i` and ℤ), document (the `solve` command, help)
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
- [x] **C4b. `i` and ℂ roots.** `Constant::I` (`i` is no longer a variable name, as
      complex.md decided), Canon's i² = −1, exact a + b·i; the real compiler refuses `i`
      with a message until Step 8's ⚠. Non-real quadratic roots printed as decision 6.
      **Done 2026-12-03**; see "C4b as built" below.
- [x] **C4c. ℤ in the CAS.** `Condition::Integer(var)` printing `{n ∈ ℤ}` (check egui's
      fonts have ∈ and ℤ; else print `{n in Z}` until front U's math font), read from
      either spelling; compiled as NaN unless n is a whole number; Canon's rules for
      sin, cos, tan at multiples of π·n and (−1)ⁿ. **Done 2026-12-03**; see "C4c as
      built" below.
- [x] **C4d. One occurrence of the unknown.** Undo the outermost operation step by step:
      + c, · c, xᵏ (odd: one root; even: ± with rhs ≥ 0), sqrt (rhs ≥ 0, square), eᵘ and
      aᵘ (rhs > 0, ln), ln (exp), sin, cos, tan (families in n ∈ ℤ, |rhs| ≤ 1 for sin and
      cos), asin and the other inverses (rhs in their range). Later: polynomials in one
      function (e^(2x) − 3e^x + 2 = 0 as a quadratic in e^x). **Done 2026-12-03**; see
      "C4d as built" below.
- [x] **C4e. Linear systems.** Several equations, several unknowns, each linear with
      rational coefficients: `solve_linear`; "no solution" and "infinitely many" (the
      free unknowns as parameters) reported. **Done 2026-12-03**; see "C4e as built"
      below.
- [x] **C4f. Symbolic coefficients.** `solve(a*x = b, x)` → `x = b/a {a ≠ 0}`: the other
      variables are parameters, for one equation up to degree 2 in the unknown. **Done
      2026-12-04**; see "C4f as built" below. Later: parameters in linear systems (C4e);
      Step 7c's numeric roots for what's left.
- [x] **C4h. Degree 3 and up with parameters.** A factor in x with rational coefficients,
      the same for every value of the parameters, is found and solved; **done 2026-12-05**,
      "C4h as built" below.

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

## C4b as built (2026-12-03)

`i` is `Expr::Const(Constant::I)`, read like `pi` (`2i` is 2·i, `xi` is x·i). It is no longer
a variable: `i = 3` is refused as a built-in name, and `solve(i^2 = 1, i)` because its
unknown isn't a variable. `solve(x^2 + 1 = 0, x)` prints
`no real solutions; in ℂ: x = -i or x = i`; `solve(x^3 = 1, x)` prints
`x = 1; in ℂ also: x = (-1 - sqrt(3)*i)/2 or x = (-1 + sqrt(3)*i)/2`.

**Canon** (`canon.rs`): i is an atom, and `from_term` reduces its powers in every product,
iᵏ = (−1)^⌊k/2⌋·i^(k mod 2), as it already did √m's (`i^3` is `-i`, `1/i` is `-i`). A
group that is an exact a + b·i (rational a, b) is worked out with the rest of its term's
numbers (`gaussian_term`): products, whole powers (by squaring; past `MAX_BITS` the power
stays as written) and quotients through the conjugate, so `(1 + i)^2` is `2*i` and
`1/(1 + i)` is `0.5 - i/2`. With a variable in the term, what's left is one group at most
(`2*x*(1 + i)`). Such a number prints real part first, `5 + 5*i`, not Canon's usual
number-last order (`imaginary_part`). `Canon::is_non_real` knows a + b·i with b ≠ 0 (signs
known exactly): `decided` says it isn't 0, and that a comparison of it fails, so `1/x`
keeps no guard at ±i, and ln(x)'s x > 0 drops a non-real root. It reads the terms, and
then the form multiplied out (2026-12-25): (−1 + √3·i)/4 is kept as ¼ of one sum, so
`solve(x^-3 = 8, x)` printed `{(-1 + sqrt(3)*i)/4 ≠ 0}` after one root of the pair. `expand` now goes through
`from_term` when a product holds a power of i or √m (`reduces`): `(1 + sqrt(2))^2`
expands to `2*sqrt(2) + 3` (before, it left `sqrt(2)^2` for a second simplify).

**The compiler** refuses i (`Constant::real_value`, the one place that says why): "i is
the imaginary unit, and complex values can't be plotted or evaluated yet". So does a root
sum's body. `approx` leaves i as it is (`approx(2i)` is `approx(2)*i`). `show` prints a
value with i in it exactly instead of evaluating it (`show (1 + 2i)*(3 - i)` is `5 + 5*i`;
`mentions` in expr.rs). `help` lists i.

**Differs from the design / choices where it was silent:**

- **Root text.** Decision 6 wrote `-1/2 - (sqrt(3)/2)*i`; the printer can't give those
  parentheses, and C4a writes a root as a textbook does, one bar over whole numbers, so a
  non-real root is C4a's form with i after the radical: `(-1 - sqrt(3)*i)/2`, `-2*i`,
  `sqrt(2)*i/2`, `1 - i`. Non-real roots are their own list (`Solutions::non_real`, now
  the roots rather than a count), by real part, then imaginary part. With an unsolved
  factor and no real root, the text starts `in ℂ:` (the factor may have real roots).
- **What stays real.** `sqrt(-1)` stays an atom, not i (NaN in real plots, as complex.md
  says); `e^(i*pi)` stays as written (values.md's "e^(iπ) = −1 follows" is Step 8's);
  `factor(x^2 + 1)` stays over ℚ. `y = i^2*x` is refused too: the compiler refuses any i
  in the tree, not only one that survives Canon (O3's ⚠ is Step 8's).
- **The Risch integrator needed no change**: `convert.rs`'s `constant` already calls any
  `Expr::Const` "a constant that isn't rational". SIN and diff treat i as a constant
  (`diff(e^(i*x))` is `i*e^(i*x)`).
- Gaussian arithmetic (`gaussian_mul`, `gaussian_pow`) lives in canon.rs, its only user.

**Found:** `stress.rs`'s `growing_coefficients_end_in_overflow_not_a_wrong_answer` (only
`Poly`) hit its 20 s timeout twice while another build loaded the machine, at e03b364 too
(checked on an export of that commit), and passed in the final full run: its time is
close to the limit under load. Not touched here.

**Tests:** `tests/complex.rs` (i not a variable, i² = −1, a + b·i, expand, guards, the
compiler's refusal, approx, diff, a huge power bounded: `(1 + i)^1000000000` stays as
written, at once), `tests/solve.rs` (`complex_roots_are_noted`,
`conditions_are_decided_at_complex_roots`, `i_is_not_an_unknown`; every root, non-real
too, substituted and expanded is exactly 0), `document/tests/actions.rs` (`show`, a plot
with i, `solve`). Properties: `gaussian_arithmetic_is_exact` (products, quotients and
powers of a + b·i against the formulas, printed and read back); `solve_finds_planted_roots`
checks the non-real roots exactly; the random trees draw constants from `Constant::ALL`,
so every Canon property (idempotent, reads back, keeps the value) now runs with i in it.
Full tier: 1121 workspace tests, 79 properties at 20,000 cases.

## C4c as built (2026-12-03)

`{n in Z}` is `Condition::Integer(e)`, a guard like `{x ≠ 0}`: lifted to the top when
parsed, kept by `simplify` as a lost piece (`Piece::Integer`), decided when e is an exact
number (`{3 in Z}` goes, `{1/2 in Z}` stays as a guard nothing meets). Compiled, it's a
value only where e is a finite whole number (the evaluator and WGSL alike). `show
cos(pi*n) {n in Z}` is `(-1)^n {n in Z}`; `sin(x + 2*pi*n) {n ∈ ℤ}` is `sin(x) {n in Z}`.

**Printing.** egui's default fonts (epaint_default_fonts 0.37) have no ℤ in any of them,
and ∈ only in Hack (the monospace one): it prints `{n in Z}` until front U's math font.
It reads `{n ∈ ℤ}`, `{n in Z}`, `{n ∈ Z}`, `{n in ℤ}`, and `{ninZ}` (spacing never matters:
`meaning_ignores_how_its_written` removes every space). `in` is a word only inside
braces, alone or ending a run of letters before Z; elsewhere `in` is still i·n, and `xin`
in braces is x·i·n. Any other set after `in` is an error that says Z is the one.

**How Canon learns n ∈ ℤ:** `walk` carries the set of whole variables down the tree
(`Integers`): the variables the `{v in Z}` guards at the top name. Guards are lifted to
the top when parsed, so that's the whole tree (a guard left deeper, in an integral's
body, isn't read). With an empty set nothing changes,
so no parity case moved. Only a variable counts: `{2*n in Z}` says nothing about n.
Two rules use it:

- **(−1)^m** for m = c + Σ kᵥ·v (c, k whole, v whole variables) is ±1 times a new atom
  `Atom::Parity(v)`, (−1)ᵛ, for each odd kᵥ: (−1)^(2n) = 1, (−1)^(n + 1) = −(−1)ⁿ,
  (−1)^(−n) = (−1)ⁿ. `from_term` reduces its powers like i's (((−1)ⁿ)² = 1, 1/(−1)ⁿ =
  (−1)ⁿ), with no context needed: the atom exists only where n ∈ ℤ was known. It's noted
  as neither a piece nor a denominator (it's ±1), so no `{(-1)^n defined}` guard appears.
- **Trig at r + π·m** (`shifted`): the argument's terms that are whole multiples of π·v
  or of π form m; if m has a variable, sin, cos, sec and csc are (−1)ᵐ·f(r), tan and cot
  f(r). So sin(π·n) = 0, tan(π·n) = 0, cos(π·n) = (−1)ⁿ, cos(π·(n + 1)) = −(−1)ⁿ (an
  argument that doesn't split as written is tried multiplied out), sin(π/2 + π·n) =
  (−1)ⁿ. csc and cot at π·m alone are left as written (undefined there). The noted piece
  is f(r)'s, so `tan(x + pi*n)` doesn't keep a `{tan(x + pi*n) defined}` guard.

**Choices where the design was silent:** the condition holds an `Expr`, not a variable
name, like the other conditions: substituting into it (C4d's checks at random n) gives
`{3 in Z}`, which is decided, and `{x/2 in Z}` means what it says. sin(x + 2π·n) =
sin(x) (decision 5) is the general shift, not only r = 0. n² and n·k aren't read (only
linear sums). A plot of a variable that is only in a guard (`y = x + n {n in Z}`) is
"unknown variable n" as before: families are C4d's. On a drawing line, `{x in Z}` is a
hole like `{x ≠ 0}` (`restrict.rs`). `help` has a line for it.

**Tests:** `tests/integers.rs` (both spellings and no spaces, `in` elsewhere, wrong sets,
lifting, compiled NaN off the integers, every rule above, what isn't read, deciding,
reading back, the value kept at whole n), `restrict.rs` (`whole_numbers_are_a_hole`),
`document/tests/actions.rs` (`show`, a plot). Properties: the random conditions now
include `{e in Z}` and `{v in Z}` for a variable of the tree (so printing round trips,
Canon reads back, meaning and lifting run with them), and
`whole_number_rules_keep_the_value` (random trees in π·n, π·k, x under sin, cos, tan,
sec and (−1)^…: the simplified value equals the input's at every whole n, k, and reads
back as itself).

**Found:** the stack. A set per level in `walk` (each `Guarded` node adding its own), and
the new arm in `compile.rs`'s `lower`, each put `stress.rs`'s deepest `hessdet` past half
the stack in a debug build: hence one set for the whole walk, and a guard's checks
compiled in their own frame (`lower_checks`). `combine` now has the `#[inline(never)]`
its comment meant (it had slid onto `exact_value`).
`growing_coefficients_end_in_overflow_not_a_wrong_answer` times out (20 s) alone at
49831aa too, on this machine (C4b's note): not touched.
Fast tier: 1082 tests; the properties touched ran at 20,000 cases.

## C4d as built (2026-12-03)

`solve(e^(2x+1) = 5, x)` is `x = (ln(5) - 1)/2`; `solve(sin(x) = 1/2, x)` is
`x = pi/6 + 2*pi*n or x = 5*pi/6 + 2*pi*n {n in Z}`; `solve(sqrt(x) = -1, x)` is
`no solutions`; `solve(2^x = 8, x)` is `x = 3`; `solve(sin(x) = 2, x)` and `e^x = -1` are
`no real solutions`. `cas/isolate.rs` (new) undoes; `cas/solve.rs` takes what it finds.

**When it runs:** where the polynomial path can't (`Poly::of` fails), and where that path
found no root and left a factor with no formula (`x^3 = 2` is now `x = 2^(1/3)`, `x^4 = 2`
`x = -2^0.25 or x = 2^0.25`; with any root found, `(x + 1)^5 = 32`, the polynomial answer
stays). x must occur once in the sides as written, or else in the simplified difference
(`sin(x) + x - x = 1/2`; what simplifying cancelled is then checked like a guard).
Otherwise it's the old "can't solve … exactly yet" (`e^(2x) - 3e^x + 2`, `e^x = x`).

**How:** one step per level of the tree, from the top down to x, each undoing its operation
on the other side t for every case at once (the steps are in the order of the decision:
+ c, c − u, · c, / c, c/u (t ≠ 0), −u, uᵏ (k < 0 through 1/t; even: ±, t ≥ 0; odd: the real
root by t's sign), u^q for a fraction q (u ≥ 0: t^(1/q), t ≥ 0), sqrt, cbrt, cᵘ and eᵘ
(t > 0; a whole power of an exact base exactly, `exact_log`), ln and log, |u|, sin, cos,
tan, cot, sec and csc (through 1/t), asin, acos, atan, acot, asec, acsc, and sinh, cosh,
tanh and their inverses). Each step's condition on t is decided exactly (`decided`): it
drops the case when it fails, stays on the root in braces when it can't be decided. The
same conditions make every operation on the way defined at the root, so of the domain
only what has no x is checked (`sqrt(x) = ln(-1)` has no solutions), and guards written on
the way (`(x {x > 3})^(1/2) = 1`). A loop as long as the tree is deep; at most
`MAX_CASES` = 64 cases (each ± doubles them; past it, an error); a root deeper than
`MAX_DEPTH` is an error. `stress.rs`'s `undoing_is_bounded`: the deepest chains, cases
doubling at every level, a target growing at every level (e^e^e^…).

**Families:** the first periodic step names n (k when the unknown is n) and gives
offset + period·n: sin two families (one at t = ±1, 0), cos ±acos(t), tan and cot one.
A second periodic step is "can't solve" (it would need a second whole number). Steps
after it keep n in t (`sin(2x) = 1/2` is `pi/12 + pi*n or 5*pi/12 + pi*n`), and their
conditions keep it too (`sin(e^x) = 1/2` is `ln(2*pi*n + pi/6) {2*pi*n + pi/6 > 0} or …`,
honest though wordy). A root linear in n is shown offset first with the period > 0
(`finished`: −2πn is 2πn over ℤ, and the case's conditions get n → −n with it).

**The textbook angles** are exact both ways in isolate.rs (`sines`, `tangents`): asin,
acos and atan of 0, ±1/2, ±√2/2, ±√3/2, ±1, ±√3/3, ±√3 give multiples of π/6 and π/4, and
sin, cos and tan of those give the values back (`asin(x) = pi/6` is `x = 0.5`). Canon has
neither (`sin(pi/6)` stays): the table's home could become Canon's `exact_value` later,
which would make roots like π/6 check exactly by substitution. Also local cancellations
that are identities where the step's condition holds: ln(e^u) = u, e^ln(u) = u,
log_c(c^w) = w, sin(asin(v)) = v (cos, tan alike), sqrt(w)² = w, cbrt(w)³ = w. After
each step t is worked out when it's an exact number, or simplified when that's strictly
smaller (`fold`, only up to 40 nodes: an e^e^e^… tower 99 high took tens of seconds).

**Choices where the design was silent:**

- **Printing.** Decision 4's form: the families, then one `{n in Z}` after the last
  (`Solutions::families`, each an `Expr` with its own `{n in Z}` last, so each reads back).
  A number prints as everywhere else: `0.5`, `2^0.25`.
- **"no real solutions"** when a case was dropped only because its root would be non-real
  (sin(u) = 2, e^u = −1, u² = −1, a t like i): roots in ℂ may exist and weren't looked for
  (`Solutions::not_real`). sqrt(u) = −1 and |u| = −1 stay "no solutions".
- **Order** is the order of construction: sin's asin(t) before π − asin(t), cos's −acos(t)
  before acos(t), − before +, reversed by a decreasing step (−u, c − u, · c < 0). Not
  sorted by value: the CAS can't compare transcendental roots, and C4a's f64 sort is for
  algebraic ones only.
- Beyond the list: |u|, sec, csc, cot, acot, asec, acsc, sinh, cosh, tanh, asinh, acosh,
  atanh (cheap, the same shape). Not undone: floor, ceil, sign, gamma and the like, sech,
  csch, coth and their inverses.

**Undecided conditions are kept, as asked.** Canon's `exact_sign` knows one term times
powers of π (π/6 − π/2 < 0) but not a + b·π, so `asin(x) = 1/2` is
`x = sin(0.5) {-pi/2 ≤ 0.5 ≤ pi/2}` and `asin(x) = 2` keeps `{-pi/2 ≤ 2 ≤ pi/2}` though it
fails; `sqrt(x) = pi - 4` keeps `{pi - 4 ≥ 0}`. Deciding a + b·π by rational bounds on π
(333/106 < π < 355/113) is the "intervals with rational ends" step of Track C; with it
these would read clean. Also not exact in Canon: (8)^(1/3) = 2, ((e^-6)^(1/3)) = e^-2,
abs(-1) = 1, so `(sin(x))^3 = 1/8` keeps `{-1 ≤ 0.125^(1/3) ≤ 1}`.

**Found:** `x^2 = i` went from "can't solve" to undone: ±√i needs i ≥ 0, decided false
(i has no order), so "no real solutions" (C4b's test changed). A first version flipped −2πn
to 2πn without flipping n in the case's conditions; the planted-root property found it
(`sin(abs(x)) = sin(1)`).

**Tests:** `tests/solve.rs` (`one_step_at_a_time`, `exponentials_in_any_base`,
`no_real_value`, `periodic_families`, `open_conditions_stay`, `inverse_functions`,
`powers_without_a_formula`, `guards_on_the_way`, `what_undoing_refuses`; each root, and
each family at n = −2..=2, makes the equation hold numerically: `common::roots_hold`, as
Canon can't cancel e^ln(5)), `document/tests/actions.rs` (the command). Property:
`solve_undoes_to_a_planted_root` (chains of up to four of 19 operations, one periodic at
most, at a planted x₀ = a/b: every root holds, a family's at n = 0, and x₀ is among them,
a family's at some |n| ≤ 12; chains whose values leave f64's comfortable range, or meet
an edge where rounding decides, sin at π/2 or u² at 0, are skipped). Stress:
`undoing_is_bounded`. Fast tier: 1095 tests; the solve properties ran at 20,000 cases.
A random case of risch_checks' `derivatives_with_exps_in_towers_are_never_proved_to_have_none`
failed once by float tolerance (e^(x²)³ ≈ 10¹¹ at x = −2.94, 1.5·10⁻⁸ apart against
10⁻⁹): not touched here, its seed not kept.

## C4e as built (2026-12-03)

`solve(x + y = 3, x - y = 1, x, y)` is `x = 2, y = 1`; `solve(x + y = 1, 2x + 2y = 2, x, y)`
is `x = 1 - y; y free`; `solve(x + y = 1, x + y = 2, x, y)` is `no solutions`;
`solve(x + z = 1, y + z = 2, x, y, z)` is `x = 1 - z, y = 2 - z; z free`;
`solve(x/x + y = 2, x, y)` is `y = 1; x free {x ≠ 0}`. `cas/system.rs` (new) solves;
top-level `solve.rs` reads the call; `document` needed no change (it prints the answer).

**Reading the call.** Two arguments are C4a–C4d's path, unchanged (`solve(x + y = 1, x)`
still says y would be a parameter). More than two are a system: the equations, each with
its `=` (in a system `= 0` isn't implied: `solve(x + y, x - y = 1, x, y)` is refused, as it
couldn't tell an equation from an unknown), then the unknowns, each a variable name, not
defined, none twice. `solve_with` returns `Answer` (`Equation(Solutions)` or
`System(SystemSolutions)`, both `Display`).

**How it solves.** Each equation is lhs − rhs, its domain kept (`simplify::domain`, as
C4a), and Canon multiplied out (`expanded_on_top`); its terms (`Canon::term_views`) must
each be an exact number alone or times one unknown to the first power (`row_of`). Anything
else is "solve can't solve this system exactly yet: … = 0 isn't linear in x, y with
rational coefficients" (x·y, 1/x, x², π·x, i·x); an approximate number is "solve needs
exact numbers"; another variable "would be a parameter" (symbolic coefficients are later,
as for one equation). A square system goes to `solve_linear` (modulo primes, then
Gauss–Jordan); one that isn't square, or that `solve_linear` finds no single solution for,
to `linear::reduce`: a reduced row 0 = c ≠ 0 is "no solutions", and an unknown without a
pivot is free. The domain is checked at the answer with C4a's `still_open` (now
`pub(crate)`), one pivot's value at a time: a condition that fails is "no solutions"
(`x/x + y = 2, x = 0`), one that can't be decided stays in braces at the end.

**`linear.rs`:** `nullspace`'s elimination became `reduce(rows, n)` (reduced echelon form
in the first n columns, the rest carried along, with the pivot columns), shared by
`nullspace` and systems; and `elimination_work(rows)`, the bound below.

**Bounds.** At most `MAX_SYSTEM` = 32 equations and 32 unknowns (a system is typed by hand;
only single letters can be typed today, so about 22 is the real limit), and at most
`MAX_SYSTEM_WORK` = 10⁹ of `elimination_work`: rows × width² × S², S the sum of each row's
largest `Field::size` (Hadamard's bound on the minors the elimination meets, in i128
words), capped at `MAX_BITS`' words. Found while building: `solve_linear` on 32 unknowns
with entries of thousands of bits (a Vandermonde matrix in 2⁴⁰ᵏ⁺¹ and the like) took half a
minute in a debug build only to overflow, and the fallback to `reduce` would have doubled
it; refused at once now. Measured under the limit: up to 3.5 ns per unit of work in a
debug build (16 unknowns with 2500-bit entries, 0.9 s). Typed systems are thousands of
times under it.

**Choices where the design was silent:**

- **Printing.** The values in the unknowns' order, `x = 2, y = 1` (comma-separated: they
  hold together, where one equation's roots are alternatives joined by `or`); then the
  free unknowns, `; y free` or `; y, z free`; all free is `x, y free`; the domain's open
  conditions last in braces. A value is written as a textbook does, the number first, then
  each free unknown with its coefficient: `1 - y`, `-y + z`, `2*y`, `1.5 - 0.5*y` (numbers
  print as everywhere else, so 1/2 is `0.5` and 1/30 `1/30`). Which unknowns go free:
  the later ones in the order named (pivots are taken left to right), so
  `solve(x + y = 1, y, x)` gives `y = 1 - x; x free`.
- An unknown in no equation is free (`solve(x = 1, x, y)` is `x = 1; y free`); equations
  that hold everywhere are allowed (`x - x = 0`).
- The free unknowns are the parameters themselves (as SymPy's `linsolve` and
  Mathematica's `Solve` write them), not new names t₁, t₂.

**Found:** big exact integers print in floating form past 15 digits (`-1.9413757157652e16`
in a 32-unknown answer): that's `format_number`'s rule everywhere, not touched here, but an
exact answer printed inexactly is worth a decision (C4a's "a number prints as everywhere
else" meets its limit).

**Tests:** `tests/systems.rs` (one solution, free unknowns, no solutions, the domain, what
it refuses, definitions, the caps; every answer substituted back and multiplied out is
exactly 0, whatever the free unknowns), `tests/solve.rs` (its helper takes `Answer`),
`document/tests/actions.rs` (the command). Property: `systems_give_back_a_planted_solution`
(1–4 unknowns, 1–4 random whole rows, sometimes a row the sum of two: never "no solutions",
every equation exactly 0 at the answer, as many free unknowns as `nullspace` has
dimensions, the planted values back at the planted free values; with the dependent row's
right side moved by 1, "no solutions"); planted bug caught: a free unknown's coefficient
with the wrong sign. Stress: `systems_are_bounded` (the deepest shapes as an equation,
a product of 200 (x + y)s; 32 unknowns: Vandermonde past and under the work limit,
Hilbert, singular), ~3 s debug. Fast tier: 1107 tests; the system and linear properties
ran at 20,000 cases.

## C4f as built (2026-12-04)

`solve(a*x = b, x)` is `x = b/a {a ≠ 0}`; `solve(a*x + b = c, x)` is `x = (c - b)/a {a ≠ 0}`;
`solve(a*x + b*x = c, x)` is `x = c/(a + b) {a + b ≠ 0}`; `solve(x^2 = a, x)` is
`x = -sqrt(a) {a ≥ 0} or x = sqrt(a) {a ≥ 0}`; `solve(a*x^2 + b*x + c = 0, x)` is
`x = (-b - sqrt(b^2 - 4*a*c))/(2*a) {a ≠ 0}{b^2 - 4*a*c ≥ 0} or x = (-b + sqrt(…))/(2*a) {…}`;
`solve(a*x^2 + b*x = 0, x)` is `x = 0 or x = -b/a {a ≠ 0}`; `solve(x^2 - 2*a*x + a^2 = 0,
x)` is `x = a`. Every other variable of the equation is a parameter now (one equation
only: a system still refuses them, below).

**How.** Most of it was lifting the refusal: when x occurs once, C4d's undoing already
carried parameters in t, and its conditions (`t ≠ 0`, `t ≥ 0`) were the guards. New is
`cas/isolate/coefficients.rs` (`coefficients_of`) and `by_coefficients` in `cas/solve.rs`,
for what undoing leaves (x more than once) when `Poly::of` fails: the top of the equation
over one denominator, multiplied out on top, is read as c₀ + c₁x + c₂x², each cₖ a `Canon`
without x (x inside a function, a negative power, degree > 2: not read, "can't solve …
exactly yet"). Then the formulas, each root with what it needs as guards: `c₁ ≠ 0` for
degree 1; for degree 2 `c₂ ≠ 0` and `D ≥ 0` (D = c₁² − 4c₂c₀), or, when c₀ = 0, the root 0
with no guard and `-c₁/c₂ {c₂ ≠ 0}`. A guard `decided` true goes (a numeric lead, `x^2 + b*x
+ 1` has none on a), the domain's conditions are checked at the root as everywhere
(`still_open`). The same guards read back to the same tree (`what_is_printed_reads_back`).

**Choices where the design was silent:**

- **The discriminant's sign** (the design question). Followed C4d's `x^2 = a`, and decision
  6 where it can be exact: the real roots carry `{D ≥ 0}`; no ℂ roots are written (they'd
  be `(-b ± sqrt(-D)*i)/(2a) {D < 0}`: possible later, as a second list in `non_real`, but
  they'd double every quadratic answer). Where D is a number its sign is decided and the
  guard is gone or the root dropped. Recommendation: leave as is until a user asks.
- **a = 0.** Only the guard says it: the answer doesn't mention the degenerate equation
  (`a*x = b` at a = 0: every x if b = 0, none otherwise; the quadratic at a = 0 is linear).
  `Solutions` has nowhere to put a note and the guard is exactly "this formula holds
  here"; `x doesn't occur` (`a = b`, with x absent) is an error, since "every x {a = b}"
  needs an equality condition the guards don't have.
- **Guards without numeric factors**: `2*a*x + 3 = 7` is `x = 2/a {a ≠ 0}`, not `{2*a ≠ 0}`
  (`without_number`; also applied to C4d's conditions, `tidy`). Roots are written as built,
  `b^2 - 4*a*c`, not Canon's `-4*a*c + b^2`, unless simplifying is smaller (`shorter`;
  the conditions simplifying adds are left off: they are factors of the leading
  coefficient, which is guarded).
- **Order** of the two quadratic roots is minus, then plus (as C4d): they can't be sorted
  by value when a's sign is unknown.
- Message: the "would be a parameter" refusal of one equation is gone (not parity-covered);
  `solve(a = b, x)` says x doesn't occur.

**Not done: parameters in linear systems** (C4e). `row_of` and `solve_linear` work on
rational coefficients; parameters would need elimination over expressions with a pivot's
non-vanishing as a guard at each step (or Cramer's rule, 2×2 and 3×3 only). It doesn't fit
without a fraction-free elimination over `Canon` coefficients: a step of its own. Also not
done: degree 3 and up with parameters (`a*x^3 + x = 0`: factoring out x when c₀ = 0 would be
cheap), and exact proofs that a root holds (Canon can't cancel `a*c/(a + b) + b*c/(a + b)
- c`), so tests check numerically at values of the parameters.

**Tests:** `tests/parameters.rs` (linear, quadratic, numeric checks where the guards
hold and NaN where they fail, reading back, defined parameters, refusals),
`solve.rs` and `systems.rs` (the refusals that became answers). Property:
`symbolic_coefficients_give_the_real_roots` (random p₂x² + p₁x + p₀ with coefficients from
12 expressions in a, b, c, whole values of the parameters: every finite root holds, and
where the leading coefficient isn't 0 the roots are exactly the real ones, each once;
planted bug caught: both roots with the same sign). Stress:
`symbolic_coefficients_are_bounded` (coefficients (a+…+h)¹² and ³⁰, a product of 26
sums, the deepest shapes beside a quadratic, degrees 9 and 10⁶): ~1 s debug.

## C4g as built (2026-12-04)

`solve(a*x + y = 1, x - y = b, x, y)` is `x = (b + 1)/(a + 1), y = (-a*b + 1)/(a + 1)
{a + 1 ≠ 0}`; `solve(a*x + b*y = 1, c*x + d*y = 2, x, y)` is `x = (-2*b + d)/(a*d - b*c), y =
(2*a - c)/(a*d - b*c) {a*d - b*c ≠ 0}`; `solve(x + y = a, x - y = 1, x, y)` is `x = (a + 1)/2,
y = (a - 1)/2` (a number pivot, no guard); `solve(a*x + y + z = 1, x - y = b, x, y, z)` is
`x = (b - z + 1)/(a + 1), y = (-a*b - z + 1)/(a + 1); z free {a + 1 ≠ 0}`; `x + a*y = 1,
x + a*y = 2` is `no solutions`. Rational systems take the old path, unchanged: the new one
is only for a system with a variable that isn't an unknown.

**`cas/fraction_free.rs` (new): the one home of elimination over expressions.**
`reduce(matrix: &[Vec<Canon>], columns) -> Reduced`: the reduced echelon form of a matrix of
canonical forms in its first `columns` columns (the rest ride along as a right-hand side),
Bareiss's fraction-free Gauss–Jordan: on a pivot p (previous pivot q) every other row goes
`(p·row − a_ic·row_pivot)/q`, exact, every entry a minor. All pivot entries end equal to one
polynomial D (the determinant of the pivot columns): `Reduced { rows (pivot rows first),
pivots, order (the row permutation, for a determinant's sign), determinant }`. Not tied to
equations: Step 9d's symbolic rref, det and rank are `reduce` plus a reading of `Reduced`
(det is `determinant` with the sign of `order`'s permutation when the matrix is square and
full rank). Canon has no division, so the work is on `MPoly` (cas/mpoly.rs, exact
`div_exact`): the entries' atoms (`x`, `sin(a)`, `pi`, a group) become the polynomial ring's
independent variables, rational coefficients, and the results go back through
`Canon::product`/`sum`. An entry that isn't a polynomial in its atoms (a negative power:
`x/a`) is refused. `mpoly.rs` gained `terms()`, an iterator (nothing else changed).

**Pivots.** For each column, among the rows not yet used with a nonzero entry: a number
first, else the entry with the fewest terms, else the first row. A column with no nonzero
entry has no pivot: its unknown is free. Which unknowns are free is the generic rank's: the
same as the numbers' answer when the numbers are generic, and as C4e's: the later unknowns.

**Guards.** The answer is `(b − Σ a·free)/D` for each pivot unknown, D the determinant of
the pivot columns, and it holds where D ≠ 0 (where D = 0 the elimination's steps are not
valid, and the system is another one: more or fewer solutions). The guard is one `≠ 0` for
each irreducible factor of D (`factors_of`, as `simplify` compares nonzero pieces:
`a*(a + 1)` is `{a ≠ 0}{a + 1 ≠ 0}`), none for a number. The intermediate pivots need no
guard of their own: D is the final one and the formulas are determinants. **The degenerate
case** is C4f's: the answer doesn't say what happens at D = 0 (no case analysis).
The domain of the equations as written is checked per value as in C4e and follows the pivot
guards.

**The rows left over** (0 = c in the pivot columns): c a number, nonzero: `no solutions`,
whatever the parameters (the row is a combination of the equations, with polynomial
multipliers, that gives 0 = c). c with parameters (`x + y = a, x + y = 1`) means solutions
exist only where c = 0, an equation among the parameters that guards can't write (C4f's
`a = b` with x absent): an error naming c, "solve: this system has solutions only where
-a + 1 = 0 …", not a guess.

**Bounds.** At most `MAX_ROWS` = 12 equations and 12 unknowns with parameters (`MAX_COLUMNS`
13 with the right-hand side); and `MAX_WORK` = 3·10⁶ pairs of terms multiplied, each
weighted by the number of atoms/8 + 1 (a monomial is a vector of that many exponents),
over the whole elimination; past it, or past `MPoly`'s 10⁴ terms, "solve: the entries got
too big to eliminate exactly". Measured (debug): 4×4 with sixteen different symbols
(24-term minors, a 4.7 kB answer) 0.15 s; 5×5 or more of different symbols is refused in
under a second (before the work limit, a 6×6 took 1 s and a 12×12 15 s to overflow MPoly's
term limit: its comparisons of 144-long exponent vectors); 12×12 with few symbols is fine
(0.3 s). Stress: `systems_with_parameters_are_bounded` (n = 2…13, four shapes, the deepest
expressions as a coefficient, a product of 60 sums), ~3 s debug.

**Found.** Canon can't prove `a/(a + 1) + 1/(a + 1) = 1` (as C4f's note says), so the tests
check each equation at whole values of the parameters, exactly (`solved_at`). The values
print in Canon's order (`-a*b + 1`, `y = -a + 2`), as everywhere. An entry with `i` is refused
(`i` would be an independent symbol in the polynomial ring, and a pivot like `i² + 1`
would look nonzero); an atom's relations (`sin(a)² + cos(a)² = 1`) aren't known to the
ring: such a pivot only makes a guard that never holds, honest and wordy.

**Not done** (next): a parameter in a denominator (`x/a + y = 1`: clear it by multiplying
the row, with `{a ≠ 0}`); the equations among the parameters for a leftover `0 = c(a)`
(needs an equality condition); the degenerate cases D = 0 as a list; degree > 1 in the
unknowns.

**Tests:** `tests/systems.rs` `parameters_in_systems` (the examples above, refusals);
property `parameters_in_systems_agree_with_the_substituted_system` (random 2×2 and 3×3
systems with entries from ten expressions in a and b, whole values of a, b: wherever
`solve_linear` on the substituted system has one solution, the answer isn't "no solutions",
and where its guards hold it has no free unknowns and its values are that solution; ran at
20,000 cases; planted bug caught: the right-hand side's sign); stress above. Fast tier:
1330 tests.

## C4h as built (2026-12-05)

`solve(a*x^3 + x = 0, x)` is `x = 0 or x = -sqrt(-1/a) {a ≠ 0}{-1/a ≥ 0} or x = sqrt(-1/a) {…}`;
`a*x^3 - a*x = 0` is `x = -1 {a ≠ 0} or x = 0 {a ≠ 0} or x = 1 {a ≠ 0}`;
`(x - 1)*(x^2 - a) = 0` is `x = 1 or x = -sqrt(a) {a ≥ 0} or x = sqrt(a) {a ≥ 0}`;
`a*x^3 + b*x + 1 = 0` is `not solved exactly: 1 + b*x + a*x^3 = 0 (numeric roots need
values for the parameters)`.

**How** (`cas/solve_parameters.rs`, `high_degree`). `coefficients_of` reads up to degree 16
(`MAX_DEGREE`). Each term is a number times a monomial in the parameters' atoms times a power
of x; terms are grouped by monomial, each group a rational polynomial in x. Their gcd `g`
(`Poly::gcd`, primitive) divides the whole for every value of the parameters; it holds every
x^k the low coefficients lack, and rational roots and factors in x. h = p/g is rebuilt by
dividing each group by g (no division of expressions). g goes to `rational_roots` (the
C4a/b path, now a function shared with `solve_equation`); h of degree 1 or 2 to C4f's formulas
(`add_formula_roots`); h of degree 3 or more is listed unsolved.

**Choices.**
- Guards keep C4f's convention. g's roots carry nothing, except when h has degree 0
  (`a(x³ − x)`): then each irreducible factor of h's constant (`factors_of`) is `≠ 0`, since
  that is what keeps the equation from being 0 = 0 (whatever decided true is dropped).
- A quadratic with no x term (`c₂x² + c₀`) is now `±sqrt(-c₀/c₂) {c₂ ≠ 0}{-c₀/c₂ ≥ 0}`, as
  `x^2 = a` is, not the formula with b = 0 (`sqrt(-4*a)/(2*a)`); this also changes C4f output
  for such quadratics when x occurs more than once.
- Unsolved with no root found is an answer (`Ok`, "not solved exactly"), no longer the
  "exactly yet" error: `solve` with a range therefore goes to the numeric search, which
  needs numbers, hence the added note in the printed text when an unsolved factor has parameters.
- More than 64 monomials: no content in x is looked for (h = p). Rational roots that depend
  on parameters (`x = b` in `(x - b)(...)`) are found only as factors of h of degree 2 or less.
- `Solutions::none`, `nonzero`, `rational_roots`, `add_formula_roots` are `pub(crate)`.

**Tests:** `parameters.rs` (`degree_three_and_up_with_parameters`, numeric checks), `solve.rs`
(the old refusal removed); property `a_rational_factor_in_x_is_found_with_parameters` (random
(x − r)(p₂x² + p₁x + p₀), r found, every root real, 20,000 cases); stress
`solving_with_parameters_of_high_degree_is_bounded`.

## `c^(1/4)` left unreduced, as built (2026-12-05)

Found 2026-12-05: `solve(a*x^4 - a = 0, x)` answered `x = -1^0.25 or x = 1^0.25 {a ≠ 0}` and
`a*x^4 - 16*a` gave `16^0.25`. With a parameter the polynomial path isn't taken, so the roots
come from `isolate.rs`'s `power()`, which builds `t^(1/k)`; nothing reduced it because **no
code anywhere folded a fractional power of an exact number**: `Number::fold`'s `Pow` took
`q.to_integer()?` and gave up on a fraction, so `16^(1/4)`, `4^(1/2)` and `8^(1/3)` all stayed
as written in every simplification (not only here).

- **The cause, fixed:** `Number::fold` now takes the root exactly when the base is a perfect
  power of the exponent's denominator: `16^(1/4) = 2`, `1^(1/4) = 1`, `81^(3/4) = 27`,
  `16^(-1/4) = 1/2`, `(8/27)^(2/3) = 4/9`, `0^(1/3) = 0`. A negative base (the evaluator's
  `(-8)^(1/3)` isn't the real root), a root that isn't whole (`2^(1/4)`, `12^(1/2)`: radicals
  keep their one form, `radical`) and `0^(-1/2)` stay written. The arithmetic is in `exact/`
  (the one home): `Integer::root_exact(k)` (Newton's iteration from a power of two, at most
  `bits/k + 2` steps; k = 2 is `sqrt_exact`) and `Rational::root_exact`. Now
  `a*x^4 - 16*a = 0` gives `x = -2 {a ≠ 0} or x = 2 {a ≠ 0}`, `a*x^3 - 8*a` gives `x = 2`.
- **Printing, the printer's doing:** an exact number with a finite decimal prints as one
  (`2^0.25`), the convention for a number standing alone (analysis.md, 7b). In a power's
  *exponent* an exact fraction now always prints as `(p/q)` (`lang/expr.rs`, `to_text`):
  `2^(1/4)`, `x^(1/2)`, `x^(3/2)`, `x^(-1/4)`; whole exponents and approximate ones are as
  before. This changed seven test expectations and one regression line (`(-1)^0.5` →
  `(-1)^(1/2)`): `canon.rs`, `complex.rs`, `expand.rs`, `integrate.rs` (`2*x^(3/2)/3`),
  `number.rs`, `solve.rs`, `regression/expected.txt`. Reversing it is the one match arm.
- **Checked by** `number.rs` (`exact_arithmetic_folds_exactly`), `integer.rs`
  (`whole_roots_of_any_degree`), `solve.rs` (`an_exact_root_of_a_perfect_power_is_reduced`),
  the property `a_perfect_power_to_a_fractional_power_is_exact` (20,000 cases), and the stress
  case `huge_exact_numbers_in_formulas` (roots of 2^30000 and denominators past the bits).

## C4i as built (2026-12-05)

`solve(a*x = 1, x)` is `x = 1/a {a ≠ 0}; for a = 0: no solutions`; `solve(a*x^2 + x = 0, x)` is
`x = 0 or x = -1/a {a ≠ 0}; for a = 0: x = 0`; `solve(a*x + y = 1, x - y = 2, x, y)` is
`x = 3/(a + 1), y = (-2*a + 1)/(a + 1) {a + 1 ≠ 0}; for a = -1: no solutions`;
`solve(x + y = a, 2x + 2y = 3, x, y)` is `no solutions; for a = 1.5: x = 1.5 - y; y free`;
and the bug of round 13, `solve(a*x + y = 1, 2*a*x + 2*y = 3, x, y)`, is `no solutions`
(it said "solutions only where a = 0"). The user's format (2026-12-05): the main answer
first, then each special value of the parameters after it, on the same answer.

**The bug.** Eliminating on the pivot a leaves `0 = a` for row 2 − 2·row 1 (= 0 = 1 times
a). The leftover row's polynomial c is now read by its irreducible factors (`factors_of`):
where D ≠ 0, c = 0 only where a factor of c that D lacks is 0. A factor D has (here a) can't
be 0, so the system has no solutions there; the values where D itself is 0 are cases of
their own (a = 0 is `y = 1, 2y = 3`: no solutions too, so it is not listed). `x + y = a,
2x + 2y = 3` (leftover `3 - 2a`) has the factor `2a - 3` that D = 1 lacks: its root is a
case.

**How** (`cas/solve_cases.rs`, new; `Case<T>`: parameter, value, answer, printed `for a = 0:
…`). *The special values* (`special_values`): from the expressions that must not be 0 (a
root's `{… ≠ 0}` guards; a system's factors of D and of its leftover rows), each with
exactly one parameter has its exact real roots found by `solve_plain` (so `a^2 - 1` gives
−1 and 1); an expression with several parameters, an unknown, or a root that isn't an exact
number is left as the guard alone (the answer is then "incomplete"); at most `MAX_CASES` = 8
values. *A case* is the equation or system with the value put in (`substitute`) and solved
again the plain way, one level only: a case has no cases of its own, and a case that can't
be solved (a parameter left in a leftover row, `a = 0` in `a*x + y = 1, x - y = b`: it is
`0 = b + 1`) is left out, the guard alone. `solve_equation` is now `solve_plain` plus
`equation_cases`, and `Solutions` has a new field `cases` (nothing renamed); a system's
answer is `SystemSolutions::Cases { main, cases }` when it has cases (`main()` and `cases()`
read either shape; `Solved` and `NoSolution` are as before). Where the leftover rows
decide, the main answer is `NoSolution` and the cases are what exists; that "no solutions"
is exact only if every special value is a case, so when one can't be (several parameters
in a factor, a case that fails) it stays the old error ("solutions only where c = 0, an
equation in its parameters that solve can't state yet"), as does every leftover row of a
system solved as a case.

**Choices.**
- Equality guards are cases, not a new `Condition`: `x = … for a = 1` is a case whose value
  is the root of the leftover's factor. No variant was added to `Condition` (every match on
  it, in typeset and the app, would change).
- A case that would be an equation among the other parameters is not stated: `a*x = b` at
  a = 0 is `0 = b` (none unless b = 0), which is neither "no solutions" nor "every x". It
  stays the guard alone, as `a*x + b = c` does. `x/a = b` at a = 0 is defined nowhere: `for
  a = 0: no solutions`. A case "no solutions" under a main answer that is "no solutions"
  already is dropped (the bug's a = 0).
- Guards with `≥` (`b^2 - 4*a*c ≥ 0`, `sqrt(a) {a ≥ 0}`) make no case: where they fail
  there are no real roots, which the answer already says by leaving them out. The
  discriminant's D = 0 is inside the main answer (the two roots agree there).
- The answer of a case with free unknowns prints with `;` as the main answer does, so
  `…; for a = 1.5: x = 1.5 - y; y free` has a `;` before the case and one inside it. A
  value prints as Canon does (`1.5`, `pi/2`).
- With two parameters the cases are per parameter: `a*x + y = 1, 2*a*x + 2*y = b` gives the
  old error, since the a = 0 case (`y = 1, 2y = b`) needs b = 2 again and a second level
  isn't made.
- Many answers that had a guard now have a case after them (`a*x^4 - a = 0` ends in `; for a
  = 0: every x`). The expectations changed on purpose in `parameters.rs` (10 lines),
  `solve.rs` (9), `systems.rs` (3: the old refusal for `x + y = a, x + y = 1` is an answer),
  and the document regression log gained three lines.
- The app (`solved_math.rs`) sets the cases after the main answer, `; for a = 0: …`, in the
  same row. The conditions of a system are still the words in braces they were.

**Bounds.** At most 8 cases, each a solve of the substituted problem (cheaper than the
generic one: a number where a parameter was), one level. Measured (debug): a product of 30
factors in a as a coefficient, and a 12×12 diagonal system with D = (a-1)…(a-12), 2.5 s
for the whole stress test.

**Tests:** `tests/cases.rs` (the bug, the leftover's case, every example above, the
quadratic and cubic cases, no case for `a*x = b`, systems with and without cases);
`parameters.rs`, `solve.rs`, `systems.rs` (the new expectations); property
`special_cases_agree_with_the_substituted_system` (random 2×2 and 3×3 systems with entries
from seven expressions in a, a = -3…3: at a special value the case's answer is the
substituted system's; elsewhere the main answer is "no solutions" exactly when the system
has none, and where its guards hold the values agree; ran at 20,000 cases; planted bug
caught: a case solved at value + 1) and `parameters_in_systems_agree_with_the_substituted_system`
(skips a special value); stress `special_cases_are_bounded`; document `actions.rs`
(the log line), `display.rs` (the row keeps its cases), the regression log; app
`display_math.rs` (`a_solve_row_sets_the_special_cases_after_the_answer`) and the
screenshot `editor_solve_rows`.

**Not done:** cases for the guards of C4d's `{a ≠ 0}` inside a family. (A second level,
several-parameter factors and a leftover as a condition were done in C4j, below.)

## The non-real roots of an undone power, as built (2026-12-10)

Found: `solve(x^3 = 2)` and `eigen([[0,0,2],[1,0,0],[0,1,0]])` listed the real root only, with no word of the other two. **The cause:** the polynomial path finds no root of x^3 - 2 (it is `unsolved`), so `by_undoing` answers instead, and undoing a power u^k = t gives the real roots only; nothing carried the fact that k roots exist in the complex plane. Decision 4 says an answer that found only some says so. **The fix:** `isolate`s `power()` flags `|k| >= 3` (unless t is 0); `Isolated`, `Solutions` and `Eigen` carry `unlisted_non_real`, and the answer ends `; more roots in ℂ, not listed` (`UNLISTED_NON_REAL`, one home) after the real roots; with no real root, "no real solutions" already says it. It applies to every power the undoing path meets, parameters too (`x^3 = a`, `a*x^4 = 2*a`). Not done: listing them (r*(-1 ± √3*i)/2 for k = 3 is easy, other k need cos(2π/k) forms; a follow-up if wanted). Tests: `undoing_a_power_says_the_other_roots_exist` (solve.rs), `a_real_cube_root_eigenvalue_says_the_complex_pair_exists` (eigen.rs); the existing expectations that print such an answer gained the note.

### Listed for k = 3, as built (2026-12-11)

`solve(x^3 = 2)` is now `x = 2^(1/3); in ℂ also: x = 2^(1/3)*(-1 - sqrt(3)*i)/2 or x = 2^(1/3)*(-1 + sqrt(3)*i)/2` (round 24: i after the radical in both): for k = 3 the pair r·(−1 ± √3·i)/2 is listed beside the real root r, in the answer's `non_real` (C4b's "in ℂ also:" form), and `eigen` shows the same. Other k (|k| ≥ 4, odd or even) keep the note `; more roots in ℂ, not listed`.

**How.** `power()` (now `cas/isolate/power.rs`, since isolate.rs hit the 800-line cap) gives each real root of a cube, with its conditions, two roots `r·(−1 ∓ √3·i)/2` in `Needs::complex`; `apply` collects them into `Isolated::non_real`, and `by_undoing` (solve.rs) moves them to `Solutions::non_real`. A parameter keeps the conditions of its real root (`x^3 = a`: four non-real roots, two under `{a < 0}` and two under `{a ≥ 0}`); `x^3 = 0` has no pair. The pair is ordered by imaginary part (for t < 0 the real root is negative, so the + form comes first); with an unknown sign the order is the cases' order.

**The steps after the power.** The list goes through the plain steps (adding, subtracting, multiplying or dividing by a constant, negating) as the real roots do: `(2x + 1)^3 = 5`, `5 - x^3 = 2`. Any other step after it (another power, a root, sin, ln, c/u: a function of a non-real number, which isn't worked out) drops the list and the answer says `; more roots in ℂ, not listed` again, as it does when the power comes after a periodic step (a family in n) or when a guard in braces was on the way (it would have to be checked at each non-real root). A second cube in the same equation, `(x^3 + 1)^3 = 2`, is such a case. Decision 4 holds either way: the answer lists what it found and says when it left some out.

**Tests:** solve.rs `a_cube_lists_its_two_roots_in_complex_numbers` (x^3 = 2, -2, 5 - x^3 = 2, (2x+1)^3 = 5, x^3 = a, x^3 = 0; the pair's factors cubed are 1 exactly: the real root's cube is a radical Canon doesn't reduce, so the whole roots can't be substituted back), `undoing_a_power_says_the_other_roots_exist` (k ≥ 4 and the dropped cases keep the note; the cubes lose it), `negative_powers_are_undone_through_the_reciprocal`, `powers_without_a_formula`, `an_exact_root_of_a_perfect_power_is_reduced` (`a*x^3 - 8*a = 0` lists -1 ± i√3), eigen.rs `a_real_cube_root_eigenvalue_says_the_complex_pair_exists`.

## C4j as built (2026-12-11)

More cases for an equation's `solve` (`cas/solve_cases.rs`; systems are as C4i left them).

- **Second level, and a third.** A case's answer has cases of its own (`Solutions.cases` was
  already a `Vec<Case<Solutions>>`; nothing renamed). `a*x = b` is `x = b/a {a ≠ 0}; for a = 0:
  (no solutions; for b = 0: every x)`; the quadratic ends `for a = 0: (x = -c/b {b ≠ 0}; for
  b = 0: (no solutions; for c = 0: every x))`. **Bounds:** `MAX_LEVELS` = 3 deep (three, so the
  quadratic reaches its constant) and `MAX_CASES` = 8 cases *in all*, every level together (a
  budget passed down; each case spends one before it is solved). **Printing:** a case that has
  cases of its own prints its answer in parentheses (`Case`'s `Display`, through the trait
  `Nested`), so `; for b = 0` is not read as a sibling of `for a = 0`. A value of a nested case
  is never one its enclosing case excludes (`assumed`: the `≠ 0` of an enclosing value's guard).
- **A leftover as a condition (item 3).** `a*x = b` at a = 0 is `0 = b`, an equation among the
  parameters: "no solutions" except where it holds, so its cases are the values that make it
  hold (`for b = 0: every x`; `a*x + b = c`: `for b = c: every x`). It is stated only when
  *every* such value is a case (`values_within` says it found them all); else the case is
  left out (the guard alone). No new `Condition` was made (`Rel` has no `=`, and every match on
  it is in typeset and the app); "every x where b = 0" is the nested case instead.
  The same for an equation with no x left at the top (`0*x + a + b = 2`): `no solutions; for a
  = 2 - b: every x`, where it said "no solutions" (wrong where a + b = 2); when the values
  can't all be found, `solve_equation` is now an error ("an equation among the parameters,
  which solve can't state yet"), not "no solutions".
- **Factors with several parameters (item 2).** `a*d - b*c ≠ 0` is a case for the first
  parameter (in name order) that the factor has exactly one exact root for, kept with its
  guard: `for a = b*c/d {d ≠ 0}`. The case puts the value in and simplifies both sides (so
  `b*c/d*d - b*c` is seen as 0). The `d = 0` branch of such a value is not a case, so it
  leaves the answer incomplete (the guard still says nothing is claimed there). When no
  parameter solves exactly (`a^2 + b^2 ≠ 0`) it stays the guard alone: that *is* "the
  condition". A product guard `a*b ≠ 0` splits into its factors (`for a = 0`, `for b = 0`).
- **Systems unchanged:** their cases are one level, one parameter (a system's answer has no
  nested answers). `a*x + y = 1, 2*a*x + 2*y = b` is still the old refusal.
- **Found, not fixed:** `solve((b*c/d*d - b*c)*x = e, x)` says `x = e/0 {0 ≠ 0}; for d = 0: no
  solutions`: the coefficient is 0 given d ≠ 0 but isn't seen as 0 (Canon doesn't cancel d/d
  inside the product), and the root's guard `0 ≠ 0` is decided false yet kept. Wrong before
  this step too (it is the equation typed by hand); the cases reach it only through a
  simplified value, which avoids it.
- **The app must follow** (`solved_math.rs`, `equation()`): it sets a case's answer with
  `equation_parts` and drops the answer's own cases, so a nested answer would show as its main
  part only (`for a = 0: no solutions`, losing `for b = 0: every x`). It needs to recurse on
  `case.answer.cases`, in parentheses when there are some.

**Tests:** `tests/cases.rs` (six: the leftover as a case, the quadratic's three levels, the
multi-parameter guard, no exact value, an unstatable condition refused, the bound);
`parameters.rs` and `solve.rs` (nine expectations gained cases on purpose); property
`nested_cases_agree_with_the_substituted_equation` (`p*x + q = r` with coefficients from eight
expressions in a, b; read through the main roots and nested cases at whole (a, b), it equals
the equation typed with those numbers; it caught the top-level `0*x + a + b - 1 = 1` saying "no
solutions"); stress `special_cases_are_bounded` (a quintic with six parameters, a product of
twelve two-parameter sums).

**Not done:** systems with a second level of cases (`a*x + y = 1, 2*a*x + 2*y = b`), the
`d = 0` branch of a several-parameter value, cases for the guards of C4d's `{a ≠ 0}` inside a
family, a leftover with factors (`a*b = 0` as its own condition is split into factors, but a
sum like `a^2 + b^2 = 0` is "can't state").

## C4k as built (2026-12-11)

Three follow-ups in `cas/solve.rs`, `cas/system.rs` and `cas/solve_cases.rs`.

- **A root whose guard is decided false is dropped.** `solve((b*c/d*d - b*c)*x = e, x)` said
  `x = e/0 {0 ≠ 0}`. **Why `0 ≠ 0`:** the guard is the coefficient of x, `b*c/d*d - b*c`, which
  Canon leaves unreduced (it doesn't cancel `d/d` inside the product), so `decided` saw a
  variable and called it open; `by_undoing` then simplified the case's conditions for
  printing (`own`), and the same coefficient became the literal `0`, never decided again. The
  fix is one helper, `decided_simplified` (`decided`, and when it can't tell, `decided` of the
  condition simplified; the condition itself stays as written), used in `still_open`,
  `add_formula_roots`, and on the conditions `by_undoing` has built. A root whose condition
  is decided false is dropped; if undoing drops every root that way it gives the equation
  up (`Ok(None)`), so the other ways say what is left: `x doesn't occur in -e = 0: it holds
  for every x when -e is 0, for none otherwise`, an error ("can't tell"), not "no
  solutions" (it holds where e = 0). Same helper: `x/0 = 1` was `every x {0 ≠ 0}`, now no
  solutions (the domain decided false in the `p = 0` branch); a system whose domain is
  decided false (`x/0 + y = 1, …`) is `no solutions`, where it said "isn't linear".
  **Not fixed (existing):** `solve(0*x = e, x)` says "no solutions" (it holds where e = 0).
- **A parameter in a system's denominator.** `symbolic_row` multiplies each row by the
  parameter factors that have a negative power in it, to the highest one (`x/a + y = 1` is
  `x + a*y = a`); an unknown in a denominator is still "isn't linear". The `{a ≠ 0}` is the
  domain's, which was already collected. The cleared factor is also a special value, so the
  answer ends `for a = 0: no solutions` (the substituted system is defined nowhere):
  `solve(x/a + y = 1, x - y = 2, x, y)` is `x = 3*a/(a + 1), y = (a - 2)/(a + 1) {a + 1 ≠ 0}{a ≠ 0};
  for a = -1: no solutions; for a = 0: no solutions`. `x/a + y = 1, x/a + y = 2` is `no
  solutions` (its leftover is `a`, the denominator itself).
- **A system's second level.** A system's cases nest as an equation's (C4j): `Depth { level,
  budget }` replaces `split: bool` in `solve_checked`/`with_cases`; the budget is
  `MAX_CASES` cases in all, `MAX_LEVELS` deep, one home with the equations' constants.
  `Nested` for `SystemSolutions` is "is a `Cases`", so a nested answer prints in parentheses.
  A leftover row's factors may have several parameters and are solved for the first they can
  be (`system_values`, `values_within(…, several = true)`): `x + y = a, x + y = b` is `no
  solutions; for a = b: x = b - y; y free`. A determinant's factors keep one-parameter
  values only (`a*d - b*c` makes no case in a system, as before). `a*x + y = 1, 2*a*x + 2*y =
  b` is `no solutions; for a = 0: (no solutions; for b = 2: y = 1; x free); for b = 2: (x =
  (-y + 1)/a; y free {a ≠ 0}; for a = 0: y = 1; x free)`. The answers of C4i's tests that
  had a case dropped for being unsolvable at one level now have it: `a*x + y = 1, x - y = b`
  ends `; for a = -1: (no solutions; for b = -1: x = -1 + y; y free)`.
- **Where it stops, said:** a case that still has a leftover at the deepest level
  (`a*x + b*y = c, 2*a*x + 2*b*y = d`: a = 0, then b = 0, then c = 0, then d) stays the old
  error, "solutions only where …, an equation in its parameters that solve can't state yet".
- **The app must follow** (`solved_math.rs`, systems): a system's case with cases of its own
  must recurse like an equation's (the app side was not changed here).

**Tests:** `tests/cases.rs` (the dropped root; the denominator; the second level),
`systems.rs` (new expectations), `properties.rs`.

## 0*x = e as built (round 19, 2026-12-11)

Nothing needed fixing: the Todos line was a false alarm. `e` is Euler's number, so
`solve(0*x = e, x)` is rightly `no solutions` (−e is never 0). With a parameter, C4j's
`equation_cases` already gave the case: `solve(0*x = b, x)` is `no solutions; for b = 0:
every x`, `0*x = b*c` has a case for each factor, `0*x = 0` and `0*x = c - c` are `every x`,
and `a*x = e` is unchanged. Tests: `a_zero_coefficient_leaves_the_right_side_as_a_case`
(tests/cases.rs) and four `solve` lines in the regression list (a new `solve; args` kind).
Found on the side: `solve(x - x = e, x)` is the error "x doesn't occur in -e = 0: it holds
for every x when -e is 0, for none otherwise", where `0*x = e` says "no solutions"; when
the leftover is a decided nonzero constant that could say "no solutions" too (not changed).

## C4l: roots that depend on parameters (design, 2026-12-23)

**The gap.** C4h finds a factor in x only when its coefficients are rational numbers (the
gcd `g` of the groups by monomial), and takes the roots of h = p/g only for degree ≤ 2.
`(a*x - 1)*(x^2 + b)` (h of degree 3, no content in x) and `(x - a)(x - b)(x - c)` expanded
are "not solved exactly", though each has a factor `u·x − v` with u, v polynomials in the
parameters. (`x^3 - b*x^2 + x - b` was found already: its groups by monomial have the
gcd x² + 1, and h = x − b is linear.)

**Method: Kronecker's, over the parameters.** p ∈ ℚ[params][x], made primitive (whole
coefficients). By Gauss's lemma a factor f of p primitive in x is in ℤ[params][x], and
for any integer t, f(t) divides p(t) in ℤ[params]. A factor of degree d in x is
determined by its values at d + 1 integers (0, 1, −1: as `split_off_quadratics` does for
numbers). So, for d = 1 then 2 (while the degree left allows it):
1. Roots 0, 1, −1 of p are divided out first (so p(0), p(1), p(−1) are not 0).
2. Each value p(t) is a polynomial in the parameters: its divisors are the integer
   divisors of its content (`factor.rs`'s `divisors`, made `pub(crate)`) times products of the powers of its
   irreducible factors. **Those factors come from the same search one variable down**
   (`partial_factors`): a polynomial in several parameters is searched for a factor of
   degree 1 or 2 in each of its variables in turn (content in the variable by `MPoly::gcd`
   first), a polynomial in one variable too (first written with `Poly::factor`: see the end). The recursion ends because
   every level has one variable fewer. What no search splits is taken as irreducible,
   which can only leave candidates out, never add a false one.
3. Each choice of divisors (A of p(0), ±B of p(1), and for d = 2 ±V of p(−1)) is one
   candidate f = A + (B − A)x (d = 1) or A + ((U − V)/2)x + ((U + V)/2 − A)x² (d = 2);
   it must have the degree and its lead must divide p's lead in x (cheap), and then
   `MPoly::div_exact` decides. **A factor is "found" only by that exact division.** Found
   factors divide out (repeatedly: multiplicities), the search restarts on the quotient.
4. Content in x that depends on the parameters (κ = gcd of the coefficients, by
   `MPoly::gcd`) is taken off first. Its factors become `{≠ 0}` guards on every root
   (where κ = 0 the equation is 0 = 0), as C4h does for degree 0.

**Where it plugs in.** `high_degree` (`solve_parameters.rs`): after C4h's content in x,
if h (`rest`) still has degree ≥ 3, h is read as an `MPoly` (atoms of the parameters, x
last: `fraction_free::polynomials`), `mfactor::low_degree_factors` splits it, and each
factor of degree 1 or 2 goes to `add_formula_roots` with its Canon coefficients (so guards
are C4f's, `{u ≠ 0}`); what remains of degree ≥ 3 is listed unsolved, as before.

**Bounds** (a bound counts exact numbers' size; nothing overflows to stop it).
`MAX_VARS` = 8 (x and 7 atoms), degree in any searched variable ≤ 64, at most
`MAX_DIVISORS` = 256 divisors of one value, and one shared work budget `MAX_WORK` = 2·10⁶
units per solve: each candidate costs the terms of the polynomials it builds, each
division the product of the terms of dividend and divisor; `MPoly`'s 10⁴ terms still
applies. A value with more divisors, a gcd that doesn't fit, or an empty budget ends that
search: the factors found so far stay (each proven), and what is left over is the
existing "not solved exactly" (decision 4: "none found", not "none"). Nothing decided
becomes undecided: the answers that exist today are produced by the code before this one.

**No user choice needed.** Alternatives weighed: lifting (Hensel/Wang), which finds
factors of any degree but needs a univariate factoring into irreducibles (ours has only
linear and quadratic factors); interpolating factors of p(t₀, …) at integer points, which
has to match factors across points. Kronecker's is the simplest that is complete for
linear and quadratic factors in x and uses only what exists.

## C4l as built (2026-12-23)

`solve((a*x - 1)*(x^2 + b) = 0, x)` is `x = 1/a {a ≠ 0} or x = -sqrt(-b) {-b ≥ 0} or x =
sqrt(-b) {-b ≥ 0}; for a = 0: x = -sqrt(-b) {-b ≥ 0} or …`; `(x - a)*(x - b)*(x + 1)` is
`x = -1 or x = a or x = b` (it was the quadratic formula with `sqrt((a + b)^2 - 4*a*b)` and
a guard `≥ 0`); `x^3 - (a + b + c)*x^2 + … - a*b*c` is `x = a or x = b or x = c`;
`(x^2 - a^2)*(x^2 - b^2)` is `x = a or x = -a or x = b or x = -b`; a content in the parameters
is a guard on each root (`(a + 1)*(x - a)*(x^2 + b)`: `x = a {a + 1 ≠ 0} …; for a = -1:
every x`). `x^3 + a*x + b` is still "not solved exactly" (no factor of degree 1 or 2 in x).

**As designed**, in `cas/mfactor.rs` (new): `low_degree_factors(p, var) -> Split { content,
factors, rest }`, Kronecker's method over the other variables (design above), every factor
found by `MPoly::div_exact`; `partial_factors` is the recursion one variable down (monomials,
then degree 1 and 2 in each variable). Plugged into
`high_degree` (`parametric_split`): h = p/g read as an `MPoly` through
`fraction_free::polynomials`/`canon_of` (the atoms of the parameters, x last), each factor's
coefficients to `add_formula_roots`.

**What differs from the design.**
- It also runs on h of **degree 2** (`rest.len() > 2`, not `> 3`): `(x - a)*(x - b)` is better
  as two roots than as the formula. When the quadratic is its own only factor, the old formula
  path is kept (`whole`), so no earlier answer changed except where a factor was found.
- The content's guards also go to the roots of g (the rational factors), not only to those
  of h (`extra`), since where the content is 0 every x solves.
- `x^3 - b*x^2 + x - b` (the example in the brief) was already found by C4h: the groups by
  monomial have the gcd x² + 1 and h = x − b is linear. The cases above are the new ones.
- `factor.rs`'s `divisors` is now `pub(crate)` (one home for divisors of an integer), and
  `MPoly::vars()` was added; nothing else of `MPoly` changed (`gcd` untouched).
- Bounds as designed: `MAX_VARS` 8, `MAX_DEGREE` 64 per variable, `MAX_DIVISORS` 256,
  `MAX_WORK` 2·10⁶. Past one, what was found stays and the rest is "not solved exactly". The
  budget is per `low_degree_factors` call, shared by all its nested searches.

**Found.** An eigenvalue cubic with a letter (`eigen([[a, 1, 0], [1, a, 0], [0, 0, a]])`) was
listed "not solved exactly" and now has λ = a, a - 1, a + 1: `eigen.rs`'s test for the unsolved
case now uses a companion matrix (`[[0, 0, a], [1, 0, b], [0, 1, c]]`, an irreducible cubic).
Not done: factors of degree 3 or more in x (they would need an irreducible univariate
factoring beyond `Poly::factor`'s linear and quadratic ones: Hensel lifting), and the
solver's `rest` of degree ≥ 3 is still unsolved.

**Tests:** `parameters.rs` `roots_that_depend_on_the_parameters_are_found`; `mfactor.rs`
(`linear_factors_with_parameters_are_found`, `what_has_no_factor_gets_none`,
`a_content_in_the_parameters_is_taken_off`, the bounds, property
`the_factors_found_multiply_back`); property `factors_with_parameters_in_both_coefficients_are_found`
((u·x − v)(x² + w)(x − r) from 12 expressions in a, b, c, 20,000 cases); stress
`roots_that_depend_on_parameters_are_bounded` (up to 12 parameters, big contents, many
divisors, degree 16, powers up to 64), 0.7 s debug.

**The search's cost (same day, after review).** C4l first made the full tier's
`constrained_extrema_of_hostile_functions_of_three_variables_are_bounded` time out: the
constrained solver asks for roots of degree 7 and 8 equations with two parameters (debug: a
product of eight linear forms with sin(x) + y + z = 0, 9.8 s before C4l, 98 s with it, one
call up to 18 s). Nearly all of it was `Poly::factor` on the values p(t), polynomials in one
variable with huge coefficients (its rational roots and quadratic factors); `MAX_WORK`
didn't count it. Two changes:
- **One variable is searched like several** (no `Poly::factor` in `mfactor.rs`): the same
  pruned Kronecker search, its values numbers.
- **`Sample`: q read modulo 101 at numbers for the other variables.** A factor of degree d
  stays one there, so with no monic factor of degree d (all 101 or 101² of them are tried)
  there is none to look for; with some, only divisors with A·g(t)/g(0) at t are paired, and a
  candidate must also divide q at two other sets of numbers before the division in all the
  variables. A necessary condition, so no factor is lost by it.

After: 20 s for that input (the factors now found give the constrained solver more to do),
9 s and 4 s for its neighbors (0.9 s and 2.1 s before C4l). The roots of a few answers print
in another order (`(x^2 - a^2)*(x^2 - b^2)`: `-a, a, -b, b`).

**A missed factor, found by the 20,000 cases and fixed.** A polynomial in several parameters
that is a quadratic in one, with no factor in it, was taken whole, though it splits in
another (`(2a - c - b)(1 + 2a - c)` in a, b, c): the divisors it gave were too few and
`b·x - v` was not found. Now only a real split ends the walk over the variables
(`split_something`); the case is in `parameters.rs` and the proptest regressions file.

## C4l as built, degree 3 and up (round 27, 2026-12-23)

**The gap closed.** `(x - (a^3 - 2))*(x - (2*a^3 - 7)) = 0` is now `x = a^3 - 2 or
x = 2*a^3 - 7`, not the discriminant formula (`sqrt(a^6 - 10*a^3 + 25)`, which Canon can't
tell is a perfect square): finding either root needs its value at x = 0,
`(a^3 - 2)*(2*a^3 - 7)`, split into its two cubic-in-a factors, which `partial_factors`
could not do before (it tried degree 1 and 2 in each variable, so two irreducible cubics
multiplying together stayed one candidate, too big to be either root alone). A factor of
degree 3 or more in x itself is also found now: `(x - b)*(x - (a^3 - 2))*(x - (2*a^3 - 7))`
= 0 (expanded) is `x = b or x = a^3 - 2 or x = 2*a^3 - 7`; `(x^3 - a)*(x - b) = 0` was
already `x = b; not solved exactly: a - x^3 = 0` (x − b alone was enough), and
`(x^3 - a)*(x^3 - b) = 0` finds one cubic factor and leaves the other as `rest` (a lone
cubic has no formula either way, so this isn't a new answer, only a cleaner one
internally).

**How.** Kronecker's method (the design above) generalizes past degree 2 the same way for
any degree d: the d + 1 points are 0, 1, −1, 2, −2, … (`sample_points`), and the candidate
through them is built by Lagrange interpolation (`interpolate`) instead of the degree 1 and
2 formulas written out by hand. What changes underneath is `Sample`: for degree 1 and 2,
trying every monic polynomial of that degree modulo the prime is cheap (at most PRIME² of
them), but for degree 3 and up it's the prime cubed and more, too many. Instead, the
sample is split into its own irreducible factors modulo the prime
(`modular::distinct_degree_factors`, then `equal_degree_factors` on a group with more than
one factor of its degree — distinct- and equal-degree factorization, the textbook's
Hensel's-family of algorithms up to but not including the lifting step itself, since a
candidate here is only ever matched by its number modulo the prime, never rebuilt from
it), and every product of those factors with the right degree is tried
(`monic_factors_of_degree`, `subset_products`), bounded by `MAX_DIVISORS` as the other
divisor lists in this file are. The two new functions in `modular.rs` (its home for
modular work; `cas/modular.rs` as built) are generic: a monic, squarefree `Poly<ModP>` in,
its irreducible factors (grouped by degree, then split within a group) out, each bounded by
its own small step count (`MAX_STEPS`), independent of `mfactor`'s shared work budget (that
budget still charges a cost for calling them, an estimate, not their exact step count: a
small open choice, not a decided promise).

**Bounds.** A new `MAX_FACTOR_DEGREE` (6) caps the degree looked for, a scope choice (not a
hard limit the algorithm needs): the search's own cost is no longer the brute-force
PRIME^d it would otherwise be, but recombining divisors at d + 1 points still grows with d,
and the C4l cost note below shows this search already came close to a timeout once. 6 was
chosen to clear degree 3 (the ask) with headroom, measured against the two tests the first
round of C4l's cost note names: `constrained_extrema_of_hostile_functions_of_three_variables_are_bounded`
went from 29.5 s before this round to 39.5 s after (debug, all cases; no case alone is
close to its own 60 s timeout), and a new stress case with ten cubics in one parameter
multiplied together, plus a degree-16 factor on top, stays under 10 s. Past `MAX_WORK` the
search still ends with what it has found, as before: never a false factor, only fewer, and
a lone cubic or higher that nothing splits is correctly "not solved exactly" either way,
since there is still no formula past degree 2 (`add_formula_roots`).

**What differs from the design.** `solve_parameters.rs`'s `parametric_split` used to pass
every factor `mfactor` found straight to `add_formula_roots`, which only has a formula to
degree 2 (`unreachable!` past that, by design, since C4l's original search never found
degree 3 or more); now a factor of degree 3 or more found there joins `rest` instead (it
still gets multiplied back in, so `rest` is exactly as complete as before this round, just
sometimes assembled from fewer, found pieces internally).

**Tests:** `mfactor.rs`'s own tests (`a_linear_factor_in_x_is_found_despite_a_cubic_cofactor`,
`two_cubic_factors_in_x_leave_one_of_them_as_rest`,
`a_product_of_two_cubics_in_one_parameter_is_split_apart`); `modular.rs`'s
`distinct_and_equal_degree_split_a_product_of_known_pieces`; property
`a_product_of_cubics_in_one_parameter_is_found` (properties.rs, 20,000 cases); stress
`factors_of_degree_three_and_up_with_parameters_are_bounded`.

## Factors that are never 0, as built (2026-12-25)

`solve(x/e^x = 0)` was refused for a day: one form for powers of a base (c1-canon.md) writes
`1/e^x` as `e^(-x)`, a factor on top where it had been a denominator, and x in two places is
no polynomial. The comparison with the version before had looked at integrals, not at `solve`.
`solve_plain` now drops the factors all terms share that are 0 nowhere (`factor.rs`,
`without_never_zero`; `Canon::is_never_zero`: a power of a known positive base), so
`(1 - x)*e^(-x) = 0` and `x*e^x + e^x = 0`, never solved before, are too. The exact critical
points had this for powers of e alone; both use the one helper now.

On random equations with powers of e, π, 2, 3 and 1/2, against the version before that form:
about 1 in 3 500 is still lost, 1 in 35 newly solved. What's left is a fraction in eˣ
(`e^(-x)/(e^(-x) + 5) = 2`) and a coefficient that joins the power (`(e - x)*e^(-x)`):
a polynomial in eˣ, C4n.

## C4m: the cubic formula, as built (2026-12-25)

`solve(x^3 - 3x + 1 = 0, x)` is `x = 2*cos(8*pi/9) or x = 2*cos(4*pi/9) or x =
2*cos(2*pi/9)`; `solve(x^3 + x + 1 = 0, x)` is Cardano's root and, in ℂ, its pair. The
user's choice: Cardano for one real root, cosines for three, no quartic formula; rational
coefficients only. `cas/cubic.rs`; `rational_roots` calls it for an irreducible cubic.

**The forms** are picked to evaluate accurately, since the printed tree is what is worked
out in f64. One real root is `u − p/(3u)` with u the cube root of `|q|/2 + √D` (two
positive numbers), its sign out front: `x^(1/3)` of a negative number is NaN. Where that
difference cancels (p > 0, √D ≫ |q|/2) it is `−q/(u² + p/3 + (p/3u)²)`; the pair's
`u − |p|/(3u)` likewise is `2√D/(u² − p/3 + (p/3u)²)`. A root that loses digits in adding
up (much smaller than shift + t, or from a cosine near a double root) is `1/y`, y the root
of the reversed cubic, when that magnifies less (`magnification`). Cosine angles are exact
where acos gives a textbook angle, brought into [0, π]. A pure cube keeps undoing's forms
(`2^(1/3)`), and where x occurs once, undoing is still tried before any formula.

**What the roots flow into.**
- A condition `g(x) ≠ 0` on a cubic's root is decided by dividing g by the cubic.
- **Not a special case of a parameter:** `(a^3 - 3a + 1)x = 1` stays under its guard; put
  back in, nothing sees that the root makes the coefficient 0.
- **Critical points and equilibria** (`stationary.rs`) are now exact where they were
  numeric. Two factors crossing at a cubic's root find it in two forms, so two points that
  intervals can't prove apart or equal are "can't tell" (`add_point`).
- **`eigen` takes the formula for a matrix of fractions** (since round 30:
  vectors-matrices.md, "Eigenvectors modulo a factor"). Put back into A − λI, the roots
  gave a 4×4 block matrix zero vectors, so a matrix with letters or roots in it still
  leaves a cubic unsolved (`solve_without_cubic_formula`), and `equilibria` in space shows
  such eigenvalues as numbers (Lorenz's C±).
- `solve(cubic, x, lo, hi)` now answers exactly, all roots, as a quadratic always did.

**Tests:** `tests/solve.rs` (forms, small roots, `eigen`), `tests/stationary.rs`, the
property `solve_finds_a_cubics_roots` (count by the discriminant, each real root within
1e-11 of an exact sign change), `stress.rs`'s `the_cubic_formula_is_bounded`.

## C4n: a polynomial in one function of x, as built (2026-12-25)

`e^(2x) - 3e^x + 2 = 0` is `x = 0 or x = ln(2)`; `cos(x)^2 = sin(x) + 1` is two families;
`sqrt(x+1) = x` is `sqrt(5)/2 + 0.5`. `cas/one_function.rs`, tried where the equation is
no polynomial in x and x occurs more than once. It reads the numerator's terms, names t,
solves the polynomial in t as any equation (`solve_plain`, so parameters and the cubic
formula come with it) and undoes each `t = tᵢ` with `isolate`.

- **t** is `b^w` (one base b known positive; each exponent a whole multiple of w plus a
  constant, which joins the coefficient: `e^(1-x)` is e/t; w's first coefficient is
  positive), `sin(v)` or `cos(v)` (the other through sin² + cos² = 1), `tan(v)` for
  `a·sin(v) + b·cos(v) = 0`, or `sqrt(a·x + b)`, where x is `(t² − b)/a`.
- **Not this:** x outside t; two bases (`4^x - 6·2^x + 8`: 4 isn't read as 2²); two
  arguments (`cos(2x) = sin(x)`); `sin(x) + cos(x) = 1`; `tan(x)^2 = tan(x)` (only sin,
  cos, the powers and roots were asked for).
- **Honesty:** nothing listed is "no real solutions", never "no solutions" (complex
  values of t weren't followed back to x). A t polynomial with no method leaves its
  factor written in x as unsolved.
- **The shared power behind constants** (`factor.rs`, `without_never_zero`): when every
  term has bᵘ⁺ᶜ with the same u, all are divided by bᵘ, so `(e - x)·e^(-x)`, which Canon
  holds as `e^(1-x) - x·e^(-x)`, is `e - x`.
- Undoing writes `ln(1/e^u)` as −u now (`e^(2x+1) = e^x` is −1).

**Tests:** `tests/solve.rs` (four tests of forms, the lost equations among them), the
properties `solve_finds_planted_roots_in_e_to_the_x` and `..._in_sin_x`, `stress.rs`'s
`an_equation_in_one_function_is_bounded`.

## Decimals beside long roots, as built (2026-12-25)

Asked by the user: `solve(x^3 - 3x + 1 = 0, x)` is `x = 2*cos(8*pi/9) ≈ -1.87939 or …`, and a
complex root `… ≈ 0.341164 - 1.16154i`. The exact form stays the answer. `cas/decimals.rs`;
the pieces are in `cas/words.rs` (`Piece::About`), so the command bar and the row agree.

- **Long** is 8 nodes or more: every root the cubic formula writes, `(ln(7)/ln(3) + 1)/2`, a
  quadratic's whose coefficients are roots themselves; not `(1 + sqrt(5))/2`, `2^(1/3)` or
  `ln((3 - sqrt(5))/2)`. For a root that isn't real, 16: it is two numbers.
- **When one is long, the others have theirs too** (real ones and the rest apart), so they
  can be placed beside each other; never a fraction or ±i, which are exact as they stand.
- **Six digits**, as the point lists and approximate eigenvalues have, all of them right: from
  an interval around the root (`enclose.rs`), narrowed until both ends round the same.
- **None** for a root with a parameter. A condition beside a root comes after its decimal
  (`≈ -1.87939 {a ≠ 0}`).
- Worked out once, in `solve_equation` (`Solutions::decimals`): a row is set again every frame.
- The long coordinates of exact critical points and equilibria have theirs too
  (critical-points.md).

**Tests:** `long_roots_have_decimals_beside_them`, and the property
`decimals_beside_a_cubics_roots_are_its_roots` (each decimal put back into its cubic).

## What C4n left, as built (2026-12-25)

`4^x - 6*2^x + 8 = 0` is `x = 1 or x = 2`; `sin(x) + cos(x) = 1` is `2*pi*n` and
`pi/2 + 2*pi*n`; `x*ln(x) = 0` is `x = 1`; `x^4 - 5x^2 + 3 = 0` has four roots. In
`cas/one_function/`, `cas/factored.rs`, `cas/composed.rs` and `cas/join.rs`. The order where
the equation is no polynomial in x: undoing, one function t, multiples of one angle
(inside the same call), parameters' coefficients (C4f), a product.

- **Bases** (`one_function/bases.rs`): each fraction base is written g^k with g > 1 and |k|
  largest; when all have one g, they are one atom. Only when there are two bases or more.
- **t = tan(v) or ln(v).** The domain of t holds by construction (x was found by undoing
  it), so it isn't repeated in braces. These roots are sorted by value (ln(1 - x) falls).
- **Multiples of one angle** (`one_function/angles.rs`): sin(kv), cos(kv) for |k| ≤ 12 and
  terms of degree ≤ 64, by Chebyshev's polynomials, reduced by s² = 1 − c² to
  P(c) + s·Q(c). Then: a polynomial in c (no s); in s (c to even powers); else a factor c
  or s taken off, each solved; else a·s + b·c = d.
- **a·sin(v) + b·cos(v) = c** (`one_function/harmonic.rs`), a, b, c numbers: none when
  c² > a² + b² (proven); v₀ and π − v₀ − 2φ when c is the value at v₀ = 0, ±π/2 or π; else
  sin(v + φ) = c/√(a² + b²) by undoing, φ = atan(b/a). c² = a² + b² is one family.
- **Products** (`factored.rs`): the numerator read as a polynomial in its atoms (x, ln(x),
  e, e^x, …) and split by the powers all terms share, then by `mfactor` with each atom in
  turn as the variable (`factor.rs` alone doesn't split `(x − 1)(ln x − cos x)`). Each
  part is solved (not split again). A part with no method is listed unsolved; if none is
  solved, the equation is refused. A part with a parameter and no root listed refuses the
  whole (`x*a^x`: a^x = 0 is "none" for a > 0 only).
- **Joining** (`join.rs`): the factors' roots and families, each once. Two roots are one
  when their difference simplifies to 0, two when an interval proves it isn't. A family
  swallows the roots and families inside it. What can't be told, or families that overlap
  in part (πn/2 and πn/3), refuses. The domain is checked **after** joining.
- **g(x^k), deg g ≤ 3** (`composed.rs`), for irreducible factors of degree 4 and up: all
  real roots; the non-real ones of x² = t < 0; any other non-real root is only said
  ("more roots in ℂ, not listed"). `solve_without_cubic_formula` keeps such factors
  unsolved, as it does cubics (`Higher::Unsolved`); `eigen` of fractions takes them.
- **The note about ℂ** (`words.rs`) now also follows "no real solutions; in ℂ: …" when
  more non-real roots exist than listed (`x^6 = -1` had x⁴ − x² + 1 unsolved before).

**Differs from the plan:** expansion is in `angles.rs` (no multiple-angle helper in
`identities.rs` or `trig_integrals.rs` fits); tan(v/2) isn't used.

**Left:** bases like 2 and 3; multiples past 12, or two angles (x and x + 1) unless a
product; equations like sin(2x) + cos(2x) + sin(x) = 0 that neither factor in s, c nor
reduce; `sin(x)^2 - 3 sin(x) cos(x) + 2 cos(x)^2 = 0` (homogeneous, through tan) unless it
factors; a product with a parameter as a factor (`a*x*ln(x)`); non-real x^k roots for
k ≥ 3 and non-real t; a root written two ways (`sqrt(e^(-2))` for 1/e, from undoing
ln(x^2)).

**Tests:** `tests/solve.rs` (the last six tests), the properties from
`solve_finds_planted_roots_in_powers_of_two` on (each listed root and family holds, and a
scan of [−7, 7] finds none missing), `stress.rs`'s `what_c4n_left_is_bounded`.

## Round 32's solve, as built (2026-12-27)

**A polynomial in one function was a chain.** `sin(12x)^5 + cos(x) = 0` (C4n's stress test) overflowed 1 MB on Windows: `InT::polynomial` added hundreds of terms left to right, one level each. `balanced_sum` (`one_function.rs`) adds them as a shallow tree: 1040 KB needed before, 197 KB after. Anything built from a list of terms should be added this way.

**A range on an exact answer** (`cas/solve_range.rs`). Only a range written in the call cuts; the view cuts nothing. Ends are exact expressions, an end counts, and membership is `decided`; what can't be decided stays as `{lo ≤ r ≤ hi}`. A family offset + period·n with numbers for both gives its members (n from intervals, so every other n is proven outside), at most `MAX_CASES` = 64; a longer list, a parameter, or n not linear (`±sqrt(πn)`) stays a family under the range. Roots in ℂ are dropped. Nothing left is `no roots in 0 ≤ x ≤ 1`.

**A complex quadratic** (`cas/solve_complex.rs`): constant coefficients, one not real, x = h ± sqrt(w) with sqrt(p + qi) in real roots. Before, `x^2 = i` said "no real solutions" and `x^2 + x = i` "no solutions", which was false. Cubes and higher with a complex number are as before.

**Logs, absolute values and monotone sums** (`cas/solve_methods.rs`), each listing every root or claiming nothing:
- Σ qₖ·ln(uₖ) + numbers = 0, two or more logs of x, fractions qₖ: Π uₖ^(M·qₖ) = e^(−M·d), with every uₖ > 0 checked at each root; ln of a number is one more factor. No log inside a log.
- |u| with x in it, at most 3 different ones, not nested: each sign solved, each root kept where its signs hold. A choice where every x solves beside another root can't be listed (`abs(x) + abs(x − 2) = 2`): no claim.
- a sum whose terms with x all rise or all fall (x^odd, ln and sqrt of a line, b^(line)) has one root at most; 0, ±1…±10, a few fractions, e and 1/e are tried exactly. Found: the answer. Not: the refusal or numeric search, as before.

**Guards.** tan, cot, sec and csc have real poles only, so at a number that isn't real their `defined` guard holds and is dropped. `a^x = 0` is `no real solutions {a ≠ 0}; for a = 0: every x {x > 0}`: `Solutions::nonzero` holds what must not be 0, and its zeros are cases like a root's guard. `b*a^x = 0` also needs b ≠ 0, which it did not say before.

## What round 32 left, as built (2026-12-27)

**Families that aren't linear in n, in a written range** (`cas/solve_preimage.rs`). n occurs
once in `sqrt(pi*n - 1)` or `1/(pi*n)`, so the range is carried back through each operation
around it (+, −, ×, ÷, powers k and 1/k, b^u, ln, sqrt, cbrt), by intervals that only grow.
The whole numbers left are then checked one by one, as a linear family's are; every other n
is proven outside. A set with no end (`sin(1/x) = 0` over −1..1), more than `MAX_CASES`, or
an operation not in the list (abs, the trig inverses) stays a family under the range.
Families that aren't linear share members (±sqrt(πn) at 0), so those of one answer are
listed all together or not at all, and two values that can't be told apart keep them
families: a root is never said twice.

**x^k = a + bi** (`solve_complex.rs`, `roots_of_a_number`; k = 3..8). All k roots by de
Moivre in real functions, |t|^(1/k)·(cos α + sin α·i) with α = (θ + 2πm)/k, so nothing
depends on which branch a complex root takes. Textbook angles are radicals, 3π/4 among
them; others stay cos and sin (of atan, when θ isn't a fraction of π). `isolate`'s power
step lists them, so `(x − 1)^3 = i` has them too. k ≥ 9 is as before ("no real solutions").

**A base below 0.** b^w is never 0 where it has a value (|b|^w > 0): `(-2)^x = 0` is "no
solutions".

**A factor without x that may be 0** (`factored.rs`): `a*x*ln(x) = 0` is `x = 1 {a ≠ 0};
for a = 0: every x {x > 0}`.

Quadratics in sin and cos (`sin(x)^2 + 3*sin(x)*cos(x) = 1`) were already solved, by the
double angle (C4n's `angles.rs`): nothing to add.

**Left.** `ln(x^2) = 2` gives `sqrt(e^2)`: Canon keeps a root of a power of a positive
constant (`(2^2)^(1/2)` is 2, `sqrt(e^2)` is as written), which is simplify's to fix.
`(-2)^x = 1` and `a*(-2)^x = 0` have no exact method.

## Round 34's solve, as built (2026-12-27)

**Negative bases** (`cas/isolate/exponential.rs`). The program's meaning (domain.md, the
evaluator): a negative base has a real power only at a whole exponent. So c^u = t with c < 0
exact is u = k for the whole k with |c|^k = |t| and (−1)^k the sign of t, and nothing else:
`(-2)^x = 4` is `x = 2`, `= -8` is `x = 3`, `= 3` and `= 8` are "no real solutions",
`(-2)^(x^2) = 16` is `x = -2 or x = 2`, `(-2)^sin(x) = 1` is `x = pi*n`. Still "can't solve":
a t that isn't an exact number (`= a`, `= sqrt(2)`), c = −1 with t = ±1 (every even or odd k),
and a |t| of more than 64 bits that the powers tried don't reach.

**"None" for a ≠ 0 only.** `a*2^x = 0` said "no real solutions", and `a*sqrt(x) + a = 0` "no
solutions": undoing divided by a, found nothing and dropped the condition. Now what was divided
by goes to `Solutions::nonzero` when no case is left, and the special case follows:
`no real solutions {a ≠ 0}; for a = 0: every x`.

**x^3 = t with i and a letter in t** (`x^3 = a*i`) listed a non-real pair under `{a*i < 0}`,
conditions no real a meets, so for a real a the roots weren't there and nothing said so. The
pair is left out now and the answer ends "; more roots in ℂ, not listed". The real roots,
`(i*a)^(1/3) {i*a ≥ 0}` and its negative's, are right for every a (they look odd because a
must be imaginary for them). Placing the other two needs the argument of t, or "a real",
which no condition says.

**A curved family's members** cut to a range: an interval around u^(1/k) is now found by
halving on exact k-th powers (`solve_range.rs`, `by_bisection`), not ln and exp
(`solve(cos(x^3) = 1/2, x, 0, 5)`: 20 → 6 ms). The rest of the cost of a long list is
`Precision::ln` (about 0.34 ms a call at 32 bits, ln 2 worked out again each time:
`exact/interval.rs`).

**Left.** An answer that is an interval and single roots (`(abs(x) + abs(x - 1) - 1)*(x - 3) =
0`): two things are missing. `abs(x) + abs(x - 1) = 1` isn't solved at all (the sign split of
`solve_methods.rs` takes one |u|), and `Solutions::everything` is "every x where …" instead
of the roots, not beside them: it would be a list of intervals, printed with the roots
(`words.rs`), with `join.rs` dropping the roots inside one, and `judge`, `solve_range.rs`,
`solve_cases.rs` and `stationary.rs` each reading both.

## Round 35's solve, as built (2026-12-28)

`isolate.rs` is split: `undoing.rs` (which operations, read off the tree), `steps.rs` (one
undo applied to every case), `inverses.rs`, `pieces.rs`.

**Intervals beside roots** (`cas/solve_spans.rs`). `Solutions::intervals` holds `Span`s;
`Solutions::every` writes a set of conditions as a span when each is a comparison linear in
x with fractions, and `Solutions::settle` makes a union of spans and roots canonical (spans
that touch are one, none holds a root, one point is a root, the whole line is `every x`).
`everything` stays for every other set. A span beside a family, beside a root with a
condition, or under a condition that isn't a comparison (a cancelled denominator) is
refused. A written range cuts spans, and `every x` under no condition; a range end may be
any exact number (`0 ≤ x ≤ pi`). When an end's order against a span's isn't decided, one
span alone keeps the old form, `every x {x ≥ 0}{-1 ≤ x ≤ …}`; roots beside spans are then
"can't tell" (`RangeEndsNotProvable`).

**Several |u|** (`solve_methods.rs`, `by_signs`): a sign choice where every x solves is the
span where its signs hold, when every u is a line with fractions.

**Base −1** (`isolate/exponential.rs`). (−1)^u = 1 is u = 2n and = −1 is u = 2n + 1, so this
step names a whole number as a periodic one does, and a second one is refused. (−1)^x = 0
stays "no solutions", as every base below 0 (`zero_of_a_power`).

**A letter in a range search** (`solve_call.rs`). No numeric search with a letter that has no
value: the answer is the one the call without a range gives, cut to the range where it is
exact. `solve(x^x = a, x, 0, 5)` said "Unknown variable(s): a".

**An inverse held** (`solve_held.rs`). Undoing needs x once, so `sin(atan(x + x)) = 1/2` is
undone simplified, but simplifying now writes that sine as a root with x in it twice. The
last thing tried before refusing: the equation's one inverse trig call is a letter while the
rest is simplified, then put back. Found by comparing with round 34 (22 random equations had
lost their answers). One shape still does: `sin(atan(x))*abs(x)/(x + x) = 1`, whose signs are
split first, was "no real solutions" and is refused.

**A root of a root** (`isolate/power.rs`, `root_of_a_root`): `(x^3)^3 = 24` is `24^(1/9)`.

**Left.** `(abs(x) - x)*(x + 2)/(x + 5) = 0` and other spans beside a cancelled denominator;
spans with letters; `max` and `min`. Pre-existing and seen on the way:
`(-1)^x*(x - 1/2) = 0` lists `x = 0.5 {(-1)^(1/2) defined}`, a guard that is never true.
