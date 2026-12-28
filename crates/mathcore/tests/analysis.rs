//! Step 7a and 7d (docs/design/analysis.md): `sum` and `product` with a bound variable,
//! and piecewise functions in braces.

use mathcore::{compile, diff, parse};

/// The value of `text` at x (and y when given), NaN where it has none.
fn at(text: &str, x: f64) -> f64 {
    compile(&parse(text).unwrap(), &["x"]).unwrap().eval(&[x])
}

fn prints_back(text: &str) -> String {
    let e = parse(text).unwrap();
    let shown = e.to_string();
    assert_eq!(parse(&shown).unwrap(), e, "{text} printed as {shown}, which reads differently");
    shown
}

// ---- 7a: sum and product ----

#[test]
fn a_sum_adds_its_terms() {
    assert_eq!(at("sum(n^2, n, 1, 4)", 0.0), 30.0);
    assert_eq!(at("product(n, n, 1, 5)", 0.0), 120.0);
    assert_eq!(at("sum(x*n, n, 1, 3)", 2.0), 12.0);
}

#[test]
fn an_empty_sum_is_0_and_an_empty_product_is_1() {
    assert_eq!(at("sum(n, n, 5, 1)", 0.0), 0.0);
    assert_eq!(at("product(n, n, 5, 1)", 0.0), 1.0);
}

#[test]
fn bounds_are_floored_so_the_plot_is_a_staircase() {
    let steps = |x: f64| at("sum(1/n^2, n, 1, x)", x);
    assert_eq!(steps(0.9), 0.0);
    assert_eq!(steps(1.0), 1.0);
    assert_eq!(steps(1.99), 1.0);
    assert_eq!(steps(2.0), 1.25);
    assert!((steps(1000.0) - std::f64::consts::PI.powi(2) / 6.0).abs() < 1.1e-3);
}

#[test]
fn past_the_term_cap_the_value_is_undefined() {
    assert!(at("sum(1, n, 1, x)", 100_000.0) == 100_000.0);
    assert!(at("sum(1, n, 1, x)", 100_001.0).is_nan());
    assert!(at("sum(1, n, 1, x)", f64::NAN).is_nan());
    assert!(at("sum(1, n, 1, x)", f64::INFINITY).is_nan());
}

#[test]
fn constant_bounds_past_the_cap_are_refused_with_the_reason() {
    let error = compile(&parse("sum(n, n, 1, 200000)").unwrap(), &[]).unwrap_err();
    assert!(error.message.contains("100000"), "{}", error.message);
}

#[test]
fn nested_sums_cost_the_product_of_their_ranges() {
    // 100000 × 100000 terms is past what one point may cost
    let nested = parse("sum(sum(1, m, 1, x), n, 1, x)").unwrap();
    assert!(compile(&nested, &["x"]).is_err());
    let small = parse("sum(sum(m*n, m, 1, 3), n, 1, 3)").unwrap();
    assert_eq!(compile(&small, &[]).unwrap().eval(&[]), 36.0);
}

#[test]
fn the_variable_is_bound_in_the_body_only() {
    // n in the bounds is another n: the one the plot has
    let e = parse("sum(n, n, 1, n)").unwrap();
    assert_eq!(compile(&e, &["n"]).unwrap().eval(&[4.0]), 10.0);
    assert!(compile(&e, &[]).is_err());
}

#[test]
fn diff_goes_inside_a_sum() {
    let d = diff(&parse("sum(x^n, n, 1, 3)").unwrap(), "x").unwrap();
    let f = compile(&d, &["x"]).unwrap();
    // 1 + 2x + 3x²
    assert_eq!(f.eval(&[2.0]), 17.0);
    // wrt the bound variable it's a constant
    let d = diff(&parse("sum(n, n, 1, 3)").unwrap(), "n").unwrap();
    assert_eq!(compile(&d, &[]).unwrap().eval(&[]), 0.0);
}

#[test]
fn diff_of_a_product_is_the_product_rule() {
    let d = diff(&parse("product(x + n, n, 1, 3)").unwrap(), "x").unwrap();
    let f = compile(&d, &["x"]).unwrap();
    // (x+1)(x+2)(x+3) at 1: 2·3·4 · (1/2 + 1/3 + 1/4) = 26
    assert!((f.eval(&[1.0]) - 26.0).abs() < 1e-12);
}

#[test]
fn dual_numbers_go_term_by_term() {
    let f = compile(&parse("sum(x^n/n, n, 1, 4)").unwrap(), &["x"]).unwrap();
    let (value, slope) = f.eval_jvp(&[0.5], &[1.0]);
    assert!((value - (0.5 + 0.125 + 0.125 / 3.0 + 0.0625 / 4.0)).abs() < 1e-12);
    // 1 + x + x² + x³ at 0.5
    assert!((slope - 1.875).abs() < 1e-12);
    let p = compile(&parse("product(x + n, n, 1, 3)").unwrap(), &["x"]).unwrap();
    assert!((p.eval_jvp(&[1.0], &[1.0]).1 - 26.0).abs() < 1e-12);
}

#[test]
fn a_sum_prints_and_reads_back() {
    assert_eq!(prints_back("sum(1/n^2, n, 1, x)"), "sum(1/n^2, n, 1, x)");
    prints_back("product(n + x, n, 1, floor(x))");
    prints_back("2*sum(n, n, 1, 3) + product(m, m, 1, 2)^2");
}

/// `sums.rs` (Step 7a, "later" in the design, built now): a sum whose bounds are symbolic
/// (here `x`, which `n`'s count can't be taken without) gets its closed form where one is
/// found (Gauss's Σn = x(x+1)/2, in floor(x) as bounds are floored, cut to 0 below x < 1 since x can be negative too, round
/// 28): no longer a `Sum` atom. Before this it printed as `2*sum(n, n, 1, x)`; the
/// `Piecewise` the cut needs is itself an atom to Canon (as `Sum` was), so the duplicate
/// still doubles as a whole, not distributed into its branches — still correct, just not
/// expanded.
#[test]
fn a_sum_with_a_symbolic_bound_becomes_its_closed_form() {
    let e = parse("sum(n, n, 1, x) + sum(n, n, 1, x)").unwrap();
    assert_eq!(mathcore::simplify(&e).expr.to_string(), "2*{x < 1: 0, floor(x)^2/2 + floor(x)/2}");
}

/// A sum whose body has no closed form found for it (here `sin`, outside this file's
/// scope: not a whole-number power of the index or a base to its power) stays an atom for
/// the canonical form, same as before, even with a symbolic bound.
#[test]
fn a_sum_with_no_closed_form_found_is_still_an_atom() {
    let e = parse("sum(sin(n), n, 1, x) + sum(sin(n), n, 1, x)").unwrap();
    assert_eq!(mathcore::simplify(&e).expr.to_string(), "2*sum(sin(n), n, 1, x)");
}

#[test]
fn the_gpu_refuses_a_sum_with_a_message() {
    let ode =
        mathcore::parse_ode_with("y' = sum(n, n, 1, 3) + x", &mathcore::Definitions::default()).unwrap();
    let error = ode.wgsl_rates().unwrap_err();
    assert!(error.message.contains("sum"), "{}", error.message);
}

#[test]
fn the_wrong_arguments_say_how_to_write_it() {
    for text in ["sum(n, 1, 3)", "sum(n, 2, 1, 3)", "product(n, n, 1)"] {
        let error = parse(text).unwrap_err();
        assert!(error.message.contains("(f, n, a, b)"), "{text}: {}", error.message);
    }
}

// ---- 7d: piecewise ----

#[test]
fn braces_where_a_value_starts_are_a_piecewise_function() {
    assert_eq!(at("{x < 0: -x, x}", -3.0), 3.0);
    assert_eq!(at("{x < 0: -x, x}", 2.0), 2.0);
    let sign = |x| at("{x < 0: -1, x > 0: 1, 0}", x);
    assert_eq!((sign(-5.0), sign(0.0), sign(5.0)), (-1.0, 0.0, 1.0));
}

#[test]
fn with_no_otherwise_nothing_holding_is_no_value() {
    assert!(at("{x < 0: -1, x > 0: 1}", 0.0).is_nan());
    assert_eq!(at("{x < 0: -1, x > 0: 1}", 3.0), 1.0);
}

#[test]
fn the_first_piece_that_holds_wins() {
    assert_eq!(at("{x < 5: 1, x < 10: 2, 3}", 3.0), 1.0);
    assert_eq!(at("{x < 5: 1, x < 10: 2, 3}", 7.0), 2.0);
    assert_eq!(at("{x < 5: 1, x < 10: 2, 3}", 70.0), 3.0);
}

#[test]
fn braces_after_a_value_stay_conditions() {
    assert!(at("x {x > 0}", -1.0).is_nan());
    assert_eq!(at("x {x > 0}", 1.0), 1.0);
    // both in one: a piecewise function with a condition after it
    assert!(at("{x < 0: -x, x} {x ≠ 3}", 3.0).is_nan());
    assert_eq!(at("{x < 0: -x, x} {x ≠ 3}", 4.0), 4.0);
    let error = parse("x {x < 0: 1, 2}").unwrap_err();
    assert!(error.message.contains("piecewise"), "{}", error.message);
}

#[test]
fn a_piece_keeps_its_own_conditions() {
    // the hole at 0 is the first piece's; it isn't reached at 0, so there's a value
    assert_eq!(at("{x < 0: 1/x {x ≠ 0}, 7}", 0.0), 7.0);
    assert_eq!(at("{x < 0: 1/x {x ≠ 0}, 7}", -2.0), -0.5);
}

#[test]
fn a_piecewise_function_prints_and_reads_back() {
    assert_eq!(prints_back("{x < 0: -x, x}"), "{x < 0: -x, x}");
    prints_back("{x < 0: -1, x > 0: 1, 0}");
    prints_back("1 + 2*{x ≤ 1: x^2, x > 1: {x < 5: 3, 4}} - x");
    prints_back("{x ≠ 0: 1/x, 0}");
    prints_back("{-1 ≤ x ≤ 1: sqrt(1 - x^2)}");
    prints_back("{x < 0: 1/x {x ≠ 0}, 1/x {x ≠ 0}}");
}

#[test]
fn diff_goes_piece_by_piece_with_the_conditions_kept() {
    let d = diff(&parse("{x < 0: -x, x^2}").unwrap(), "x").unwrap();
    let f = compile(&d, &["x"]).unwrap();
    assert_eq!(f.eval(&[-2.0]), -1.0);
    assert_eq!(f.eval(&[3.0]), 6.0);
    // the corner of {x < 0: -x, x} at 0: the derivative of the piece that holds there (a
    // known limit: there is none)
    let d = diff(&parse("{x < 0: -x, x}").unwrap(), "x").unwrap();
    assert_eq!(compile(&d, &["x"]).unwrap().eval(&[0.0]), 1.0);
    // no value where nothing holds, derivative or not
    let d = diff(&parse("{x > 0: x}").unwrap(), "x").unwrap();
    assert!(compile(&d, &["x"]).unwrap().eval(&[-1.0]).is_nan());
}

#[test]
fn dual_numbers_pick_the_piece_that_holds() {
    let f = compile(&parse("{x < 0: x^2, x^3}").unwrap(), &["x"]).unwrap();
    assert_eq!(f.eval_jvp(&[-2.0], &[1.0]), (4.0, -4.0));
    assert_eq!(f.eval_jvp(&[2.0], &[1.0]), (8.0, 12.0));
}

#[test]
fn a_piecewise_function_is_an_atom_for_the_canonical_form() {
    let e = parse("{x < 0: -x, x} + {x < 0: -x, x}").unwrap();
    assert_eq!(mathcore::simplify(&e).expr.to_string(), "2*{x < 0: -x, x}");
}

#[test]
fn the_gpu_writes_a_piecewise_function_as_selects() {
    let defs = mathcore::Definitions::default();
    let ode = mathcore::parse_ode_with("y' = {y < 0: -y, y > 5: 5, y}", &defs).unwrap();
    let text = ode.wgsl_rates().unwrap();
    assert!(text.contains("select("), "{text}");
}

#[test]
fn badly_written_braces_say_how_to_write_a_piecewise_function() {
    for text in ["{x}", "{x < 0}", "{x < 0: 1,}", "{x < 0: 1, 2, 3}", "{x < 0 1}"] {
        assert!(parse(text).is_err(), "{text} should be refused");
    }
    let error = parse("{x < 0}").unwrap_err();
    assert!(error.message.contains("{x < 0: -x, x}"), "{}", error.message);
}

#[test]
fn a_drawing_lines_formula_may_be_a_piecewise_function() {
    use mathcore::split_restrictions;
    assert_eq!(split_restrictions("y = {x < 0: -x, x}"), ("y = {x < 0: -x, x}", None));
    assert_eq!(split_restrictions("y = {x < 0: -x, x} {x > -2}"), ("y = {x < 0: -x, x}", Some("{x > -2}")));
    assert_eq!(split_restrictions("y = x {x > 0}"), ("y = x", Some("{x > 0}")));
}

// ---- coverage round (O8j) ---------------------------------------------------------------

#[test]
fn a_piecewise_function_has_at_most_64_pieces() {
    let pieces = |n: usize| {
        let list: Vec<String> = (1..=n).map(|k| format!("x < {k}: {k}")).collect();
        format!("{{{}}}", list.join(", "))
    };
    // 64 pieces: the first one that holds wins, so x = 0.5 gives 1 and x = 63.5 gives 64
    assert_eq!(at(&pieces(64), 0.5), 1.0);
    assert_eq!(at(&pieces(64), 63.5), 64.0);
    assert!(at(&pieces(64), 64.0).is_nan(), "no piece holds and there is no otherwise");
    // a 65th is refused, saying why
    let message = parse(&pieces(65)).unwrap_err().message;
    assert_eq!(message, "at most 64 pieces in braces");
}

// ---- P(k)·r^k and telescoping sums (round 35, C5) ----

fn closed(text: &str) -> String {
    mathcore::simplify(&parse(text).unwrap()).to_string()
}

#[test]
fn a_polynomial_times_a_power_has_a_closed_form() {
    assert_eq!(closed("sum(k*2^k, k, 1, n)"), "{n < 1: 0, 2^(floor(n) + 1)*(floor(n) - 1) + 2}");
    assert_eq!(closed("sum(k/2^k, k, 1, n)"), "{n < 1: 0, -0.5^floor(n)*(floor(n) + 2) + 2}");
}

#[test]
fn a_rational_sum_that_telescopes_has_a_closed_form() {
    assert_eq!(closed("sum(1/(k*(k + 1)), k, 1, n)"), "{n < 1: 0, -1/(floor(n) + 1) + 1}");
    assert_eq!(
        closed("sum(1/(k*(k + 2)), k, 1, n)"),
        "{n < 1: 0, -1/(2*(floor(n) + 1)) - 1/(2*(floor(n) + 2)) + 0.75}"
    );
}

#[test]
fn what_does_not_telescope_stays_a_sum() {
    for text in [
        "sum(1/k^2, k, 1, n)",
        "sum(1/k, k, 1, n)",
        "sum(1/(k*(k + 33)), k, 1, n)",
        // the lower bound isn't an exact number past every root
        "sum(1/(k*(k + 1)), k, -3, n)",
        "sum(1/(k*(k + 1)), k, m, n)",
        "sum(k*0^k, k, 1, n)",
    ] {
        assert!(closed(text).starts_with("sum("), "{text}: {}", closed(text));
    }
}
