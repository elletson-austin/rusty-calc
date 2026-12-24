# I3: the Risch algorithm

Status: decided; I3a–I3f built · Front: I (and O for I3a's bigints) · Touches: mathcore (exact/integer.rs, cas/poly.rs, new cas/risch/, cas/integrate.rs, lang/expr.rs for `RootSum`, cas/calculus.rs, numeric/compile.rs), document (help text)
Dates: discussed and decided 2026-11-29; scope revised the same day (decisions 1, 2, 7); I3b built 2026-11-30, I3c1 and I3c2 2026-12-01; I3d decided and built 2026-12-01; I3e decided and built, I3f decided and I3f1 built 2026-12-02; I3f2 built 2026-12-03
Checked by: `mathcore/tests/integrate.rs`, `rootsum.rs` (I3c2), `integer.rs` (I3a), `poly.rs` (I3b); `properties.rs` (`antiderivatives_differentiate_back`, `exact_definite_integrals_match_numeric`); `stress.rs` (hostile integrands); `mathcore/src/risch_checks.rs` (a derivative is never proved to have no antiderivative, in towers of ln, atan and exp; hidden relations found; what is undecided says why) and unit tests in `mathcore/src/cas/risch/`.

Front I's third step, after I2: decide whether an elementary antiderivative exists, and
find it when it does. C3 left this out of scope (`c3-integration.md`, "Where it starts");
the user brought it in on 2026-11-29.

## Where it starts

- `integrate(f, x)` runs SIN's methods (C3) and, after I2, trig reductions. When they fail
  the message can't tell "none exists" from "not found" (C3's decision 3).
- `Integer` is an i128 (`exact/integer.rs`); `numbers.md` decision 3 left "homemade or a
  crate" for when bigints were needed. Subresultants and Hermite reduction outgrow i128
  on ordinary inputs, so they are needed now.
- `Poly` is one atom with `Rational` coefficients. Risch works over a tower of
  differential fields ℚ(x)(t₁)…(tₙ), each tᵢ a log or an exp of the field below, so
  polynomials need coefficients that are themselves fractions of polynomials.
- No algebraic numbers yet (C4b). The log part of ∫ 1/(x³ + x + 1) sums over the roots
  of an irreducible cubic.
- Stewart §7.5 ("Can We Integrate All Continuous Functions?") says e^(x²) and sin(x)/x have
  no elementary antiderivative but doesn't prove it. This step proves it for e^(x²) and the
  like, per integrand; sin(x)/x stays undecided (trig is out of scope, decision 1).

How others do it: Axiom/FriCAS has the most complete Risch (Bronstein wrote much of it,
including the algebraic case); Maple and Mathematica run it behind heuristics; SymPy's
`risch_integrate` covers the transcendental case for exp and ln (no tan), after
`manualintegrate` and heuristics fail. Reference for every rule here: Manuel Bronstein,
*Symbolic Integration I: Transcendental Functions*, 2nd ed. (2005).

## Decisions (2026-11-29, the user's, in menus)

1. **Scope (revised 2026-11-29, the user's, after "how practical is it?" and "why isn't
   there a full implementation?"): rational functions, exp and ln, where every system but
   FriCAS stops.** Decided: ∫ of a rational function of x and towers of exp and ln over
   it (Bronstein ch. 2 and 5–7, the exponential and primitive cases); sinh and cosh come
   in through exp. Out of scope: the tan case (Bronstein §5.10 and ch. 8: few systems
   have it, SymPy doesn't, and its answers jump at π) and every algebraic integrand
   (below). Trig gets in later through e^(ix) once C4b brings i, if wanted then. First
   decided as "as many as it can, trig included: towers of ln, exp and tan"; revised
   when the costs were laid out ("How practical each stage is").
2. **Algebraic integrands are out (revised the same day).** Risch's papers only sketched
   them; Trager's algorithm needs integral bases and divisors on curves, the mixed case
   (√(eˣ + 1)) is partly still research, and Bronstein's volume II never appeared. √ of
   a quadratic stays with SIN's table and substitutions (C3, I2). First decided as a last,
   optional stage I3h (√ of a quadratic by Euler's substitution).
3. **Risch is the fallback and the decider.** SIN (and I2) run first, since their answers
   look like the textbook's and record steps. If they find nothing, Risch runs and either
   finds the answer or proves there is none: "e^(x^2) has no elementary antiderivative".
   When the integrand is outside what Risch decides (trig, roots, constants it can't decide, or past a
   bound), the old "may have none" message stays, saying why it couldn't decide.
   Rejected: Risch replacing SIN (answers unlike the textbook's, no steps); a separate
   command.
4. **Homemade bigints in `exact/`** (I3a; also `numbers.md`, closing its decision 3):
   `Integer` becomes small-or-big, an i128 fast path and limbs past it. No new dependency.
   Rejected: num-bigint (a dependency in a core crate); keeping i128 and giving up on
   overflow (Risch would rarely finish a proof).
5. **Generic `Poly<K>`** over a small `Field` trait. Today's `Poly` becomes
   `Poly<Rational>`; the tower's coefficients are a second real use (CLAUDE.md's rule on
   generics). Rejected: one recursive type with no generics.
6. **Log parts: ln and atan when they can be written, else a `RootSum`.** When the
   Rothstein–Trager resultant factors over ℚ into linear and quadratic factors, the answer
   is ln and atan over ℝ (Rioboo's conversion: no i, no jumps). Otherwise it's a new
   `Expr::RootSum`, Σ over the roots α of p of α·ln(v(α, x)), printed as
   `rootsum(z^3 + z + 1, z, z*ln(x - q(z)))`, with a note saying why. It plots, `diff`s
   and evaluates (by p's numeric roots), so there is always a formula. Rejected: an error
   naming the polynomial; always a RootSum.
7. **Constants are decided exactly, or the answer is "undecided"** (the same day, from
   "why isn't there a full implementation?"). Every step asks whether a constant is zero,
   which can't be decided in general (Richardson's theorem). Here the constants are exact
   rationals, algebraic numbers (C4b's, as they come), and one transcendental at a time
   treated as a symbol, π or e (each is proved transcendental, Lindemann and Hermite, so
   ℚ(π) has no hidden zero). Two at once (π and e: whether they're algebraically
   independent is unknown) or logs of numbers (ln 2 + ln 3 − ln 6 is 0) make the answer
   "undecided", never a wrong "none". This is what makes "none" a proof within its scope.

## The tower's type (decision 5, refined)

`Poly<K>` alone fixes the tower's height when the code compiles (`Poly<Frac<Poly<Rational>>>`
is exactly two levels), but Risch learns the height from the integrand at run time
(∫ x needs none, ∫ e^(eˣ) two). So:

```text
exact/   Field trait: zero, one, add, sub, mul, checked_div, is_zero (Option on overflow
         stays, as in Poly today; with bigints it becomes "past the work bound")
cas/     Poly<K: Field>   dense, today's algorithms made generic (div_rem, gcd, derivative,
                          square-free, subresultants), one copy of each
         Rational: Field  the bottom of every tower
         Tower: Field     one run-time type: a level number and, above level 0, a reduced
                          fraction of Poly<Tower> one level down (Box'd), plus the
                          monomial each level adds (Monomial::{Log(u), Exp(u), Tan(u)},
                          its derivative Dt in the level below)
```

Generic code runs on both `Poly<Rational>` (fast, today's uses) and `Poly<Tower>` (Risch).
`Tower` is plain owned data with `Clone`; no `Rc`. This is the one recursive coefficient
type; nothing else is generic.

## The stages

Each one is a step with its own "as built" note here, tests first, every rule citing
Bronstein by section in its doc comment. Stewart has none of these algorithms (its §7.4
does partial fractions by hand, with no Hermite or Rothstein–Trager), so each rule also
gets a one-line idea of why it holds here, as I2's decision 3 asks. Bronstein's section
numbers below are from memory of the 2nd edition, to be checked against a copy.

| Stage | What | Bronstein |
|---|---|---|
| **I3a** | Bigints: `Integer` small-or-big (it loses `Copy`, so each use changes once); `Rational` over it; properties against i128 where both fit; stress on huge products | (numbers.md) |
| **I3b** | `Field`, `Poly<K>`, `Poly<Rational>` replacing `Poly` with no behavior change; subresultant PRS and resultants | §1.4–1.5 |
| **I3c** | Rational functions, a decision procedure, in two parts. **I3c1** (built): Hermite reduction (rational part, no factoring), Lazard–Rioboo–Trager (log part from the subresultants), Rioboo's ln → atan over ℝ, for resultants that split over ℚ into degrees 1 and 2. **I3c2**: `Expr::RootSum` (diff, compile, print, parse, canon) for the rest | §2.2, §2.5, §2.8 |
| **I3d** | The tower: rewrite f as a rational function in monomials over ℚ(x), checking each new one is transcendental over the field below (e^(2x) is (eˣ)², ln(x²) is 2 ln x, e^(ln x) is x); sinh, cosh → exp; atan of a rational function is a primitive monomial (its derivative is rational, so no i); sin, cos, tan and roots → undecided (decisions 1, 2) | ch. 9 (structure theorems), §5.1 |
| **I3e** | Transcendental Hermite reduction and the residue criterion (the log part exists only if the residues are constants), for every monomial kind; the primitive (ln) case: polynomial reduction, limited integration | §5.3–5.8 |
| **I3f** | The hyperexponential (exp) case: the Risch differential equation y′ + f·y = g, degree bounds, its parametric form; this proves ∫ e^(x²) has none | §5.9, ch. 6–7 |
| ~~I3g~~ | Out of scope (decision 1, revised): the hypertangent (tan) case. Trig may come later through e^(ix) once C4b brings i | (§5.10, ch. 8) |
| ~~I3h~~ | Out of scope (decision 2, revised): algebraic integrands, √ of a quadratic included | (Trager's thesis) |

## How practical each stage is (assessed 2026-11-29, after I3a)

The user asked how practical the whole algorithm is; this is the answer, and the plan
now follows it. In short: I3b–I3c are certain and pay off at once; I3d–I3f are a
multi-session project, decided on after I3c; I3g and I3h were stretch goals, and are
out of scope since (decisions 1 and 2, revised: the plan stops where every system but
FriCAS stops).

- **I3b–I3c: very practical, do next.** Hermite plus Lazard–Rioboo–Trager is a complete
  decision procedure for ∫ P/Q, a few hundred lines on `Poly<K>` and subresultants;
  I3a gave it the numbers it needed. It covers what `apart` can't (1/(x³ + x + 1), high
  powers of irreducible quadratics, denominators with no rational root), and its answers
  are checked by differentiating back, as C3's are.
- **I3d–I3f: practical but large; decide after I3c.** About what SymPy has
  (`risch.py`, `rde.py`, `prde.py`: some 4 000 lines of Python, following Bronstein
  closely), so several steps the size of I3a or more. The hard parts:
  - *Building the tower (I3d)* means deciding that a new eˣ or ln x isn't already in the
    field below, which needs deciding whether constant expressions are zero: undecidable
    in general (Richardson). Rational and algebraic constants are fine; π and e need care,
    or an "undecided" answer.
  - *Constants grow on the way:* ∫ 1/(x² − 2) is ln|x − √2| − …, so the tower's constant
    field must become ℚ(√2) mid-integration. Algebraic numbers in the coefficients, which
    overlaps C4b.
  - *The Risch differential equation and its parametric form* (Bronstein ch. 6–7) are most
    of the work, with degree bounds and many special cases: where implementations have
    their bugs.
  - *"None" can't be checked by differentiating.* Found answers keep C3's oracle; proofs
    of "none" get only the property that Risch never says "none" for an integrand made by
    differentiating something. It catches wrong refusals, not wrong proofs.
- **I3g: hard; out of scope.** Bronstein's hypertangent case needs a coupled system of
  two differential equations; few systems implement it (SymPy doesn't), and answers via
  tan(x/2) jump at π and need making continuous over ℝ. Research-paper territory with
  little reference code. Trig may come cheaper through e^(ix) once C4b brings i (as big
  CASes do), with answers turned back to real form, a choice to make then.
- **I3h: not practical; out of scope.** The full algebraic case (Trager:
  function fields, integral bases, divisors) is essentially only in Axiom/FriCAS. Euler's
  substitution for √(ax² + bx + c) stays the scope.

**What "complete" realistically means here:** rational functions, exp and ln decided,
with "none" proved in those cases: e^(x²), eˣ/x, 1/ln x, e^(eˣ). sin(x)/x would follow
through e^(ix) if trig is brought in after C4b; until then trig and roots are "undecided". That
is about SymPy's reach, and well past a Calc II course.

**The order now:** I3b → I3c (then stop and judge how the code feels) → I3d–I3f, if
wanted. That is the whole plan: nothing after I3f.

## Wired into `integrate` (decision 3)

```text
cas/integrate.rs   antiderivative: SIN's methods (and I2's); on "not found" → risch
cas/risch/         mod.rs        risch(f, x) → Decided::{Found(Integrated), None(Proof),
                                                Undecided(Reason)}
                   (the full list of files: "The files" below)
```

## The files (`crates/mathcore/src/cas/risch/`; moved here from CLAUDE.md's architecture block, O7a, 2026-12-05)

One line per file, checked against the directory. Everything is `pub(crate)` except
`structure.rs` and `surd.rs`, which are private to `risch/`. `mod.rs` is the only public
door: `decide`.

- `mod.rs`: `decide`, what the integrator calls after SIN; `Decided::{Found, None, Undecided}`.
  Tested in `src/risch_checks.rs`, at the top of mathcore since it parses and evaluates.
- `rational.rs` (I3c1): the rational case: Hermite reduction, Lazard–Rioboo–Trager, ln and
  atan. For roots of degree 3 or more, `Expr::RootSum`, `rootsum(p, z, f)` (I3c2): Σ f over
  the roots of p, evaluated in `numeric/root_sum.rs` by numeric roots, continuous on ℝ.
- `tower.rs` (I3d): a tower's numbers, `Tower`; level 1 is ℚ(t).
- `surd.rs`: the field K(√w): numbers a + b√w over a field K (the quadratic factors of the
  Rothstein–Trager resultant, and Rioboo's conversion to atan when the roots are complex).
- `levels.rs` (I3d): a tower's description: what each level adds (x, ln, exp, atan) and D.
- `structure.rs` (I3d): whether a new ln, exp or atan is new over the tower (the structure
  theorems).
- `convert.rs` (I3d): Expr ↔ tower, and why an integrand is undecided (`Undecided`).
- `hermite.rs` (I3c, I3e): Hermite reduction for any field and derivation, and its split in
  a tower (an exp's special part, powers of t, taken out first).
- `log_part.rs` (I3e): the residue criterion and the log part, shared by the primitive and
  the exponential case.
- `primitive.rs` (I3e): any tower of ln and atan decided, level by level: the residue
  criterion and polynomial reduction, so "none" is a proof.
- `parametric.rs` (I3e2): the parametric problem Σ cᵢfᵢ = Db, limited integration in any
  tower, exp levels too.
- `exponential.rs` (I3f): exps in any tower decided, each power of the Laurent polynomial
  by `rde.rs`.
- `rde.rs` (I3f): the (parametric) Risch differential equation Dy + f·y = Σ cᵢgᵢ over a
  tower.
- `logderivative.rs` (I3f2): which sums can be Dz/z, for `rde.rs`'s degree bounds.

**Stale in the earlier version of this list** (the tree that stood here, 2026-11-29 to
12-05): it lacked `log_part.rs`, `parametric.rs`, `logderivative.rs` and `surd.rs`, and said
`hermite.rs` held the residue criterion (that is `log_part.rs`).

- **The messages:** found → the answer, with one recorded step, `Step::Risch`; none →
  "e^(x^2) has no elementary antiderivative" (which part has no antiderivative, from
  `Proof`, when wanted); undecided → today's message plus the reason ("sin and cos aren't
  decided", "roots aren't decided", "a constant with both π and e in it").$
- **Proof means proof within the tower:** the answer is "none" only when every step was
  exact. An approximate number in f (`approx(…)`, a decimal from a slider made
  approximate) makes it undecided, since a zero test on an f64 decides nothing.
- **Continuity over ℝ (C3's decision 2):** Rioboo's conversion removes the jumps that
  atan of a quotient makes, so log parts stay one continuous function. With no tan case
  (decision 1, revised) there are no tan(x/2) answers to jump at π; that question comes
  back only if trig is brought in later.
- **Definite integrals** use the antiderivative under C3's decision 5 unchanged (where f
  and the answer are defined everywhere); a `RootSum` counts as defined where each ln's
  argument is nonzero.
- **Bounded:** a tower of at most `MAX_TOWER` (8) monomials; degree and work bounds in
  Hermite, the subresultants and the RDE, with bigints counted by limbs; past a bound,
  undecided (not "none").
- **Tests:** a table per stage, each answer differentiated back (C3's oracle); for "none",
  a list of textbook non-elementary integrals (e^(x²), 1/ln x, eˣ/x, e^(eˣ); sin(x)/x is
  undecided, and a test says so),
  next to near misses that are elementary (eˣ·e^(eˣ) is e^(eˣ); x·e^(x²)), and the property
  that Risch never says "none" for a random integrand made by differentiating a random
  elementary function (the strongest check of a proof that we can run); the share of
  those Risch finds that SIN misses is measured, as C3 measured SIN's.

## I3d decided (2026-12-01, the user's, in menus)

Discussed before building. I3d alone integrates nothing new (I3e does); it is what makes a
later "none" a proof: every monomial in the tower must be new over the field below.

1. **What it delivers: the tower, plus reasons.** Expr → tower → Expr (round trips tested by
   value), and the "may have none" message says why Risch can't decide when the integrand is
   outside its scope ("sin and cos aren't decided", "roots aren't decided", "a constant like
   ln 2"). Rejected: groundwork with nothing visible; merging I3d into I3e (a long step with
   no checkpoint).
2. **Hidden relations by the structure theorems** (Bronstein ch. 9): each new exp(u) or
   ln(u) is checked by a small linear system over ℚ (`solve_linear`) against the monomials
   already there; when it isn't new, it is rewritten in them (e^(2x) = (eˣ)², ln(x²) =
   2 ln x, e^(x + ln x) = x·eˣ, e^(x/2) becomes the generator with eˣ = t²). Rejected:
   syntactic rewrite rules with "undecided" when unsure (gives up more often).
3. **Constants: ℚ only for now.** Coefficients stay `Rational`; an integrand whose tower
   needs π, e or ln 2 among the constants (2^x = e^(x·ln 2); eˣ beside e^(x+π)) is
   undecided, with that reason. e^(x+1) alone is still a monomial (t′ = t). Decision 7's
   ℚ(π) or ℚ(e) can come later as its own step. Rejected for now: one transcendental
   symbol at the bottom.
4. **The tower's type: plain elements, a separate description.** A `Tower` element is a
   level and, above level 0, a reduced fraction of `Poly<Tower>` one level down, with
   `Field` arithmetic only. The description (each level's monomial and its derivative in
   the level below) is its own value, passed explicitly to the derivation and to the
   conversion back to `Expr`. This refines "The tower's type" above (each element there
   carried its monomial). `RatFn` becomes level 1 and goes away (one home). Rejected: the
   monomial in every element (copied everywhere; two elements could disagree).

## I3a as built (2026-11-29)

Decided in a menu when building, the user's: **one large cap for every exact number**,
`MAX_BITS` = 32 768 bits (about 9 865 digits), as Mathematica and SymPy are exact far past
an i128. Rejected: today's 38 digits in formulas with bigints only inside algorithms (a Risch
answer with a 40-digit coefficient would print as a decimal); printing huge integers
shortened.

- **`exact/nat.rs`** (new): magnitudes as little-endian `u64` limbs, the schoolbook
  algorithms (Knuth vol. 2 §4.3.1): add, sub, mul, Algorithm D for division, short
  division and a remainder that builds no quotient (half a limb at a time below 2^32, a
  hardware u64 division per step), decimal digits 19 at a time. Unit tests include the
  case that reaches D's add-back step (Hacker's Delight §9-2, in 64-bit limbs), which
  random numbers hit about once in 2^64 digits; a panic planted there fired.
- **`Integer`** is `Small(i64)` or `Big(Box<{sign, limbs}>)`, one form per value, so it
  stays 16 bytes like the `i128` it replaced (the stress tests count stack bytes, and every
  `Expr::Num` holds two). Differs from the design: the fast path is i64, not i128; two
  i64s multiply in an i128 without a check, and anything larger is limbs. Arithmetic is
  exact or `None` past `MAX_BITS`; powers too big are refused before they're worked out
  (`checked_pow` bounds the size from the bits first: 9^9^9 costs nothing). Operations
  read the limbs in place (`view`); `Rational` uses unbounded products for steps whose
  results it doesn't keep (comparing by cross-multiplying, `to_f64`'s digits).
- **`Copy` is gone** from `Integer`, `Rational` and `Number`, as `exact/mod.rs` said it
  would be: methods take `&self` and `&other`; about 300 call sites changed, by the
  compiler's list. `Integer::new(i128) → Option` became `From<i128>` and
  `Rational::integer` returns a `Rational`: every i128 is an Integer now, `i128::MIN`
  included.
- **What the user sees:** 2^1000 is its 302 digits; `1e300` and `1e-400` are exact;
  10^20·10^20 is `1e40`, not `approx(1e40)`. Past the bound a number is also past f64
  (2^32768 > 2^1024), so "an exact result that overflows turns approximate" can't happen
  between exact numbers any more: such a result stays written (`10^9000*10^9000`), and
  `expand` refuses it ("a number too big to work out"). `approx(2^2000)` stays exact,
  since no f64 holds it (`Number::approximate` gives `None`). Printing is unchanged: a
  decimal only with at most 38 significant digits (now a rule, `DECIMAL_DIGITS`, where it
  was i128's size), else a fraction, or all the digits of a whole number.
- **Work bounds by size, found by the tests' times:** before, i128 overflow stopped
  `factor`'s searches on big coefficients at once; now they run. The property tests went
  from 8.4 s to over 60 s, `poly_factor_overflow_is_never_wrong` from 6.5 s to over
  100 s. Fixed, each measured: trial division bounded by `Integer::trial_limit` (the 10^6
  of before up to 128 bits, then by the square of how much larger, at least 100: shared by
  `square_part` and `factor`'s `divisors`); the divisors loop over plain `u64`s with
  `Integer::magnitude_rem` (also `modular::residue`'s now); rational roots tested by
  Horner's rule on whole numbers (`is_root`: no gcd per step); and the root and Kronecker
  searches charge their work by `Poly::size` (i128s per coefficient) and `Poly::work`
  (coefficients × size²). The property tests now take 10.4 s (from 8.4 s), with big
  numbers going through factoring, gcds and CRT where they used to stop.
- **A gap it makes visible:** x² − 4^100 doesn't factor into (x − 2^100)(x + 2^100):
  rational roots are tried from the constant term's small divisors only (trial division),
  and 2^100 is past them. Before I3a it didn't factor either (4^100 stayed a power). The
  cure, when wanted, is factoring integers properly or checking whether the constant term
  is a perfect power; Risch's subresultants don't need it.
- **Behaviour that improved on its own:** the modular gcd and `solve_linear` can use all
  16 primes (`MAX_PRIMES`) where an i128 held 4; `solve_linear` returns answers past i128;
  `Rational::from_f64` takes every finite f64 (5e-324 and f64::MAX included), and
  `to_f64` is infinite only past f64's range.
- **Tests:** `tests/integer.rs` and `tests/rational.rs` rewritten for the bound (and
  checked against .NET's BigInteger for the big products); properties: big integers follow
  the laws, checked modulo primes against arithmetic on the decimal digits (`mod_p`,
  sharing no limb code), i128 arithmetic agrees where i128's result fits, every finite
  float round-trips; `rational()` makes 500-bit fractions, polynomials stay on
  `i128_rational()` (their products still pass i128). Stress: `numbers_at_the_bound…`
  (the largest products, Euclid on neighbouring Fibonacci numbers near the bound, roots,
  the longest decimal) and `huge_exact_numbers_in_formulas`. Parity: one mathcore
  `KNOWN_DIFFERENCES` (`show 10^400` is `1e400`), python-differences.md.

## I3b as built (2026-11-30)

- **`exact/field.rs`:** `Field`: `zero`, `one`, `is_zero`, `checked_add/sub/mul/div`,
  `negate`, `times(k)` (the whole numbers in every field: derivatives), `size` (cost, for
  work bounds). Differs from the design: **`zero` and `one` are asked of a number**
  (`c.zero()`, "the 0 of c's field"), not of the type: a number modulo p knows its p, and
  a `Tower` element will know its level; the type alone knows neither. A `Poly<K>` always
  has a coefficient at hand where it needs one; the zero polynomial has none and needs
  none.
- **`exact/modp.rs`:** `ModP { value, p }`, a `Field`, with `+ − ×` operators (nothing
  overflows mod p); `ModP::of(&Integer, p)` replaces `modular::residue`, and `mul_mod`,
  `pow_mod`, `inv_mod`, `sub_mod` left `modular.rs`, which keeps the primes and Chinese
  remainders. (The Todo "ModP as a Field, with I3b".)
- **`cas/poly.rs`:** `Poly<K = Rational>`. In `impl<K: Field>`: arithmetic, `div_rem`,
  `derivative`, `eval`, `monic`, `monic_gcd` (Euclid), `pseudo_rem`, `subresultants`,
  `resultant`, `size`, `work`. In `impl Poly` (ℚ only): `of`/`to_canon`, `primitive`, the
  modular `gcd`, `square_free`. The modular gcd now runs `Poly<ModP>::monic_gcd` (the old
  `gcd_mod` on `Vec<u64>` is gone), and `linear.rs`'s `solve_mod` is `gauss_jordan` over
  `ModP` (one Gauss–Jordan, generic). The type default keeps `Poly` meaning
  `Poly<Rational>` in every signature; only a bare `Poly::zero()` with nothing to infer
  from needs `Poly::<Rational>`, once, in a test. `Poly::MAX_DEGREE` became the constant
  `MAX_POLY_DEGREE` (an associated constant of a generic type can't be named without its
  parameter).
- **Subresultants** (`Poly::subresultants`, Bronstein §1.5's SubResultant, quoted in the
  doc comment): the sequence and the resultant; `resultant` swaps the arguments when
  needed. Checked against definitions with no subresultant algorithm in them: each Rᵢ₊₁ is
  the determinant-defined subresultant S at one below deg Rᵢ, and the resultant is
  Sylvester's determinant (`tests/common`, an example test and a property, also modulo a
  prime); Knuth's example sequence (TAOCP §4.6.1) comes out as published. A planted sign
  error in β₁ failed the property and three examples.
- **Found: a work bound was needed.** Over ℚ the coefficients grow every round, and
  nothing stopped them but `MAX_BITS`: subresultants of two dense degree-999 polynomials
  ran 400 s before giving up. Now Euclid and the subresultants charge each round's
  `Poly::work` against `MAX_SEQUENCE_WORK` (10⁶) and return `None` past it. One unit didn't
  fit every field: Euclid's remainders over ℚ are fractions, reduced by a gcd at every
  step, and ran 12 µs per unit against the subresultants' whole numbers' 1–4 µs and
  nanoseconds mod p. So **`Rational::size` counts a fraction at three times its length**
  (nine times the work); `factor`'s bounds only measure whole polynomials, so they're
  unchanged. Measured, debug: subresultants over ℚ reach about degree 200, Euclid about
  degree 45; at degree 1 000 both give up within 2 and 4 s; mod p degree 1 000 takes about
  half the budget, so the modular gcd never stops on it.
- **No behavior change** for anything that used `Poly`: the parity tests and every
  existing test pass unchanged; the stress test of Fibonacci polynomials' gcds takes 8.5 s
  before and after.
- **Tests:** `tests/poly.rs` (resultants, Knuth's sequence, the gcd as the last
  subresultant, polynomials mod 7); property `subresultants_are_their_determinants`;
  stress `subresultants_of_the_highest_degree`.

## I3c1 as built (2026-12-01)

**Split from I3c** (my call, while building): `Expr::RootSum` touches the parser, printer,
Canon, `diff`, the evaluator and the GPU's text, a step of its own (I3c2). I3c1 is the
algorithm, written with ln and atan wherever that's possible over ℚ and quadratic fields.

- **`cas/risch/rational.rs`**, `integrate_rational(f, x)`: the polynomial part; Hermite
  reduction (§2.2, Mack's linear version: gcds and `Poly::solve_bezout`, no factoring);
  Lazard–Rioboo–Trager (§2.5: `subresultants` of D* and A* − t·D*′ over ℚ(t), the
  resultant's square-free parts Qᵢ, Sᵢ the subresultant of degree i with the shared
  factors of its lead divided out); then each Qᵢ factored over ℚ (`Poly::factor`): a
  rational root α gives α·ln|S(α, x)|; a quadratic's real roots u ± √w give the same over
  ℚ(√w); its complex roots u ± iv give u·ln|A² + B²| + v·LogToAtan(A, B) (§2.8, Rioboo:
  atans with no poles on ℝ, so no jumps). A factor of degree 3 or more: `None` (I3c2).
  Every S is made monic first (ln(c·S) is ln|c| + ln S: the same up to a constant), and
  the u·ln term is left out when u = 0 (it was 0·ln(…), whose guard stayed behind).
- **Two fields of its own** (I3b's `Field`): `RatFn`, ℚ(t), fractions of `Poly` in lowest
  terms with a monic denominator, for the subresultants (whose results have denominator 1);
  `Surd`, ℚ(√w) for a w that isn't a square, a + b√w carrying its w as `ModP` carries its
  p. Differs from the design: ℚ(t) is `RatFn`, not yet `Tower` (one level is all I3c
  needs; `Tower` comes with I3d, and may absorb it).
- **`Poly`** gained `half_gcdex` and `solve_bezout` (§1.3, generic, bounded like
  `monic_gcd`), for Hermite and LogToAtan.
- **Wired in** as the integrator's last method, after parts (`Step::Risch`), so it also
  runs on what u-substitution and partial fractions hand down (each term of `apart`'s
  answer that SIN's `quadratic` can't take, a quadratic to a power, goes to it).
- **Bounds, measured in a debug build:** a denominator of degree at most
  `MAX_RATIONAL_DEGREE` (24; Hermite is cheap: 1/(x² + 1)¹² in 80 ms) and a square-free
  part of degree at most `MAX_LOG_DEGREE` (12: dense ones take 0.4 s; 16 took 1.8 s and
  24 took 3.9 s, too long for work done while a formula is read). Each Risch call on
  textbook sizes takes about 3 ms; a whole ∫ of a degree-9 denominator about 120 ms, most
  of it SIN's partial fractions before Risch is reached.
- **Found:** exact definite integrals of rational functions stay numeric (∫₀¹ 1/(1 + x²)²):
  C3's decision 5 takes only integrands with nothing to divide by that has x in it, which
  1/(1 + x²) already failed before I3. A Todo (it needs deciding that 1 + x² ≠ 0 on
  [a, b]). The layers test only read files directly in each folder; it now descends into
  subfolders (cas/risch/ is cas's).
- **Tests:** a table in `tests/integrate.rs` (each answer differentiated back); property
  `rational_functions_are_integrated` (random P/Π(linear or quadratic)^k: always found,
  always differentiates back; a 32nd of the configured cases since I3c2, each a whole
  integration: 8 in the fast tier, 625 in the 20 000 run); unit tests of `RatFn` and
  `Surd`; stress `rational_integrals_at_the_bounds`. A planted sign error in Hermite's
  Bézout equation failed the table and the property. The fast tier went from about 20 s
  to about 25 s warm (noisy: 23 to 31 s in repeated runs).

## I3c2 as built (2026-12-01)

The rational case is complete: every rational function of x with exact coefficients (within
`MAX_RATIONAL_DEGREE` and `MAX_LOG_DEGREE`) is integrated, with ln and atan where the
residues are rational or quadratic, and `rootsum` for the rest (decision 6).

- **`Expr::RootSum { poly, var, body }`**, read and printed as `rootsum(p, z, f)`: Σ f over
  the roots z of p, z bound. Through every exhaustive match: printing, children,
  `free_vars` (z bound), `diff` (Σ ∂f/∂x: the roots don't move), substitution (z renamed
  when a value would be captured), `bound_vars`, Canon (`Atom::RootSum`, noted whole: no
  pieces from inside it, which are about a complex root), lifting guards (conditions on z
  dropped, the rest lifted), `approx` (the polynomial stays exact), the GPU (refused:
  "rootsum"), the help text.
- **Differs from the design: written over the denominator's roots.** The design's form,
  Σ α·ln S(α, x) over the resultant's roots α, was built first and evaluated badly: at a
  large root (α ≈ 1 224, next to roots near 0.01) S(α, x)'s coefficients cancelled in ~24
  digits, and a derivative was off by 3e-4. The same sum over the roots β of D* (the roots
  of S(α, ·) are the β with residue α) is Σ r(β)·ln(x − β), r the residue as a polynomial
  (A·D*′⁻¹ modulo D*), over D_p = gcd(D*, p(r)) for a factor p of Qᵢ: `rootsum(z^3 + z + 1,
  z, ln(x - z)*(6*z^2 - 9*z + 4)/31)`, ∫ 1/(x³ − 2) = `rootsum(z^3 - 2, z, z*ln(x - z)/6)`.
  The textbook form, roots of D's small coefficients, linear logs: 950 random integrals
  within 1.1e-11 relative. LRT still gives the ln/atan parts.
- **Evaluating** (`numeric/root_sum.rs`, `roots.rs`, `complex.rs`): p's roots by
  Durand–Kerner, polished by Newton, when compiled; the body lowered to a complex tree
  (numbers, the root, inputs, + − × ÷, whole powers, ln of a polynomial in z and one
  input; anything else an error saying so) and evaluated per root with `Complex<S>`, so dual
  numbers work unchanged. **Continuous on ℝ:** ln S(α, x) is ln(lead) + Σ ln(x − rₖ) over
  S(α, ·)'s roots rₖ (found when compiled), each ln(x − r) with arg(x − r) =
  atan((x − a)/b) − sign(b)·π/2, a branch with no jump in x; Durand–Kerner accepts a
  plateau below 1e-8 of Cauchy's bound when close roots stop it short of 1e-14.
  `lower` in compile.rs is fallible now (only a root sum fails); the stress tests hold.
- **Found, and fixed: Risch ran once per term.** A rational function over one denominator
  is a sum (x³/D + x²/D + …), and each term went to Risch alone, each factoring its own
  resultant: 1.3 s for some dense degree-6 integrands (release). Now a rational sum is
  tried term by term with Risch off, and Risch runs once on the whole: by the product
  around it (its last method), or `integrate_or_risch` at the top and under
  u-substitution. Rescuing the sum inside SIN's "multiply out" answered before SIN's own
  partial fractions (∫ (x + 3)/(x³ + x) got a Risch answer): hence only there.
- **Found: factoring the resultant was most of the rest.** Its coefficients reach 10¹⁸ and
  `factor` tried divisors up to 10⁶: 0.3 s. Risch factors with `Poly::factor_trying(10⁴)`;
  a residue it misses still ends up, right, in a root sum (none did in 1 500 random ones).
  The `factor` command is unchanged. Release, 1 500 random dense integrands of degree ≤ 6
  with fractions: mean 27 ms, slowest 0.44 s, most of that SIN failing before Risch (as
  before I3c, when it then said "not found").
- **Smaller:** a constant atan left by LogToAtan (`atan(-1.234375)/2`) is left out, a
  constant of integration.
- **Tests:** `tests/rootsum.rs` (sums, reading and printing, substitution, derivatives,
  errors); `tests/integrate.rs` (root sums, continuity of ∫ (x² + 3)/(x⁴ + 1) on [−4, 4], the
  ill-conditioned case); property `every_rational_function_is_integrated` (random P/Q: always
  found, differentiates back to 1e-6 (the worst of 20 000, 1.7e-7, had no root sum: a
  polynomial part with coefficients like 25ᵏ); near poles, |f| ≥ 10⁴, skipped: any formula loses
  digits there); unit tests of the root finder; stress `root_sums_at_the_limits` and the
  degree-12 root sum in `rational_integrals_at_the_bounds`.
- **Not done:** definite integrals stay numeric (C3's decision 5; the Todo); the "note
  saying why" of decision 6 (a `rootsum` explains itself in print; `Step::Risch` has no
  note).

## I3d as built (2026-12-01)

Decided first ("I3d decided"), then built in five steps the same day. An integrand outside
what Risch decides now says why; one inside it reads into a tower, for I3e and I3f.

- **`Tower`** (`cas/risch/tower.rs`): `Number(Rational)` at level 0, or a `Fraction` above it:
  num/den, polynomials in t_level whose coefficients may come from *any* level below
  (t₁·t₂ + 3 mixes levels 0 and 1). One form per value, so `==` is equality: lowest terms,
  a monic denominator, and each number kept at the lowest level it belongs to ((t₁·t₂)/t₂
  is t₁); arithmetic lifts the lower number. `RatFn` is gone: `rational.rs` works over
  level 1 (`of_rational_poly`, `as_rational_poly`). `Field` gained `power` (it was a private
  helper in poly.rs; one home).
- **`Levels`** (`cas/risch/levels.rs`), the description: level 1 is x, each level above a
  `Monomial` (`Log { arg, abs }`, `Exp(arg)`, `Atan(arg)`) with its Dt stored as a polynomial
  in t (Bronstein §3.4: all three are monomials); `derivative` and `derivative_poly`, the
  quotient rule over Σ D(cᵢ)tⁱ + (dp/dt)·Dt; at most `MAX_TOWER` (8) symbols above x.
  ln u and ln|u| are one symbol (same derivative, differ by a constant), written back as
  first met.
- **The structure theorems** (`cas/risch/structure.rs`; Bronstein ch. 9, as SymPy's
  `is_deriv_k` and `is_log_deriv_k_t_radical` state them): a new ln u is in the tower when
  Du/u = Σ rᵢ·Daᵢ/aᵢ + Σ rⱼ·Dbⱼ + Σ rₖ·D atan cₖ for rational r's; a new e^u when Du is. The
  r's are found by evaluating at points (the symbols are independent, so a relation is an
  identity in them): a square system (`solve_linear`), its solution checked at three more
  points (one failure proves there's no relation: a relation would be that unique
  solution), then exactly in the tower. Differs from the design: no tower-wide linear
  algebra over ℚ(x), which needed a multivariate representation we don't have.
- **Reading** (`cas/risch/convert.rs`, `to_tower`, `to_expr` back): bottom up; e^u becomes
  Π aᵢ^rᵢ·Π tⱼ^rⱼ when related, with rational rⱼ handled by *starting over* with that exp's
  argument divided (e^x then e^(x/2): the symbol becomes e^(x/2), at most 16 restarts,
  divisors up to 64); a fractional power of a log's argument is a root (e^(ln(x)/2));
  ln u = Σ rᵢtᵢ + Σ rⱼbⱼ + c with c = 0 exactly when what's left, u^q over the product, is
  ±1 (ln(2x) beside ln x: the constant ln 2). sinh … coth through one e^u; atanh, acoth
  as two logs; x^x as e^(x·ln x); atan relations other than atan(±u) (atan(1/x) = π/2 −
  atan x) are undecided. Constants: only rational (decision 3); π, e^2, ln(2), a letter:
  undecided, with the reason.
- **The message** (decision 1): when no method finds an antiderivative and the integrand
  doesn't read into a tower, "(it may have none in elementary functions; undecided because
  sin is a trig function, and those aren't decided yet)", and the like for roots, inverse
  trig, irrational constants, letters, approximate numbers, other functions, relations,
  bounds. Inside the scope (e^(x²)) the message is unchanged until I3e and I3f decide it.
- **Found: tall towers cost level by level, three ways, each now bounded:**
  - Reducing a fraction ran Euclid's gcd, whose steps do arithmetic a level down, with its
    own gcds: an 8-level test took 261 s. A constant numerator or denominator now skips the
    gcd (0.3 s), and otherwise `coprime` proves gcd 1 at a rational point first (a common
    factor would survive there, with its degree, where the leads don't vanish); Euclid only
    runs when that fails, and only below `MAX_EUCLID_WORK` (at 50 000 a tall tower took 4 s
    in a debug build, at 10 000 0.05 s), when its coefficients are of level 2 or more: over
    ℚ(t₁) the gcds a level down go by primes and don't nest, and bounding there too refused
    (a·b)/b for small level-2 numbers (found by the 20 000-case run of the field laws).
  - Summing a wrong candidate relation exactly, across eight levels of fractions, hung: the
    cheap check at more points refutes it first.
  - Derivatives grow with the chain rule: eight nested 1/(e^(1/(… + 1)) + x) triple in size
    per level (3, 9, …, 2 187); `MAX_SIZE` (300) refuses past it, under 1 s in a debug build.
  The real cure, a gcd that doesn't nest, came after I3d ("The tower's gcd", below):
  `MAX_EUCLID_WORK` is gone.
- **Found, not I3d's: SIN took minutes** on nine nested ln(1/u + x²) or atan(u² + 1/x) before
  failing: u-substitution simplified f/u′ for each of ~50 u's. Fixed after I3d with a size
  budget per integral (`MAX_SUBSTITUTION_WORK`); the stress test runs nine deep.
- **Found, not I3d's: a definite integral was NaN**: the 20 000-case run drew ∫ (((y·x)³)²)³
  dx, whose exact answer n·y¹⁸/d (d printed 1.9e324) has n and d each past f64's range, so
  compiled it was ∞/∞. Fixed after I3d: compile works out n/d exactly first.
- **An unused level stays:** e^(ln x) reads as x, but the ln x met on the way stays in the
  tower. Harmless: Risch works at the level of the number itself, and a "none" over a
  bigger tower is one over the smaller.
- **Tests** (`src/risch_checks.rs`, at the top since they parse and evaluate, which `cas/`
  may not; the tower is crate-private): a table of hidden relations (e^(2x) with e^x,
  e^(x/3) with e^(x/2), ln(x²) with ln x, e^(ln x), ln(e^x), e^x·e^(x + ln x), sinh·cosh,
  atanh, atan(−x), x^x), each written back and compared at points; a table of reasons;
  tall towers of three shapes up to height 9; property: random integrands of x, + − × ÷,
  powers, e^, ln, atan, sinh, cosh, tanh, atanh read back with the same values (5 000 in
  the 20 000 run, all held) or are undecided for a reason they can have. Unit tests of
  `Tower` (field laws property), `Levels` (derivatives) and `relation`. `tests/integrate.rs`
  for the message; `towers_at_their_limits_stop_quickly` in stress. Planted: no drop to the
  lowest level (four tests failed), a sign flip in the exp case's constant (two failed).

## The tower's gcd (2026-12-01, after I3d; the user's: "do that then")

Reducing a tower's fraction takes a gcd of polynomials in t_k whose coefficients are numbers
of the levels below. Euclid's algorithm there does arithmetic a level down at every step,
and that arithmetic reduces fractions a level down, with Euclid's again: the cost multiplied
level by level, so I3d bounded it (`MAX_EUCLID_WORK`) and refused past it.

**Decided:** the symbols are independent (no polynomial relation holds between x, ln x, eˣ,
… once the structure theorems have made each new), so as an algebra the tower is the
fractions of polynomials in t₁ … t_k over ℚ. A gcd in t_k over the field below is then a gcd
in ℚ[t₁, …, t_k] of the two polynomials with their denominators cleared: the denominators
have no t_k, so they are numbers of the field below, and by Gauss's lemma the gcds agree up
to such a number. That gcd is worked out by **Brown's modular algorithm** (Geddes, Czapor and
Labahn, *Algorithms for Computer Algebra*, §7.4), as `Poly::gcd_by_primes` does it in one
variable (O4b), with one step more per variable:

1. Modulo a prime p, take out the contents in the last variable t_k; then at values b of
   t_k, the gcd of a(b) and b(b), a problem in one variable fewer (recursively, down to one
   variable, where it is Euclid's over ModP: nothing grows).
2. Interpolate those gcds in t_k (Newton's form), each scaled to have the lead the true gcd
   would, until there are more values than its degree in t_k can be; its primitive part is a
   candidate, kept if it divides both. A value where the gcd comes out of higher degree is
   unlucky and dropped; one of lower degree means the ones before were.
3. Rebuild the coefficients from several primes by Chinese remainders (`Crt`), and keep the
   primitive part when it divides both over ℚ.

Every step is in fewer variables or modulo a prime, so nothing nests: the work is about the
gcd's size times the degrees, not a product over the levels.

**As built:** `cas/mpoly.rs`, `MPoly<K>`: terms by their exponent vectors in a `BTreeMap`
(lexicographic, x₀ first), at most `MAX_TERMS` (10 000); `checked_add`, `checked_mul`,
`eval` at one variable, `div_exact` (division on leading terms: `None` when it doesn't
divide), `powers_of` and `times_power` for the tower's conversion, and `gcd` (primitive,
positive lead) by `gcd_by_primes` and `gcd_mod_p`; at most `MAX_UNLUCKY` (8) unlucky values
per variable. `Crt::push_zero` for a coefficient seen first at a later prime. In tower.rs,
`gcd` keeps its two cheap ways first (over ℚ by `Poly::gcd`; gcd 1 shown at a point by
`coprime`), then `flat_poly` (a polynomial in t_k as num/den in t₁ … t_k, den the product of
its coefficients' different denominators), `MPoly::gcd`, and `unflat` back, made monic.

- **Measured** (debug build): (a·b)/(c·b) with b of degree 2 in t₆ and coefficients down to
  t₁ cancels in 0.04 s (Euclid's refused it). Nine nested ln(1/u + x²) now read four deep
  (three before; three took 450 ms, now 50 ms); past that the derivatives' bound
  (`MAX_SIZE`) stops them, not the gcd. The exp and atan shapes were already stopped by
  `MAX_SIZE` and are unchanged.
- **Tests:** in mpoly.rs, arithmetic and exact division, gcds in three variables (contents
  in one variable, rational coefficients, 0 and numbers), coefficients past one prime (a
  2¹⁰⁰ coefficient, four primes), and properties: gcd(a·c, b·c) divides both, is a multiple of
  c, and leaves coprime cofactors; in one variable it is `Poly::gcd`'s answer. In tower.rs,
  `common_factors_cancel_high_in_a_tall_tower` (fails with Euclid's: refused). Field laws,
  risch_checks and stress unchanged, and 20 000-case runs of all of them pass.
- **Found, an oracle's:** the 20 000-case run of `integrands_read_into_a_tower_keep_their_values`
  drew atanh(tanh(eˣ)), which the tower reads as eˣ, rightly; the float check was off in the
  7th digit, as tanh(13) is 1 − 10⁻¹¹ and atanh multiplies its rounding by 10¹¹. The check
  now skips points where an atanh or acoth argument is within 10⁻⁵ of ±1 (`ill_conditioned`);
  the case is a saved seed.
- **Left for I3e:** the Risch algorithm's own gcds (square-free factoring, Hermite) are
  `Poly<Tower>::monic_gcd`, Euclid's at the top level; each step's arithmetic below now goes
  through this gcd, so it no longer nests, but the top level's remainders can still grow.
  If they do, the same conversion runs them through `MPoly::gcd`.

## I3e decided (2026-12-02, the user's, in menus)

Discussed before building. I3e is the primitive case: the top monomial t is ln(u) or atan(u),
whose derivative is in the field below K (Bronstein ch. 5). For f ∈ K(t):

- **Hermite reduction** (§5.3): f = Dg + h + p, h with a square-free denominator, p ∈ K[t],
  by gcds alone (over `Tower`, through `MPoly::gcd` below the top).
- **The residue criterion** (§5.6): for h = a/d, R(z) = res_t(d, a − z·Dd). The integral is
  elementary only if R's roots are constants (R ∈ ℚ[z] up to a factor of K): otherwise
  **none, proved**. If they are, the log part is Σ c·ln gcd(d, a − c·Dd) over R's roots,
  ln/atan where R splits over ℚ into degrees 1 and 2, `rootsum` otherwise (I3c's).
- **Polynomial reduction** (§5.8): p's coefficients from the top, each a limited
  integration problem, find v ∈ K and a constant c with pᵢ = Dv + c·Dt; none ⇒ **none,
  proved**; the last coefficient is integrated in K (new logs allowed there).

Decided:

1. **Split: I3e1, then I3e2.** I3e1: one ln or atan directly over ℚ(x) (K = ℚ(x), so limited
   integration is I3c's Hermite remainders compared: f − c·w must have no log part). I3e2:
   any tower of ln and atan (ln(ln x), ln x·atan x), where limited integration over a tower
   is the parametric version of the whole pipeline, recursively. An exp level anywhere stays
   undecided until I3f ("needs the exp case"). Rejected: all primitive towers in one step
   (no checkpoint); one level only, then I3f.
2. **A proved "none" reads plainly:** "1/ln(x) has no elementary antiderivative". Undecided
   integrands keep "may have none" and its reason. Rejected: naming the test that failed;
   naming the special function (li, the dilogarithm).
3. **Definite integrals stay numeric** when there is no elementary antiderivative, as now;
   only `integrate(f, x)`'s message changes. Rejected: a note beside the number.

What I3e1 proves has none: ∫ 1/ln x (residue x), ∫ x/ln x, ∫ ln(x)/(x + 1) (limited
integration: 1/(x + 1) isn't Dv + c/x), ∫ e^… stays I3f's. What it finds is checked by
differentiating back (C3's oracle); its "none"s by the property that Risch never says none
for the derivative of a random function of x and one ln or atan.

## I3e1 as built (2026-12-02)

One ln or atan over ℚ(x) decided: an antiderivative, or a proof there is none.

- **Where:** `risch/primitive.rs` (`integrate_primitive`: Hermite, the residue criterion,
  polynomial reduction, limited integration over ℚ(x), ∫ of what's left in ℚ(x) by I3c);
  `risch/hermite.rs`, Mack's linear Hermite reduction written once for any field, gcd and
  derivation (I3c's moved here: over ℚ(x) with `Poly::gcd` and d/dx, over K(t) with
  `monic_gcd` and the tower's D); `risch/mod.rs`'s `decide(f, x) → Decided::{Found, None,
  Undecided}`, which reads f into a tower and picks the case by its top: a ln or atan whose
  coefficients and Dt are in ℚ(x) is I3e1's (an unused level below it doesn't matter); an
  exp anywhere is `Undecided::Exp`, the rest `Undecided::Nested`. `integrate.rs` calls it
  when SIN finds nothing: found → `Step::Risch`; none → "1/ln(x) has no elementary
  antiderivative"; undecided → "may have none" with the reason, now always one (e^(x²):
  "it has an exp, and the exp case isn't decided yet"). `Poly::exact_quotient`, generic,
  replaces two private copies.
- **The residue criterion** works the resultant out with z as a symbol over ℚ(x) (level 2 of
  a tower of its own, as I3c used level 1 for t), makes it monic in z, and asks that every
  coefficient be rational. Each rational root α gives α·ln|gcd(d, a − α·Dd)|, the gcd monic
  in t: then the log part's D is exactly a/d (D(g)/g of a monic g is proper), which is
  checked. A root that isn't rational is `Undecided::Residues` (I3e2 writes those).
- **Limited integration over ℚ(x)** (f = Db + c·Dt): Hermite-reduce f and Dt over ℚ; c is the
  ratio of their square-free remainders when that's a constant; otherwise none.
- **Proved none** (tests/integrate.rs): 1/ln x, x/ln x, ln(x)/(x + 1), atan(x)/x,
  ln(x)²/(x² + 1). **Found where SIN isn't:** ln(x)/(ln(x) + 1)² = D(x/(ln x + 1)),
  (ln² x + x)/(ln x + x)², atan(x)² + 2x·atan(x)/(x² + 1).
- **Measured** (2 000 random derivatives of a function of x and one ln(u) or atan(u), u
  from six rational functions, release): of the 1 731 that stay in the case, SIN finds 730
  (42%) and the Risch algorithm the other 1 001; none is left unfound, and none is "none".
- **Tests:** hermite.rs (the rational part over ℚ(x, ln x)); primitive.rs (three nones,
  four finds, on towers built directly); tests/integrate.rs (the messages, the nones, the
  finds with `Step::Risch`, each differentiated back); the property
  `derivatives_are_never_proved_to_have_none` (src/risch_checks.rs): F random with the
  symbol kept at its top (at first most cancelled to rational ones, which aren't this case),
  ∫ F′ is never "none", and what's found differentiates back to F′. 20 000 cases pass.
- **Left for I3e2:** towers of ln and atan (ln(ln x), ln x·atan x), where limited integration
  is the parametric problem over a tower; log parts with irrational residues (ℚ(√w) as I3c
  does, or a `rootsum`).

## I3e2 as built (2026-12-02)

Any tower of ln and atan decided: an antiderivative, or a proof there is none. With I3e1,
the primitive case (Bronstein ch. 5) is done.

- **Where:** `risch/parametric.rs` (new), the parametric problem: every rational
  c = (c₁ … cₙ) with Σ cᵢfᵢ = Db for b in K_j (no new logs), as a basis, each with its b.
  Solved level by level: Hermite-split each fᵢ = Dgᵢ + hᵢ + pᵢ; Σ cᵢhᵢ = 0 (rational
  relations: a proper fraction with a square-free denominator is D of nothing but 0); then
  Σ cᵢpᵢ from its top power m down, each power the same problem one level down with one
  unknown more (tᵐ's coefficient of Db is D(bₘ) + (m + 1)·b_{m+1}·Dt). At level 0, ℚ, Db = 0:
  the relations alone. Limited integration (f = Db + c·w) is its case n = 2, now in any
  tower. `primitive.rs`'s `integrate_tower` picks the case by the integrand's own level
  and recurses for what polynomial reduction leaves in K (∫ p₀: elementary over K(t) exactly
  when over K, t being a log over K). `hermite.rs`'s `split` is Hermite reduction in a
  tower, shared by both. `structure.rs`'s `relations`: all rational relations among tower
  numbers, from their values at points (`nullspace`, new in `cas/linear.rs`), each checked
  exactly, more points when one fails. Differs from I3e1: its limited integration over ℚ(x)
  (`reduce_in_x`) is gone, ℚ(x) being level 1 of the same recursion (Dx = 1 over ℚ);
  `Undecided::Nested` is gone.
- **An exp level** the integrand (or a parametric problem) doesn't reach is passed over: b
  can't have it (D(bₖtᵏ) still has tᵏ for k ≠ 0). One it reaches is `Undecided::Exp`, as
  before: ln(e^(x²) + 1) waits for I3f.
- **Residues:** rational as in I3e1; a quadratic's two roots u ± √w now written, over
  K(√w): `Surd` made generic (`Surd<Rational>` for I3c, `Surd<Tower>` here; √w isn't in a
  tower, whose constants are ℚ), the gcd G monic, so G = A + √w·B. Real roots:
  (u ± √w)·ln|A ± √w·B|. Complex: Rioboo's u·ln(A² + v²B²) + v·LogToAtan(A, vB), I3c's
  `log_to_atan`, now shared (the identity is algebraic, so it holds for any derivation).
  Roots of degree 3 or more stay `Undecided::Residues` ("its log part needs the roots of a
  polynomial of degree 3 or more, which aren't written yet over ln and atan"): a `rootsum`
  of α·ln S(α, t) with t = ln x isn't one `rootsum` evaluates (its body is a log of a
  polynomial in z and one input).
- **The residue criterion by values:** r(z) = res_t(d, a − z·Dd) is worked out at
  z = 0, 1, …, deg d, each a resultant over K; r = c·P with P ∈ ℚ[z] exactly when every
  value is a rational multiple of one that isn't 0, and P is those multiples interpolated
  (`Poly::interpolate`, new). I3e1 made z a symbol one level up: the arithmetic of the
  higher level took 0.6 s of a 0.6 s integral (release, a ln under an atan under a ln).
- **Found: the subresultant PRS took the remainder by a constant**, always 0, multiplying by
  the constant's powers first; over a tower that product of fractions took 14 s (a degree 2
  by degree 1 resultant at level 3, release). `Poly::subresultants` now stops at a constant.
  With both, that integral takes 0.13 s.
- **Proved none** (tests/integrate.rs): ln(ln x), ln x·atan x, atan(ln x), ln(atan x),
  1/ln(ln x), ln(1 + ln x). **Found where SIN isn't:** ln(ln x) + 1/ln x = D(x·ln(ln x))
  (each part alone has none), D(x·ln x·atan x), D(x·atan(ln x)), D(x·atan x·ln(ln x)) (three
  levels), and with quadratic residues one level down: + 1/(x(ln² x + 1)) (an atan),
  + 1/(x(ln² x − 2)) (logs with √2).
- **Measured** (release): of 2 000 random derivatives of a function of x and two lns or
  atans (the second over the first, or beside it), 1 574 reach two levels or more; SIN finds
  402 (26%) and the Risch algorithm the other 1 172; none is left undecided, and none is
  "none". Of 2 000 random such integrands (not derivatives), 1 677 are proved to have none
  and 30 found; the slowest took 0.5 s.
- **Tests:** linear.rs (`nullspace`), poly.rs (`interpolate`), structure.rs (`relations`),
  parametric.rs (over ℚ(x), up a tower of ln, atan and ln ln, limited integration; every
  solution's b checked by differentiating), primitive.rs (two levels of logs, complex
  residues), tests/integrate.rs, and the property
  `derivatives_in_towers_are_never_proved_to_have_none` (src/risch_checks.rs, `tower_function`).
- **Found, an oracle's:** the 20 000-case run failed a right answer: ∫ of the derivative of
  (x + 1)·atan(1/x)²/(x − 3/atan(1/x)) came back in a form whose terms reach 10⁹ near
  x = 0, and at x = −0.0377 the float check kept only 8 digits. The property now checks a
  found antiderivative exactly (D(F) − f, read into the tower, must be 0), with floats only
  when that can't be read; the case is a saved seed. Planted: log coefficients doubled
  (caught); a wrong power in polynomial reduction is caught earlier, by the degree check,
  as "undecided".
- **Found, not I3e2's:** `growing_coefficients_end_in_overflow_not_a_wrong_answer` (mathcore
  stress) takes 19 s of its 20 s alone in a debug build on this machine, and times out when
  the stress file runs its tests in parallel; the same at f925e89, before I3e2.
- **Left:** I3f, the exp case. Residues of degree 3 or more over a tower, if wanted: `rootsum`
  would need logs of polynomials in a ln or atan.

## I3f decided (2026-12-02, the user's, in menus)

Discussed before building. I3f is the hyperexponential case: the top monomial t is e^u, with
Dt = Du·t (Bronstein §5.9, ch. 6). For f ∈ K(t):

- **The special part:** t divides Dt, so t is the one *special* irreducible; f's denominator
  splits as tˢ·dₙ, dₙ normal (no factor t). Partial fractions (`solve_bezout`) give f = a
  Laurent polynomial Σ pᵢtⁱ (i from −s up) + b/dₙ.
- **Hermite reduction** on b/dₙ, as in I3e; **the residue criterion** as in I3e, with one
  difference: D(g)/g for g monic of degree n is n·Du plus a proper fraction (D(tⁿ) = n·Du·tⁿ),
  so the log part Σ α·ln gα also gives Σ α·deg(gα)·Du, taken off the t⁰ coefficient.
- **The Laurent part:** for i ≠ 0, D(yᵢtⁱ) = (Dyᵢ + i·Du·yᵢ)tⁱ, so each pᵢ needs a solution
  yᵢ ∈ K of the **Risch differential equation** Dy + i·Du·y = pᵢ; none ⇒ **none, proved**
  (nothing else makes tⁱ: logs of normal polynomials give proper fractions and constants
  times Du, ln t = u is in K). The t⁰ coefficient, less the logs' Σ α·deg(gα)·Du, is
  integrated in K, one level down.
- **The RDE over ℚ(x)** (Bronstein ch. 6, the base case): y = q/h with a denominator bound h
  (a pole of y of order m at P gives g a pole of order m + 1, or m + k where f has one of
  order k ≥ 2; f = i·Du has no simple poles, since a derivative has no residues: so h =
  g_d/gcd(g_d, f_d) is a bound), then q's degree bound from the leading terms, then q's
  coefficients by a linear system over ℚ.

Decided:

1. **Split: I3f1, then I3f2.** I3f1: one exp directly over ℚ(x) (u, the coefficients, and so
   the RDE all in ℚ(x)): proves e^(x²), eˣ/x, eˣ/(x + 1), e^(−x²)/x² have none. I3f2: exps
   anywhere in a tower (e^(eˣ), eˣ·ln x, ln(eˣ + 1)): the RDE and its parametric form over
   towers (Bronstein ch. 6–7). An exp with anything else in its tower stays
   `Undecided::Exp` until then. Rejected: all at once (no checkpoint); three steps
   (I3f1, then the RDE over towers, then the parametric RDE).
2. **Answers stay in exps:** an integrand with sinh or cosh gets an answer in e^u, as the
   algorithm works it out (every answer checked the same way). Rejected: pairing e^u and
   e^(−u) back into sinh and cosh.
3. Unchanged from I3e: a proved "none" reads plainly, definite integrals stay numeric.

## I3f1 as built (2026-12-02)

One exp over ℚ(x) decided: an antiderivative, or a proof there is none.

- **Where:** `risch/exponential.rs` (new), `integrate_exponential`, picked by
  `integrate_tower` for an exp level (it was `Undecided::Exp`); u, and every coefficient of f
  in t, must be in ℚ(x), else `Undecided::Exp`, whose message is now "it has an exp together
  with another ln, exp or atan, and exps in towers aren't decided yet". `risch/rde.rs` (new),
  `rde_in_x`: the RDE over ℚ(x), as designed (h = g_d/gcd(g_d, f_d), the degree bound, q's
  coefficients by `nullspace` with −C as one more column; the solution is checked by
  differentiating, a mismatch is `TooBig`, not an answer). `risch/log_part.rs` (new): the
  residue criterion and log part moved out of `primitive.rs`, now shared; it also returns
  Σ α·deg gα, and its check is Σ α·D(gα)/gα = a/d + (Σ α·deg gα)·η, with η =
  `Levels::rate(k)` (Dt's coefficient of t: Du for an exp, 0 otherwise). For a quadratic's
  two roots u ± √w the sum is 2u·deg G. `hermite.rs`'s `split` takes an exp's special part
  out first (`special_part`: f's denominator tˢ·dₙ, partial fractions by `solve_bezout`), its
  negative powers in the new `Split::special`, empty for the other kinds. The Laurent part is
  written back as one fraction, Σ yᵢ·t^(i+s)/tˢ.
- **Found, by the property test on its first run:** the degree bound missed constant
  solutions. ∫ 1 − e^(1/x)/x² (D(x + e^(1/x))) was "none": y′ − y/x² = −1/x² has y = 1, but
  A·q′ + B·q = C with deg B < deg A − 1 gave deg q ≤ deg C − deg A + 1 = −1, and A·q′
  vanishes for a constant q. The bound is now never below 0 (Bronstein's max(0, …)); a unit
  test keeps the case.
- **Found, a gap in the property:** a planted bug (the logs' Σ α·deg gα·Du not taken off
  the t⁰ coefficient) passed 2 000 cases, since the random functions had no log of the exp
  and so their derivatives no log part. With ln(eᵘ + 1), 3·ln(eᵘ + x), atan(eᵘ) and
  ln(e^(2u) + eᵘ + 1)/2 among the shapes it fails at once. The property accepts
  `Undecided::Exp` only when the integrand still has a ln or atan (a·ln(eᵘ + 1)'s
  derivative is I3f2's).
- **Proved none** (tests/integrate.rs): e^(x²), eˣ/x, eˣ/(x + 1), e^(−x²)/x², x²·e^(1/x),
  sinh(x²), e^(x²) + e^(2x²). **Found where SIN isn't:** 2e^(x²) − e^(x²)/x² = D(e^(x²)/x);
  eˣ(x − 1)/(eˣ + x)², found as −x/(x + eˣ) (Hermite's form, eˣ/(eˣ + x) less 1).
- **Measured** (release, 2 000 random derivatives of a function of x and one eᵘ, u from seven
  rational functions): 1 844 stay over one exp; SIN finds 878 (48%) and the Risch algorithm
  the other 966; none is "none"; the other 156 are an exp under a ln (I3f2's) but one past a
  bound. Of 2 000 random such integrands (not derivatives): 1 035 proved to have none, 316
  found by SIN, 183 by Risch, 466 undecided (an exp under a ln); the slowest took 32 ms.
- **Tests:** rde.rs (solutions, nones, the constant one), exponential.rs (nones; finds,
  each checked exactly, D of what's found less the integrand read into a tower as 0),
  tests/integrate.rs (the messages, nones and finds), and the property
  `derivatives_with_one_exp_are_never_proved_to_have_none` (src/risch_checks.rs,
  `exp_function`). The stress test's integrands may now end in a proved "none".
- **Left for I3f2:** exps anywhere in a tower: the RDE over a tower (Bronstein ch. 6's
  denominators and degree bounds with t-coefficients, and SPDE), its parametric form for an
  exp under a ln (ch. 7), and the exp case's limited integration.

## I3f2 as built (2026-12-03)

Exps anywhere in a tower decided: e^(eˣ), eˣ·ln x, xˣ, ln(eˣ + 1), atan(eˣ) are proved to
have none; D(e^(eˣ)/x), xˣ(ln x + 1), e^(eˣ + x), eˣ·ln x + eˣ/x, e^(x + ln x) are found.
`Undecided::Exp` is gone.

- **The RDE over a tower** (`risch/rde.rs`, rewritten): `prde(levels, j, f, gs)`, the
  parametric form (every rational c with Dy + f·y = Σ cᵢgᵢ for a y ∈ K_j, a basis, each
  with its y), which the plain RDE is the one-g case of. It leans on one invariant: Dy + f·y
  = 0 has no y ≠ 0 in K_j (f is i·Du, and every f on the way is that plus a logarithmic
  derivative of the substitutions). From it: a level neither f nor the g's reach is passed
  over (y's top coefficient would solve the homogeneous equation), and b = 0 is a bug, not a
  case. The steps (Bronstein ch. 6):
  - **weak normalization** (§6.1): q = Π Pⁿ over f's simple normal poles whose residue n is
    a positive whole number, y = z/q, f − Dq/q. The residues are found where res(d₁, a₁ −
    z·Dd₁) is worked out at a point of the tower and interpolated (`tower::point`), each
    candidate checked exactly. I3f1 didn't need it (f = i·Du has no residues); f's at the
    levels below do (e^(x + ln x): f = 1 + 1/x, y = 1 − 1/x);
  - **the normal denominator** h = lcm(g_d)/gcd(lcm(g_d), f_d), normal parts only (§6.1);
  - **the special denominator** tᵐ for an exp (§6.2), from the valuations at t = 0: φ = ν(f)
    < 0 gives m = φ − ν(g), φ > 0 gives −ν(g), and φ = 0 also the m at which f(0) − m·η is a
    logarithmic derivative (the lowest terms cancel). e^(eˣ + x) needs this: y′ + (eˣ + 1)y
    = 1 has y = e^(−x);
  - **the degree bound** (§6.3) by the monomial's kind: for x, a ln or an atan, deg b = deg a
    − 1 adds −lc(b)/lc(a)'s whole-number c from limited integration one level down, and deg
    b = deg a is `Undecided::Cancellation` when −lc(b)/lc(a) might be Dz/z; for an exp, deg
    b = deg a adds the n with −lc(b)/lc(a) − n·η a logarithmic derivative. Never below 0
    (I3f1's constant case), never past `MAX_POLY_DEGREE`;
  - **SPDE** (§6.4): while deg a > 0, gcd(a, b) is divided out (its remainders constrain c),
    then Cᵢ = b·rᵢ + a·sᵢ and Z = a·W + Σ cᵢrᵢ. Every step keeps all c's as a basis
    (`structure::relations` on what must vanish);
  - **no cancellation** (deg b > 0, §6.5): W's coefficients from the top by division;
    **cancellation** (b ∈ K, §6.6): coefficient by coefficient, `prde` one level down, with
    f = b + k·η for an exp (powers kept apart), f = b with Cₖ − (k + 1)·Dt·Wₖ₊₁ from the top
    for a ln, atan or x.
  Every y is checked: Dy + f·y = Σ cᵢgᵢ exactly, else `TooBig` (a bug is never an answer).
  Over ℚ(x) this is I3f1's `rde_in_x` (its tests kept, now through `prde`).
- **Logarithmic derivatives** (`risch/logderivative.rs`, new; Bronstein §5.12, §7.3):
  `cancellation(levels, l, w, η)` gives the r with w − r·η ∈ 𝓛 (the ℚ-span of the Dz/z in
  K_l), or whether w is in 𝓛 at all. Level by level: Hermite's fractions must vanish, the
  residues must be constants (asked only when one combination alone has a simple part: with
  several the condition isn't linear), the powers of t but t⁰ vanish, and an exp's η is a
  free direction. A superset, never missing an r: a cancellation that can't happen only
  makes a bound bigger. Where r isn't one number it's `Undecided::Cancellation`, the new
  reason ("a Risch differential equation on the way has a case that isn't decided (a
  cancellation)").
- **The parametric problem at an exp level** (`parametric.rs`, `exp_level`): Hermite after
  the special part, Σ cᵢhᵢ = 0 for the simple parts, then each power of the Laurent parts on
  its own: `prde` one level down with f = k·η for k ≠ 0, `parametric` for k = 0. What
  `integrate_primitive` and the limited integration over an exp under a ln use.
- **exponential.rs:** the ℚ(x)-only check is gone; each Laurent power i ≠ 0 is `prde(levels,
  k − 1, i·η, [pᵢ])`. `hermite.rs` gained `t_power`, `t_valuation` and `without_t`, shared
  by the three. `log_part::residues` is now shared with `logderivative.rs`.
- **Property and planted bugs:** `derivatives_with_exps_in_towers_are_never_proved_to_have_none`
  (`exp_tower_function`: an exp over a ln, atan or exp, or a ln or atan over an exp, with
  logs of the top). Two planted bugs: dropping the special denominator's cancellation fails
  at once (D(e^(eˣ + x)·…)); dropping weak normalization passed 2 000 cases until e^(x + ln
  x) and `{t}/x` joined the shapes (the only weak case before was e^(x + ln(x)/2), residue
  ½). Both are caught now. The I3f1 property no longer accepts any undecided exp.
- **Measured** (release, 2 000 random derivatives from `exp_tower_function`): SIN finds 603
  (30%), the Risch algorithm 1 253, none is "none", 144 undecided (114 a relation the tower
  reading doesn't decide, 30 past a bound); no `Cancellation`. Of the 2 000 functions
  themselves (not derivatives): 1 559 proved to have none, 73 found by SIN, 146 by Risch,
  222 undecided (172 relations, 50 bounds). Slowest 721 ms, a derivative over e^(x²) and
  e^(1/(e^(x²) + 1)) with three levels of fractions; most take a few.
- **Found, not I3f2's (done in I3g, below):** an exp whose u is related to an atan level is
  `Undecided::Relation` when the tower is read (convert.rs: e^(atan x) beside atan x,
  ∫ e^(atan x) itself). e^(atan x) is a new monomial over ℚ(x, atan x) (atan x is
  (1/2i)·ln((i − x)/(i + x)), not a rational combination of real logs), so reading it in
  would decide these. A follow-up, in Todos.
- **Tests:** rde.rs (over ℚ(x), weak normalization over a ln, over an exp with the special
  denominator, over a ln), logderivative.rs, tests/integrate.rs
  (`risch_proves_there_is_none_with_exps_in_towers`, `risch_finds_with_exps_in_towers`; the
  messages test lost its exp cases, e^(e^x) left the not-found list).

## Found by the code review: slow proofs of "none" (2026-12-03)

Found while probing for O8g (organization.md, "O7 and O8"), timing integrands where the
work limits nest. Right answers, too slow: an integral is worked out while its line is
read, so the app would stall this long. Timed after I3f2, from `antiderivative`:

| Integrand | debug | release |
|---|---|---|
| `x*e^x*(e^(11x) + 5)/(e^(12x) - 3*e^(7x) + 2)` | 0.97 s | 0.36 s |
| `x*ln(x)*e^x*(e^(11x) + 5)/(e^(12x) - 3*e^(7x) + 2)` | 50 s | 9.9 s |
| `x^2*ln(x)*e^x*(…the same)` | 104 s | 20 s |
| `ln(x)*e^x*(…the same)` (before I3f2) | | 0.5 s |
| `sin(x)*x*e^x*(…the same)` (before I3f2) | 0.05 s | |

Each says "has no elementary antiderivative". The ln level times the polynomial in x
multiplies the cost: x alone, or ln alone, is under a second. Probably `decide` (with sin, a
trig function, `decide` stops at once and the whole is 45 ms), not SIN's search, but
`decide` isn't public, so not measured alone. Before I3f2 the times were 55 s / 12 s and
32 s in release for `x^2`: I3f2 didn't change it much. Open: where the time goes, then a
bound or a fix; then O8g's stress test takes these cases (it would fail today at the
30 s the other integration stress tests allow).

**Where the time went (measured 2026-12-03,** release, temporary timers around each stage,
since taken out; this machine was ~2× slower than the table's that day): all of it in the
residue criterion, `log_part::residues`. Hermite's split took 0.6 ms, the tower's reading
1.6 ms; no RDE or parametric problem was reached, as the log part already says "none". For
`x*ln(x)*…`, d = t¹² − 3t⁷ + 2 (t = eˣ) and a = x·ln x·(a polynomial in t): r(z) was worked
out from its 13 values r(0) … r(12), each a resultant over K = ℚ(x, ln x) by the
subresultant PRS. The 13 took 28.8 s of the 28.8 s: 21 million multiplications of tower
numbers, 0.44 million fractions reduced, 52 000 gcds in the tower (13 s; the coefficients
grow down the PRS, as polynomials in x and ln x of degree up to 12 in each). With x alone,
K = ℚ(x) is one level lower and its gcds are over ℚ: 0.9 s. The answer was decided by
comparing those values: their ratios weren't rational.

**The fix** (`log_part.rs`): r is first worked out at points of the tower (`residues_at`):
x, ln x, … given rational values (`tower::point`) in a, d and Dd, so each r(i) is a
resultant over ℚ. That is r's value there: d is monic, so res(d, g) = Π g(β) over d's roots,
the determinant of multiplication by g modulo d, a polynomial in the coefficients of d and g
whatever g's degree. Then:

- **none, at once:** if r = c·P (c ∈ K, P ∈ ℚ[z]: constant residues), r at any point p is
  c(p)·P; so two points where r isn't 0 and its monic forms differ prove r isn't c·P, and
  ∫ a/d isn't elementary. A proof, not a guess (`at_points`, three points).
- **constant residues, without r over K:** when r is the same at every point, its roots are
  the candidates, and the gcds gα = gcd(d, a − α·Dd) settle it: d is square-free and normal,
  so gcd(d, Dd) = 1, the residue at a root β of d is a(β)/Dd(β), and gα's roots are the β
  with residue α. The gα of different α share no root, so if their degrees add up to deg d
  (a quadratic's two conjugate G's counting 2·deg G), every residue is one of these
  constants: r over K is c·Π (α_β − z), with the same roots, and the log part is the one r
  over K would give, term for term (a unit test compares the two). Otherwise (degrees short,
  an unlucky point, a factor of degree 3 or more) r is worked out over K as before
  (`residues_over_k`). With r over K the degrees always add up; a shortfall there would be
  a bug and is `TooBig`, like the existing check that Σ α·Dgα/gα = a/d + (Σ α·deg gα)·η.
- `rde.rs`'s `positive_whole_residues` (weak normalization) worked out r over K and then
  took it at a point; it now takes `residues_at` directly, and only checks each candidate
  exactly (one resultant over K each, as before).

No answer changes from found to undecided or from none to found: "none" from points is the
residue criterion's own proof, and a log part from points is the same as over K. Undecided
can become decided: a case whose resultants over K went past a bound now gets its answer
(the atan row below: "may have none" after 65 s, now "has no elementary antiderivative").

| Integrand | debug before | debug after | release before | release after |
|---|---|---|---|---|
| `x*e^x*(e^(11x) + 5)/(e^(12x) - 3*e^(7x) + 2)` | 0.97 s | 0.12 s | 0.36 s | 0.025 s |
| `ln(x)*e^x*(…the same)` | | 0.13 s | 0.5–0.75 s | 0.025 s |
| `x*ln(x)*e^x*(…the same)` | 50 s | 0.13 s | 9.9–20 s | 0.027 s |
| `x^2*ln(x)*e^x*(…the same)` | 104 s | 0.16 s | 20–48 s | 0.031 s |
| D ln\|e^(12x) − 3x·ln(x)·e^(7x) + 2\| + x·ln(x)·eˣ (constant residues) | | 0.18 s | over 90 s (stopped) | 0.037 s |
| D atan(e^(6x) + x·ln x) + x·ln(x)·eˣ (residues ±i/2) | | 0.28 s | 65 s, then "may have none" | 0.060 s |

(Before: the table above and this session's runs, which were slower; after: this session.)
All seven of O8g's cases (these, and `sin(x)*x*e^x*(…)`) run in 1.2 s together in debug
on a 1 MB stack: `log_parts_over_big_denominators_stop_quickly` (mathcore `tests/stress.rs`),
at the 30 s the other integration stress tests allow, so far inside it. Tests:
log_part.rs (none at points; one rational residue, two, and a quadratic's, each the same
log part as over K), tests/integrate.rs (`risch_decides_log_parts_over_big_denominators`:
the nones, and two finds beside D(e^(eˣ)/x)). The Risch properties (src/risch_checks.rs)
and tests/properties.rs pass at 20 000 cases (release).

**Left:** a factor of r of degree 3 or more still sends r over K (it ends in
`Undecided::Residues` either way, but slowly for a big d); `logderivative.rs` asks
`residues` only whether it's `None`, which points now answer when it is, but a constant
answer is still confirmed over K there.

## I3g as built (2026-12-11)

An exp whose argument has an atan in it is read in as an exponential monomial over the
tower, not stopped at `Undecided::Relation`: e^(atan x)/(1 + x²) = D(e^(atan x)), and
∫ e^(atan x), x·e^(atan x)/(1 + x²), e^(2·atan x + x), e^(atan x)·atan x are proved to have
none (each by hand too: y′ + y/(1 + x²) = g has no y over ℚ(x, atan x)). Found:
atan x·e^(atan x) (from its derivative), (1 − x)·e^(atan x)/(1 + x²)² =
e^(atan x)(x² + x + 4)/(5(x² + 1)), e^(x + atan x), cosh(atan x)/(1 + x²).

- **The claim** (Bronstein ch. 9, the structure theorems; `convert.rs`, `Reader::span`): e^u
  is a radical over the tower exactly when Du is a *rational* combination of the logs'
  Dz/z and the exps' Db. atan c = (1/2i)·ln z over ℂ, so D atan c = (1/2i)·Dz/z: r·D atan c is
  a rational multiple of a Dz/z only for r = 0. So atan levels leave the span when an exp
  or a log is read (`Ask::ExpOrLog`), and e^(atan x) is a new monomial (`Monomial::Exp` with
  an atan in its argument; its rate Du = 1/(1 + x²) is in K as for any exp). Combinations
  still found: e^(atan x + ln x) = x·e^(atan x) once either is in the tower (the exp's Db =
  D atan + 1/x is in the span, with the ln's 1/x), and e^(2·atan x) = (e^(atan x))².
  For an atan being read (`Ask::Atan`) the span is the logs and atans, not the exps: an
  exp level e^(atan x) has Db = D atan x, the atan level's own derivative, and a span with
  two equal members is singular (the relation comes back undecided). The two arms in
  `exp` and `log` that stopped at an atan are now `unreachable!`.
- **Found: the cancellation test was too weak for an atan.** The first property run found
  atan x·e^(atan x)/(1 + x²) + e^(atan x)/(1 + x²) (D(atan x·e^(atan x))) as
  `Undecided::Cancellation`: the degree bound for y′ + y/(1 + x²) = … at the atan level asks
  whether −1/(1 + x²) is in 𝓛, the ℚ-span of Dz/z, and `logderivative.rs` only asked the
  residues to be *constants* (±i/2: constants, so "maybe"). A ℚ-combination of Dz/z has
  rational residues (the order of z there, weighted), so `log_part::all_rational` now also
  asks r's roots to be rational (every irreducible factor of degree 1). Tighter, still a
  superset; no earlier answer changes except undecided into decided. Unit test in
  logderivative.rs (1/(x² + 1) isn't in 𝓛, 2x/(x² + 1) is).
- **Property and tests:** `exp_tower_function` gained five towers over an atan
  (e^(2·atan x + x), e^(atan x − x), e^(−atan x), e^(atan x/2 + 1/x), e^(atan(x² + 1)));
  `risch_reads_an_exp_of_an_atan_as_a_monomial` (tests/integrate.rs: finds, each checked by
  differentiating, and the nones). 20 000 cases pass for all four tower properties
  (release).
- **Left:** an atan over an exp over an atan (atan(e^(atan x))) is read as before; no
  case is known to fail. The property still accepts `Relation` (other relations the tower
  reading can't decide).

## I3h as built (2026-12-11)

A log part whose Rothstein–Trager residues are the roots c of an irreducible factor of
degree m ≥ 3 is now an answer (before: `Undecided::Residues`, which is gone), over ln, atan
and exp levels alike: `log_part.rs`'s `root_sum`.

- **The number field.** `risch/extension.rs`, `Extended`: a `Field` of polynomials in c over
  the tower K, reduced modulo p (monic, irreducible over ℚ), carrying p as `Surd` carries its
  w. It is a field because ℚ is algebraically closed in a tower (each level is transcendental),
  so p stays irreducible over K and every nonzero number inverts by `half_gcdex` against p.
  `Poly<Extended>` then gives `monic_gcd`, with `Poly`'s own work bounds (`charge`), so no
  new loop: the gcd of d and a − c·Dd, G(c), is Euclid over K(c).
- **The term.** `rootsum(p(z), z, z*ln(G(z)))`, G(z) written as Σⱼ zʲ·Gⱼ with Gⱼ ∈ K[t]
  (`to_expr` of each). The log is `ln`, not `ln|…|`: G(c) is complex at a complex root, and
  the evaluator takes real parts (I3c2's choice, as `rational.rs`'s `root_sum`); written
  with `abs` the derivative carried `sign` guards. Σ c·deg G is −p's second coefficient
  times deg G (the roots' sum), for the part of the integrand in K (`LogPart::degrees`); G has
  the same degree at every root (they're conjugate), so `covered` adds m·deg G.
- **Candidates from points** (`Where::Points`) are now taken too (the enum is gone): the
  argument that the gα's degrees adding up to deg d proves every residue is constant holds for
  a root of a degree-3 factor as it did for a rational one, and a wrong candidate has G = 1
  (no term), so `covered` falls short and r over K decides as before.
- **Not checked at run time:** the `Σ α·Dg/g = a/d + degrees·η` assertion that the rational
  roots have is skipped when a rootsum is present (it would need K(c) arithmetic on the
  derivative); the tests differentiate the answers instead.
- **Evaluation.** `numeric/root_sum.rs` takes only `ln` of a polynomial in z and one input,
  so an answer whose coefficients hold ln x, eˣ or atan x (any tower one) differentiates
  (`diff` of a RootSum) but can't be plotted or evaluated yet. Tests therefore compare D(F)
  with the integrand with the tower's symbols as inputs (`rootsum_integral` in
  tests/integrate.rs: D(F)'s body is rational in z, x, L, E, A). The 1/(x·(ln³x − ln x − 1)) of
  the task is found by the substitution u = ln x as `rootsum(z^3 - z - 1, z, -ln(-z + ln(x))*(6*z^2 - 9*z - 4)/23)`
  (SIN's, through I3c2), not through this path.
- **Examples** (each differentiated back): Σ c·ln(ln x − c·x) over c³ − c − 1 (built from
  its derivative, 2t + 3x − 2t² − 3xt over t³ − x²t − x³), and the same with eˣ and with atan x;
  1/(x(ln³x + ln x + 1)) → `rootsum(z^3 - 3*z/31 - 1/31, z, z*ln(…))`; 1/(e³ˣ − eˣ − 1) →
  `-x + rootsum(z^3 - z^2 + 9*z/23 - 1/23, z, z*ln(…))`.

## I3i as built (2026-12-12)

`numeric/root_sum.rs` evaluates (so plots) the rootsums over a tower that I3h produces,
`Σ c·ln(ln x − c·x)`, the eˣ and atan x versions, and `1/(x(ln³x + ln x + 1))`'s: tests in
`tests/rootsum_tower.rs`, which compare the evaluated answer's compiled derivative and a
central difference with the integrand, and walk 2000 samples of an interval checking that
neighbours differ by no more than the integrand's slope allows (no jump of a branch).

- **Atoms.** A part of the body with no z that holds more than + − × ÷, whole powers, numbers and
  inputs (`ln x`, `eˣ`, `atan x`, `sum(…)`, a power past 64) is an *atom*: compiled by
  `compile.rs` like any expression, its value found once per point and handed to
  `eval_root_sum` (`CompiledRootSum`; root_sum.rs can't import compile.rs, `layers.rs`). So
  coefficients like `ln x` in the body, and `ln(1/x)`, evaluate; before they were refused.
- **One generator.** An ln whose argument is a polynomial in z and one *generator* w (an input or
  an atom) is the old formula with w for x: the roots of S(α, ·) in w, and
  `ln|w − r| + i(atan((w − a)/b) − sign(b)π/2)`, continuous in w, so in x. This covers
  1/(x(ln³x + ln x + 1)), 1/(e³ˣ − eˣ − 1), e^x/(…) and the substitution route's answers.
- **Several generators** (x and ln x in `ln(ln x − c·x)`) have no closed form. The principal log is
  used where it is *provably continuous* (`show_continuous`): per root α, Im S(α, ·) is one
  monomial b·m(x) (every other coefficient real), m's factors being x, ln x, atan x or eˣ (zeros
  0, 1, 0, none), and at each zero of m inside the domain (x > 0 if an ln x is there) Re S > 0
  (or S = 0 there: a log singularity of the answer anyway). Then S(α, x) never meets the
  negative reals. Otherwise compiling says "the branch of its ln can't be shown continuous
  (why)": several imaginary terms, a factor whose zeros aren't known, several inputs, a
  crossing. A wrong number is never given. The three tower examples above pass the proof; the
  general case (an unwound log along the path) is the open part.
- **Real.** The sum takes real parts over all the roots, conjugate pairs adding to a real
  number; the imaginary parts aren't summed, so nothing is checked at run time.
- **Limits.** At most three generators in one ln, at most 64² monomials, degree ≤ 64 in each.
- **What changed in old tests:** `ln(z*x*y)` now says "several inputs"; `sum(…)` and `ln(1/x)` in
  a body (no z) evaluate; stress's `x^65` in an ln is an atom, so evaluates.

## I3i mixed generators as built (2026-12-21)

A rootsum whose ln mixes several functions of x (`ln(ln x − α(x + atan x))`) evaluates where
the principal log can't be shown continuous: the argument of S(α, x) is followed along the
line (`numeric/root_sum/unwind.rs`). The proof of I3i stays first, so its answers are as
they were.

- **A step is certified, not sampled.** A step [a, b] is taken only when the box holding
  S([a, b]) is off 0: it then lies in a half-plane, so arg turns by less than π and the turn
  is Arg(S(b)/S(a)). No crossing of the negative reals can be missed. The box comes from the
  evaluator itself run on `Range`, an outward-rounded f64 interval implementing `Scalar`
  (+ − × ÷, powers, ln, exp, atan, sqrt, abs; `exact::Interval` is rational and would have
  needed its own walk over `Expr`). A step whose box holds 0 is halved.
- **Done once, when compiling.** The walks' knots (x, S's direction, arg) are kept; a value
  at x is the knot below's arg turned by Arg of S(x) against it (which carries the dual's
  derivative). So F(x) depends on x alone, and evaluating costs a binary search.
- **Base points.** ±1, ±1/2, ±2, ±1/32, ±8, ±64, ±1024, in that order, each skipped if an
  earlier walk reached it; a walk that reaches a neighbouring run is joined to it on one
  branch. Separate domains (beyond a singularity) get their own constants.
- **A zero of S is stepped over** where S points the same way or the opposite one just past
  it (S ≈ a(x − x₀)ᵏ): arg carries on with that sign dropped, the branch of ln|x − x₀|. So
  where the singularities of the logs cancel (g = ln x, h = x − 1 at 1: Σα = 0) the plot is
  continuous. Closer to 0 than about 1e-12 counts as 0. Any other turn isn't stepped over.
- **Found: the proven case jumped.** I3i took "S = 0 where Im S = 0" as continuous; it isn't
  for a complex α: ln(x − α·atan x) at 0 (the integrand of g = x, h = atan x, continuous
  there) jumped by 3.5 in the plot. Such a zero is now followed like the rest.
- **Three kinds.** Where no walk reaches (outside the atoms' domain, past a zero that isn't
  stepped over, |x| ≥ 1e12, where an atom overflows) the value is NaN. Compiling fails with
  "can't tell the branch of its ln" when nothing is reached or the work runs out; with "can't
  be shown continuous (why)", as before, for several inputs or an atom with no interval
  bound (sin, sum, …).
- **Limits.** 4·10⁶ units of work (atom nodes and terms, per step tried) for all the lns of a
  rootsum; 2¹⁵ steps tried a direction from a base point; the least step 1e-13·(1 + |x|).
  Expanded powers lose digits near a zero (the box widens by dependency and the steps
  shrink): ln((ln x − α(x − 2))⁴) takes 6000 knots where the first power takes about 100.
- **Tests.** `tests/rootsum_tower.rs` (Σα ln(g − αh) with g, h in different functions, whose
  derivative is written out rationally), a property (F(b) − F(a) = ∫ of the derivative,
  which holds no ln) and a stress case.

**The never-none property had a false premise (found by the property, fixed 2026-12-23).**
`derivatives_with_one_exp_are_never_proved_to_have_none` builds an F, differentiates it, and
asserts Risch never proves the result has no elementary antiderivative — F being one by
construction. But the generator composes *text*, so it can divide by something that cancels
to zero: `(1 + x + x/(e^u − e^u))·1/(e^u + 2)`, found at 20 000 cases (the case is a seed,
and shrinking found a second shape with `ln(e^u + 1)` in place of the fraction).

Such an F is no function at all. `x/(e^u − e^u)` simplifies to `x/0`, which has no value
anywhere, so differentiating F gives only what is left of it — and Risch proving *that* has
no elementary antiderivative is **right**. The counterexample was the test's, not the
algorithm's.

`never_none_for_a_derivative` now skips an F that is nowhere defined, by either spelling the
collapse can take: a division by an exact 0 left in the simplified F (`divides_by_zero`), or
a guard decided false (`{0 ≠ 0}`, which is what is left when the whole product collapses to
0 instead). Both seeds are kept and now pass by being skipped, which is the honest outcome:
the property has nothing to say about an input that is not a function.
