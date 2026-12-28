//! The rule on plain functions: what it gets right, and what it refuses.

use super::*;

fn run(lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> Result<Integral, Failure> {
    let points = breakpoints(lo, hi, Fineness::Fine);
    let mut left = 1_000_000;
    integrate(&points, &mut |x| {
        left -= 1;
        (left > 0).then(|| Sample { value: Complex::new(f(x), 0.0), error: f64::EPSILON * f(x).abs() })
    })
}

/// The value is within its error of the truth, and the error leaves `digits` of it.
fn close(lo: f64, hi: f64, f: impl Fn(f64) -> f64, exact: f64, digits: i32) {
    let found = run(lo, hi, f).unwrap_or_else(|e| panic!("{e:?} for {exact}"));
    let off = (found.value.re - exact).abs();
    let ulps = 4.0 * f64::EPSILON * exact.abs();
    assert!(off <= found.error + ulps, "{} is {off} from {exact}, error {}", found.value.re, found.error);
    assert!(found.error <= 10f64.powi(-digits) * exact.abs().max(1.0), "error {} for {exact}", found.error);
}

#[test]
fn the_rules_are_exact_to_their_degrees() {
    let table = table();
    for degree in 0..=22 {
        let exact = if degree % 2 == 0 { 2.0 / f64::from(degree + 1) } else { 0.0 };
        let with = |w: &[f64; POINTS]| (0..POINTS).map(|i| w[i] * table.x[i].powi(degree)).sum::<f64>();
        assert!((with(&table.kronrod) - exact).abs() < 1e-14, "Kronrod, x^{degree}");
        if degree <= 13 {
            assert!((with(&table.gauss) - exact).abs() < 1e-14, "Gauss, x^{degree}");
        }
    }
}

#[test]
fn the_polynomials_are_orthonormal_and_reach_the_end() {
    let table = table();
    for j in 0..POINTS {
        for k in 0..POINTS {
            let dot: f64 =
                (0..POINTS).map(|i| table.kronrod[i] * table.basis[j][i] * table.basis[k][i]).sum();
            assert!((dot - f64::from(u8::from(j == k))).abs() < 1e-10, "{j}, {k}: {dot}");
        }
    }
    // x^3 at the ends, from its coefficients
    for (end, sign) in [(1.0, false), (-1.0, true)] {
        let value: f64 = (0..POINTS)
            .map(|k| {
                let c: f64 =
                    (0..POINTS).map(|i| table.kronrod[i] * table.basis[k][i] * table.x[i].powi(3)).sum();
                c * table.end[k] * if sign && k % 2 == 1 { -1.0 } else { 1.0 }
            })
            .sum();
        assert!((value - end).abs() < 1e-10, "{value}");
    }
}

#[test]
fn smooth_integrals_have_all_their_digits() {
    close(0.0, 3.0, |t| t * t, 9.0, 12);
    close(0.0, 1.0, f64::exp, std::f64::consts::E - 1.0, 12);
    close(0.0, 50.0, |t| t.cos(), 50f64.sin(), 11);
    close(-1.0, 1.0, |t| 1.0 / (t * t + 1e-4), 200.0 * 100f64.atan(), 11);
}

#[test]
fn a_narrow_peak_in_a_wide_range_is_found() {
    let half = 0.5 * std::f64::consts::PI.sqrt();
    for hi in [10.0, 1000.0, 1e6, 1e12] {
        close(0.0, hi, |t| (-t * t).exp(), half, 11);
    }
    close(0.0, 1000.0, |t| (-(t - 700.0) * (t - 700.0)).exp(), 2.0 * half, 11);
}

#[test]
fn kinks_and_jumps_wherever_they_are() {
    // 97 places, some of them in the gap between a piece's end and its first point
    for i in 1..98 {
        let c = f64::from(i) / 98.0 + 1e-5;
        let jump = |t: f64| if t < c { 0.0 } else { 1.0 };
        close(0.0, 1.0, jump, 1.0 - c, 9);
        close(0.0, 1.0, |t| (t - c).abs(), 0.5 * (c * c + (1.0 - c) * (1.0 - c)), 9);
    }
    for c in [0.5 + 1e-9, 0.500_01, 1.0 / 64.0 + 1e-12] {
        close(-1.0, 2.0, |t| if t < c { -1.0 } else { 1.0 }, 1.0 - 2.0 * c, 9);
    }
}

#[test]
fn integrable_singularities_keep_the_digits_they_can() {
    close(0.0, 1.0, |t| t.sqrt().recip(), 2.0, 9);
    close(0.0, 1.0, f64::ln, -1.0, 9);
    close(0.0, 1.0, |t| t.powf(-0.9), 10.0, 6);
    let exact = 2.0 * (0.3f64.sqrt() + 0.7f64.sqrt());
    close(0.0, 1.0, |t| (t - 0.3).abs().sqrt().recip(), exact, 3);
}

#[test]
fn what_diverges_does_not_settle() {
    for (lo, hi) in [(-1.0, 1.0), (-1.0, 2.0), (0.0, 1.0)] {
        let found = run(lo, hi, |t| 1.0 / t);
        assert!(matches!(found, Err(Failure::NotSettling(_) | Failure::Undefined(_))), "{found:?}");
    }
    assert!(run(-1.0, 1.0, |t| 1.0 / (t * t)).is_err());
    assert!(run(0.0, 1.0, |t| t.powf(-0.999)).is_err());
    assert!(run(0.0, 0.5, |t| 1.0 / (t * t.ln())).is_err());
}

#[test]
fn where_there_is_no_value_it_says_so() {
    assert!(matches!(run(-1.0, 1.0, f64::sqrt), Err(Failure::Undefined(_))));
    // one removable point is stepped around
    close(-1.0, 1.0, |t| t.sin() / t, 1.892_166_140_734_366, 11);
}

#[test]
fn nothing_but_zeros_shows_nothing() {
    assert_eq!(run(0.0, 1.0, |_| 0.0), Err(Failure::AllZero));
    // a spike the first pieces miss altogether
    assert_eq!(run(0.0, 1e6, |t| (-1e4 * (t - 12_345.678) * (t - 12_345.678)).exp()), Err(Failure::AllZero));
}

#[test]
fn an_odd_function_over_a_symmetric_range_cancels_to_nothing() {
    let found = run(-1.0, 1.0, f64::sin).expect("settles");
    assert!(found.value.re.abs() <= found.error && found.error < 1e-12, "{found:?}");
}

#[test]
fn what_is_too_fast_to_follow_is_refused() {
    assert!(run(0.0, 1.0, |t| (1e9 * t).sin()).is_err());
}

#[test]
fn the_first_pieces_are_ordered_and_reach_every_scale() {
    for fineness in [Fineness::Fine, Fineness::Medium, Fineness::Coarse] {
        let points = breakpoints(-3.0, 1e6, fineness);
        assert_eq!((points[0], points[points.len() - 1]), (-3.0, 1e6));
        assert!(points.windows(2).all(|w| w[0] < w[1]));
        assert!([0.0, 1.0, -1.0, 1024.0].iter().all(|p| points.contains(p)));
    }
    // the widest range doesn't overflow
    assert!(breakpoints(-1e308, 1e308, Fineness::Fine).iter().all(|p| p.is_finite()));
}
