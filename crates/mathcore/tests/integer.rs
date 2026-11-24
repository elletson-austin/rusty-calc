//! Exact whole numbers (O4a, docs/design/numbers.md): the one home for integer arithmetic.
//! The examples; the laws for every input are property tests in properties.rs.

use mathcore::{Integer, Rational};

fn n(value: i64) -> Integer {
    Integer::from(value)
}

#[test]
fn every_i128_but_the_lowest_is_an_integer() {
    assert_eq!(Integer::new(i128::MIN), None);
    assert_eq!(Integer::new(i128::MAX).and_then(Integer::to_i128), Some(i128::MAX));
    assert_eq!(Integer::new(-i128::MAX).and_then(Integer::to_i128), Some(-i128::MAX));
    assert_eq!(n(-7).to_i128(), Some(-7));
    assert_eq!(n(-7).to_i64(), Some(-7));
    assert_eq!(Integer::new(i128::MAX).unwrap().to_i64(), None);
}

#[test]
fn arithmetic_is_exact_or_nothing() {
    assert_eq!(n(2).checked_add(n(3)), Some(n(5)));
    assert_eq!(n(2).checked_sub(n(3)), Some(n(-1)));
    assert_eq!(n(-4).checked_mul(n(3)), Some(n(-12)));
    let max = Integer::new(i128::MAX).unwrap();
    assert_eq!(max.checked_add(n(1)), None);
    assert_eq!(max.checked_mul(n(2)), None);
    // −MAX − 1 is i128::MIN, which is never an Integer
    assert_eq!((-max).checked_sub(n(1)), None);
    assert_eq!(max.checked_sub(max), Some(Integer::ZERO));
}

#[test]
fn division_truncates_and_dividing_by_zero_is_nothing() {
    assert_eq!(n(7).checked_div_rem(n(2)), Some((n(3), n(1))));
    assert_eq!(n(-7).checked_div_rem(n(2)), Some((n(-3), n(-1))));
    assert_eq!(n(7).checked_div_rem(Integer::ZERO), None);
    assert_eq!(n(7).checked_rem(n(-2)), Some(n(1)));
    assert_eq!(n(7).checked_rem(Integer::ZERO), None);
}

#[test]
fn gcd_is_of_the_magnitudes() {
    assert_eq!(n(12).gcd(n(18)), n(6));
    assert_eq!(n(-12).gcd(n(18)), n(6));
    assert_eq!(n(12).gcd(n(-18)), n(6));
    assert_eq!(n(0).gcd(n(-5)), n(5));
    assert_eq!(n(0).gcd(n(0)), n(0));
    assert_eq!(n(17).gcd(n(5)), n(1));
    let max = Integer::new(i128::MAX).unwrap();
    assert_eq!(max.gcd(-max), max);
}

#[test]
fn lcm_is_of_the_magnitudes_and_can_overflow() {
    assert_eq!(n(4).checked_lcm(n(6)), Some(n(12)));
    assert_eq!(n(-4).checked_lcm(n(6)), Some(n(12)));
    assert_eq!(n(0).checked_lcm(n(6)), Some(n(0)));
    let big = Integer::new(1 << 100).unwrap();
    assert_eq!(big.checked_lcm(n(3)), Some(big.checked_mul(n(3)).unwrap()));
    assert_eq!(big.checked_lcm(Integer::new((1 << 100) + 1).unwrap()), None);
}

#[test]
fn sign_magnitude_and_parity() {
    assert_eq!(n(-5).abs(), n(5));
    assert_eq!(-n(5), n(-5));
    assert_eq!((n(-5).signum(), n(0).signum(), n(5).signum()), (-1, 0, 1));
    assert!(n(0).is_zero() && !n(1).is_zero());
    assert!(n(-4).is_even() && !n(-3).is_even());
    assert!(n(-3) < n(2));
    assert_eq!(n(-42).to_string(), "-42");
}

#[test]
fn fractions_are_built_from_and_give_integers() {
    let r = Rational::of(n(4), n(-6)).unwrap();
    assert_eq!((r.numer(), r.denom()), (n(-2), n(3)));
    assert_eq!(Rational::of(n(1), Integer::ZERO), None);
    assert_eq!(Rational::from(n(-7)).to_integer(), Some(n(-7)));
    assert_eq!(r.to_integer(), None);
}

#[test]
fn content_is_the_gcd_of_numerators_over_the_lcm_of_denominators() {
    let r = |a: i128, b: i128| Rational::new(a, b).unwrap();
    // 2/3, 4/9, −8/15: gcd(2, 4, 8) / lcm(3, 9, 15) = 2/45
    assert_eq!(Rational::content(&[r(2, 3), r(4, 9), r(-8, 15)]), Some(r(2, 45)));
    assert_eq!(Rational::content(&[r(-6, 1), r(9, 1)]), Some(r(3, 1)));
    assert_eq!(Rational::content(&[Rational::ZERO, Rational::ZERO]), Some(Rational::ZERO));
    assert_eq!(Rational::content(&[]), Some(Rational::ZERO));
    // the lcm of the denominators past i128
    let p = 1i128 << 100;
    assert_eq!(Rational::content(&[r(1, p), r(1, p + 1)]), None);
}
