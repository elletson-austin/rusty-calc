# Numbers: exact integers and fractions (O4)

Status: built (O4a–O4c, 2026-11-24; bigints in I3a, 2026-11-29) · Front: O, then C · Touches: mathcore (rational.rs, number.rs, canon.rs, poly.rs, factor.rs, linear.rs, modular.rs)
Dates: decided 2026-11-24
Checked by: `mathcore/tests/integer.rs`, `rational.rs`, `number.rs`, `properties.rs` (the integer and rational laws, `number_folding_agrees_with_f64`, `simplify_keeps_exact_numbers_exact`), `stress.rs`; unit tests in `mathcore/src/exact/`.

The design record for exact numbers: what exists, where its limits come from, and the plan.
C1's design (`cas/c1-canon.md`) made numbers exact (`Number = Exact(Rational) | Approx(f64)`,
typed decimals exact, `approx(…)` marks approximate); C2 decision 10 (`cas/c2-polynomials.md`)
made every overflow turn approximate *and be marked* `approx(…)`, so an inexact result can
never pass for exact. Both stay.

## What was found (2026-11-24)

- **The swap to bigger integers wasn't contained.** `rational.rs` said only it knows what's
  inside a `Rational`, but its API speaks i128 (`numer()`, `denom()`, `integer(i128)`,
  `to_integer()`, and `Number::exact_integer()`), and `factor.rs`, `canon.rs` and `poly.rs`
  do their own i128 arithmetic on what it returns (`TRIAL_LIMIT`, `SHARE_LIMIT`, divisor
  search). A switch would touch four files, not one.
- **Four copies of an integer gcd:** `rational.rs:29` (C1a, private, u128), `canon.rs:653`
  (C2a), `poly.rs:262` (C2b), `factor.rs:517` (C2c), each written in its own step because
  the first was private. They already differ at i128::MIN (one takes the absolute value
  before the loop, which would panic there; each relies on its own comment saying that
  value never arrives). The "content and common denominator" loop is also written twice
  (`poly.rs:183`, `factor.rs:266`). The user's reaction: "that's insane: why are there 3
  copies of gcd in the first place?" A mistake made across sessions, not a decision.
- **Of the "three open i128 limits", two are about numbers.** The stack margin (C2c′ as
  built, `cas/domain.md`) is the parser's recursion depth, unrelated to i128: it moves to
  O2's parser redesign.
- **The two real limits are coefficient growth in the algorithms**, more than i128's size:
  `Poly::gcd` overflows near degree 8 because Euclid's algorithm over fractions grows
  coefficients exponentially even when the gcd is small; `solve_linear` fails near 15
  distinct roots because Gaussian elimination over fractions grows entries the same way.
  Bigints alone would turn these overflows into slowness. Real CASes (Mathematica, Maple,
  SymPy, FLINT) have arbitrary-size integers *and* algorithms that control the growth.
- **Coursework fits i128:** a 10×10 determinant with entries up to 100 is at most about
  3·10²⁴ (Hadamard's bound); i128 holds about 1.7·10³⁸.

## Decisions (2026-11-24, in a menu and the user's words)

1. **Leave a place for arbitrary-size integers; don't add them.** In the user's words:
   "I don't see needing bigints as a pain point right now and it is a low priority since
   it also adds a dependency, so leave a place for arbitrary size integers but it is low
   on the list to add." The place is an `Integer` type (O4a).
2. **Better algorithms first**, staying on i128: the limits move far out, still exact.
   Bigints only when something real needs them.
3. **Homemade or a crate is decided when bigints are needed.** The trigger: an exact
   result a course needs that i128 can't hold. Then: our own (mathcore stays dependency
   free; only +, −, ×, division with remainder, gcd; a Track C piece) or an established
   crate (mathcore's first dependency, checked by hand against the determinism rules,
   CLAUDE.md: ask first).
   **Decided 2026-11-29: homemade**, because the Risch algorithm needs them
   (`cas/i3-risch.md`, decision 4); built in I3a, with every exact number up to
   2^32768 and an i64 fast path ("I3a as built" there).

## Plan

- [x] **O4a. One home for exact integers.** A new `Integer` type in mathcore (i128 inside,
      private), with what callers need: checked arithmetic, `gcd`, `lcm`, `abs`,
      comparisons, divisors for the rational-root search. `Rational`'s parts become
      `Integer`; the four gcd copies and the two content loops are deleted in favor of
      one each. Callers (`canon`, `poly`, `factor`, `number`, `linear`) use `Integer`, never
      i128. No behavior change: every test passes unchanged, and a property pins `gcd`
      against the old results. After it, moving to bigints changes `Integer`'s file only.
      A rule goes into CLAUDE.md so it doesn't happen again (below).
- [x] **O4b. `Poly::gcd` by the primitive remainder sequence** (or subresultant; the
      choice in its own design, with how other CASes do it): coefficients kept whole and
      divided by their content at each step, so they stay near the size of the answer.
      A test that degree-8 (and higher) gcds that overflow today come out exact.
      **Built 2026-11-24 modulo primes instead** (Brown's algorithm), as C2d's note had
      suggested: see "O4b and O4c as built" in `cas/c2-polynomials.md`.
- [x] **O4c. `solve_linear` fraction-free (Bareiss elimination):** every intermediate entry
      is a determinant of the input, so it stays small and exact. A test that 15+ distinct
      roots in `apart` work. **Built 2026-11-24 modulo primes instead**: Bareiss's last
      pivot is the determinant, about 10⁶⁵ for 15 distinct roots, so it can't pass this
      test on i128 (same section).

O4b and O4c are Track C work (their notes go in `cas/c2-polynomials.md` as built); O4a
comes first, since both build on `Integer`.

## O4a as built (2026-11-24)

As planned, except:

- **A folder, `mathcore/src/exact/`**, holds `integer.rs` (new) and `rational.rs` (moved
  in). `Integer`'s i128 field is `pub(super)`: visible to `Rational`, whose overflow-safe
  algorithms (comparing by continued fractions, digits without multiplying) work on the
  parts directly, and to nothing else. So the promise is "a move to bigints changes
  `exact/`", two files, not one. `exact/mod.rs` says so, with the one exception: both
  types are `Copy`, which a big integer wouldn't be; dropping `Copy` would be part of that
  move, the compiler pointing at each place that relies on it.
- **One Euclid loop in the crate:** `gcd_u128` in `integer.rs`, used by `Integer::gcd`
  and by `Rational`. The copies in `rational.rs`, `canon.rs`, `poly.rs` and `factor.rs`
  are gone; `Rational::content` replaces the two content loops (`Poly::primitive`,
  factor's common factor), and `Integer::checked_lcm` replaces canon's lcm loop.
- **The API:** `Integer::new(i128)` (None only for i128::MIN), `From<i64>`, `to_i128` /
  `to_i64` ("if it fits"), `is_zero`, `is_even`, `signum`, `abs`, `checked_add` / `sub` /
  `mul` / `div_rem` / `rem`, `gcd`, `checked_lcm`, `Neg`, `Ord`, `Display`. `Rational`
  gains `of(Integer, Integer)`, `From<Integer>` and `content`; `numer()`, `denom()`,
  `to_integer()` and `Number::exact_integer()` now give `Integer`. Building a `Rational`
  from machine integers (`Rational::new(i128, i128)`, `integer(i128)`) stays: a
  conversion *in* is fine with bigints too.
- **Callers:** `canon`, `factor`, `number`, `parser` and `poly` use `Integer`; the only
  i128 left outside `exact/` is in comments and in those conversions in.
  `factor`'s `TRIAL_LIMIT` and canon's `SHARE_LIMIT` became i64 constants.
- **Tests:** `tests/integer.rs` (8 examples: construction, exact-or-nothing arithmetic,
  division, gcd, lcm, sign, the Rational bridge, content); properties
  `integer_gcd_and_lcm_are_right` (against the tests' own independent gcd) and
  `integer_arithmetic_matches_i128`. **A planted lcm without the gcd passed the first
  version of the properties** (only the examples caught it): two random i128s almost
  never share a factor and their product almost always overflows. The generator
  `integer_pair` now makes half its pairs share a factor with a product that fits; then
  the planted lcm and a planted gcd (capped at 1) were each caught by the properties.
  The old tests changed only to read parts through `to_i128()`. No behavior change: every
  existing test passes unchanged in what it checks.
- **The 200 000-case run** passed every property but one, `simplify_is_idempotent`,
  which also fails on the commit before O4a: a `simplify` bug with an approximate zero,
  recorded in `cas/c2-polynomials.md` ("Found after C2") and fixed as its own step.

## Big exact numbers print exactly (checked 2026-12-04)

Todos.md had "exact integers past ~15 digits print as floats (`format_number`)", found by
C4e while numbers were still `i128`. Checked after I3a: nothing exact goes through `f64` on
its way to text. `format_number` is only reached by `Number::Approx` (`approx(…)`), the
numeric roots' range and `tangent`'s point. An exact `Number` prints from its `Rational`
(`lang/number.rs`: a decimal when it has one with at most 38 significant digits, else the
fraction or all the digits), `solve`'s answers and `factor`/`expand` coefficients included
(`x = 6.17283945061728394506172839455e28` is exact). What stays: an integer of 17 to 38
digits prints in scientific notation (`2^100` is `1.267650600228229401496703205376e30`), by
C1's decision "like f64's printing", so
it can look like a float though every digit is there and it reads back as the same exact
number. Tests added: `number.rs` `big_exact_numbers_print_with_every_digit`, and the
property `big_exact_numbers_print_and_read_back_exactly`. Nothing changed in printing.

**In full since 2026-12-25** (the user's call): a whole number prints as its digits unless
it's round, meaning more than half of them are zeros at its end (`is_round`,
`lang/number.rs`). So `2^100` is `1267650600228229401496703205376`, `19!` is
`121645100408832000`, and `1e20`, `2e20*x`, `6.02214076e23` stay short. Counting significant
digits, the first idea, would have left 19! and 20! as they were: they have 15. Up to 16
digits nothing is shortened, as before; past 38 significant digits everything already
printed in full; decimals that aren't whole and `approx(…)` are unchanged. Checked by
`number.rs` (`whole_numbers_print_in_full_unless_they_are_round`) and the property
`whole_numbers_print_in_full_or_round`.

## Small numbers take a short way (built 2026-12-25)

Asked whether schoolbook multiplication should go. Counted over the regression inputs,
factoring, expanding and Risch integrals: nearly every product has a factor of at most 3
limbs, and what costs is `gcd`, called about twice per fraction made, which copied both
numbers to the heap even when each was one `i64`. Now:

- `Integer::gcd` copies nothing for numbers below 2^128, and Euclid's loop goes on in `u64`
  once both numbers fit;
- two whole numbers add and multiply as fractions without a gcd.

Measured in release together with Canon's sorted lists (`cas/c1-canon.md`, "Sorted lists, as
built"), the answers identical:

| | time | bytes allocated |
|---|---|---|
| the regression inputs, simplified | 5.1 → 3.8 ms | 49.6 → 12.0 MB |
| factor `x^24 - 1` | 0.28 → 0.07 ms | 0.7 → 0.1 MB |
| expand `(x + y + z + 1)^12` | 2.7 → 1.0 ms | 6.4 → 2.5 MB |
| ∫ 1/(x⁸ + x + 1) | 3.4 → 1.6 ms | 9.1 → 2.8 MB |
| simplify a nest of 40 logarithms | 0.93 → 0.81 ms | 11.1 → 1.8 MB (peak 3.7 → 0.5) |

**Karatsuba: not built, on purpose.** A prototype was even with `nat::mul` at 32 limbs, 1.2×
faster at 64 (4096 bits) and 2.7× at the 512-limb cap. Worth it only if numbers of thousands
of bits become ordinary.

## Square parts by cube roots (built 2026-12-25)

`Integer::square_part` (n = k²·m, what `sqrt` of a whole number simplifies by) tried every
divisor up to √n or its limit: 0.3 ms for 40 bits, and a messy cubic critical point asked
often enough to take 192 ms. Now each prime found is taken out whole, and the search stops
when what is left is below the **cube** of the next divisor: it is then 1, a prime, two
different primes, or a prime squared, and a perfect-square test tells the last from the rest.
The divisors skip multiples of 2, 3 and 5, one remainder per group of them.

The answers are the same on 3,978 random numbers of 20 to 256 bits, 4 to 340 times faster (40
bits: 287 → 0.8 µs). Past the divisors tried it finds more: the square of a prime beyond the
limit was seen only when nothing was beside it, now also with small factors beside it
(√(1000003²·6)). Test: `square_parts_are_the_largest`.

## The rule (in CLAUDE.md since O4's decisions)

**One home per helper.** Before writing a helper (a gcd, a bound, a conversion), search for
an existing one; if it's private where it lives, make it shared there rather than copying
it. Integer arithmetic lives in `Integer`, fraction arithmetic in `Rational`.
