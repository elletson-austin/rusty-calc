//! Exact and approximate numbers in expressions (Track C, C1b): the examples.

use mathcore::{BinOp, Constant, Expr, Number, Rational, compile, diff, free_vars, parse, simplify};

fn exact(num: i128, den: i128) -> Expr {
    Expr::Num(Number::Exact(Rational::new(num, den).unwrap()))
}

fn approx(x: f64) -> Expr {
    Expr::Num(Number::Approx(x))
}

fn simplified(text: &str) -> Expr {
    simplify(&parse(text).unwrap()).expr
}

/// `text` worked out to one number.
fn simplified_number(text: &str) -> Number {
    match simplified(text) {
        Expr::Num(n) => n,
        other => panic!("{text} isn't one number: {other}"),
    }
}

#[test]
fn typed_decimals_are_exact() {
    assert_eq!(parse("0.1"), Ok(exact(1, 10)));
    assert_eq!(parse("2.50"), Ok(exact(5, 2)));
    assert_eq!(parse("-0.75"), Ok(exact(-3, 4)));
    assert_eq!(parse("1e20"), Ok(exact(100_000_000_000_000_000_000, 1)));
    assert_eq!(parse("1e-20"), Ok(exact(1, 100_000_000_000_000_000_000)));
}

#[test]
fn literals_past_the_bound_are_approximate() {
    // exact up to MAX_BITS (I3a): 10^300 and 10^-400 are exact, 10^10000 isn't
    assert_eq!(parse("1e300").map(|e| e.to_string()).as_deref(), Ok("1e300"));
    assert!(matches!(parse("1e300"), Ok(Expr::Num(Number::Exact(_)))));
    assert!(matches!(parse("1e-400"), Ok(Expr::Num(Number::Exact(_)))));
    assert!(matches!(parse("1e400"), Ok(Expr::Num(Number::Exact(_)))));
    assert_eq!(parse("1e-10000"), Ok(approx(0.0)));
    assert!(parse("1e10000").unwrap_err().message.contains("too large"));
}

#[test]
fn an_integer_over_an_integer_reads_as_one_number() {
    assert_eq!(parse("1/3"), Ok(exact(1, 3)));
    assert_eq!(parse("6/3"), Ok(Expr::int(2)));
    assert_eq!(parse("-1/3"), Ok(exact(-1, 3)));
    assert_eq!(parse("-(1/3)"), Ok(exact(-1, 3)));
    assert_eq!(parse("1/-3"), Ok(exact(-1, 3)));
    // but only an integer over an integer, as the precedence groups them
    assert_eq!(parse("1/0"), Ok(Expr::bin(BinOp::Div, Expr::int(1), Expr::int(0))));
    assert_eq!(parse("x/3"), Ok(Expr::bin(BinOp::Div, Expr::var("x"), Expr::int(3))));
    assert_eq!(parse("0.5/2"), Ok(Expr::bin(BinOp::Div, exact(1, 2), Expr::int(2))));
    assert_eq!(
        parse("2^1/3"),
        Ok(Expr::bin(BinOp::Div, Expr::bin(BinOp::Pow, Expr::int(2), Expr::int(1)), Expr::int(3)))
    );
    assert_eq!(parse("1/3/2"), Ok(Expr::bin(BinOp::Div, exact(1, 3), Expr::int(2))));
}

#[test]
fn approx_marks_numbers_approximate() {
    assert_eq!(parse("approx(0.1)"), Ok(approx(0.1)));
    assert_eq!(parse("approx(1/3)"), Ok(approx(1.0 / 3.0)));
    assert_eq!(parse("approx(sqrt(2))"), Ok(approx(std::f64::consts::SQRT_2)));
    assert_eq!(parse("approx(pi)"), Ok(approx(std::f64::consts::PI)));
    assert_eq!(parse("approx(2 + 3)"), Ok(approx(5.0)));
    assert_eq!(parse("approx(x/3)"), Ok(Expr::bin(BinOp::Div, Expr::var("x"), approx(3.0))));
    assert_eq!(parse("approx(x)"), Ok(Expr::var("x")));
    assert_eq!(parse("approx(approx(0.5))"), Ok(approx(0.5)));
    assert!(parse("approx(1, 2)").is_err());
    assert!(parse("approx(1/0)").is_ok()); // undefined stays as it is: 1/approx(0)
}

#[test]
fn pi_and_e_are_symbols() {
    assert_eq!(parse("pi"), Ok(Expr::Const(Constant::Pi)));
    assert_eq!(parse("e"), Ok(Expr::Const(Constant::E)));
    assert_eq!(parse("2pi").unwrap().to_string(), "2*pi");
    assert!(free_vars(&parse("pi*e").unwrap()).is_empty());
    assert_eq!(compile(&parse("pi").unwrap(), &[]).unwrap().eval(&[]), std::f64::consts::PI);
    assert_eq!(compile(&parse("e").unwrap(), &[]).unwrap().eval(&[]), std::f64::consts::E);
    assert_eq!(diff(&parse("sin(pi*x)").unwrap(), "x").unwrap().to_string(), "pi*cos(pi*x)");
    // ln(e) is exactly 1 (C3: what ∫ eˣ/(1 + eˣ) left behind); once `ln(e)*e^x`
    assert_eq!(diff(&parse("e^x").unwrap(), "x").unwrap().to_string(), "e^x");
    assert_eq!(simplified("ln(e)"), Expr::int(1));
    assert_eq!(simplified("pi - pi"), Expr::int(0)); // equal trees cancel already
}

#[test]
fn printing_numbers() {
    let printed = |text: &str| parse(text).unwrap().to_string();
    assert_eq!(printed("0.5"), "0.5");
    assert_eq!(printed("1/3"), "1/3");
    assert_eq!(printed("-1/3"), "-1/3");
    assert_eq!(printed("x/(1/3)"), "x/(1/3)");
    assert_eq!(printed("(1/3)^x"), "(1/3)^x");
    assert_eq!(printed("x^(1/3)"), "x^(1/3)");
    assert_eq!(printed("x^(-1/3)"), "x^(-1/3)");
    assert_eq!(printed("1/3*x"), "1/3*x");
    assert_eq!(printed("x*(1/3)"), "x*(1/3)");
    assert_eq!(printed("1e20"), "1e20");
    assert_eq!(printed("1.5e-20"), "1.5e-20");
    assert_eq!(printed("123456.789"), "123456.789");
    assert_eq!(printed("1000000000000000"), "1000000000000000");
    assert_eq!(printed("approx(0.1)"), "approx(0.1)");
    assert_eq!(printed("approx(-2)"), "approx(-2)");
    assert_eq!(printed("1e300"), "1e300"); // exact since I3a
    // a decimal only with at most 38 significant digits: 1/2^126 has 89
    let tiny = Number::Exact(Rational::new(1, 1 << 126).unwrap());
    assert_eq!(tiny.to_string(), "1/85070591730234615865843651857942052864");
    assert_eq!(parse(&tiny.to_string()), Ok(Expr::Num(tiny.clone())));
    assert_eq!(parse(&format!("x^({tiny})")).unwrap().to_string(), format!("x^({tiny})"));
    assert_eq!(
        Number::Exact(Rational::new(1, 1 << 40).unwrap()).to_string(),
        "9.094947017729282379150390625e-13"
    );
}

#[test]
fn big_exact_numbers_print_with_every_digit() {
    // Todos.md "exact integers past ~15 digits print as floats": since I3a (Integer, Rational)
    // nothing exact goes through f64 on its way to text. A whole number prints in full (the
    // user's call, 2026-12-25), a round one in scientific notation, and a fraction as
    // numerator/denominator.
    let printed = |text: &str| parse(text).unwrap().to_string();
    let digits = |n: &str| match parse(n).unwrap() {
        Expr::Num(Number::Exact(q)) => q,
        other => panic!("{n} isn't an exact number: {other}"),
    };
    for text in [
        "12345678901234567",
        "123456789012345678",
        "12345678901234567890123456789",
        "123456789012345678901234567890123456789012345678901234567890",
        "-98765432109876543210987654321",
    ] {
        let q = digits(text);
        let shown = Number::Exact(q.clone()).to_string();
        assert_eq!(digits(&shown), q, "{text} printed as {shown}");
        assert_eq!(parse(&format!("x + {shown}")).unwrap().to_string(), format!("x + {shown}"));
    }
    assert_eq!(printed("123456789012345678901234567890"), "123456789012345678901234567890");
    assert_eq!(
        printed("123456789012345678901234567891/123456789012345678901234567890"),
        "123456789012345678901234567891/123456789012345678901234567890"
    );
    // arithmetic on them keeps every digit
    assert_eq!(simplified_number("12345678901234567890 + 1").to_string(), "12345678901234567891");
    let product = simplified_number("123456789012345678901234567890 * 98765432109876543210");
    assert_eq!(
        digits(&product.to_string()),
        match &product {
            Number::Exact(q) => q.clone(),
            Number::Approx(x) => panic!("a product of exact numbers is exact, not approx({x})"),
        }
    );
    assert_eq!(
        simplified_number("123456789012345678901234567890 * 98765432109876543210 / 98765432109876543210")
            .to_string(),
        "123456789012345678901234567890"
    );
}

#[test]
fn whole_numbers_print_in_full_unless_they_are_round() {
    let printed = |text: &str| simplified_number(text).to_string();
    // 19! and 20! end in zeros, but aren't round: under half their digits
    assert_eq!(printed("121645100408832000"), "121645100408832000");
    assert_eq!(printed("2432902008176640000"), "2432902008176640000");
    assert_eq!(printed("2^64"), "18446744073709551616");
    assert_eq!(printed("-(2^64)"), "-18446744073709551616");
    assert_eq!(printed("10^16 + 1"), "10000000000000001");
    // round: more than half the digits are zeros at the end
    assert_eq!(printed("10^16"), "1e16");
    assert_eq!(printed("-3*10^38"), "-3e38");
    assert_eq!(printed("1.5e20"), "1.5e20");
    assert_eq!(printed("6.02214076e23"), "6.02214076e23");
    // up to 16 digits nothing is shortened
    assert_eq!(printed("10^15"), "1000000000000000");
    // exactly half (9 of 18), and one more zero
    assert_eq!(printed("123456789*10^9"), "123456789000000000");
    assert_eq!(printed("123456789*10^10"), "1.23456789e18");
    // a decimal that isn't whole is as before
    assert_eq!(printed("1/2^40"), "9.094947017729282379150390625e-13");
}

#[test]
fn exact_arithmetic_folds_exactly() {
    assert_eq!(simplified("0.1 + 0.2 - 0.3"), Expr::int(0));
    assert_eq!(simplified("1/3 + 1/6"), exact(1, 2));
    assert_eq!(simplified("2^-1"), exact(1, 2));
    assert_eq!(simplified("(2/3)^2"), exact(4, 9));
    assert_eq!(simplified("0^0"), Expr::int(1));
    // exact powers work out up to MAX_BITS (I3a); past it, one stays as written, still exact
    assert_eq!(simplified("2^100").to_string(), "1267650600228229401496703205376");
    let two_to_1000 = simplified("2^1000").to_string();
    assert!(
        two_to_1000.starts_with("10715086071862673209484250490600018105614") && two_to_1000.len() == 302,
        "{two_to_1000}"
    );
    assert_eq!(simplified(&two_to_1000), simplified("2^1000"), "and it reads back");
    assert_eq!(simplified("2^100000").to_string(), "2^100000");
    // unless it never grows: 0, 1 and -1 to any power
    assert_eq!(simplified("1^8589934592"), Expr::int(1));
    assert_eq!(simplified("(-1)^8589934593"), Expr::int(-1));
    assert_eq!(simplified("0^8589934592"), Expr::int(0));
    // a non-whole power of an exact number isn't a fraction: it stays, and prints as one
    assert_eq!(simplified("2^0.5").to_string(), "sqrt(2)");
    // (its whole part comes out, as √(1/2) is √2/2)
    assert_eq!(simplified("2^(-1/4)").to_string(), "2^(3/4)/2");
    // unless the base is a perfect power of the denominator: the root is exact
    for (text, value) in [
        ("16^(1/4)", "2"),
        ("1^(1/4)", "1"),
        ("0^(1/3)", "0"),
        ("4^(1/2)", "2"),
        ("8^(1/3)", "2"),
        ("32^(1/5)", "2"),
        ("81^(3/4)", "27"),
        ("16^(-1/4)", "0.5"),
        ("(8/27)^(2/3)", "4/9"),
        ("0.25^0.5", "0.5"),
        ("(10^40)^(1/4)", "10^10"),
        ("(7^20)^(1/10)", "49"),
    ] {
        assert_eq!(simplified(text), simplified(value), "{text}");
    }
    // a half power is a square root
    for (text, root) in [("12^(1/2)", "2*sqrt(3)"), ("(1/2)^(1/2)", "sqrt(2)/2"), ("0^(-1/2)", "1/0")] {
        assert_eq!(simplified(text).to_string(), root, "{text}");
    }
    // a negative base and a root that isn't whole stay written
    for text in ["(-8)^(1/3)", "2^(1/4)", "9^(1/3)"] {
        assert!(matches!(simplified(text), Expr::Bin(BinOp::Pow, ..)), "{text}: {}", simplified(text));
    }
    assert_eq!(simplified("1/0").to_string(), "1/0");
    assert_eq!(simplified("0^-1").to_string(), "1/0"); // the canonical form prints it as a division
}

#[test]
fn trig_functions_at_multiples_of_a_quarter_and_a_sixth_of_pi_are_exact() {
    for (text, value) in [
        ("sin(pi/6)", "0.5"),
        ("cos(pi/3)", "0.5"),
        ("tan(pi/4)", "1"),
        ("cot(-pi/4)", "-1"),
        ("sin(pi/4)", "sqrt(2)/2"),
        ("sin(-pi/3)", "-sqrt(3)/2"),
        ("cos(5pi/6)", "-sqrt(3)/2"),
        ("tan(pi/6)", "sqrt(3)/3"),
        ("tan(2pi/3)", "-sqrt(3)"),
        ("sec(pi/4)", "sqrt(2)"),
        ("sec(pi/6)", "2*sqrt(3)/3"),
        ("csc(pi/3)", "2*sqrt(3)/3"),
        ("csc(7pi/6)", "-2"),
        ("sin(1000000000000000000000001*pi/6)", "0.5"),
        ("tan(pi/3) - sqrt(3)", "0"),
    ] {
        assert_eq!(simplified(text), simplified(value), "{text}");
    }
    assert_eq!(simplified("cos(pi/4)").to_string(), "sqrt(2)/2");
    // an approximate angle isn't an exact one
    assert!(simplified("sin(approx(1)*pi/6)").to_string().starts_with("sin("));
}

#[test]
fn approximate_is_catching() {
    assert_eq!(simplified("approx(0.1) + 0.2"), approx(0.1 + 0.2));
    assert_eq!(simplified("approx(2)^0.5"), approx(std::f64::consts::SQRT_2));
    assert_eq!(simplified("100000000000000000000*100000000000000000000").to_string(), "1e40"); // exact
    // past the bound is past f64 too (2^1024): no number holds it, so it stays a product
    assert!(matches!(simplified("10^9000*10^9000"), Expr::Bin(BinOp::Mul, ..)));
    // only an exact zero vanishes
    assert_eq!(simplified("0*x"), Expr::int(0));
    assert_eq!(simplified("approx(0)*x").to_string(), "approx(0)*x");
}

#[test]
fn number_fold_rules() {
    let int = Number::int;
    assert_eq!(Number::fold(BinOp::Div, &int(1), &int(0)), None);
    assert_eq!(Number::fold(BinOp::Pow, &int(0), &int(-1)), None);
    assert_eq!(Number::fold(BinOp::Pow, &int(-8), &Number::Exact(Rational::new(1, 3).unwrap())), None);
    assert_eq!(Number::fold(BinOp::Pow, &Number::Approx(-8.0), &Number::Approx(0.5)), None);
    assert_eq!(Number::fold(BinOp::Div, &Number::Approx(1.0), &int(0)), None);
    assert_eq!(Number::fold(BinOp::Add, &int(2), &int(3)), Some(int(5)));
    // an exact number past f64's range has no approximate value
    assert_eq!(Number::fold(BinOp::Mul, &int(2).approximate().unwrap(), &simplified_number("2^2000")), None);
    assert_eq!(simplified_number("2^2000").approximate(), None);
    assert!(int(3).is_exact() && !Number::Approx(3.0).is_exact());
    assert_eq!(Number::from_f64(0.1), Number::Exact(Rational::new(1, 10).unwrap()));
    assert_eq!(Number::from_f64(1e300).to_string(), "1e300");
    assert!(Number::from_f64(1e300).is_exact());
}

#[test]
fn trig_functions_at_multiples_of_half_pi_are_exact() {
    // what ∫₀^π sin²x left as sin(π)·cos(π) (I2)
    let printed = |text: &str| simplified(text).to_string();
    for (text, value) in [
        ("sin(pi)", "0"),
        ("cos(pi)", "-1"),
        ("sin(pi/2)", "1"),
        ("cos(3pi/2)", "0"),
        ("sin(-pi/2)", "-1"),
        ("cos(-7pi)", "-1"),
        ("tan(2pi)", "0"),
        ("sec(pi)", "-1"),
        ("csc(pi/2)", "1"),
        ("cot(pi/2)", "0"),
        ("sin(1000001*pi/2)", "1"),
    ] {
        assert_eq!(printed(text), value, "{text}");
    }
    // undefined there, or not a textbook angle: left as written
    for text in ["tan(pi/2)", "sec(pi/2)", "csc(pi)", "cot(0)", "sin(pi/12)", "sin(2)", "sin(pi + 1)"] {
        assert!(printed(text).contains('('), "{text}: {}", printed(text));
    }
}
