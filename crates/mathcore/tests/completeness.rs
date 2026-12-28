//! O9b: how complete the exact methods are, reported (docs/design/verdict.md, "O9b"). For
//! each area a fixed set of the property tests' kinds of question, drawn from a seed, and a
//! table of how each was answered: found (exact or approximate, all of them or some), none,
//! or can't tell by its reason (decision 4). Not a ratchet (the user, 2026-12-22): it fails
//! only on a panic or a malformed verdict (a `Found` holding nothing with coverage `All`,
//! or a can't-tell with no words). See the table with
//! `cargo test -p mathcore --test completeness -- --nocapture`; organization.md,
//! "O9b as built", holds the first one.

use std::collections::BTreeMap;

use mathcore::{
    CantTell, Coverage, Definitions, Exactness, Expr, Found, Reason, Verdict, antiderivative_verdict,
    definite, parse, solve_equation, solve_system,
};

/// The columns, in order.
const COLUMNS: [&str; 10] = [
    "exact, all",
    "exact, some",
    "approx, all",
    "approx, some",
    "none",
    "undecidable",
    "unknown",
    "too costly",
    "outside scope",
    "error",
];

/// A fixed stream of small numbers (xorshift64): the seed is the only input.
struct Seeded(u64);

impl Seeded {
    /// A whole number in `lo..=hi`.
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let span = u64::try_from(hi - lo + 1).expect("lo ≤ hi");
        lo + i64::try_from(self.0 % span).expect("a small span")
    }

    /// One of `choices`.
    fn pick<'a>(&mut self, choices: &[&'a str]) -> &'a str {
        let last = i64::try_from(choices.len()).expect("a short list") - 1;
        choices[usize::try_from(self.int(0, last)).expect("in range")]
    }
}

/// One area's counts, by column.
#[derive(Default)]
struct Tally(BTreeMap<&'static str, usize>);

impl Tally {
    /// Counts `answer`; panics, naming the question, on a malformed verdict. `empty` says
    /// whether a found value holds nothing.
    fn count<T>(&mut self, question: &str, answer: &mathcore::Result<Verdict<T>>, empty: fn(&T) -> bool) {
        let column = match answer {
            Err(_) => "error",
            Ok(Verdict::Found(Found { value, exactness, coverage })) => {
                if let Coverage::Some(why) = coverage {
                    well_formed(question, why);
                }
                assert!(
                    !(empty(value) && *coverage == Coverage::All),
                    "{question}: found nothing, yet says it is all of them"
                );
                match (exactness, coverage) {
                    (Exactness::Exact, Coverage::All) => "exact, all",
                    (Exactness::Exact, Coverage::Some(_)) => "exact, some",
                    (Exactness::Approximate(_), Coverage::All) => "approx, all",
                    (Exactness::Approximate(_), Coverage::Some(_)) => "approx, some",
                }
            }
            Ok(Verdict::None(_)) => "none",
            Ok(Verdict::CantTell(why)) => {
                well_formed(question, why);
                match why.reason() {
                    Reason::Undecidable(_) => "undecidable",
                    Reason::Unknown(_) => "unknown",
                    Reason::TooCostly => "too costly",
                    Reason::OutsideScope => "outside scope",
                }
            }
        };
        *self.0.entry(column).or_default() += 1;
    }

    fn total(&self) -> usize {
        self.0.values().sum()
    }
}

/// A can't-tell says why.
fn well_formed(question: &str, why: &CantTell) {
    assert!(!why.to_string().trim().is_empty(), "{question}: can't tell, with no words");
}

/// The table: one row per area, a column per kind of answer.
fn table(areas: &[(&str, Tally)]) -> String {
    let mut text = format!("| {:<13} |", "area");
    for column in COLUMNS {
        text.push_str(&format!(" {column} |"));
    }
    text.push_str(" total |\n|---|");
    for _ in COLUMNS {
        text.push_str("---|");
    }
    text.push_str("---|\n");
    for (area, tally) in areas {
        text.push_str(&format!("| {area:<13} |"));
        for column in COLUMNS {
            let n = tally.0.get(column).copied().unwrap_or(0);
            text.push_str(&format!(" {:>width$} |", n, width = column.len()));
        }
        text.push_str(&format!(" {:>5} |\n", tally.total()));
    }
    text
}

fn p(text: &str) -> Expr {
    parse(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// Equations in x of the kinds `solve`'s properties ask: planted roots, a quadratic factor
/// that may be irreducible or non-real, trigonometric and exponential ones, quintics.
fn equations(seed: &mut Seeded, n: usize) -> Vec<(String, String)> {
    (0..n)
        .map(|_| {
            let (a, b, c) = (seed.int(-4, 4), seed.int(1, 5), seed.int(-3, 3));
            match seed.int(0, 5) {
                0 => (format!("(x - ({a}))*(x - ({c}))*(x^2 + ({b})*x + ({c}))"), "0".to_string()),
                1 => (format!("x^2 + ({a})*x + ({c})"), "0".to_string()),
                2 => (format!("{}({b}*x)", seed.pick(&["sin", "cos", "tan"])), format!("{a}/5")),
                3 => (format!("e^({b}*x)"), format!("{c} + {a}*x")),
                4 => (format!("x^5 + ({a})*x + ({c})"), "0".to_string()),
                _ => (format!("a*x^2 + ({b})*x"), format!("{c}")),
            }
        })
        .collect()
}

/// The equations' verdicts, exact methods only.
fn solve_area(seed: &mut Seeded) -> Tally {
    let mut tally = Tally::default();
    for (lhs, rhs) in equations(seed, 60) {
        let answer = solve_equation(&p(&lhs), &p(&rhs), "x");
        tally.count(&format!("{lhs} = {rhs}"), &answer, nothing_solved);
    }
    tally
}

/// A found equation that lists nothing.
fn nothing_solved(s: &mathcore::Solutions) -> bool {
    s.roots.is_empty()
        && s.families.is_empty()
        && s.non_real.is_empty()
        && s.intervals.is_empty()
        && s.everything.is_none()
        && s.unsolved.is_empty()
        && s.cases.is_empty()
}

/// The same equations through `solve(…, x, -5, 5)`: the exact methods, then a numeric
/// search where they can't tell.
fn solve_in_range_area(seed: &mut Seeded) -> Tally {
    let mut tally = Tally::default();
    for (lhs, rhs) in equations(seed, 30) {
        let text = format!("solve({lhs} = {rhs}, x, -5, 5)");
        let answer = mathcore::solve_with(&text, &Definitions::default());
        tally.count(&text, &answer, |solved| match solved {
            mathcore::Solved::Equation(s) => nothing_solved(s),
            mathcore::Solved::System(_) => false,
            mathcore::Solved::Numeric(roots) => roots.roots.is_empty(),
        });
    }
    tally
}

/// Systems: linear with whole coefficients, with a parameter, and nonlinear.
fn systems_area(seed: &mut Seeded) -> Tally {
    let mut tally = Tally::default();
    let names = ["x".to_string(), "y".to_string()];
    for _ in 0..40 {
        let k: Vec<i64> = (0..6).map(|_| seed.int(-3, 3)).collect();
        let (first, second) = match seed.int(0, 2) {
            0 => {
                (format!("{}*x + {}*y = {}", k[0], k[1], k[2]), format!("{}*x + {}*y = {}", k[3], k[4], k[5]))
            }
            1 => (format!("a*x + {}*y = {}", k[1], k[2]), format!("{}*x + {}*y = {}", k[3], k[4], k[5])),
            _ => (format!("x*y = {}", k[2]), format!("x + {}*y = {}", k[4], k[5])),
        };
        let side = |eq: &str| {
            let (l, r) = eq.split_once('=').expect("an equation");
            (p(l), p(r))
        };
        let answer = solve_system(&[side(&first), side(&second)], &names);
        tally.count(&format!("{first}, {second}"), &answer, |_| false);
    }
    tally
}

/// Integrands of the kinds the integration properties ask.
fn integrands(seed: &mut Seeded, n: usize) -> Vec<String> {
    (0..n)
        .map(|_| {
            let (a, b) = (seed.int(1, 4), seed.int(-3, 3));
            match seed.int(0, 9) {
                0 => format!("x^{a}*e^({b}*x)"),
                1 => format!("1/(x^2 + {a})"),
                2 => format!("e^(x^{})", a + 1),
                3 => format!("sin({a}*x)/x"),
                4 => format!("x^{a}*ln(x)"),
                5 => format!("sqrt(x^2 + {a})"),
                6 => format!("(x + {b})/(x^3 + {a}*x)"),
                7 => format!("sin(x)^{a}*cos(x)"),
                8 => format!("1/ln(x + {a})"),
                _ => format!("e^x/(x + {a})"),
            }
        })
        .collect()
}

fn integrate_area(seed: &mut Seeded) -> Tally {
    let mut tally = Tally::default();
    for f in integrands(seed, 40) {
        tally.count(&f, &antiderivative_verdict(&p(&f), "x"), |_| false);
    }
    tally
}

fn definite_area(seed: &mut Seeded) -> Tally {
    let mut tally = Tally::default();
    for f in integrands(seed, 40) {
        let (lo, hi) = (seed.int(0, 2), seed.int(3, 4));
        let answer = Ok(definite(&p(&f), "x", &Expr::int(lo), &Expr::int(hi)));
        tally.count(&format!("{f} on [{lo}, {hi}]"), &answer, |_| false);
    }
    tally
}

/// A polynomial in x and y with coefficients from the seed, up to `degree`.
fn surface(seed: &mut Seeded, degree: u32) -> String {
    let mut terms = Vec::new();
    for i in 0..=degree {
        for j in 0..=(degree - i) {
            let c = seed.int(-3, 3);
            if c != 0 {
                terms.push(format!("({c})*x^{i}*y^{j}"));
            }
        }
    }
    if terms.is_empty() { "x^2 + y^2".to_string() } else { terms.join(" + ") }
}

fn critical_area(seed: &mut Seeded) -> Tally {
    let mut tally = Tally::default();
    for k in 0..24 {
        let text = format!("z = {}", surface(seed, if k % 3 == 2 { 3 } else { 2 }));
        let parsed = mathcore::parse_equation(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
        let answer = mathcore::CriticalSurface::new(&parsed).and_then(|s| s.exact());
        tally.count(&text, &answer, |found| found.points.is_empty());
    }
    tally
}

fn constrained_area(seed: &mut Seeded) -> Tally {
    let mut tally = Tally::default();
    for _ in 0..16 {
        let text = format!("z = {}", surface(seed, 2));
        let constraint =
            format!("x^2 + {}*x*y + {}*y^2 = {}", seed.int(-1, 1), seed.int(1, 3), seed.int(1, 4));
        let parsed = mathcore::parse_equation(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
        let answer = mathcore::ConstrainedSurface::new(&parsed, &constraint, &Definitions::default())
            .and_then(|s| s.exact());
        tally.count(&format!("{text} on {constraint}"), &answer, |found| found.points.is_empty());
    }
    tally
}

fn equilibria_area(seed: &mut Seeded) -> Tally {
    let mut tally = Tally::default();
    for _ in 0..16 {
        let text = format!("x' = {}, y' = {}", surface(seed, 2), surface(seed, 2));
        let answer = mathcore::parse_ode_with(&text, &Definitions::default())
            .and_then(|system| mathcore::Equilibria::new(&system))
            .and_then(|e| e.exact());
        tally.count(&text, &answer, |found| found.points.is_empty());
    }
    tally
}

#[test]
fn completeness_report() {
    let mut seed = Seeded(0x09b0_2026_1222_0001);
    let areas = [
        ("solve", solve_area(&mut seed)),
        ("solve, range", solve_in_range_area(&mut seed)),
        ("systems", systems_area(&mut seed)),
        ("integrate", integrate_area(&mut seed)),
        ("definite", definite_area(&mut seed)),
        ("critical", critical_area(&mut seed)),
        ("constrained", constrained_area(&mut seed)),
        ("equilibria", equilibria_area(&mut seed)),
    ];
    report(&table(&areas));
}

/// The report is this test's output, so it prints (O9b; the bans are about the library).
#[allow(clippy::disallowed_macros)]
fn report(table: &str) {
    println!("O9b completeness, the exact methods' verdicts:\n{table}");
}
