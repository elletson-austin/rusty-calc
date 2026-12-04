# Special functions

Status: built (6a–6e) · Front: F · Touches: mathcore (special.rs, expr.rs, calculus.rs, compile.rs, canon.rs); the help text (document/src/commands.rs)
Dates: Step 6; 6c and 6d 2026-11-24
Checked by: `mathcore/tests/special.rs` (known values of 6a–6e), `trig.rs`, `calculus.rs` (`derivatives_match_finite_differences`); `properties.rs` (`diff_matches_finite_differences`).

Moved from ROADMAP.md word for word.

## Step 6: Special functions

Each follows "New one-argument math function" in CLAUDE.md (a `Func` variant, then
`derivative_of` and `apply`), or a `Func2` for two arguments. mathcore has no dependencies,
so each is written here (Lanczos for gamma, a rational approximation for erf), with
accuracy checked against known values.

- [x] **6a. `gamma`, `lgamma`, `digamma`, and `polygamma(n, x)`.** Γ′ = Γ·ψ, so digamma
      comes with it.
      - **`mathcore::special`**: plain `f64` functions. Γ by Lanczos (g = 7, 9 terms),
        lgamma = ln|Γ| (finite where Γ overflows), ψ and ψ⁽ⁿ⁾ by stepping x up then an
        asymptotic series (B₂ … B₂₀). Below x = ½ each uses a reflection formula, with
        sin(πx) and tan(πx) taken of x reduced first (exact; π·x lost 1e-10 near the poles
        at x ≈ −7000, found by the recurrence property). The derivatives of cot(πx) that
        polygamma's reflection needs come from a polynomial recurrence. No loop runs more
        than 20 + n steps. Poles are NaN, so curves break there.
      - **`polygamma` is a `Func2`** so `diff` never runs out: ψ′ = ψ⁽¹⁾, ψ⁽ⁿ⁾′ = ψ⁽ⁿ⁺¹⁾,
        so `diff` of gamma works to any order. n must be a whole number from 0 to 50
        (`MAX_POLYGAMMA_ORDER`), else NaN, and `diff` refuses an n that depends on the
        variable. It counts as 300 nodes toward plot cost (its measured worst case), so
        a plot of it inside integrals is refused instead of hanging.
      - Accuracy: about 1e-13 relative (Γ to 1e-12 near x ≈ 170, where it overflows).
      - Tests: `mathcore/tests/special.rs` (15): known values (factorials, √π, ζ(3), π²/6,
        lgamma(10⁶)), poles and edges, derivatives through `diff`, and properties
        (recurrences for Γ, ψ, ψ⁽ⁿ⁾ down to x = −10 000; lgamma = ln|Γ|; each is the
        derivative of the last), 20 000 cases each. Finite-difference derivative cases,
        a mesh test (y = gamma(x) breaks at every pole), stress cases.
- [x] **6b. `x!`** as a postfix operator meaning `gamma(x + 1)`.
      - **A `Func::Factorial` variant**, not rewritten to `gamma(x + 1)` while parsing, so
        `show` prints what was typed (`show diff(x!, x)` → `x!*digamma(x + 1)`) and the
        compiler and `diff` treat it like any function. `factorial(x)` reads the same.
      - **Binds tighter than anything:** `2^3!` is 2^(3!), `-3!` is −(3!), `2x!` is 2·x!,
        `3!x` is 3!·x (a `!` can end an implicit product). The printer adds parentheses
        around anything but a single term: `(x + 1)!`, `(-3)!`.
      - **`x!!` is refused** (it usually means the double factorial); `(x!)!` works and
        prints that way. Each `!` counts toward `MAX_DEPTH`.
      - **Whole numbers are exact:** Γ(n) for whole n from 1 to 171 is the product
        (n − 1)! instead of Lanczos, so `5!` is 120, not 120.00000000000018.
      - Tests in `mathcore/tests/special.rs` (precedence, printing as typed, `!!`, the
        derivative, nesting and the depth limit); the printing round-trip property now
        builds factorials too (20 000 cases); finite-difference and stress cases.
- [x] **6c. `erf`, `erfc`** (erf′ = 2/√π·e^(−x²)). **`beta(a, b)`** as a `Func2`.
      Built 2026-11-24. As built:
      - **erf and erfc** are `Func` variants (total, so `erf(x) − erf(x)` cancels with no
        guard). Below |x| = 1.5 a series of positive terms, 2/√π e^(−x²) Σ 2ⁿx²ⁿ⁺¹/(2n+1)!!
        (≤ 25 terms); above, erfc's continued fraction by Lentz's method (≤ 91 terms at
        1.5, 7 at x = 20), and the other one is 1 minus it. So erfc keeps its relative
        accuracy into the tail (erfc(10) ≈ 2.09e-45), not 1 − erf, which is 0 past x ≈ 6.
        e^(−x²) is taken in two parts (x = h + r, h on a 1/16 grid so h² is exact), else
        x²'s rounding costs 1e-13 at x = 26. Accuracy about 1e-16; past x = 27, erfc is 0
        (below the smallest f64). No loop runs past 120 steps. Help line added.
      - **beta is a `Func2`** with the **Γ extension** (the user's pick, 2026-11-24):
        Γ(a)Γ(b)/Γ(a + b) everywhere. A pole of Γ(a) or Γ(b) is NaN, even where a limit
        along one axis exists (B(−2, 1) → −½: not continuous in two variables); where only
        a + b is a pole, B is 0. **Found:** lgamma(a) + lgamma(b) − lgamma(a + b) cancels
        badly when one argument is big (B(1, 10⁴) lost 1e-11, B(10⁶, 1) 3e-12). So for
        arguments past 60, the three Lanczos forms are combined first, so their big parts
        cancel exactly (`beta_lanczos`, with ln(1 − u/t) as `ln_1p` or as a quotient,
        whichever doesn't cancel); a small or negative argument down to −60 is stepped up
        to ½ by B(a, b) = B(a + 1, b)(a + b)/a. Only far out on the negative side does it
        use lgamma's logarithms. About 1e-13 relative up to a few thousand. The Lanczos
        sum is one helper now (`lanczos_sum`), shared by gamma, lgamma and beta.
      - **diff of beta works in both arguments**: ∂B/∂a = B·(ψ(a) − ψ(a + b)), and ψ goes
        on to polygamma, so it differentiates to any order. Only an argument that depends
        on the variable gets a term (a term times 0 left a needless `{digamma(x) defined}`).
      - **Found: the 1 MB stack margin of `derivative` is thin.** A new arm ending in
        `diff_beta(…)?` overflowed `repeated_derivatives_stop_before_they_explode` in a
        debug build: each `?` in that match adds a `Result` slot to every level of the
        recursion. The arm is `return diff_beta(…)` instead (no new slot), with a comment.
        The next arm added to `derivative` may hit the same wall.
      - Cost: erf is 3.5–6× sin per evaluation and beta 2.5× (gamma 1.7×); like gamma,
        they count as ordinary nodes (polygamma's 42× is what got a special cost).
      - Tests in `mathcore/tests/special.rs` (+9): known values (erf, erfc out to x = 20,
        beta including negative and big arguments), edges and poles, printing, the
        derivatives as printed and by value; properties (20 000 cases each): erf odd and
        erfc its complement, erf equals the integral of the Gaussian (by `integrate`),
        erfc's tail against its asymptotic series (independent of the fraction), erf′ by
        differences across the switch at 1.5, beta symmetric and B(a, b) = B(a + 1, b) +
        B(a, b + 1) on (−20, 300), and beta equals its integral for a, b in [3, 8] (below
        3 the 64-point rule's own error is ~1e-8). Finite-difference cases (7), render
        stress cases (6).
- [x] **6d. `besselJ(n, x)`** (vibrating drums in the ODE course). Built 2026-11-24. As
      built:
      - **The user's picks:** whole orders only (n = …, −1, 0, 1, …, |n| ≤ 1000 =
        `MAX_BESSEL_ORDER`; a fractional n is NaN), and the Desmos spelling `besselJ`
        (planned as `besselj`): the first name with a capital letter, room for besselY,
        besselI, besselK in the same style. Names match case-sensitively already.
      - **A `Func2`**, like polygamma: defined for every x, J₋ₙ = (−1)ⁿJₙ and
        Jₙ(−x) = (−1)ⁿJₙ(x). Up to x = 25, Miller's backward recurrence from k ≈
        max(n, x) + √(160·max) down to 0, scaled by J₀ + 2(J₂ + J₄ + …) = 1 and rescaled
        as it grows. Past 25, J₀ and J₁ from Hankel's asymptotic series (sin x and cos x
        rather than cos(x − π/4), which would round), then the forward recurrence while
        n < x, and the backward one scaled to J₀ or J₁ (whichever is away from a zero)
        when n ≥ x. About 1e-16 absolute against published values out to J₀(1000), so
        relative everywhere but beside a zero. No loop past ~1 400 steps.
      - **diff:** Jₙ′ = (Jₙ₋₁ − Jₙ₊₁)/2 with n ± 1 worked out for a number (so
        `besselJ(3, x)`, not `besselJ(2 + 1, x)`), and J₀′ = −J₁ printed as the textbook
        has it. An order that depends on the variable is refused, with polygamma's message
        (one `cant_differentiate` for both). Like `diff_beta`, its own function, reached by
        `return` (6c's stack finding).
      - **Cost:** order 1000 is 53× sin in a debug build, order 3 is 2–3×; it counts as
        60 nodes (`BESSEL_COST`, measured like polygamma's 300).
      - Tests in `mathcore/tests/special.rs` (+6): known values, the first zeros of J₀ and
        J₁, symmetries and edges (order range, NaN, ∞, underflow to 0), printing,
        derivatives as printed and by value, cost; properties (200 000 cases each): the
        three-term recurrence (across both switches, x = 25 and n = x), the even orders
        summing to 1 past x = 25 (where nothing uses it), Bessel's integral by
        `integrate`, and Bessel's equation through `diff` twice. Each property was checked
        by planting a bug (a Hankel sign, a short recurrence start, a recurrence index):
        each bug was caught by at least two. Finite-difference cases (4), render stress
        cases (5).
- [x] **6e. The rest of the trig family** (added 2026-11-21): `asec acsc acot`,
      `sech csch coth`, `asech acsch acoth`. `acot` uses the (0, π) convention (Stewart's):
      continuous, `acot(0) = π/2`, rather than `atan(1/x)`, which jumps at 0. Derivatives use
      |u| where the sign matters (asec, acsc, acsch). Tests: `mathcore/tests/trig.rs`
      (known values, domains and poles, longest-name matching, properties: each inverse
      undoes its function, tanh² + sech² = 1, coth² − csch² = 1), and a finite-difference
      case for every derivative on both sides of 0.
