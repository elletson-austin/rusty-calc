//! Exact fractions (Track C, C1a): the examples. The laws they follow for every input are
//! property tests in properties.rs.

use mathcore::{Integer, Rational};
use std::cmp::Ordering;

fn r(num: i128, den: i128) -> Rational {
    Rational::new(num, den).unwrap()
}

fn int(n: i128) -> Rational {
    Rational::integer(n).unwrap()
}

/// The numerator and denominator as plain numbers.
fn parts(q: Rational) -> (i128, i128) {
    (q.numer().to_i128().unwrap(), q.denom().to_i128().unwrap())
}

#[test]
fn fractions_are_kept_in_lowest_terms_with_a_positive_denominator() {
    assert_eq!(r(2, 4), r(1, 2));
    assert_eq!(parts(r(2, 4)), (1, 2));
    assert_eq!(parts(r(1, -2)), (-1, 2));
    assert_eq!(parts(r(-3, -6)), (1, 2));
    assert_eq!(parts(r(0, -5)), (0, 1));
    assert_eq!(r(6, 3), int(2));
}

#[test]
fn a_zero_denominator_is_no_fraction() {
    assert_eq!(Rational::new(1, 0), None);
    assert_eq!(Rational::new(0, 0), None);
}

#[test]
fn i128_min_is_kept_out_so_negating_never_overflows() {
    assert_eq!(Rational::new(i128::MIN, 1), None);
    assert_eq!(Rational::integer(i128::MIN), None);
    assert_eq!(Rational::new(1, i128::MIN), None); // the denominator would be 2^127
    assert_eq!(r(i128::MIN, 2), int(i128::MIN / 2)); // reduces into range
    assert_eq!(-int(i128::MAX), int(-i128::MAX));
}

#[test]
fn arithmetic_is_exact() {
    // the classic: 0.1 + 0.2 is not 0.3 in f64, but it is here
    let tenth = r(1, 10);
    assert_eq!(tenth.checked_add(r(2, 10)), Some(r(3, 10)));
    assert_eq!(tenth.checked_add(r(2, 10)).and_then(|s| s.checked_sub(r(3, 10))), Some(Rational::ZERO));
    assert_eq!(r(1, 3).checked_add(r(1, 6)), Some(r(1, 2)));
    assert_eq!(r(2, 3).checked_mul(r(3, 4)), Some(r(1, 2)));
    assert_eq!(r(1, 2).checked_div(r(1, 4)), Some(int(2)));
    assert_eq!(r(1, 2).checked_sub(r(3, 4)), Some(r(-1, 4)));
    assert_eq!(-r(1, 3), r(-1, 3));
}

#[test]
fn dividing_by_zero_gives_nothing() {
    assert_eq!(int(1).checked_div(Rational::ZERO), None);
    assert_eq!(Rational::ZERO.recip(), None);
    assert_eq!(r(-2, 3).recip(), Some(r(-3, 2)));
}

#[test]
fn integer_powers() {
    assert_eq!(r(2, 3).pow(3), Some(r(8, 27)));
    assert_eq!(r(2, 3).pow(-2), Some(r(9, 4)));
    assert_eq!(r(-1, 2).pow(3), Some(r(-1, 8)));
    assert_eq!(r(5, 7).pow(0), Some(Rational::ONE));
    assert_eq!(Rational::ZERO.pow(0), Some(Rational::ONE)); // as f64's powf: 0^0 = 1
    assert_eq!(Rational::ZERO.pow(-1), None);
    assert_eq!(int(2).pow(126), Some(int(1 << 126)));
    assert_eq!(int(2).pow(127), None); // 2^127 doesn't fit
    assert_eq!(int(-2).pow(127), None); // -2^127 is i128::MIN, kept out
    assert_eq!(int(2).pow(1000), None);
}

#[test]
fn overflow_gives_nothing_instead_of_a_wrong_answer() {
    let big = int(i128::MAX);
    assert_eq!(big.checked_add(Rational::ONE), None);
    assert_eq!(big.checked_mul(int(2)), None);
    assert_eq!(r(1, i128::MAX).checked_mul(r(1, 2)), None);
    assert_eq!(r(1, i128::MAX - 1).checked_add(r(1, i128::MAX)), None);
    // ...but cancelling first keeps what fits
    assert_eq!(big.checked_mul(r(1, i128::MAX)), Some(Rational::ONE));
    assert_eq!(big.checked_sub(big), Some(Rational::ZERO));
}

#[test]
fn whole_numbers() {
    assert!(int(7).is_integer());
    assert!(!r(7, 2).is_integer());
    assert_eq!(int(-7).to_integer().and_then(Integer::to_i128), Some(-7));
    assert_eq!(r(7, 2).to_integer(), None);
    assert!(Rational::ZERO.is_zero());
    assert_eq!((r(-1, 3).signum(), Rational::ZERO.signum(), r(1, 3).signum()), (-1, 0, 1));
}

#[test]
fn ordering_is_by_value() {
    assert!(r(1, 3) < r(1, 2));
    assert!(r(-1, 2) < r(-1, 3));
    assert!(r(-1, 2) < Rational::ZERO);
    assert_eq!(r(2, 4).cmp(&r(1, 2)), Ordering::Equal);
    // neighbours too big to cross-multiply in i128
    let m = i128::MAX;
    assert!(r(m - 2, m - 1) < r(m - 1, m));
    assert!(r(-(m - 1), m) < r(-(m - 2), m - 1));
    assert!(r(m, m - 1) < r(m - 1, m - 2));
    assert!(r(1, m) < r(1, m - 1));
}

#[test]
fn reading_decimal_text() {
    let read = |text| Rational::from_decimal(text);
    assert_eq!(read("0.1"), Some(r(1, 10)));
    assert_eq!(read("12.50"), Some(r(25, 2)));
    assert_eq!(read(".5"), Some(r(1, 2)));
    assert_eq!(read("3."), Some(int(3)));
    assert_eq!(read("007"), Some(int(7)));
    assert_eq!(read("3e2"), Some(int(300)));
    assert_eq!(read("3.14e-2"), Some(r(314, 10_000)));
    assert_eq!(read("1E+3"), Some(int(1000)));
    // every digit is kept, more than an f64 holds
    assert_eq!(read("0.1234567890123456789"), Some(r(1_234_567_890_123_456_789, 10_000_000_000_000_000_000)));
    // trailing and leading zeros don't count against the size
    assert_eq!(read("0.100000000000000000000000000000000000000000000"), Some(r(1, 10)));
    assert_eq!(read("0000000000000000000000000000000000000000000012"), Some(int(12)));
    assert_eq!(read("120000000000000000000000000000000000000000000e-43"), Some(int(12)));
    // a power of 10 too big for i128 is fine when the fraction cancels down: 1/2^40 is
    // written over 10^40, but is 5^40 over it
    assert_eq!(read("9.094947017729282379150390625e-13"), Some(r(1, 1 << 40)));
    assert_eq!(Rational::from_decimal(&r(3, 5i128.pow(54)).to_decimal().unwrap()), Some(r(3, 5i128.pow(54))));
}

#[test]
fn decimal_text_that_doesnt_fit_or_isnt_a_number_reads_as_nothing() {
    let read = |text| Rational::from_decimal(text);
    assert_eq!(read("1e300"), None);
    assert_eq!(read("1e-300"), None);
    assert_eq!(read("1e99999999999999999999"), None);
    assert_eq!(read("123456789012345678901234567890123456789012"), None);
    for bad in ["", ".", "e5", "1e", "1e+", "-1", "1.2.3", "1x", " 1", "1 "] {
        assert_eq!(read(bad), None, "{bad:?}");
    }
}

#[test]
fn from_f64_takes_the_decimal_the_float_prints_as() {
    assert_eq!(Rational::from_f64(0.1), Some(r(1, 10)));
    assert_eq!(Rational::from_f64(-2.5), Some(r(-5, 2)));
    assert_eq!(Rational::from_f64(0.0), Some(Rational::ZERO));
    assert_eq!(Rational::from_f64(-0.0), Some(Rational::ZERO));
    assert_eq!(Rational::from_f64(1.0 / 3.0), Some(r(3_333_333_333_333_333, 10_000_000_000_000_000)));
    assert_eq!(Rational::from_f64(1e20), Some(int(100_000_000_000_000_000_000)));
    assert_eq!(Rational::from_f64(1e300), None);
    assert_eq!(Rational::from_f64(5e-324), None);
    assert_eq!(Rational::from_f64(f64::NAN), None);
    assert_eq!(Rational::from_f64(f64::INFINITY), None);
}

#[test]
fn to_f64_is_the_nearest_float() {
    assert_eq!(r(1, 10).to_f64(), 0.1);
    assert_eq!(r(1, 3).to_f64(), 1.0 / 3.0);
    assert_eq!(r(-2, 3).to_f64(), -2.0 / 3.0);
    assert_eq!(int(i128::MAX).to_f64(), i128::MAX as f64);
    assert_eq!(r(1, i128::MAX).to_f64(), 1.0 / i128::MAX as f64);
    assert_eq!(Rational::ZERO.to_f64(), 0.0);
    // too many digits for either part to be exact as an f64, and still the nearest
    let nearest: f64 = "123.456789012345678901".parse().unwrap(); // Rust's parse rounds correctly
    assert_eq!(r(123_456_789_012_345_678_901, 1_000_000_000_000_000_000).to_f64(), nearest);
}

#[test]
fn printing() {
    assert_eq!(int(3).to_string(), "3");
    assert_eq!(int(-3).to_string(), "-3");
    assert_eq!(r(1, 3).to_string(), "1/3");
    assert_eq!(r(-1, 3).to_string(), "-1/3");
}

#[test]
fn decimals_exist_only_when_the_denominator_is_twos_and_fives() {
    assert_eq!(r(1, 2).to_decimal().as_deref(), Some("0.5"));
    assert_eq!(r(-9, 4).to_decimal().as_deref(), Some("-2.25"));
    assert_eq!(r(1, 10).to_decimal().as_deref(), Some("0.1"));
    assert_eq!(int(1000).to_decimal().as_deref(), Some("1000"));
    assert_eq!(r(1, 1 << 20).to_decimal().as_deref(), Some("0.00000095367431640625"));
    assert_eq!(r(1, 3).to_decimal(), None);
    assert_eq!(r(1, 6).to_decimal(), None);
}
