# C1: exact numbers and the canonical form

Status: built · Front: C · Touches: mathcore (rational.rs, number.rs, canon.rs, simplify.rs, meaning.rs)
Dates: designed 2026-11-22, built 2026-11-22 to 2026-11-23
Checked by: `mathcore/tests/canon.rs` (C1c), `number.rs` (C1b), `rational.rs` (C1a), `simplify.rs` (C1d), `meaning.rs` (C1e); `properties.rs` (`canon_keeps_the_value`, `canon_reads_back_as_itself`, `canon_ignores_order`, `canon_ignores_grouping`, `canon_cancels_exactly`, `simplify_keeps_the_value`, `meaning_ignores_how_its_written`); `stress.rs`.

C1a Rational, C1b Number in Expr, C1c Canon, C1d simplify with guards, C1e meaning. Moved from ROADMAP.md word for word.

#### C1 design (written 2026-11-22, for the user's review)

**The idea in one line:** numbers in `Expr` become exact unless marked approximate; then
`Expr` stays what you type and what gets printed, and a new pure module `canon.rs` turns an
`Expr` into a `Canon`, a form where most simplification happens just by building it, and
back. `simplify(e)` becomes `to_expr(canon(e))`, plus guards.

**Numbers:**

- **`Rational`** (new, `rational.rs`): an `i128` numerator and a positive denominator,
  always in lowest terms, so equal numbers are equal values (`derive(PartialEq, Eq, Ord)`
  works). Arithmetic returns `Option`: `None` on overflow. Only `rational.rs` knows what's
  inside, so bignums later (our own, or a dependency, asked first) change that one file.
- **`Number`** (new): `enum Number { Exact(Rational), Approx(f64) }`, and
  `Expr::Num(Number)`. Exact combined with approximate gives approximate. An exact
  operation that overflows `i128` gives approximate, so a result is never silently wrong,
  only marked approximate. A power that would overflow (2^1000) stays unfolded instead:
  as written, it's still exact. Division by zero stays unfolded (undefined), as now.
- **Where numbers come from:**
  - typed literals are read **straight from their digits** into an exact rational (`0.1`
    is 1/10; `0.1234567890123456789` keeps all its digits). A literal too large or too
    small for `i128` (`1e300`) is approximate, so it still works as it does today;
  - **`approx(e)`** makes every number in `e` approximate and folds what's constant:
    `approx(1/3)` is the approximate 0.333…, `approx(x/3)` is x · approx(0.333…). It
    reads like any function, but isn't a `Func`: it's applied while parsing, like a
    user function, so the tree holds only `Number`s;
  - slider values and dragged coordinates are exact: the decimal they're displayed as
    (an f64 turns into the rational of its shortest decimal, which Rust's printing gives);
  - numeric results (a numeric integral, a root from `solve`, later) are approximate.
- **Printing:** an exact rational whose denominator has only 2s and 5s prints as a decimal
  (0.5, 2.5); any other as p/q (1/3). An approximate number prints as
  `approx(<shortest decimal>)`, which reads back as the same f64. (Editor lines keep the
  user's text; this printing is for results: `show`, derivatives, hessdet's D.)
- **Plotting** is unchanged in speed: `compile` turns each number into an f64 once.
- **Equality:** exact 1/10 and approx(0.1) are different numbers, so `y = 0.1x` and
  `y = approx(0.1)*x` are different plots. An approximate coefficient that comes out near
  zero stays (only an exact 0 vanishes), as in Mathematica.

**The canonical form:**

- **`Canon`** (plain owned data, `BTreeMap`s, an `Ord` on everything):
  - a **sum** is a `Number` constant plus a map term → nonzero `Number` coefficient
    (3x + 2y − x + 5 is {5; x ↦ 2, y ↦ 2});
  - a **product** is a map base → nonzero integer exponent (x·y·x⁻¹ is {y ↦ 1}), with its
    coefficient kept by the sum it sits in;
  - **no subtraction or division inside**: a − b is a + (−1)·b, a/b is a·b⁻¹;
  - **opaque atoms**: a variable, a function call with its argument canonicalized
    (`sin(x + x)` is `sin(2x)`), `diff`, `integrate`, and a power whose exponent isn't an
    exact integer (`x^(1/3)`, `x^y`).
  Like terms meet because equal terms are equal map keys: x − x is gone, x·x is x².
- **Only integer exponents combine** (x²·x⁻¹ → x; (x²)³ → x⁶). Non-integer powers stay
  opaque in C1, since combining them changes where things are defined for negative
  bases (x^(1/3)·x^(2/3) is NaN for x < 0 but x isn't), and (x²)^(1/2) is |x|, not x.
- **Guards**, the domain policy: `Simplified { expr: Expr, guards: Vec<Guard> }`, where
  `Guard::NonZero(e)` comes from a denominator that cancelled away and `Guard::Defined(e)`
  from any other piece that disappeared (ln(x) − ln(x) → 0 keeps "ln(x) defined").
  The rule is one comparison: the denominators and opaque calls of the input, minus those
  of the output. Guards print as "for x ≠ 0"; for a computed result that is drawn,
  `compile` gets the guards and returns NaN wherever one fails.
- **Printing order:** variables alphabetically, higher degree first, the constant last
  (x² + 2x + 1, not 1 + 2x + x²); a negative coefficient prints as subtraction; x·y⁻¹
  prints as x/y.
- **`meaning` compares (canonical form, guards)**: `x + 1` and `1 + x` become the same plot,
  `x/x` and `1` stay different. `meaning.rs`'s doc comment changes to say so.

**Bounded:** canonicalizing recurses on the tree (already ≤ `MAX_DEPTH`) and only merges
maps; it never expands (C2's job), so its result is never bigger than its input plus the
guards. Stress cases: the deepest sums and products, 5 000-term sums, coefficients that
overflow i128.

**Tests first** (mathcore):
- `Rational`: field laws and lowest terms as properties; overflow gives `None`.
- `Number`: exact stays exact, anything touching approximate is approximate; overflow
  turns approximate; parsing and printing round-trip (exact and approximate, as a
  property); `0.1 + 0.2` folds to exactly 0.3; `1e300` still reads and plots.
- canon: idempotence (canon of the printed result is the same canon); order independence
  (permuting a sum or product's terms gives the same canon); x − x, x·x, x/x (with a guard),
  0.1x + 0.2x − 0.3x → 0 exactly.
- The oracle, in both directions: `simplify_keeps_the_value` stays, and a new property says
  holes stay holes (where the input is NaN, the guarded result is too).
- **Parity:** printed derivatives and `show` results change text (better order, collected
  terms). Each changed case goes in `KNOWN_DIFFERENCES`, is checked by the oracle, and gets
  a line in "Deliberate differences": one entry for the whole change, not one per case.

**Plan:**
- [x] C1a `Rational`, with its properties (done 2026-11-22). `rational.rs`, exported as
      `mathcore::Rational`; nothing uses it yet. As designed, plus what building it
      settled: arithmetic is `checked_add`/`checked_sub`/`checked_mul`/`checked_div`
      (Rust's name for "None on overflow"; clippy refuses `add` returning `Option`), and
      `None` can also mean a *step* overflowed though the answer would fit (the steps
      cancel common factors first, so this is rare). Ordering is by value without
      cross-multiplying (compares continued fractions: Euclid's steps, bounded).
      `from_decimal` reads the tokenizer's literal forms digit for digit; `from_f64` reads
      the f64's shortest decimal; `to_f64` is the nearest float (exact division when both
      parts are below 2^53, otherwise a 40-digit decimal through Rust's correctly rounded
      parse); `to_decimal` gives terminating decimals only (denominators of 2s and 5s).
      Tests: `tests/rational.rs` (15 examples), 10 properties in `properties.rs` (field
      laws, order by value, nearest float checked exactly against the neighbouring floats'
      exact values, round trips; 20 000 cases each), a stress case (100 000-digit literals,
      the worst-case Euclid comparison). Shown to fail on two planted bugs (a wrong step in
      the comparison; `to_f64` without its final digit).
- [x] C1b `Number` in `Expr` (done 2026-11-22). `number.rs` (`Number`, `fold`, printing);
      `Expr::Num(Number)`, `Expr::int(n)`; the tokenizer reads literals with
      `Number::literal`; `compile` takes `to_f64()`; today's `simplify` folds with
      `Number::fold` (identities like x + 0 only for an *exact* 0 or 1). What building it
      settled, beyond the design above:
      - **pi and e are symbols** (the user's choice, 2026-11-22, over approximate
        numbers): a new variant `Expr::Const(Constant)`, printed by name, exact,
        compiled to its f64. `diff(sin(pi*x))` prints `pi*cos(pi*x)`; constants count
        as numbers for "constants first" (`pi*cos(…)`). `show` of an expression with no
        variables still prints its value (`show 2*pi` → 6.283185307), unless it is a
        single number (`show 1/3` → `1/3`).
      - **An exact integer over an exact integer reads as one number** (`1/3`, `6/3` is 2,
        `-1/3`), as in Mathematica and SymPy, and as `-3` already reads as the number −3:
        that's what lets the fraction 1/3 print as `1/3` and read back as itself. Only an
        integer over an integer, grouped by precedence: `2^1/3`, `x/3`, `0.5/2`, `1/0`
        stay divisions. A consequence: `y = 0.5x` and `y = 1/2 x` are now the same plot.
      - **Printing:** an exact negative number or fraction gets parentheses where unary
        minus would (`x^(-1/3)`, `x/(1/3)`); terminating decimals use scientific notation
        from 10^16 up and below 10^-5 (`1e20`, `1.5e-20`), like f64's printing; an
        approximate number prints as `approx(…)` and never needs parentheses.
      - **`approx(e)`** is worked out while parsing (in `CALCULUS`, so it's a reserved
        name): every number and constant approximate, each node whose parts are all
        numbers worked out (bottom up, once per node). `approx(x/3)` is `x/approx(3)`
        (the design said x·approx(0.333…); dividing is as accurate and keeps the tree).
      - **A defined constant** is exact when `simplify` gives it a single number
        (`a = 1/3`, `a = 0.1 + 0.2`), otherwise approximate (`a = sqrt(2)`, `a = 2*pi`).
        `Definitions::value` returns a `Number`.
      - **A tangent's numbers** (evaluated f64s and the point) go in as the decimals they
        print as (`Number::from_f64`), not as approximate, so tangent text reads exactly as
        before (`z = 2 + 2*(x - 1) + (y - 2)`). Strictly they're numeric results: marking
        them approximate is a later choice if C1's canonical forms make it matter.
      - `meaning`'s worked-out range ends are approximate (so `2pi` and
        `6.283185307179586` still match). A literal like `1e-400` is approximate 0.
        (Changed by O2, 2026-11-24: the ends are simplified exactly, so those two no
        longer match; organization.md, "O2: the CAS's floats, as built".)
      - `Rational` made `Expr` larger (two i128s, 16-byte aligned), which pushed
        `document`'s `Item::Plot` past clippy's enum-size limit: it's `Box<Plot>` now.
      Tests: `tests/number.rs` (9 examples); properties: the generator makes exact
      integers, decimals and fractions, approximate numbers and constants (and, like
      Neg(Num), never an integer over an integer); new: folding agrees with f64 and
      approximate in means approximate out, literals read as their value (exact exactly
      when they fit), `approx` keeps the value and leaves nothing exact, `simplify` keeps
      exact numbers exact; 20 000 cases each. A planted printing bug (fractions not
      wrapped under `*`) is caught by `printing_numbers` and, at 20 000 cases, by
      `printing_round_trips`. Document parity: one entry (`show 1/3`); mathcore's
      132 parity cases are unchanged. Screenshots unchanged.
- [x] C1c `Canon` (done 2026-11-23). `canon.rs`: `Canon::of(&Expr) -> Option<Canon>` and
      `to_expr() -> Option<Expr>`, exported as `mathcore::Canon`; nothing else uses it
      yet (C1d does). As designed, plus what building it settled:
      - **Shape:** a `Canon` is a sum (constant + `BTreeMap<Product, Number>`); a
        `Product` is `BTreeMap<Atom, i64>`. Atoms: a number whose power doesn't work out
        (`2^1000`, `0^-1`: holes stay written), `pi`/`e`, variables, calls, non-integer
        powers, `diff`/`integrate`, and a **group** (a sum used as a factor). `Number`
        got a total order (exact by value, then approximate; −0 = 0) to be a key.
      - **Order is the print order:** `Product`'s `Ord` compares the first atom where two
        products differ, higher power first, so the map is already `x^2 + 2*x + 1`;
        the constant prints last (`1/x + 1`, `-x + 1`), as in textbooks rather than
        Mathematica's 1 + 2x + x². Factors: numbers, constants, variables, the rest.
      - **Groups and distributing:** nothing is multiplied out, but a number times a
        lone sum is (`2(x + 1)` is `2x + 2`, so `x + 1 − (x + 1)` cancels), and a group's
        leading coefficient is taken out (`y(2x + 2)` is `2y(x + 1)`, so `(1 − x)²` and
        `(x − 1)²` meet). Both only when exactly undoable: an exact number times exact
        coefficients with no overflow, or a sign. Otherwise the number stays outside
        (`approx(0.5)*(x + 1)`, `3*(x + approx(0.1))`, `1e20*(x + 1e20)`), and a group
        with an approximate lead is only sign-normalized. Found by the read-back
        property: floats don't undo (3·0.1/3 ≠ 0.1), and the form must be a fixed point.
      - **Printing details** found the same way: a negative power of 0 is always `0^-1`
        (`1/0^2` reads back as `1/0`); with a number atom in a term, each denominator
        divides on its own (`-1/0/pi`, `0.5/0`), since `1/(0*pi)` reads back as `1/0`.
      - **`None`** from `of` only when an approximate number leaves f64's range or a power
        leaves i64's; from `to_expr` when the result would be deeper than `MAX_DEPTH`
        (5 000 terms). Depth is counted while building, never measured afterwards.
      - **Stack:** the first version took 7 KB per level in a debug build (`of`) and
        12.7 KB (printing), so the deepest trees overflowed 1 MB. Now the recursion is
        in small frames and the work in non-recursive helpers (`combine`, `sum_of`,
        `Atom::assemble`): 0.66 KB and 1.7 KB per level.
      - **Fixed in C1b's code, found by the new properties:** a decimal over a power of 10
        past i128 (1/2^40 is 5^40/10^40) now reads, by cancelling 2s and 5s first; and an
        exact number prints as a decimal only when that reads back exactly (1/2^126 has 89
        digits: it prints as a fraction).
      Tests: `tests/canon.rs` (12 examples); properties (`algebraic_expr`: + − × ÷,
      integer and 1/n powers, atan, exp, exact and approximate numbers): the oracle
      `canon_keeps_the_value` (at points where every part of the input is finite: atan(1/0)
      is a finite ±π/2 at a hole; sin and ln left out, since sin(10^15) and ln(rounding
      error) are noise in f64), `canon_reads_back_as_itself` (every kind of node),
      `canon_ignores_order`, `canon_ignores_grouping` (exact only: float addition isn't
      associative), `canon_cancels_exactly`; 200 000 cases each. Four planted bugs were
      each caught. Stress: the deepest shapes (and e − e for each, comparing the deepest
      atoms), 5 000-term sums and products, overflowing coefficients and powers.
- [x] C1d `simplify` through `Canon`, with guards (done 2026-11-23). `simplify.rs`:
      `simplify(&Expr) -> Simplified { expr, guards: Vec<Guard> }`, exported with
      `Guard` (`NonZero(Expr)`, `Defined(Expr)`); the old rule-by-rule simplify is gone.
      What building it settled:
      - **Guards** are the pieces of the input that must be defined, minus the result's:
        `Canon::of_noting` lists them while building (`canon::Piece`): each denominator's
        factors must be ≠ 0 (x·y ≠ 0 is x ≠ 0 and y ≠ 0; 2x + 2 ≠ 0 is x + 1 ≠ 0), and a
        call that's only partly defined (`Func::is_total` says which), a power that isn't
        whole, `polygamma` and `integrate` must be defined. Pieces with no variables that
        hold are dropped (`sqrt(2) - sqrt(2)` is `0`); a defined guard is dropped when a
        nonzero one says it; what the result's pieces imply counts as kept (ln(u) means
        u ≠ 0, so `diff(x^x)` is `x^x*(ln(x) + 1)` with no guard).
      - **Printing** (the user's choice, 2026-11-23): Desmos braces after the result,
        `1 {x ≠ 0}{y ≠ 0}`; a defined guard as the comparison it means where there's a
        simple one (`{x > 0}` for ln, `{x ≥ 0}` for sqrt and x^(1/3), `{-1 ≤ x ≤ 1}`
        for asin), otherwise `{tan(x) defined}`. The UI font has ≠, ≤ and ≥.
      - **Holes in plots** (the user's choice: guards beside the tree, not a new `Expr`
        node): `diff` and `hessian_det` give the simplified tree when it has no guards,
        and otherwise the tree as differentiated, which has every hole on its own
        (`simplify_keeping_holes`). So `compile`, `substitute` and a `hessdet(…)` worked
        out while parsing need no guards, and none can be dropped on the way; `show`
        simplifies again and finds the same guards. `Hessdet::d_shown` is D's text for
        the editor's note.
      - **The derivative table** had to stop inventing holes the old simplify hid by
        folding 0·anything to 0: d/dx f^0 is 0 (the power rule's 0·f^(−1)·f′ is undefined
        where f = 0), and the power rule writes n − 1 worked out (f^(1 − 1) differentiated
        again gave 0·0^(−1)). Found by `diff_matches_finite_differences` and
        `mixed_partials_commute`.
      - **Fixed in C1c's canonical form**, found by the new idempotence property: a sum
        could keep a term 1·(group) after adding (3G − 2G) or dividing out a lead; it
        printed as a plain sum and read back as a different form. `settle` multiplies such
        terms out, for each node's result and each group as it's made. And `1^8589934592`
        (an exponent past i32) now folds to 1, as do 0 and −1 to any power
        (`pi^((-8)^11)` didn't read back as itself).
      - **Printing:** a coefficient that clears the fractions in its group goes back
        inside: `(2*x*exp(2*x) - exp(2*x))/x^2`, not `2*(x*exp(2*x) - exp(2*x)/2)/x^2`.
        `show tangent(f, a, b)` now prints collected (`2*x + 4*y - 5`); tangent rows keep
        their point-slope text.
      Tests: `tests/simplify.rs` (8 examples), `show_prints_guards` (document); properties
      `simplify_keeps_holes` and `guards_hold_where_the_input_is_defined` (at points
      where holes are: 0, ±1, …; a generator with sqrt, ln, asin, acosh) and
      `simplify_is_idempotent`; 200 000 cases each, fresh seeds, several runs. Three
      planted bugs (denominators not noted, nothing subtracted, every call noted as ≠ 0)
      each caught; the third only after the guard properties got partial functions.
      `simplify_keeps_the_value` and `diff_matches_finite_differences` now skip points
      where a part is past 10^4 (sin of e^18 turns last-bit rounding into the 9th digit).
      Stress: nested divisions, x/x/x/…, ln(ln(…)), approximate groups in groups.
      Parity: see "Deliberate differences". Screenshots unchanged apart from the D text.
- [x] C1e `meaning` by canonical form (done 2026-11-23). `Meaning::Equation` and
      `Meaning::Parametric` hold `Simplified` (the canonical form and its guards) in place
      of the parsed tree; a range end with names is simplified too, one without stays an
      approximate number. What building it settled:
      - **The output is inferred from the text as written**, not the simplified one, so
        `x*y - y*x + x` is still a `z =` plot (simplified, it would read as `y = x`).
      - **Equal guards are the same plot:** `x/x` and `x^2/x^2` are both `1 {x ≠ 0}`;
        `x/x` and `1` stay apart, as do `ln(x) - ln(x)` and `0`.
      - **What it doesn't reach stays apart:** `(x + 1)^2` and `x^2 + 2x + 1` (no
        expanding until C2), and exact `0.1x` and `approx(0.1)*x`.
      - Seen in the app: `remove`, "already plotted", `contour … every 5`, refusing an
        edit into a copy, and the editor's "repeats line n's formula" warning all follow,
        since they all go through `meaning`: with `y = x + 1` plotted, `plot 1 + x` says
        it's already plotted.
      Tests: `tests/meaning.rs` (two new examples tests; `x + 1` vs `1 + x` moved from
      "different" to "the same"); `remove_by_meaning` (document) likewise, its "different"
      case is now `x/x` vs `1`; properties `meaning_is_the_simplified_form` (the printed
      result is the same plot exactly when there are no guards) and `meaning_ignores_order`,
      200 000 cases, fresh seeds three times; a planted bug (guards dropped) was caught.
      Stress: `meaning` on every deepest shape. Parity tests unchanged; screenshots
      unaffected (nothing drawn changes).

**`canon_reads_back_as_itself` and `{n in Z}` (found by the property, fixed 2026-12-10).** `sec(pi*s) {s in Z}` canonicalizes to the atom (-1)^s, which exists only where s is known to be whole; `Canon` holds the value and the guard travels apart (as a `Piece::Integer`, kept by `simplify`). So `to_expr` alone prints `(-1)^s`, which reads back as a plain power: not a lost guard in the printer or parser (`simplify(...)` prints `(-1)^s {s in Z}` and reads back as itself) but a property that read a guard-relative form back without its guard. The property now reads back under the same whole-number guards; `parity_forms_need_their_guard_to_read_back` (canon.rs) pins the contract.

**A guard that every real value satisfies is dropped (found by the property, fixed 2026-12-23).**
`sqrt((x + 1)^6)` needs `(x + 1)^6 ≥ 0`, which every real x satisfies — an even power of a
real number is never negative. Kept, that guard was expanded to its monomials, and the
expansion is catastrophic in f64 near x = −1: `(x + 1)^6` is 1.4e−15 at
x = −0.996672673301474 while `x⁶ + 6x⁵ + 15x⁴ + 20x³ + 15x² + 6x + 1` cancels into rounding
noise that comes out *negative*. The guard then read false and a correct answer evaluated to
NaN (`roots_of_powers_keep_the_value` at 20 000 cases; the case is a seed).

The lesson is sharper than the bug. A guard that cannot be decided is kept, which
`enclose.rs` already notes is "never wrong, only wordy" — but a guard that is decided
**wrongly** is the one thing an answer may never do, and keeping an undecidable-looking
guard is not free when its printed form is numerically worse than the form it came from.

`simplify::every_value_satisfies` now proves such a guard true from the shape of the
polynomial in it: `p ≥ 0` where p's square-free parts (`Poly::square_free`) all have even
multiplicity and the content is positive, so p = c·q² with c > 0. Sufficient only, never a
refutation — a factor of odd multiplicity may still keep a sign (x² + 1 never turns), and
such a p is simply kept, as before. One variable, and `Poly` bounds the degree, so the work
is bounded. `sqrt(x^3)` keeps `{x ≥ 0}`, `sqrt(-x^2)` keeps its guard, and `sqrt(x^2 - 1)`
keeps `{x^2 - 1 ≥ 0}` (`tests/simplify.rs`).

## Sorted lists, as built (2026-12-25)

`Canon`'s terms and `Product`'s atoms are `SortedMap`s (`cas/canon/sorted.rs`): a list in key
order in place of a `BTreeMap`, the same entries in the same order, so nothing prints
differently. A `BTreeMap` node has room for eleven entries of 56 to 64 bytes, and nearly every
product is one atom: those nodes were about 80% of the bytes `simplify` allocated. Its `add`
("add to the entry, take it out if that cancels") replaced the same match written three
times. Adding in the middle moves what follows, which `MAX_TERMS` (5,000) bounds; the largest
expansions were timed and got faster. Not changed: `MPoly`'s map, and the `BTreeSet`s of guards.

## Nests, as built (2026-12-25)

`simplify` cost the square of the nesting depth. Three causes: the identities pass worked
every level out again (c5-trig-identities.md, "Only what's in the sum itself counts");
`add`, `scale`, `multiply`, `power` and `as_factor` borrowed what they combined and copied
it, and a canonical form holds everything inside it; and expanding copied each call several
times with nothing to expand. The arithmetic now takes its operands (`as_factor` is
`into_factor`), a kept factor is multiplied in without a copy (`times_kept`), and the
conditions a result implies (`add_implied`) are worked out only when the ones written don't
already cover what was there.

Release build, µs, before → after:

| nest | depth 10 | 20 | 40 |
|---|---|---|---|
| `sin(sin(…))` | 287 → 23 | 1041 → 54 | 3975 → 128 |
| `x*cos(x*cos(…))` | 979 → 43 | 4529 → 104 | 17081 → 301 |
| `sqrt(1 + sqrt(…))` | 144 → 39 | 479 → 100 | 1743 → 307 |
| `ln(1 + ln(…))` | 59 → 36 | 177 → 93 | 646 → 291 |

Still more than linear for `ln` and roots: each partial call's guard holds a copy of all
that's inside it. Ending that takes shared subtrees (`Rc`), which the rules leave to the user.
`1/(1 + 1/(…))` is rational work, bounded by `MAX_UNNEST_NODES`.

Checked against the version before on random expressions: of 3.5 million simplified, 6 came
out differently (a root beside an identity, or a sum past the 64); of 0.7 million integrals,
16, and of 0.9 million derivatives, 1 (past the 64: the integrals come out shorter).
Expanding and `Canon::of` never differed. Where both sides have real values, they agree. Why:
c5-trig-identities.md, "Only what's in the sum itself counts".

## Powers of one base, as built (2026-12-25)

Round 28's merge of `bᵘ·bᵛ` left `Canon` depending on how a product was grouped (found by
`canon_ignores_grouping` at 20 000 cases): `π^(1/3)·π^(1/3)·π^(2/3)` was `π^(4/3)` or
`π·π^(1/3)`, and the same for `eˣ`, `2ˣ` and `(2π)^(1/3)`. Folding an atom's own power
alone, the first idea, trades one such case for another. One form (`arith.rs`,
`merge_positive_power_bases`), for a base known positive:

- **π, e, any base that's an atom:** every power of it in one exponent, its own whole powers
  too, wherever one of them isn't whole. `e·eˣ` is `e^(x + 1)`, `(eˣ)²` is `e^(2x)`, `1/eˣ`
  is `e^(-x)`.
- **Any other base** (2, 2π, π^(1/3)): the constant in the exponent is kept in [0, 1), and
  the whole part comes out: `2^(4/3)` is `2·2^(1/3)`. A coefficient 2 doesn't say it came
  from a power, so the exponent can't keep it. This is how √8 = 2√2 was written already (C4).

**Printing.** `2^(x + 1)` is 2·2ˣ inside and prints as `2^(x + 1)` (`print.rs`, `sharing`),
since the number is a power of the base; `6*2^x` stays. `2^x/2` prints as `2^(x - 1)`.
With a number in the exponent it prints as it is: `2^(-1/4)` is `2^(3/4)/2`.

**What it changed elsewhere.** The integrator looks for u as it's written, and a canonical
form no longer has eˣ in `e^(-x)`: c3-integration.md, "u isn't written there, as built".

Checked by: `properties.rs` (`powers_of_a_positive_base_ignore_grouping`: any product of
powers of two bases, grouped and turned, is one form, reads back as itself and keeps its
value; `canon_ignores_grouping`), `number.rs`, `integrate.rs`.

## One square root, textbook angles, as built (2026-12-27)

**A half power is `sqrt`.** `u^(1/2)`, `u^0.5` and `sqrt(u)` are one atom, `sqrt(u)`, and
`u^(-1/2)` is `1/sqrt(u)` (`arith.rs`, `half_power`): `x^(1/2) - sqrt(x)` is `0 {x ≥ 0}`.
A number goes the way of its square root: `12^(1/2)` is `2*sqrt(3)`. Not other powers:
`u^(3/2)` stays (`sqrt(u)^3` reads worse), and `u^(1/3)` has no value below 0, where
`cbrt(u)` has one. For a base known positive, √b is b^(1/2) when it meets other powers of b
(`merge_positive_power_bases`, `square_root_of`): `pi*sqrt(pi)` is `pi^(3/2)`, `sqrt(2)*2^x`
is `2^(x + 0.5)`, and √3 beside a power of 12 is a half of it.

**√u ≠ 0 is u > 0** in a guard (`simplify.rs`, `normalized`): `sqrt(x)/sqrt(x)` is
`1 {x > 0}`, where it said `{sqrt(x) ≠ 0}`.

**Textbook angles.** sin, cos, tan and their reciprocals at every multiple of π/6 and π/4 are
worked out (`rules.rs`, `trig_at_textbook_angle`): `sin(pi/4)` is `sqrt(2)/2`. So
∫₀^(π/2) 1/(2 + cos x) is `pi*sqrt(3)/9`, where it printed `tan(pi/4)` inside an atan.
`cas/isolate/angles.rs` reads its table from there. Not π/12 and finer.

**A merged power is worked out.** `1/q^approx(1e300)` merged to the atom
`q^approx(-1e300)`, which reads back as `approx(0)` (found by `canon_reads_back_as_itself`):
the merge now goes through `power`.

**1/sqrt(2*pi) is sqrt(2*pi)/(2*pi)**, as 1/√2 is √2/2: `(2*pi)^(-1/2)` already printed that
way, and a whole part taken out of a product's exponent can't be put back. Only for a u of
numbers, constants and roots or powers of those (`rationalizes`): it writes u twice, and a
nest of `1/sqrt(pi*…)` doubled at every level (a `(pi*…)^(-1/2)` nest did before this too:
9 s at 24 deep, now linear).

**Left.** Two numeric bases sharing a radical (3 and 12 share √3) with number exponents: the
smaller takes it, so `3^(1/3)*sqrt(3)*12^(1/3)` can come out two ways by how it's grouped.
A number that isn't squarefree takes a root only for a number exponent. Checked by: `simplify.rs`, `number.rs`, `canon.rs`, `properties.rs`.

## Powers of positive powers, inverse trig at textbook values, as built (2026-12-27)

**A power of a positive power comes onto its base** (`rules.rs`, `power_of_a_positive_power`):
(bᵘ)ᵛ = b^(u·v) for b > 0 and real u, v, whenever v isn't a whole number. `sqrt(e^2)` is e,
`(e^2)^(1/3)` is e^(2/3), `sqrt(pi^3)` is pi^(3/2), `sqrt(e^x)` is e^(x/2), `sqrt(2)^x` is
2^(x/2), `sqrt(2*2^(1/3))` is 2^(2/3). `cbrt` as `sqrt`. So `solve(ln(x^2) = 2, x)` is
`x = -e or x = e`. Letter exponents too, not roots alone: powers of one base merge, so
(e²)ˣ·(e²)^(1/3 − x) is a root however the rest is grouped, and e² can't stay a base beside
it. The exponent is multiplied out ((x + 1)/3 is x/3 + 1/3), as adding to it would. A base
of unknown sign keeps its form and guards (`sqrt(x^2)`), as does an exponent with i in it.
A root also comes off a product that all comes out (`sqrt(4*e^2)` is 2e; `sqrt(2*e^2)`
stays). 1ᵘ is 1 for real u (exactly 1, not `approx(1)`): the integrator took 1ˣ for an
exponential and divided by ln 1. A letter is a real number here, so a complex constant held
by its name is never simplified (`Definitions::uses_complex_uncertain`).

**A number that's a power of a smaller one** (`power_of_a_perfect_power`, numbers to 128
bits): 8^(1/6) is `sqrt(2)`, 4^(1/3) is 2^(2/3), for a number exponent. 4^x stays. With
letters in the exponent, its number comes out: 4^(x + 1/3) is 2^(2/3)·4^x. `cbrt` of a
perfect cube is a number (`cbrt(-8)` is −2); `cbrt(4)` stays.

**asin, acos and atan** give the textbook angle of a textbook value (`inverse_at_textbook_value`,
which reads `trig_at_textbook_angle` the other way): `asin(1)` is pi/2, `acos(1)` is 0,
`atan(sqrt(3))` is pi/3. So `atan(1) - pi/4` is exactly 0.

**Left.** Bases that share a radical without being powers of one number (3 and 12, by √3):
`3^(1/3)*sqrt(3)*12^(1/3)` can still come out two ways. One form needs every base factored
into primes (12^(1/3) as 2^(2/3)·3^(1/3), and `sqrt(6)` against `sqrt(2)*sqrt(3)`), which
isn't built.

## Trig of inverse trig, pi/12, one root per index, as built (2026-12-28, round 35 C1–C3)

**Trig of inverse trig** (`rules.rs`, `of_inverse`): the table of round-35.md, for a u of at
most 40 nodes without i. asin's and acos's domain is kept; where the result has √(1 − u²) the
interval is not said twice, and where neither is kept the interval is (`simplify.rs`,
`said_by_root`). The root's condition is noted by Canon although the input didn't write it,
so a printed result reads back the same. `solve` is as before for a lone trig of an inverse
(it works on the tree as written): `sin(atan(x)) = 1/2` still lists a family
(the coordinator kept that answer; listing a family's finitely many members is a later round).

**pi/12** (`odd_twelfths`): the six functions at every multiple; asin, acos and atan read it
back, compared multiplied out, so both `(sqrt(6) - sqrt(2))/4` and `sqrt(6)/4 - sqrt(2)/4`
give pi/12. A sum of exactly two numbers or roots of numbers of opposite signs prints the
positive one first (`print.rs`, `is_surd_pair`). `solve` gives the new angles with no change
to `isolate/`. Found once the round was combined, by comparing random answers with round 34:
the table's last branch gave csc's value for every other function too (`ln(pi/12)` was
`sqrt(2) + sqrt(6)`); `every_function_keeps_its_value_at_twelfths_of_pi` goes over them all.

**One root per index** (`canon/roots.rs`): trial division up to `SQUARE_PART_LIMIT`; a prime
that also has a power with letters in the exponent goes into that (2^(x + 1/2)). A root of
such a product is a product of roots too (`root_of_numeric_roots`): (24^(1/3))^(1/3) is
24^(1/9), where writing 24^(1/3) as 2·3^(1/3) first would have made a second form. Not where
the roots are all square roots: `sqrt(2*sqrt(6))` stays beside `24^(1/4)`, as before, since
3√2 is a base of its own whose roots merge with its powers with letters (tried, and
`powers_of_a_positive_base_ignore_grouping` failed at 20,000 cases).

**Found, left.**
- A power of a composite number with letters (6^x) still takes only its own root, so
  `6^x*sqrt(6)/sqrt(2)` is `sqrt(2)*6^(x + 0.5)/2` and `6^x*sqrt(3)` stays: two forms of one
  value (letters in exponents were out).
- In a nest of 28 or more `sin(acos(…))`, the answer is stable but its conditions are reduced
  further when read back.
- A condition whose root is squared can lose that root's own condition when the identities
  reduce it: `acos(sqrt(1 - sqrt(1 - x^2)^2))` minus itself is `0 {-1 ≤ sqrt(x^2) ≤ 1}`,
  without 1 − x² ≥ 0 (not compared with the code before this round).
