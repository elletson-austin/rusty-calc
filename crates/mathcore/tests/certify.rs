//! V1: the roots in a range, proven (docs/design/confidence.md §5, "V1 as built").

use mathcore::{
    Coverage, CriticalSurface, Definitions, Equilibria, Interval, Rational, compile, diff, narrowed, parse,
    parse_equation_with, roots_in, solve_with, system_of, zeros_in,
};

fn range(lo: &str, hi: &str) -> Interval {
    let end = |text: &str| {
        let (sign, digits) = text.strip_prefix('-').map_or((1, text), |rest| (-1, rest));
        let q = Rational::from_decimal(digits).unwrap();
        if sign < 0 { -q } else { q }
    };
    Interval::new(end(lo), end(hi)).unwrap()
}

/// How many roots are proven in the range, or why it isn't proven.
fn count(f: &str, lo: &str, hi: &str) -> Result<usize, String> {
    let r = range(lo, hi);
    roots_in(&parse(f).unwrap(), "x", &r, &r).map(|boxes| boxes.len()).map_err(|why| why.to_string())
}

fn shown(text: &str) -> String {
    solve_with(text, &Definitions::default()).unwrap().to_string()
}

#[test]
fn every_box_decided_is_all_of_them() {
    assert_eq!(count("cos(x) - x", "-5", "5"), Ok(1));
    assert_eq!(count("sin(x) - x/3", "-10", "10"), Ok(3));
    assert_eq!(count("e^x - 3*x", "-10", "10"), Ok(2));
    assert_eq!(count("e^x - x", "-10", "10"), Ok(0));
    assert_eq!(count("2^x - x^2", "-5", "5"), Ok(3));
    assert_eq!(count("abs(x) - cos(x)", "-3", "3"), Ok(2));
    assert_eq!(count("x^9 - 9*x^7 + 3*x^2 - 1", "-10", "10"), Ok(3));
}

#[test]
fn boxes_hold_their_roots_and_narrow_onto_them() {
    let f = parse("x^2 - 2").unwrap();
    let r = range("0", "5");
    let boxes = roots_in(&f, "x", &r, &r).unwrap();
    let [only] = &boxes[..] else { panic!("{boxes:?}") };
    let narrow = narrowed(&f, "x", only);
    assert!((narrow.lo().to_f64() - 2f64.sqrt()).abs() < 1e-12, "{narrow:?}");
    assert!((narrow.hi().to_f64() - 2f64.sqrt()).abs() < 1e-12, "{narrow:?}");
}

#[test]
fn a_root_at_an_end_or_on_a_cut() {
    assert_eq!(count("x*(x - 1)", "0", "1"), Ok(2));
    assert_eq!(count("sin(x)", "0", "3"), Ok(1));
    // a root where the domain ends: sqrt has no derivative at 0, and Rolle does it
    assert_eq!(count("sqrt(x) - x", "0", "5"), Ok(2));
    assert_eq!(count("sqrt(x) - 1", "0", "5"), Ok(1));
    // 63/128 of [0, 128], where the first cut is made
    assert_eq!(count("sin(x - 63)", "0", "128"), Ok(41));
    // outside the range, clear of it, and too near to tell
    assert_eq!(count("x - 1.1", "0", "1"), Ok(0));
    assert_eq!(count("x - 1 - 1/2^50", "0", "1"), Err(near_end()));
    // 2^-50 inside the end is inside
    assert_eq!(count("x - 1 + 1/2^50", "0", "1"), Ok(1));
}

fn near_end() -> String {
    "a root is too near an end of the range to prove which side it is on".to_string()
}

#[test]
fn a_root_of_even_or_higher_order_is_not_claimed_unless_square_free_finds_it() {
    // a polynomial is replaced by its square-free part
    assert_eq!(count("(x - 1)^2*(x + 2)^3", "-5", "5"), Ok(2));
    assert_eq!(count("(x^5 - x - 1)^2", "-5", "5"), Ok(1));
    for f in ["e^x - 1 - x", "1 - cos(x)", "tan(x) - x", "(sin(x) - 1/2)^2"] {
        let why = count(f, "-2", "2").unwrap_err();
        assert!(why.contains("flat"), "{f}: {why}");
    }
}

#[test]
fn an_interval_of_roots_is_never_all() {
    for f in ["abs(x) - x", "sin(x)^2 + cos(x)^2 - 1", "x - x"] {
        assert!(count(f, "-5", "5").is_err(), "{f}");
    }
}

#[test]
fn a_root_must_be_where_the_function_is() {
    // no root at a pole, a hole or outside the domain
    assert_eq!(count("1/x", "-1", "1"), Ok(0));
    assert_eq!(count("tan(x)", "1", "2"), Ok(0));
    assert_eq!(count("ln(-1 - x^2)", "-5", "5"), Ok(0));
    assert_eq!(count("(x^2 - 1)/(x + 3)", "-5", "5"), Ok(2));
    // the numerator is 0 where the denominator is: not told apart from a root
    for f in ["(x^2 - 1)/(x - 1)", "1/tan(x)", "x/x - 1 + x^2/x"] {
        assert!(count(f, "-2", "2").is_err(), "{f}");
    }
}

#[test]
fn what_cannot_be_enclosed_is_said() {
    for f in ["floor(x) - 2", "gamma(x) - 2", "erf(x) - 1/2", "polygamma(1, x) - 1"] {
        assert!(count(f, "-5", "5").is_err(), "{f}");
    }
}

#[test]
fn what_is_shown_says_all_only_when_proven() {
    assert_eq!(
        shown("solve(1/x = sin(x), x, -5, 5)"),
        "all the roots in -5 ≤ x ≤ 5, approximate: x ≈ -2.772604708 or x ≈ -1.114157141 or x ≈ \
         1.114157141 or x ≈ 2.772604708"
    );
    assert_eq!(shown("solve(ln(-1 - x^2) = x, x, -5, 5)"), "no roots in -5 ≤ x ≤ 5");
    assert!(shown("solve(tan(x) = x, x, -6, 6)").starts_with("roots found in"));
    assert!(shown("solve(ln(x) = cos(x), x, 0.1, 10)").starts_with("all the roots in"));
    // the range's end is the nearest float to pi, not pi
    assert!(!shown("solve(sin(x) = x - pi, x, 0, pi)").starts_with("all"));
}

#[test]
fn a_root_the_search_missed_is_added() {
    // two roots 2^-40 apart: one float root, two proven boxes
    let text = shown("solve((cos(x) - x)*(cos(x) - x - 1/2^40) = 0, x, -5, 5)");
    assert!(text.starts_with("all the roots in") && text.matches("x ≈").count() == 2, "{text}");
}

/// "all the roots", and how many.
fn all_of(text: &str) -> usize {
    let said = shown(text);
    assert!(said.starts_with("all the roots in"), "{text}: {said}");
    said.matches("x ≈").count()
}

#[test]
fn a_domain_may_end_inside_the_range() {
    assert_eq!(
        shown("solve(sqrt(x) = cos(x), x, -10, 10)"),
        "all the roots in -10 ≤ x ≤ 10, approximate: x ≈ 0.6417143709"
    );
    assert_eq!(
        shown("solve(ln(x) = cos(x), x, -10, 10)"),
        "all the roots in -10 ≤ x ≤ 10, approximate: x ≈ 1.302964001"
    );
    assert_eq!(all_of("solve(ln(x) = x - 2, x, -5, 5)"), 2);
    assert_eq!(all_of("solve(x^x = 2, x, -5, 5)"), 1);
    // the derivative is infinite at both edges
    assert_eq!(all_of("solve(sqrt(4 - x^2) = e^x/2, x, -10, 10)"), 2);
    assert_eq!(all_of("solve(x^(3/2) = cos(x), x, -10, 10)"), 1);
    assert_eq!(all_of("solve(x*ln(x) = 1, x, -5, 5)"), 1);
    assert_eq!(all_of("solve(asin(x) = 1 - x, x, -5, 5)"), 1);
    assert_eq!(all_of("solve(acos(x) = x, x, -5, 5)"), 1);
    assert_eq!(all_of("solve(sqrt(x - 1)*ln(5 - x) = cos(x), x, -10, 10)"), 2);
    // ln x + 1/x beside 0: the quotient x*ln x + 1 over x, bounded term by term
    assert_eq!(all_of("solve(ln(x) + 1/x = 3, x, -10, 10)"), 1);
    // the range starts at the edge
    assert_eq!(all_of("solve(sqrt(x) = cos(x), x, 0, 10)"), 1);
    // a root of the factor outside the domain isn't one
    assert_eq!(count("(x + 3)*(x - 2)*(sqrt(x) + 1)", "-5", "5"), Ok(1));
    assert_eq!(count("(x + 3)*(x - 2)/sqrt(x)", "-5", "5"), Ok(1));
    assert_eq!(count("sqrt(x - 1) + 1", "-5", "5"), Ok(0));
}

#[test]
fn a_root_at_the_edge_of_a_domain_is_never_claimed_complete() {
    // flat at the edge: neither a sign nor a slope says anything beside it
    for f in ["x^(3/2) - x*sin(x)", "(x - 2)*sqrt(x - 2)", "sqrt(x) - sqrt(x)*cos(x)"] {
        let why = count(f, "-5", "5").unwrap_err();
        assert!(why.contains("edge"), "{f}: {why}");
    }
    // x^x has a value at some points of the negative half only
    assert!(shown("solve(x^x = 1/4, x, -5, 5)").starts_with("roots found in"));
}

#[test]
fn cube_roots_and_steps() {
    assert_eq!(all_of("solve(cbrt(x) = cos(x), x, -10, 10)"), 1);
    assert_eq!(all_of("solve(floor(x) = 10*x + 1/3, x, -5, 5)"), 1);
    assert_eq!(all_of("solve(ceil(x) = 10*x - 1/3, x, -5, 5)"), 1);
    // a root where cbrt or abs has a corner: f goes one way through it
    assert_eq!(all_of("solve(x*ln(x) = cbrt(2*x - 2), x, 0, 5)"), 2);
    assert_eq!(all_of("solve(abs(x - 1) + 3*x = 3*cos(x - 1), x, -5, 5)"), 3);
    assert_eq!(all_of("solve(sign(x) = 3*x - 5 + cos(x)/9, x, -5, 5)"), 1);
    // a jump from one side of 0 to the other is not a root, and not claimed either way
    assert!(count("floor(x) - x + 1/2", "-2", "2").is_err());
    assert!(count("sign(x)", "-2", "2").is_err());
}

/// A root at a whole number that no box decides ends the search at once, and says so.
#[test]
fn a_flat_root_at_a_whole_number_is_not_claimed() {
    // ln x + 1/x has its least value, 1, at 1
    assert!(count("ln(x) + 1/x - 1", "-5", "5").is_err());
    assert!(count("abs(x - 1) + 3*x*abs(x - 1) + x - 1", "-5", "5").is_err());
}

// V2: the zeros of two equations in two unknowns (docs/design/confidence.md, "V2 as built").

/// The critical points of z = `surface` over `x` × `y`: how many, and whether that is all.
fn critical_over(surface: &str, x: (f64, f64), y: (f64, f64)) -> (usize, Result<(), String>) {
    let surface = parse_equation_with(&format!("z = {surface}"), &Definitions::default()).unwrap();
    let found = CriticalSurface::new(&surface).unwrap().find(x, y).unwrap();
    (found.points.len(), said(&found.coverage))
}

fn equilibria_of(system: &str) -> (usize, Result<(), String>) {
    let system = system_of(system, &Definitions::default()).unwrap();
    let found = Equilibria::new(&system).unwrap().find(&[(-10.0, 10.0), (-10.0, 10.0)]).unwrap();
    (found.points.len(), said(&found.coverage))
}

fn said(coverage: &Coverage) -> Result<(), String> {
    match coverage {
        Coverage::All => Ok(()),
        Coverage::Some(why) => Err(why.cause.to_string()),
    }
}

const VIEW: (f64, f64) = (-10.0, 10.0);

#[test]
fn critical_points_in_the_view_are_all_of_them() {
    for (surface, count) in [
        // cos x·cos y = −1/3 and sin x·sin y = 0
        ("sin(x)*cos(y) + x/3", 84),
        ("e^x*sin(y) + x^2 + y^2", 5),
        ("x*y*e^(-x^2 - y^2)", 5),
        ("x^3 - 3*x*y + y^3", 2),
        ("x^2 + y^2", 1),
        ("cos(x) + cos(y) + x*y/20", 49),
        ("atan(x*y) + x^2/10 - y^2/7", 1),
        // a domain that ends inside the view, or is the view's inside
        ("x*ln(x) + y^2", 1),
        ("sqrt(x) + y^2 - x", 1),
        ("x^(3/2) - x + y^2", 1),
        ("sqrt(4 - x^2 - y^2)", 1),
    ] {
        assert_eq!(critical_over(surface, VIEW, VIEW), (count, Ok(())), "{surface}");
    }
    assert_eq!(critical_over("x^2 + y^2", (1.0, 2.0), VIEW), (0, Ok(())));
}

#[test]
fn equilibria_in_the_view_are_all_of_them() {
    for (system, count) in [
        ("x' = y, y' = -sin(x) - 0.2*y", 7),
        ("x' = y, y' = x - x^3 - y/2 + 1/10", 3),
        ("x' = y - cos(x), y' = x - cos(y)", 1),
        ("x' = e^x - y, y' = x^2 + y^2 - 4", 2),
        ("x' = x - x*y, y' = x*y - y", 2),
        ("x' = 0*x, y' = 1", 0),
    ] {
        assert_eq!(equilibria_of(system), (count, Ok(())), "{system}");
    }
}

#[test]
fn what_can_t_be_proven_is_never_all() {
    let said = |surface: &str, x, y| critical_over(surface, x, y).1.unwrap_err();
    // a curve of critical points
    assert!(said("(x - y)^2", VIEW, VIEW).starts_with("the critical points form a curve"));
    // a degenerate point
    assert!(said("x^4 + y^4", VIEW, VIEW).starts_with("a root where the function is flat"));
    // on the view's edge
    assert!(said("x^2 + y^2", (0.0, 1.0), VIEW).starts_with("a root is too near an end"));
    assert!(said("x*y", (-1.0, 0.0), (0.0, 1.0)).starts_with("a root is too near an end"));
    // a domain's edge that isn't shown free of zeros
    assert!(said("ln(x^2 + y^2) - x", VIEW, VIEW).contains("may have no value"));
    // more boxes than the cap
    assert!(said("sin(x*y) + x/5", VIEW, VIEW).starts_with("too many boxes"));
    // a function with no bounds here
    assert!(said("erf(x) - x/2 + y^2", VIEW, VIEW).contains("no interval bounds"));
}

/// A fine grid of Newton runs, the proof's check from outside: it finds nothing the proof
/// doesn't list, and everything listed is a zero.
#[test]
fn the_proof_agrees_with_a_fine_grid() {
    for surface in
        ["sin(x)*cos(y) + x/3", "e^x*sin(y) + x^2 + y^2", "cos(x) + cos(y) + x*y/20", "x^3 - 3*x*y + y^3"]
    {
        let z = parse(surface).unwrap();
        let partial = [diff(&z, "x").unwrap(), diff(&z, "y").unwrap()];
        let f = partial.each_ref().map(|e| compile(e, &["x", "y"]).unwrap());
        let second = partial
            .each_ref()
            .map(|e| ["x", "y"].map(|v| compile(&diff(e, v).unwrap(), &["x", "y"]).unwrap()));
        let equation = parse_equation_with(&format!("z = {surface}"), &Definitions::default()).unwrap();
        let found = CriticalSurface::new(&equation).unwrap().find((-5.0, 5.0), (-5.0, 5.0)).unwrap();
        assert_eq!(found.coverage, Coverage::All, "{surface}");
        for point in &found.points {
            let residual = f[0].eval(&point.at).abs().max(f[1].eval(&point.at).abs());
            assert!(residual < 1e-6, "{surface}: {:?} leaves {residual}", point.at);
        }
        for i in 0..60 {
            for j in 0..60 {
                let mut p = [-5.0 + (f64::from(i) + 0.5) / 6.0, -5.0 + (f64::from(j) + 0.5) / 6.0];
                for _ in 0..30 {
                    let g = [f[0].eval(&p), f[1].eval(&p)];
                    let [[a, b], [c, d]] = second.each_ref().map(|row| row.each_ref().map(|e| e.eval(&p)));
                    let det = a * d - b * c;
                    p = [p[0] - (g[0] * d - g[1] * b) / det, p[1] - (g[1] * a - g[0] * c) / det];
                }
                let settled = f[0].eval(&p).abs().max(f[1].eval(&p).abs()) < 1e-9;
                if settled && p.iter().all(|v| v.abs() < 4.999) {
                    let listed = found
                        .points
                        .iter()
                        .any(|q| (q.at[0] - p[0]).abs().max((q.at[1] - p[1]).abs()) < 1e-6);
                    assert!(listed, "{surface}: {p:?} is a zero that isn't listed");
                }
            }
        }
    }
}

/// A box the operator shrinks to no width at all (a zero it finds exactly) is still left
/// behind: once, this ran to the cap.
#[test]
fn a_zero_found_exactly_inside_a_box_is_left_behind() {
    let side = |n: i128| Interval::new(Rational::integer(-n), Rational::integer(n)).unwrap();
    let range = [side(6), side(7)];
    let (f, g) = (parse("x*sin(x - 4/7)").unwrap(), parse("y - 1").unwrap());
    let boxes = zeros_in([&f, &g], ["x", "y"], None, &range, &range, &[]).unwrap();
    assert_eq!(boxes.len(), 5);
}

/// f is 0 exactly at the edge and its slope has one sign beside it, so by Rolle that's the
/// only root there; or, at 0, the terms with ln x are bounded and f isn't 0 beside it.
#[test]
fn a_root_on_the_edge_of_a_domain_or_beside_a_limit_is_proven() {
    for (f, roots) in [
        ("sqrt(x) - x*cos(x)", 1),
        ("sqrt(x)*(x - 2)", 2),
        ("sqrt(x) - sin(x)", 1),
        ("asin(x) - pi/2", 1),
        ("asin(x) - pi*x/2", 3),
        ("acos(x)", 1),
        ("acos(x) - (x - 1)*e^x", 1),
        ("sqrt(1 - x^2) - x + 1", 1),
        ("sqrt(4 - x^2) - (x - 2)*cos(x)", 2),
        ("sqrt(x - 1) - (x - 1)*cos(x)", 1),
        ("sqrt(x) + sqrt(5 - x) - sqrt(5) - x*cos(x)", 2),
        ("x*ln(x) + 1/5", 2),
        ("x^2*ln(x) + 1/10", 2),
        ("sqrt(x)*ln(x) + 1/2", 2),
        ("x*ln(x)^2 - 1/10", 3),
        ("3*x*ln(x) + x^2 + 1/4 - cos(x)/10", 2),
    ] {
        assert_eq!(count(f, "-5", "5"), Ok(roots), "{f}");
    }
    // the edge is the range's end
    assert_eq!(all_of("solve(sqrt(x) = x*cos(x), x, -5, 0)"), 1);
    assert_eq!(all_of("solve(x*ln(x) = -1/5, x, 0, 5)"), 2);
}

// Known signs clip (docs/design/confidence.md): the domain's u > 0 cuts u's ranges to it.

#[test]
fn a_partial_read_on_both_sides_of_its_edge_is_cut_to_the_domain() {
    // 1/x is the partial of ln x, and the domain says x > 0: one point, proven
    for (surface, count) in [
        ("ln(x) - x^2/2 + y^2", 1),
        ("ln(-x) - x^2/2 + y^2", 1),
        ("ln(x - 1) - x^2/2 + y^2", 1),
        ("ln(2 - y) - y^2/2 + x^2", 1),
        ("ln(x) + ln(y) - x - y", 1),
        ("sqrt(x) - x/2 + y^2", 1),
        ("ln(x) - x/2 + ln(3 - x) + y^2", 1),
        // a restriction is part of the domain, strict or not, either way round
        ("(x - 1)^2 + y^2 {x ≥ 0}", 1),
        ("(x + 1)^2 + y^2 {x > 0}", 0),
        // no point of the domain at all
        ("ln(-x^2 - 1) + x^2 + y^2", 0),
    ] {
        assert_eq!(critical_over(surface, VIEW, VIEW), (count, Ok(())), "{surface}");
    }
}

#[test]
fn cutting_to_the_domain_claims_nothing_it_can_t() {
    // right, or can't tell
    for (surface, points) in [("sqrt(x)*y - x", 0), ("x*ln(x) + y^2", 1)] {
        let (count, said) = critical_over(surface, VIEW, VIEW);
        assert_eq!(count, points, "{surface}");
        assert!(said.is_ok() || said.unwrap_err().contains("may have no value"), "{surface}");
    }
    let said = |surface: &str, x, y| critical_over(surface, x, y).1.unwrap_err();
    // x^2 + y^2 != 0 gives no sign
    assert!(said("ln(x^2 + y^2) - x", VIEW, VIEW).contains("may have no value"));
    // a zero on the domain's own edge is neither claimed nor cut away
    assert!(said("x^2 + y^2 {x ≥ 0}", VIEW, VIEW).contains("may have no value"));
    assert!(said("x^2 + y^2 {x > 0}", VIEW, VIEW).contains("may have no value"));
    // x*y > 0 gives no sign to x or y alone
    assert!(said("ln(x*y) - x - y", VIEW, VIEW).contains("may have no value"));
    // on the view's edge, and degenerate, inside a domain that is cut
    assert!(said("ln(x) - x + y^2", (1.0, 2.0), VIEW).starts_with("a root is too near an end"));
    assert!(said("ln(x) - x + y^4", VIEW, VIEW).starts_with("a root where the function is flat"));
}
