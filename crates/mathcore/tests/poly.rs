//! Polynomials in one variable (Track C, C2b): the examples. The laws they follow for every
//! input are property tests in properties.rs; hostile sizes are in stress.rs.

mod common;

use common::{resultant_by_sylvester, subresultant_by_determinants};
use mathcore::{Canon, MAX_BITS, MAX_POLY_DEGREE, Poly, Rational, SquareFree, parse};

fn r(num: i128, den: i128) -> Rational {
    Rational::new(num, den).unwrap()
}

/// The polynomial with these whole coefficients, lowest power first.
fn p(coeffs: &[i128]) -> Poly {
    Poly::new(coeffs.iter().map(|&c| r(c, 1)).collect()).unwrap()
}

fn canon(text: &str) -> Canon {
    Canon::of(&parse(text).unwrap()).unwrap()
}

/// `text` read as a polynomial in `x`.
fn poly(text: &str, x: &str) -> Option<Poly> {
    Poly::of(&canon(text), &canon(x))
}

/// The polynomial printed back, in `x`.
fn printed(q: &Poly, x: &str) -> String {
    q.to_canon(&canon(x)).unwrap().to_expr().unwrap().to_string()
}

#[test]
fn coefficients_are_lowest_power_first_without_trailing_zeros() {
    assert_eq!(p(&[-1, 0, 3, 0, 0]).coeffs(), &[r(-1, 1), r(0, 1), r(3, 1)]);
    assert_eq!(p(&[0, 0]), Poly::zero());
    assert_eq!(Poly::<Rational>::zero().degree(), None);
    assert_eq!(Poly::<Rational>::zero().lead(), None);
    assert_eq!(p(&[5]).degree(), Some(0));
    assert_eq!(p(&[-1, 0, 3]).degree(), Some(2));
    assert_eq!(p(&[-1, 0, 3]).lead(), Some(r(3, 1)));
    assert_eq!(Poly::constant(r(0, 1)), Poly::zero());
}

#[test]
fn the_degree_is_bounded() {
    let mut coeffs = vec![r(0, 1); MAX_POLY_DEGREE];
    coeffs.push(r(1, 1));
    assert!(Poly::new(coeffs.clone()).is_some(), "degree MAX_DEGREE is allowed");
    coeffs.push(r(1, 1));
    assert_eq!(Poly::new(coeffs), None);
    // trailing zeros don't count
    let mut padded = vec![r(1, 1)];
    padded.extend(vec![r(0, 1); 2 * MAX_POLY_DEGREE]);
    assert_eq!(Poly::new(padded), Some(p(&[1])));
    // a product past the limit is refused
    let half = Poly::new([vec![r(0, 1); 600], vec![r(1, 1)]].concat()).unwrap();
    assert_eq!(half.checked_mul(&half), None);
}

#[test]
fn reading_a_polynomial_out_of_a_canonical_form() {
    assert_eq!(poly("3*x^2 - 1", "x"), Some(p(&[-1, 0, 3])));
    assert_eq!(poly("(x + 1)*(x - 1)", "x"), None, "not multiplied out: a product of groups");
    assert_eq!(poly("x/2 + 1/3", "x"), Some(Poly::new(vec![r(1, 3), r(1, 2)]).unwrap()));
    assert_eq!(poly("7", "x"), Some(p(&[7])));
    assert_eq!(poly("0", "x"), Some(Poly::zero()));
    assert_eq!(poly("x", "x"), Some(p(&[0, 1])));
    assert_eq!(poly("x^1000", "x").and_then(|q| q.degree()), Some(1000));
}

#[test]
fn only_polynomials_in_the_atom_with_exact_coefficients_are_read() {
    assert_eq!(poly("x + y", "x"), None, "another variable");
    assert_eq!(poly("x*y", "x"), None);
    assert_eq!(poly("x^2 + 1/x", "x"), None, "a negative power");
    assert_eq!(poly("sin(x) + x", "x"), None, "another atom with x in it");
    assert_eq!(poly("approx(0.5)*x", "x"), None, "an approximate coefficient");
    assert_eq!(poly("x + approx(1)", "x"), None);
    assert_eq!(poly("x^(1/2)", "x"), None);
    assert_eq!(poly("x^1001", "x"), None, "past the degree limit");
}

#[test]
fn any_one_atom_can_be_the_variable() {
    // C2 decision 8: factor(sin(x)^2 - 1) reads a polynomial in sin(x)
    assert_eq!(poly("sin(x)^2 - 1", "sin(x)"), Some(p(&[-1, 0, 1])));
    assert_eq!(poly("2*pi + 1", "pi"), Some(p(&[1, 2])));
    assert_eq!(poly("y^3 - y", "y"), Some(p(&[0, -1, 0, 1])));
    assert_eq!(poly("sin(x)^2 + x", "sin(x)"), None);
}

#[test]
fn the_variable_must_be_one_atom_alone() {
    for x in ["2*x", "x^2", "x + 1", "x*y", "3", "2^1000"] {
        assert_eq!(poly("x", x), None, "reading in {x}");
        assert_eq!(p(&[0, 1]).to_canon(&canon(x)), None, "writing in {x}");
    }
}

#[test]
fn writing_a_polynomial_back() {
    assert_eq!(printed(&p(&[1, 3, 3, 1]), "x"), "x^3 + 3*x^2 + 3*x + 1");
    assert_eq!(printed(&p(&[-1, 0, 1]), "sin(x)"), "sin(x)^2 - 1");
    assert_eq!(printed(&Poly::new(vec![r(1, 3), r(-1, 2)]).unwrap(), "t"), "-t/2 + 1/3");
    assert_eq!(printed(&Poly::zero(), "x"), "0");
    assert_eq!(printed(&p(&[0, 2]), "x"), "2*x");
    // and it's the canonical form the text reads as
    for text in ["x^3 + 3*x^2 + 3*x + 1", "-x/2 + 1/3", "5", "0", "x^7 - x"] {
        assert_eq!(poly(text, "x").unwrap().to_canon(&canon("x")).unwrap(), canon(text));
    }
}

#[test]
fn arithmetic() {
    let (a, b) = (p(&[1, 1]), p(&[-1, 1])); // x + 1, x − 1
    assert_eq!(a.checked_add(&b), Some(p(&[0, 2])));
    assert_eq!(a.checked_sub(&a), Some(Poly::zero()));
    assert_eq!(a.checked_mul(&b), Some(p(&[-1, 0, 1])));
    assert_eq!(a.checked_mul(&Poly::zero()), Some(Poly::zero()));
    assert_eq!(-a.clone(), p(&[-1, -1]));
    assert_eq!(a.checked_scale(&r(1, 2)), Some(Poly::new(vec![r(1, 2), r(1, 2)]).unwrap()));
    assert_eq!(a.checked_scale(&r(0, 1)), Some(Poly::zero()));
    assert_eq!(p(&[1, 1, 1, 1]).derivative(), Some(p(&[1, 2, 3])));
    assert_eq!(p(&[4]).derivative(), Some(Poly::zero()));
    assert_eq!(p(&[1, 0, 1]).eval(&r(1, 2)), Some(r(5, 4)));
    assert_eq!(Poly::zero().eval(&r(3, 1)), Some(r(0, 1)));
}

#[test]
fn past_the_bound_is_none_never_wrong() {
    // a coefficient of MAX_BITS bits (2^32767), where i128 used to stop at 2^127
    let top = Rational::integer(2).pow(MAX_BITS as i32 - 1).unwrap();
    let big = Poly::new(vec![top.clone(), Rational::ONE]).unwrap();
    assert_eq!(big.checked_add(&big), None);
    assert_eq!(big.checked_mul(&big), None);
    assert_eq!(big.checked_scale(&r(4, 1)), None);
    assert_eq!(big.eval(&top), None);
    // what overflowed i128 fits now
    let was_too_big = p(&[i128::MAX / 2 + 1, 1]);
    let doubled = was_too_big.checked_add(&was_too_big).unwrap();
    assert_eq!(doubled.coeffs()[0], Rational::integer(2).pow(127).unwrap());
    let huge = p(&[0, i128::MAX]);
    assert_eq!(huge.checked_mul(&huge).map(|q| q.coeffs()[2].numer().bits()), Some(254));
}

#[test]
fn division_with_remainder() {
    // x³ − 2x² − 4 = (x − 3)(x² + x + 3) + 5
    let (q, rem) = p(&[-4, 0, -2, 1]).div_rem(&p(&[-3, 1])).unwrap();
    assert_eq!((q, rem), (p(&[3, 1, 1]), p(&[5])));
    // rationals divide: (x² + 1)/(2x) = x/2, remainder 1
    let (q, rem) = p(&[1, 0, 1]).div_rem(&p(&[0, 2])).unwrap();
    assert_eq!((q, rem), (Poly::new(vec![r(0, 1), r(1, 2)]).unwrap(), p(&[1])));
    // exact division
    assert_eq!(p(&[-1, 0, 1]).div_rem(&p(&[1, 1])), Some((p(&[-1, 1]), Poly::zero())));
    // a lower degree divides 0 times
    assert_eq!(p(&[1, 1]).div_rem(&p(&[0, 0, 1])), Some((Poly::zero(), p(&[1, 1]))));
    assert_eq!(Poly::zero().div_rem(&p(&[1, 1])), Some((Poly::zero(), Poly::zero())));
    // by a number
    assert_eq!(p(&[2, 4]).div_rem(&p(&[2])), Some((p(&[1, 2]), Poly::zero())));
    // by zero
    assert_eq!(p(&[1, 1]).div_rem(&Poly::zero()), None);
}

#[test]
fn content_and_primitive_part() {
    let half = |coeffs: &[(i128, i128)]| Poly::new(coeffs.iter().map(|&(n, d)| r(n, d)).collect()).unwrap();
    assert_eq!(p(&[6, 4]).primitive(), Some((r(2, 1), p(&[3, 2]))));
    assert_eq!(p(&[-6, -4]).primitive(), Some((r(-2, 1), p(&[3, 2]))), "the lead is made positive");
    assert_eq!(p(&[4, -6]).primitive(), Some((r(-2, 1), p(&[-2, 3]))));
    // x/2 + 1/3 = (1/6)(3x + 2)
    assert_eq!(half(&[(1, 3), (1, 2)]).primitive(), Some((r(1, 6), p(&[2, 3]))));
    // 2x/3 + 4/9 = (2/9)(3x + 2)
    assert_eq!(half(&[(4, 9), (2, 3)]).primitive(), Some((r(2, 9), p(&[2, 3]))));
    assert_eq!(p(&[-5]).primitive(), Some((r(-5, 1), p(&[1]))));
    assert_eq!(Poly::zero().primitive(), Some((r(0, 1), Poly::zero())));
}

#[test]
fn greatest_common_divisor() {
    // (x − 1)(x + 2) and (x − 1)(x − 3)
    let (a, b) = (p(&[-2, 1, 1]), p(&[3, -4, 1]));
    assert_eq!(a.gcd(&b), Some(p(&[-1, 1])));
    // primitive whatever the inputs' contents: 6(x − 1) and 4(x − 1)(x + 1)
    assert_eq!(p(&[-6, 6]).gcd(&p(&[-4, 0, 4])), Some(p(&[-1, 1])));
    // with fractions, and a negative lead: −(x − 1/2) is −(1/2)(2x − 1)
    assert_eq!(Poly::new(vec![r(1, 2), r(-1, 1)]).unwrap().gcd(&p(&[-1, 2])), Some(p(&[-1, 2])));
    // nothing in common: 1
    assert_eq!(p(&[1, 0, 1]).gcd(&p(&[-1, 1])), Some(p(&[1])));
    // with zero
    assert_eq!(p(&[2, 2]).gcd(&Poly::zero()), Some(p(&[1, 1])));
    assert_eq!(Poly::zero().gcd(&p(&[2, 2])), Some(p(&[1, 1])));
    assert_eq!(Poly::zero().gcd(&Poly::zero()), Some(Poly::zero()));
    // a repeated factor: gcd((x + 1)³, (x + 1)²(x − 1)) is (x + 1)²
    assert_eq!(p(&[1, 3, 3, 1]).gcd(&p(&[-1, -1, 1, 1])), Some(p(&[1, 2, 1])));
}

/// Small numbers from a fixed seed, −9..=9 (a linear congruential generator: the tests
/// stay the same run to run).
fn small_numbers(seed: u64) -> impl FnMut() -> i128 {
    let mut s = seed;
    move || {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((s >> 33) % 19) as i128 - 9
    }
}

/// A polynomial of exactly this degree with small coefficients from `next`.
fn random_poly(degree: usize, next: &mut impl FnMut() -> i128) -> Poly {
    let mut c: Vec<i128> = (0..=degree).map(|_| next()).collect();
    if c[degree] == 0 {
        c[degree] = 1;
    }
    p(&c)
}

#[test]
fn gcds_past_euclids_reach_come_out_exact() {
    // O4b (docs/design/numbers.md): Euclid over fractions overflowed i128 on these (degree
    // 7 cofactors once in 200, degree 8 in 4 of 10); the gcd works modulo primes now.
    let g = p(&[1, 1, 1]); // x² + x + 1
    let u = p(&[7, 9, -5, -6, -2, -6, -7, 8]);
    let v = p(&[7, -3, -2, 5, -4, 2, -9, -7]);
    let (a, b) = (u.checked_mul(&g).unwrap(), v.checked_mul(&g).unwrap());
    assert_eq!(a.gcd(&b), Some(g.clone()), "degree 7 cofactors");
    // cofactors up to degree 14, a planted factor of degree 3: always found exactly
    let planted = p(&[-1, 0, 2, 3]);
    let mut next = small_numbers(12345);
    for degree in 8..=14 {
        for _ in 0..10 {
            let (u, v) = (random_poly(degree, &mut next), random_poly(degree, &mut next));
            let (a, b) = (u.checked_mul(&planted).unwrap(), v.checked_mul(&planted).unwrap());
            let found = a.gcd(&b).unwrap_or_else(|| panic!("gcd of degree {} cofactors gave up", degree));
            // the cofactors themselves may share a factor, so the gcd is a multiple of the planted one
            assert_eq!(found, u.gcd(&v).unwrap().checked_mul(&planted).unwrap().primitive().unwrap().1);
        }
    }
}

#[test]
fn an_unlucky_prime_never_makes_a_gcd_wrong() {
    // The first prime used is 2³¹ − 1. Modulo it, x − 1 and x − 1 − (2³¹ − 1) are the
    // same polynomial, so the gcd there has degree 1; the true gcd is 1.
    let first = 2_147_483_647;
    assert_eq!(p(&[-1, 1]).gcd(&p(&[-1 - first, 1])), Some(p(&[1])));
    // a lead the prime divides (the degree drops there): that prime is skipped
    let a = p(&[1, first]).checked_mul(&p(&[2, 1])).unwrap(); // (2³¹ − 1)x + 1, times x + 2
    let b = p(&[2, 1]).checked_mul(&p(&[-3, 1])).unwrap(); // (x + 2)(x − 3)
    assert_eq!(a.gcd(&b), Some(p(&[2, 1])));
    // common factors whose coefficients need more than one prime to rebuild
    let big = p(&[-3_000_000_000_007, 1_000_000_000_001]);
    let (a, b) = (big.checked_mul(&p(&[1, 1])).unwrap(), big.checked_mul(&p(&[-1, 1])).unwrap());
    assert_eq!(a.gcd(&b), Some(big));
}

#[test]
fn square_free_parts() {
    let sf = |content: i128, parts: &[&[i128]]| SquareFree {
        content: r(content, 1),
        parts: parts.iter().map(|c| p(c)).collect(),
    };
    // (x − 1)³(x + 2) = s₁·s₂²·s₃³ with s₁ = x + 2, s₂ = 1, s₃ = x − 1
    let q = p(&[-1, 3, -3, 1]).checked_mul(&p(&[2, 1])).unwrap();
    assert_eq!(q.square_free(), Some(sf(1, &[&[2, 1], &[1], &[-1, 1]])));
    // already square-free
    assert_eq!(p(&[-1, 0, 1]).square_free(), Some(sf(1, &[&[-1, 0, 1]])));
    // 4x² − 4x + 1 = (2x − 1)²
    assert_eq!(p(&[1, -4, 4]).square_free(), Some(sf(1, &[&[1], &[-1, 2]])));
    // the content comes out: −2x⁵ = −2·x⁵
    assert_eq!(p(&[0, 0, 0, 0, 0, -2]).square_free(), Some(sf(-2, &[&[1], &[1], &[1], &[1], &[0, 1]])));
    // x(x − 1)²(x + 1)²: x once, x² − 1 twice
    let q = p(&[0, 1]).checked_mul(&p(&[-1, 0, 1])).unwrap().checked_mul(&p(&[-1, 0, 1])).unwrap();
    assert_eq!(q.square_free(), Some(sf(1, &[&[0, 1], &[-1, 0, 1]])));
    // an irreducible quadratic squared
    let q = p(&[1, 0, 1]).checked_mul(&p(&[1, 0, 1])).unwrap();
    assert_eq!(q.square_free(), Some(sf(1, &[&[1], &[1, 0, 1]])));
    // numbers have no parts
    assert_eq!(p(&[-3]).square_free(), Some(sf(-3, &[])));
    assert_eq!(Poly::zero().square_free(), Some(sf(0, &[])));
}

// ---- I3b: any field, subresultants and resultants -----------------------------------

#[test]
fn resultants_say_whether_there_is_a_common_root() {
    // x² + 1 and x − 2 share no root: res = (−1)^2·(2² + 1) = 5
    assert_eq!(p(&[1, 0, 1]).resultant(&p(&[-2, 1])), Some(r(5, 1)));
    assert_eq!(p(&[-2, 1]).resultant(&p(&[1, 0, 1])), Some(r(5, 1)));
    // x² − 1 and x − 1 share 1
    assert_eq!(p(&[-1, 0, 1]).resultant(&p(&[-1, 1])), Some(r(0, 1)));
    // a number: res(a, c) = c^deg a
    assert_eq!(p(&[1, 2, 3]).resultant(&p(&[2])), Some(r(4, 1)));
    // with 0: 0
    assert_eq!(p(&[1, 1]).resultant(&Poly::zero()), Some(r(0, 1)));
    // against Sylvester's determinant, degrees in both orders
    let (a, b) = (p(&[3, -1, 4, 1, -5, 9]), p(&[2, 6, -5, 3]));
    assert_eq!(a.resultant(&b).unwrap(), resultant_by_sylvester(&a, &b));
    assert_eq!(b.resultant(&a).unwrap(), resultant_by_sylvester(&b, &a));
}

#[test]
fn the_subresultant_sequence_is_the_subresultants() {
    // Knuth's example (TAOCP vol. 2, §4.6.1), whose Euclid remainders over ℚ grow fast
    let a = p(&[-5, 2, 8, -3, -3, 0, 1, 0, 1]);
    let b = p(&[21, -9, -4, 0, 5, 0, 3]);
    let found = a.subresultants(&b).unwrap();
    let printed: Vec<String> = found.sequence.iter().map(|q| printed(q, "x")).collect();
    assert_eq!(
        printed[2..],
        ["15*x^4 - 3*x^2 + 9", "65*x^2 + 125*x - 245", "9326*x - 12300", "260708"],
        "{printed:?}"
    );
    // each Rᵢ₊₁ is S at one below Rᵢ's degree (the fundamental theorem, Bronstein §1.5)
    for w in found.sequence.windows(2).skip(1) {
        let j = w[0].degree().unwrap() - 1;
        assert_eq!(w[1], subresultant_by_determinants(&a, &b, j), "S_{j}");
    }
    assert_eq!(found.resultant, resultant_by_sylvester(&a, &b));
    // the last one is the gcd, up to a constant
    let shared = p(&[1, 1, 1]); // x² + x + 1
    let (a, b) = (shared.checked_mul(&p(&[-3, 0, 2])).unwrap(), shared.checked_mul(&p(&[5, 1])).unwrap());
    let found = a.subresultants(&b).unwrap();
    assert_eq!(found.sequence.last().unwrap().monic(), shared.monic());
    assert_eq!(found.resultant, r(0, 1));
}

#[test]
fn polynomials_modulo_a_prime() {
    use mathcore::{Field, ModP};
    let p7 = |coeffs: &[u64]| Poly::new(coeffs.iter().map(|&c| ModP::new(c, 7)).collect()).unwrap();
    // x² − 1 = (x − 1)(x + 1) and x² + 5x + 6 = (x + 2)(x + 3) ≡ (x + 2)(x − 4): over ℚ no
    // common factor; modulo 7, x + 6 ≡ x − 1 and x + 3 ≡ x − 4, still none, but x² + 5x + 6
    // and x² + 3x + 2 = (x + 1)(x + 2) share x + 2
    assert_eq!(p7(&[6, 0, 1]).monic_gcd(&p7(&[6, 5, 1])), Some(p7(&[1])));
    assert_eq!(p7(&[6, 5, 1]).monic_gcd(&p7(&[2, 3, 1])), Some(p7(&[2, 1])));
    // 2x + 1 divided by 3: 3·(3x + 5) = 9x + 15 ≡ 2x + 1
    assert_eq!(p7(&[1, 2]).div_rem(&p7(&[3])), Some((p7(&[5, 3]), Poly::zero())));
    // the derivative of x⁷ is 7x⁶ ≡ 0
    assert!(p7(&[0, 0, 0, 0, 0, 0, 0, 1]).derivative().unwrap().is_zero());
    // a resultant modulo 7 is the resultant over ℚ, reduced: res(x² + 1, x − 2) = 5
    assert_eq!(p7(&[1, 0, 1]).resultant(&p7(&[5, 1])), Some(ModP::new(5, 7)));
    assert!(ModP::new(3, 7).checked_div(&ModP::new(0, 7)).is_none());
}

#[test]
fn half_extended_euclid_and_bezout() {
    // a = x² − 1, b = x − 1: the monic gcd is x − 1, and s·a ≡ g (mod b)
    let (a, b) = (p(&[-1, 0, 1]), p(&[-1, 1]));
    let (s, g) = a.half_gcdex(&b).unwrap();
    assert_eq!(g, p(&[-1, 1]));
    assert!(s.checked_mul(&a).unwrap().checked_sub(&g).unwrap().div_rem(&b).unwrap().1.is_zero());
    // a = 0 has no gcd to give
    assert_eq!(Poly::<Rational>::zero().half_gcdex(&b), None);
    // s·a + t·b = c with deg s < deg b: (x + 1)·½ − (x − 1)·½ = 1
    let (a, b) = (p(&[1, 1]), p(&[-1, 1]));
    let c = p(&[1]);
    let (s, t) = a.solve_bezout(&b, &c).unwrap();
    assert_eq!(s, Poly::constant(r(1, 2)));
    assert_eq!(s.checked_mul(&a).unwrap().checked_add(&t.checked_mul(&b).unwrap()).unwrap(), c);
    // a multiple of the gcd works too: c = x − 1 with a = x² − 1, b = x − 1 (gcd x − 1)
    let (a, b, c) = (p(&[-1, 0, 1]), p(&[-1, 1]), p(&[-1, 1]));
    let (s, t) = a.solve_bezout(&b, &c).unwrap();
    assert!(s.degree() < b.degree());
    assert_eq!(s.checked_mul(&a).unwrap().checked_add(&t.checked_mul(&b).unwrap()).unwrap(), c);
    // c = 1 isn't a multiple of x − 1: no solution
    assert_eq!(a.solve_bezout(&b, &p(&[1])), None);
}

#[test]
fn pseudo_remainders() {
    // lead(b)^(da − db + 1)·a = 2²(x² + 1) = 4x² + 4, divided by 2x: remainder 4
    assert_eq!(p(&[1, 0, 1]).pseudo_rem(&p(&[0, 2])), Some(p(&[4])));
    // a lower than b in degree: a itself; a = 0: 0; b = 0: nothing
    assert_eq!(p(&[1, 1]).pseudo_rem(&p(&[0, 0, 1])), Some(p(&[1, 1])));
    assert_eq!(Poly::<Rational>::zero().pseudo_rem(&p(&[1, 1])), Some(Poly::zero()));
    assert_eq!(p(&[1, 1]).pseudo_rem(&Poly::zero()), None);
}

#[test]
fn interpolation_through_points() {
    // x² − x + 3 through x = 0, 1, 2: 3, 3, 5
    let points =
        |xs: &[i128], ys: &[i128]| xs.iter().zip(ys).map(|(&x, &y)| (r(x, 1), r(y, 1))).collect::<Vec<_>>();
    assert_eq!(Poly::interpolate(&points(&[0, 1, 2], &[3, 3, 5])), Some(p(&[3, -1, 1])));
    // fewer points than the degree's: the lowest-degree one through them
    assert_eq!(Poly::interpolate(&points(&[1, 2], &[2, 2])), Some(p(&[2])));
    // fractions at fractional points; none; the same x twice
    assert_eq!(Poly::interpolate(&[(r(1, 2), r(1, 3))]), Some(Poly::constant(r(1, 3))));
    assert_eq!(Poly::<Rational>::interpolate(&[]), Some(Poly::zero()));
    assert_eq!(Poly::interpolate(&points(&[1, 1], &[2, 3])), None);
}
