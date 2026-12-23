# One answer type: `Verdict<T>` (O9a, with O9f A and O9b)

Status: designed 2026-12-22; building · Front: O · Touches: mathcore (lang/verdict.rs, cas/risch/, cas/integrate.rs, cas/solve*.rs, cas/system.rs, cas/stationary.rs, the top's solve.rs, hessdet.rs, critical*.rs, constrained*.rs, equilibria.rs, exact_points.rs, work_out.rs), document (the rows that show answers), app (solved_math.rs), render (the exact points it draws)
Dates: accepted 2026-12-06 (O9a), 2026-12-10 (O9f A), 2026-12-22 (O9b: a report); designed 2026-12-22
Checked by: `mathcore/tests/verdict.rs`; the regression tests (printed answers unchanged); `mathcore/tests/completeness.rs` (O9b's report)

The spec is the user's rule in CLAUDE.md, "Every answer is one of three kinds", and
`cas/decisions.md`, decision 4. Today each feature says it its own way: Risch's `Decided`
and `Undecided`, a system's `NoSolution`, the top `solve`'s `Answer` and `NumericRoots`,
an error that `gave_up` recognises by its words, `if let Ok(exact)` for "no exact method
answered", hessdet's and the constrained test's `Fails`. O9a gives them one type.

## The type

In `lang/verdict.rs`: below `cas/` (which produces most answers) and above `exact/`; it
uses only `lang/error.rs`. Plain owned data; the one generic is `Verdict<T>` itself.

```rust
pub enum Verdict<T> {
    Found(Found<T>),     // (1) the answer
    None(Proof),         // (2) none, proven
    CantTell(CantTell),  // (3) can't tell, and why
}

pub struct Found<T> {
    pub value: T,
    pub exactness: Exactness,   // Exact | Approximate
    pub coverage: Coverage,     // All | Some(CantTell): only those found, and why not all
}

pub enum Proof {
    Risch,                 // the Risch algorithm: no elementary antiderivative (I3)
    Contradiction,         // the equations reduce to 0 = c ≠ 0, or the domain fails at the solution
    NotReal,               // every solution would be non-real (sin(x) = 2), and the unknown is real
    Exhausted(Methods),    // an exact method that gives every solution gave none in the domain
}
pub struct Methods { pub isolation: bool, pub resultants: bool }  // cas/stationary.rs's two

pub struct CantTell { pub reason: Reason, pub detail: String }
pub enum Reason { Undecidable(Theorem), Unknown(OpenProblem), TooCostly, OutsideScope }
pub enum Theorem { Richardson, Matiyasevich }     // each cites its paper
pub enum OpenProblem { Schanuel }
```

- `Coverage::Some` carries a `CantTell`: an answer that lists only some says why the rest
  isn't known (a numeric search sees only what it samples; a factor of degree 5 left
  unsolved). "All" is the claim that needs proof.
- `CantTell::detail` is the words that say why, as the user reads them: today's message
  (`Undecided`'s clause, solve's "can't solve … exactly yet"). The reason is what O9b counts.
- `Undecidable` and `Unknown` name their source (decision 4); nothing claims them yet:
  every can't-tell today is too costly or outside the scope, honestly. They are in the type
  so the first honest claim has its place.
- `Display for Verdict<T: Display>`: the value, the proof's words (`no solutions`,
  `no real solutions`, `no elementary antiderivative`), or the detail.
- Constructors: `Verdict::exact(v)`, `Verdict::approximate(v, coverage)`,
  `CantTell::outside_scope(detail)`, `CantTell::too_costly(detail)`; `found()` gives the
  value of a `Found`.

**Inside mathcore, a method that stops** returns `Result<T, Stop>`, `Stop` being
`Error(MathError)` (bad input: still an error) or `CantTell(CantTell)`; `?` turns a
`MathError` into a `Stop`. The function that answers turns that into
`Result<Verdict<T>>` (`Stop::into_verdict`). So "bad input" and "can't tell" stop being one
type told apart by its words (`gave_up` goes). Risch keeps `Undecided` as its own `Stop`:
ten files use it with `?`, and it names the reason precisely; it becomes a `CantTell` where
Risch answers (`decide`), its `Display` the detail, `TooBig` too costly, the rest outside
the scope.

## Each shape

| Today | After |
|---|---|
| `risch::Decided { Found, None, Undecided }` | `Verdict<Expr>`: exact found; `None(Proof::Risch)`; can't tell from `Undecided` |
| `risch::convert::Undecided` | Risch's internal stop, as above; `Undecided::reason()` gives the `Reason` |
| `antiderivative → Result<Integrated>`, "no antiderivative found" an error | `Result<Verdict<Integrated>>`; the messages are made in one place (`integral_message`) for `work_out` and `steps` |
| `definite → Option<Expr>` | `Verdict<Expr>`: exact found, or can't tell why (O9f A) |
| `cas::solve::Solutions` + errors that `gave_up` matched | `solve_equation → Result<Verdict<Solutions>>`: nothing listed and no cases is `None` (`NotReal` when `not_real`, else `Exhausted`); an unsolved factor or `unlisted_non_real` is `Coverage::Some`; "can't solve exactly yet" and approximate numbers are can't tell. A case's answer is a `Verdict<Solutions>` too: a case is a question of its own |
| `SystemSolutions::NoSolution` | `Verdict::None(Proof::Contradiction)`, also inside `Cases` (main and each case are `Verdict<SystemSolutions>`); the refusals (not linear, approximate, too big, a leftover it can't state) are can't tell |
| top `Answer { Equation, System, Numeric }` | `Verdict<Solved>`, `Solved { Equation(Solutions), System(SystemSolutions), Numeric(NumericRoots) }`: the found value's shape |
| `NumericRoots` | the value of an approximate `Found` with `Coverage::Some` (a search never proves all); none found is can't tell ("no roots found in …, approximate", decision 4) |
| hessdet's `Verdict { Saddle, Min, Max, Fails }` | `Verdict<Extremum>`, `Extremum { Min, Max, Saddle }`; "test fails" is can't tell (outside the scope: no higher-order test). Exact where the signs were decided exactly, approximate where in floating point (`exact_points::sign` says which) |
| `ConstrainedVerdict { Max, Min, Neither, Fails }` | `Verdict<CurveExtremum>`, `CurveExtremum { Max, Min, Neither }`, the same way |
| `ExactCritical`, `ExactConstrained`, `ExactEquilibria` + `if let Ok` | `exact() → Result<Verdict<…>>`: found (points listed); `None(Proof::Exhausted(methods))` ("no critical points, exact (isolation)"); can't tell from `cas/stationary.rs`'s stops ("a curve of solutions", "too many points": too costly) |

`EquilibriumKind`'s `LinearCenter` and `Degenerate` already say "can't tell" with a reason
and aren't in O9a's list: left for a later step.

## O9f A: the held integral

`Expr::Integrate` keeps one meaning, "the user wrote an integral". Whether an exact value
was found is `definite`'s `Verdict<Expr>`, beside it: `work_out` puts the found value in
the user's integral's place, and otherwise keeps the user's integral, which is shown as
written and computed numerically when compiled (as today). The verdict's reason is there
for whatever shows it later; nothing prints it yet. An indefinite integral with no
antiderivative is not held: it is the verdict's message, as today.

## What the user sees

Nothing changes in this step. Where a can't-tell was an error, it is still shown as that
error with the same words (the top `solve_in` turns a can't-tell of the exact methods
that no numeric search follows into `Err` with the detail, in one place, so the command
bar and the solve rows behave as before); where it was an answer ("no roots found in …"),
it is still that answer. Showing every can't-tell as an answer rather than ⚠ is a
question for the user.

## The answer's words in one home (stage 3)

`cas/solve.rs` and the app's `solved_math.rs` both write the solve answer's words
("no real solutions; in ℂ: ", "not solved exactly: ", "free", the cases' "; for a = 0: ").
mathcore gives the answer as a list of pieces, `Vec<Piece>` (`Words(String)`,
`Equals(name, Expr)`, `Value(Expr)`, `Comma`, `Space`), from one function per shape;
`Display` joins them as text, and the app sets each piece as math. The words live only in
mathcore.

## O9b: completeness, reported

`mathcore/tests/completeness.rs`: for each area (solve, systems, integrate, definite,
critical, constrained), a fixed seeded set of the property tests' kinds of question, and a
printed table: found (exact / approximate × all / some), none, can't tell by reason. It
fails only on a panic or a malformed verdict (a `Found` with nothing in it and coverage
`All`, a `CantTell` with no detail). Not a ratchet (the user, 2026-12-22).
