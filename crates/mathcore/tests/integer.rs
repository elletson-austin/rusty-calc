//! Exact whole numbers (O4a, docs/design/numbers.md; big since I3a,
//! docs/design/cas/i3-risch.md): the one home for integer arithmetic. The examples; the
//! laws for every input are property tests in properties.rs.

use mathcore::{Integer, MAX_BITS, Rational};

fn n(value: i64) -> Integer {
    Integer::from(value)
}

fn big(value: i128) -> Integer {
    Integer::from(value)
}

/// 2^k.
fn two_to(k: u32) -> Integer {
    n(2).checked_pow(k).unwrap()
}

/// The number written in decimal.
fn decimal(digits: &str) -> Integer {
    match digits.strip_prefix('-') {
        Some(rest) => -Integer::from_decimal(rest).unwrap(),
        None => Integer::from_decimal(digits).unwrap(),
    }
}

/// An Integer is as small as the i128 it replaced, and a Rational and a Number no bigger
/// than before I3a: every `Expr::Num` holds one, and the stress tests count stack bytes.
#[test]
fn numbers_stay_small() {
    assert_eq!(std::mem::size_of::<Integer>(), 16);
    assert_eq!(std::mem::size_of::<Rational>(), 32);
    assert!(std::mem::size_of::<mathcore::Number>() <= 48);
}

#[test]
fn every_i128_is_an_integer() {
    for v in [i128::MIN, i128::MIN + 1, -i128::MAX, -1, 0, 1, i128::MAX, i128::from(i64::MIN) - 1] {
        assert_eq!(big(v).to_i128(), Some(v), "{v}");
    }
    assert_eq!(n(-7).to_i128(), Some(-7));
    assert_eq!(n(-7).to_i64(), Some(-7));
    assert_eq!(n(i64::MIN).to_i64(), Some(i64::MIN));
    assert_eq!(big(i128::MAX).to_i64(), None);
    assert_eq!(two_to(127).to_i128(), None);
    assert_eq!((-two_to(127)).to_i128(), Some(i128::MIN));
}

#[test]
fn arithmetic_is_exact_or_nothing() {
    assert_eq!(n(2).checked_add(&n(3)), Some(n(5)));
    assert_eq!(n(2).checked_sub(&n(3)), Some(n(-1)));
    assert_eq!(n(-4).checked_mul(&n(3)), Some(n(-12)));
    // past i64 and i128, where an i128 would have overflowed
    let max = big(i128::MAX);
    assert_eq!(max.checked_add(&n(1)), Some(two_to(127)));
    assert_eq!(max.checked_mul(&n(2)), two_to(128).checked_sub(&n(2)));
    assert_eq!((-&max).checked_sub(&n(1)), Some(big(i128::MIN)));
    assert_eq!(max.checked_sub(&max), Some(Integer::ZERO));
    assert_eq!(n(i64::MAX).checked_add(&n(1)), Some(big(1 << 63)));
    assert_eq!(n(i64::MIN).checked_mul(&n(-1)), Some(big(1 << 63)));
    let a = decimal("123456789012345678901234567890");
    let b = decimal("-987654321098765432109876543210");
    assert_eq!(
        a.checked_mul(&b),
        Some(decimal("-121932631137021795226185032733622923332237463801111263526900"))
    );
    assert_eq!(a.checked_add(&b), Some(decimal("-864197532086419753208641975320")));
    // past the bound: nothing
    let top = two_to(MAX_BITS as u32 - 1);
    assert_eq!(top.bits(), MAX_BITS);
    assert_eq!(top.checked_add(&top), None);
    assert_eq!(top.checked_mul(&n(2)), None);
    assert_eq!(top.checked_mul(&n(-1)), Some(-&top));
    assert_eq!(n(2).checked_pow(MAX_BITS as u32), None);
}

#[test]
fn division_truncates_and_dividing_by_zero_is_nothing() {
    assert_eq!(n(7).checked_div_rem(&n(2)), Some((n(3), n(1))));
    assert_eq!(n(-7).checked_div_rem(&n(2)), Some((n(-3), n(-1))));
    assert_eq!(n(7).checked_div_rem(&Integer::ZERO), None);
    assert_eq!(n(7).checked_rem(&n(-2)), Some(n(1)));
    assert_eq!(n(7).checked_rem(&Integer::ZERO), None);
    assert_eq!(n(i64::MIN).checked_div_rem(&n(-1)), Some((big(1 << 63), n(0))));
    // big by big (Knuth's algorithm D), and big by small
    let a = decimal("121932631137021795226185032733622923332237463801111263526901");
    let b = decimal("987654321098765432109876543210");
    assert_eq!(a.checked_div_rem(&b), Some((decimal("123456789012345678901234567890"), n(1))));
    assert_eq!((-&a).checked_div_rem(&b), Some((decimal("-123456789012345678901234567890"), n(-1))));
    // a remainder by a small number takes its own path (no quotient): the same answer
    let p = n(1_000_000_007);
    assert_eq!(a.checked_rem(&p), a.checked_div_rem(&p).map(|(_, r)| r));
    assert_eq!(two_to(200).checked_div_rem(&two_to(100)), Some((two_to(100), n(0))));
    assert_eq!(two_to(64).checked_rem(&n(3)), Some(n(1)));
    assert_eq!((-two_to(64)).checked_rem(&n(3)), Some(n(-1)));
}

#[test]
fn gcd_is_of_the_magnitudes() {
    assert_eq!(n(12).gcd(&n(18)), n(6));
    assert_eq!(n(-12).gcd(&n(18)), n(6));
    assert_eq!(n(12).gcd(&n(-18)), n(6));
    assert_eq!(n(0).gcd(&n(-5)), n(5));
    assert_eq!(n(0).gcd(&n(0)), n(0));
    assert_eq!(n(17).gcd(&n(5)), n(1));
    let max = big(i128::MAX);
    assert_eq!(max.gcd(&-&max), max);
    // past i128: gcd(2^300·3, 2^200·9) = 2^200·3
    let a = two_to(300).checked_mul(&n(3)).unwrap();
    let b = two_to(200).checked_mul(&n(9)).unwrap();
    assert_eq!(a.gcd(&b), two_to(200).checked_mul(&n(3)).unwrap());
    assert_eq!(a.gcd(&Integer::ZERO), a);
    // a power of two takes a shortcut: the fewer twos of the pair
    assert_eq!(two_to(200).gcd(&n(-12)), n(4));
    assert_eq!(n(-12).gcd(&two_to(200)), n(4));
    assert_eq!(two_to(70).gcd(&two_to(130)), two_to(70));
    assert_eq!(two_to(200).gcd(&n(9)), n(1));
    assert_eq!(two_to(200).gcd(&Integer::ZERO), two_to(200));
    assert_eq!(n(1).gcd(&n(10)), n(1));
}

#[test]
fn lcm_is_of_the_magnitudes() {
    assert_eq!(n(4).checked_lcm(&n(6)), Some(n(12)));
    assert_eq!(n(-4).checked_lcm(&n(6)), Some(n(12)));
    assert_eq!(n(0).checked_lcm(&n(6)), Some(n(0)));
    let b = big(1 << 100);
    assert_eq!(b.checked_lcm(&n(3)), b.checked_mul(&n(3)));
    // coprime, so the product: past i128 now
    let next = big((1 << 100) + 1);
    assert_eq!(b.checked_lcm(&next), b.checked_mul(&next));
    let top = two_to(MAX_BITS as u32 - 1);
    assert_eq!(top.checked_lcm(&n(3)), None);
}

#[test]
fn whole_roots_of_any_degree() {
    assert_eq!(n(16).root_exact(4), Some(n(2)));
    assert_eq!(n(15).root_exact(4), None);
    assert_eq!(n(17).root_exact(4), None);
    assert_eq!(n(27).root_exact(3), Some(n(3)));
    assert_eq!(n(1).root_exact(7), Some(n(1)));
    assert_eq!(n(0).root_exact(7), Some(n(0)));
    assert_eq!(n(5).root_exact(1), Some(n(5)));
    assert_eq!(n(-8).root_exact(3), None);
    assert_eq!(n(8).root_exact(0), None);
    assert_eq!(n(8).root_exact(2), None);
    assert_eq!(n(49).root_exact(2), Some(n(7)));
    // a root of 2 or more needs 2^k ≤ n
    assert_eq!(n(1_000_000).root_exact(1_000_000), None);
    for k in 2..=12u32 {
        for b in [2i64, 3, 5, 10, 12345] {
            let power = n(b).checked_pow(k).unwrap();
            assert_eq!(power.root_exact(k), Some(n(b)), "{b}^{k}");
            assert_eq!(power.checked_add(&n(1)).unwrap().root_exact(k), None, "{b}^{k} + 1");
            assert_eq!(power.checked_sub(&n(1)).unwrap().root_exact(k), None, "{b}^{k} - 1");
        }
    }
    let big = decimal("123456789012345678901234567890").checked_pow(5).unwrap();
    assert_eq!(big.root_exact(5), Some(decimal("123456789012345678901234567890")));
    assert_eq!(Rational::of(n(16), n(81)).unwrap().root_exact(4), Rational::of(n(2), n(3)));
    assert_eq!(Rational::of(n(16), n(80)).unwrap().root_exact(4), None);
}

#[test]
fn square_roots_and_square_parts() {
    assert_eq!(n(49).sqrt_exact(), Some(n(7)));
    assert_eq!(n(50).sqrt_exact(), None);
    assert_eq!(n(-4).sqrt_exact(), None);
    assert_eq!(n(0).sqrt_exact(), Some(n(0)));
    let root = decimal("123456789012345678901234567890");
    assert_eq!(root.checked_mul(&root).unwrap().sqrt_exact(), Some(root.clone()));
    assert_eq!(root.checked_mul(&root).unwrap().checked_add(&n(1)).unwrap().sqrt_exact(), None);
    assert_eq!(n(8).square_part(), Some((n(2), n(2))));
    assert_eq!(n(72).square_part(), Some((n(6), n(2))));
    assert_eq!(n(0).square_part(), None);
    // 2^101·3 = (2^50)²·6
    let n_big = two_to(101).checked_mul(&n(3)).unwrap();
    assert_eq!(n_big.square_part(), Some((two_to(50), n(6))));
}

/// Square parts beside every square tried in turn, and where the prime squared is past the
/// divisors tried.
#[test]
fn square_parts_are_the_largest() {
    for v in 1i64..=5000 {
        let k = (1..=71i64).rev().find(|k| v % (k * k) == 0).unwrap();
        assert_eq!(n(v).square_part(), Some((n(k), n(v / (k * k)))), "{v}");
    }
    let product = |factors: &[i64]| factors.iter().fold(Integer::ONE, |p, &f| p.checked_mul(&n(f)).unwrap());
    // 997 and 1009 are primes on both sides of a cube root, 1000003 and 1000033 are past the limit
    for (factors, k, m) in [
        (&[997, 997, 1009][..], &[997][..], &[1009][..]),
        (&[1009, 1009, 997], &[1009], &[997]),
        (&[999_983, 999_983, 1_000_003], &[999_983], &[1_000_003]),
        (&[1_000_003, 1_000_003, 6], &[1_000_003], &[6]),
        (&[1_000_003, 1_000_033, 4], &[2], &[1_000_003, 1_000_033]),
        (&[1_000_003, 1_000_003, 1_000_033, 1_000_033, 7, 7, 7], &[1_000_003, 1_000_033, 7], &[7]),
        (&[999_983, 999_983, 999_979, 999_979, 999_961, 999_961, 10], &[999_983, 999_979, 999_961], &[10]),
    ] {
        assert_eq!(product(factors).square_part(), Some((product(k), product(m))), "{factors:?}");
    }
    // past 128 bits, what's left falling back below them
    let n_big = two_to(140).checked_mul(&product(&[49, 1_000_003, 1_000_003, 5])).unwrap();
    assert_eq!(n_big.square_part(), Some((two_to(70).checked_mul(&product(&[7, 1_000_003])).unwrap(), n(5))));
}

#[test]
fn sign_magnitude_and_parity() {
    assert_eq!(n(-5).abs(), n(5));
    assert_eq!(-n(5), n(-5));
    assert_eq!((n(-5).signum(), n(0).signum(), n(5).signum()), (-1, 0, 1));
    assert!(n(0).is_zero() && !n(1).is_zero());
    assert!(n(-4).is_even() && !n(-3).is_even());
    assert!(two_to(100).is_even() && !two_to(100).checked_add(&n(1)).unwrap().is_even());
    assert!(n(-3) < n(2));
    assert!(-two_to(100) < n(i64::MIN) && n(i64::MAX) < two_to(100));
    assert!(two_to(100) < two_to(101) && -two_to(101) < -two_to(100));
    assert_eq!(n(-42).to_string(), "-42");
    assert_eq!((-two_to(64)).to_string(), "-18446744073709551616");
    assert_eq!(two_to(127).to_string(), "170141183460469231731687303715884105728");
    assert_eq!((n(0).bits(), n(5).bits(), n(-5).bits(), two_to(64).bits()), (0, 3, 3, 65));
}

#[test]
fn reading_decimal_digits() {
    assert_eq!(Integer::from_decimal("0"), Some(n(0)));
    assert_eq!(Integer::from_decimal("000123"), Some(n(123)));
    assert_eq!(Integer::from_decimal("18446744073709551616"), Some(two_to(64)));
    for bad in ["", "-1", "1.5", "1e3", " 1", "x"] {
        assert_eq!(Integer::from_decimal(bad), None, "{bad:?}");
    }
    assert_eq!(Integer::from_decimal(&"9".repeat(9_864)).map(|v| v.bits()), Some(MAX_BITS));
    assert_eq!(Integer::from_decimal(&"9".repeat(9_866)), None);
}

#[test]
fn fractions_are_built_from_and_give_integers() {
    let r = Rational::of(n(4), n(-6)).unwrap();
    assert_eq!((r.numer(), r.denom()), (&n(-2), &n(3)));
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
    // the lcm of the denominators past i128 is fine now
    let p = 1i128 << 100;
    let lcm = big(p).checked_mul(&big(p + 1)).unwrap();
    assert_eq!(Rational::content(&[r(1, p), r(1, p + 1)]), Rational::of(n(1), lcm));
}

// O8j: numbers modulo a prime (exact/modp.rs), whose operators cargo-mutants found
// unchecked (`+` in `checked_add`, `-` in `p - 2` of `inverse` passed every test).

#[test]
fn modp_field_operations_are_checked_against_residues() {
    use mathcore::{Field, ModP};
    for p in [2u64, 3, 7, 101, 65_537, 2_147_483_629] {
        for a in [0, 1, 2, p - 1, p / 2, p / 3 + 1] {
            for b in [0, 1, 3, p - 1, p / 2] {
                let (x, y) = (ModP::new(a, p), ModP::new(b, p));
                let (a, b) = (a % p, b % p);
                assert_eq!(x.checked_add(&y).unwrap().value(), (a + b) % p, "{a}+{b} mod {p}");
                assert_eq!(x.checked_sub(&y).unwrap().value(), (a + p - b) % p, "{a}-{b} mod {p}");
                assert_eq!(x.checked_mul(&y).unwrap().value(), a * b % p, "{a}*{b} mod {p}");
                assert_eq!((x + y).value(), (a + b) % p);
                assert_eq!((x - y).value(), (a + p - b) % p);
                assert_eq!((x * y).value(), a * b % p);
                assert_eq!(x.negate().value(), (p - a) % p);
                match x.inverse() {
                    None => assert_eq!(a, 0),
                    Some(inv) => {
                        assert_eq!((x * inv).value(), 1, "{a} * 1/{a} mod {p}");
                        if b != 0 {
                            assert_eq!(
                                y.checked_div(&x).map(|q| (q * x).value()),
                                Some(b),
                                "{b}/{a} mod {p}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn modp_of_integers_and_debug_text() {
    use mathcore::ModP;
    assert_eq!(ModP::of(&n(-10), 7).value(), 4);
    assert_eq!(ModP::of(&n(-14), 7).value(), 0);
    assert_eq!(ModP::of(&n(10), 7).value(), 3);
    assert_eq!(format!("{:?}", ModP::new(5, 7)), "5 (mod 7)");
}
