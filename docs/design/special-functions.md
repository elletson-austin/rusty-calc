# Special functions

Status: 6a, 6b, 6e built; 6c–d open · Front: F · Touches: mathcore (special.rs, expr.rs, calculus.rs, compile.rs)
Dates: Step 6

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
- [ ] **6c. `erf`, `erfc`** (erf′ = 2/√π·e^(−x²)). **`beta(a, b)`** as a `Func2`.
- [ ] **6d. `besselj(n, x)`** (vibrating drums in the ODE course), if a course asks for it.
- [x] **6e. The rest of the trig family** (added 2026-11-21): `asec acsc acot`,
      `sech csch coth`, `asech acsch acoth`. `acot` uses the (0, π) convention (Stewart's):
      continuous, `acot(0) = π/2`, rather than `atan(1/x)`, which jumps at 0. Derivatives use
      |u| where the sign matters (asec, acsc, acsch). Tests: `mathcore/tests/trig.rs`
      (known values, domains and poles, longest-name matching, properties: each inverse
      undoes its function, tanh² + sech² = 1, coth² − csch² = 1), and a finite-difference
      case for every derivative on both sides of 0.
