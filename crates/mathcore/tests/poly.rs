//! Polynomials in one variable (Track C, C2b): the examples. The laws they follow for every
//! input are property tests in properties.rs; hostile sizes are in stress.rs.

use mathcore::{Canon, Poly, Rational, SquareFree, parse};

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
    assert_eq!(Poly::zero().degree(), None);
    assert_eq!(Poly::zero().lead(), None);
    assert_eq!(p(&[5]).degree(), Some(0));
    assert_eq!(p(&[-1, 0, 3]).degree(), Some(2));
    assert_eq!(p(&[-1, 0, 3]).lead(), Some(r(3, 1)));
    assert_eq!(Poly::constant(r(0, 1)), Poly::zero());
}

#[test]
fn the_degree_is_bounded() {
    let mut coeffs = vec![r(0, 1); Poly::MAX_DEGREE];
    coeffs.push(r(1, 1));
    assert!(Poly::new(coeffs.clone()).is_some(), "degree MAX_DEGREE is allowed");
    coeffs.push(r(1, 1));
    assert_eq!(Poly::new(coeffs), None);
    // trailing zeros don't count
    let mut padded = vec![r(1, 1)];
    padded.extend(vec![r(0, 1); 2 * Poly::MAX_DEGREE]);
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
    assert_eq!(a.checked_scale(r(1, 2)), Some(Poly::new(vec![r(1, 2), r(1, 2)]).unwrap()));
    assert_eq!(a.checked_scale(r(0, 1)), Some(Poly::zero()));
    assert_eq!(p(&[1, 1, 1, 1]).derivative(), Some(p(&[1, 2, 3])));
    assert_eq!(p(&[4]).derivative(), Some(Poly::zero()));
    assert_eq!(p(&[1, 0, 1]).eval(r(1, 2)), Some(r(5, 4)));
    assert_eq!(Poly::zero().eval(r(3, 1)), Some(r(0, 1)));
}

#[test]
fn overflow_is_none_never_wrong() {
    let big = p(&[i128::MAX / 2 + 1, 1]);
    assert_eq!(big.checked_add(&big), None);
    assert_eq!(big.checked_mul(&big), None);
    assert_eq!(big.checked_scale(r(4, 1)), None);
    assert_eq!(big.eval(r(i128::MAX / 2 + 1, 1)), None, "2^126 + 2^126 is past i128");
    // a coefficient past i128 halfway through, cancelled at the end, is still refused
    let huge = p(&[0, i128::MAX]);
    assert_eq!(huge.checked_mul(&p(&[1, 1])).map(|q| q.degree()), Some(Some(2)));
    assert_eq!(huge.checked_mul(&huge), None);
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
