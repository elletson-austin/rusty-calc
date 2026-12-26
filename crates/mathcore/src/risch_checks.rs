//! Tests of the Risch algorithm's tower (I3d, docs/design/cas/i3-risch.md, "I3d decided"),
//! here at the top because they read text (`parse`, the top's) and evaluate (`numeric/`),
//! which `cas/` may use neither of. The tower is crate-private, so not in `tests/`.

use crate::lang::cause::Unread;
use crate::lang::expr::Var;
use proptest::prelude::*;

use crate::cas::risch::convert::{Undecided, to_expr, to_tower};
use crate::cas::risch::decided;
use crate::cas::risch::levels::Levels;
use crate::cas::risch::tower::Tower;
use crate::cas::simplify::{decided as guard_decided, simplify};
use crate::exact::Field;
use crate::lang::expr::{BinOp, Expr, Func};
use crate::numeric::compile::compile;
use crate::work_out::parse;

/// The tower of `text`, and its value written back: both checked against the original at
/// points (the written-back value must equal it wherever both are defined).
fn tower(text: &str) -> (Levels, Tower) {
    let f = parse(text).unwrap();
    let (levels, t) = to_tower(&f, "x").unwrap_or_else(|why| panic!("{text}: undecided: {why}"));
    let back = to_expr(&levels, &t);
    assert!(same_values(&f, &back, text) > 0, "{text}: never defined on (−3, 3)");
    (levels, t)
}

/// The symbols above x, each written out and simplified.
fn symbols(levels: &Levels) -> Vec<String> {
    (2..=levels.top()).map(|k| simplify(&to_expr(levels, &Tower::symbol(k))).to_string()).collect()
}

fn undecided(text: &str) -> Undecided {
    match to_tower(&parse(text).unwrap(), "x") {
        Ok((levels, _)) => panic!("{text}: read, with symbols {:?}", symbols(&levels)),
        Err(why) => why,
    }
}

/// f and g agree, relatively, at every point in (−3, 3) where both are finite and f can be
/// worked out in floats (`ill_conditioned`): how many such points there were.
fn same_values(f: &Expr, g: &Expr, text: &str) -> usize {
    let (cf, cg) = (compile(f, &["x"]).unwrap(), compile(g, &["x"]).unwrap());
    let mut compared = 0;
    for i in 0..60 {
        let x = -2.95 + 0.1 * f64::from(i) + 0.0123;
        let (a, b) = (cf.eval(&[x]), cg.eval(&[x]));
        if a.is_finite() && b.is_finite() && a.abs() < 1e12 && !ill_conditioned(f, x) {
            // terms ~10¹¹ that cancelled to a value ~1 carry rounding of 10⁻⁵ (the 20 000-case
            // run, 2026-12-03: e^(x²) at x = −2.94 is 5600, cubed in the derivative): what
            // the biggest term allows is allowed too
            let noise = 1e-14 * magnitude(f, x).max(magnitude(g, x));
            assert!((a - b).abs() <= 1e-9 * (1.0 + a.abs()) + noise, "{text} at x = {x}: {a} vs {g} = {b}");
            compared += 1;
        }
    }
    compared
}

/// The size of the biggest term of a sum in `e` at x: how big the parts that cancelled were
/// (the same idea as `magnitude` in tests/properties.rs, which this lib-internal test
/// module can't reach). Sums take the biggest term, products multiply, a quotient divides
/// by the divisor's value, an exponential scales by its argument's size; anything else is
/// its value.
fn magnitude(e: &Expr, x: f64) -> f64 {
    let value_of = |e: &Expr| compile(e, &["x"]).unwrap().eval(&[x]).abs();
    match e {
        Expr::Bin(BinOp::Add | BinOp::Sub, a, b) => magnitude(a, x).max(magnitude(b, x)),
        Expr::Neg(a) | Expr::Guarded(a, _) => magnitude(a, x),
        Expr::Bin(BinOp::Mul, a, b) => magnitude(a, x) * magnitude(b, x),
        Expr::Bin(BinOp::Div, a, b) => magnitude(a, x) / value_of(b),
        Expr::Call(Func::Exp, a) => value_of(e) * magnitude(a, x).max(1.0),
        Expr::Bin(BinOp::Pow, a, p) if matches!(**p, Expr::Num(_)) => {
            // an error δ in the base moves a^p by about |p|·|a|^(p−1)·δ
            let (base, p) = (value_of(a), value_of(p));
            let spread = p * base.powf(p - 1.0) * magnitude(a, x);
            if spread.is_finite() { value_of(e).max(spread) } else { value_of(e) }
        }
        Expr::Bin(BinOp::Pow, ..)
        | Expr::Call(..)
        | Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. } => value_of(e),
    }
}

/// Whether f has an atanh or acoth whose argument is within 10⁻⁵ of ±1 at x: there its
/// rounding (10⁻¹⁶) is multiplied by 1/(1 − u²), past the 10⁻⁹ `same_values` allows.
/// atanh(tanh(eˣ)) is eˣ, but at x = 2.56, tanh(13) is 1 − 10⁻¹¹ and the float is off in
/// the 7th digit (the 20 000-case run).
fn ill_conditioned(f: &Expr, x: f64) -> bool {
    let near_one = |u: &Expr| (1.0 - compile(u, &["x"]).unwrap().eval(&[x]).abs()).abs() < 1e-5;
    if let Expr::Call(Func::Atanh | Func::Acoth, u) = f
        && near_one(u)
    {
        return true;
    }
    crate::lang::expr::children(f).into_iter().any(|child| ill_conditioned(child, x))
}

#[test]
fn hidden_relations_are_found() {
    let count = |text: &str| symbols(&tower(text).0);
    // e^(2x) is (e^x)²; e^x is (e^(x/2))², read in either order (the second: a restart)
    assert_eq!(count("e^(2*x) + e^x"), ["e^x"]);
    assert_eq!(count("e^(x/2) + e^x").len(), 1);
    assert_eq!(count("e^x + e^(x/2)").len(), 1);
    assert_eq!(count("e^(x/3) + e^(x/2)").len(), 1); // both powers of e^(x/6)
    // ln(x²) is 2 ln x, either way round
    assert_eq!(count("ln(x^2) + ln(x)").len(), 1);
    assert_eq!(count("ln(x) + ln(x^2)"), ["ln(x)"]);
    assert_eq!(count("ln(x) + ln(abs(x))"), ["ln(x)"]); // ln|x| is ln x where both are defined
    assert_eq!(count("ln(-x) + ln(abs(x))"), ["ln(-x)"]); // ln(−x) = ln|x| + 0: −1 is no constant
    // they cancel down to x: a number of level 1 (the ln or exp read on the way stays in
    // the tower, unused, which changes nothing for what's integrated over it)
    let level = |text: &str| tower(text).1.level();
    assert_eq!(level("e^(ln(x))"), 1);
    assert_eq!(level("ln(e^x)"), 1);
    assert_eq!(level("e^(3*ln(x)) - x^3"), 0);
    // x·e^x, when e^x is there; new when it isn't
    assert_eq!(count("e^x * e^(x + ln(x))"), ["e^x", "ln(x)"]);
    assert_eq!(count("e^(x + ln(x))").len(), 2);
    // hyperbolic functions through one exp; atanh through logs
    assert_eq!(count("sinh(x)*cosh(x) + tanh(x)"), ["e^x"]);
    assert_eq!(count("sinh(2*x) + cosh(x)").len(), 1);
    assert_eq!(count("atanh(x)").len(), 2);
    assert_eq!(count("acoth(x) + ln(abs(x + 1))").len(), 2); // ln|x + 1| is one of acoth's
    // atan(−x) is −atan x
    assert_eq!(count("atan(x) + atan(-x) + atan(x)"), ["atan(x)"]);
    // new symbols, nothing hidden
    assert_eq!(count("e^(x^2)"), ["e^x^2"]);
    assert_eq!(count("1/ln(x)"), ["ln(x)"]);
    assert_eq!(count("e^(e^x)").len(), 2);
    assert_eq!(count("x^x").len(), 2); // ln x, then e^(x ln x)
    assert_eq!(count("e^(x+1)/x + ln(x)*atan(x)").len(), 3); // e^(x + 1) alone is fine
    assert!(count("(x^2 + 1)/(x - 3)").is_empty());
}

#[test]
fn what_isnt_decided_says_why() {
    assert_eq!(undecided("sin(x)"), Undecided::Trig(Func::Sin));
    assert_eq!(undecided("x*tan(x^2)"), Undecided::Trig(Func::Tan));
    assert_eq!(undecided("sqrt(x)"), Undecided::Root);
    assert_eq!(undecided("x^(1/2)"), Undecided::Root);
    assert_eq!(undecided("e^(ln(x)/2)"), Undecided::Root);
    assert_eq!(undecided("asin(x)"), Undecided::InverseWithRoot(Func::Asin));
    assert_eq!(undecided("abs(x)"), Undecided::Function(Unread::Func(Func::Abs)));
    assert_eq!(undecided("a*x"), Undecided::Letter(Var::literal("a")));
    assert!(matches!(undecided("pi*x"), Undecided::Constant(_)));
    assert_eq!(undecided("2^x"), Undecided::LnOf(Box::new(Expr::int(2))));
    // ln(2x) is read first, so ln x = ln(2x) − ln 2
    assert_eq!(
        undecided("ln(2*x) + ln(x)"),
        Undecided::Constant(Box::new(Expr::call(Func::Ln, Expr::int(2))))
    );
    assert!(matches!(undecided("ln(x) + ln(x^2/4)"), Undecided::Constant(_)));
    assert!(matches!(undecided("e^x + e^(x+1)"), Undecided::Constant(_)));
    assert!(matches!(undecided("e^(2)*x"), Undecided::Constant(_)));
    assert_eq!(undecided("approx(0.5)*x"), Undecided::Approximate);
    assert_eq!(undecided("atan(1/x) + atan(x)"), Undecided::Relation); // π/2·sign(x)
    // the reasons, as the message will give them
    assert_eq!(undecided("sin(x)").to_string(), "sin is a trig function, and those aren't decided yet");
    assert_eq!(
        undecided("2^x").to_string(),
        "the constant ln(2) isn't rational, and only rational constants are decided"
    );
}

/// An integrand made of x, small whole numbers, + − × ÷, whole powers, and the functions
/// the tower reads (e^, ln, atan, sinh, cosh, tanh, atanh).
fn integrand() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![Just("x".to_string()), (1i32..4).prop_map(|n| n.to_string())];
    leaf.prop_recursive(4, 24, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone(), prop::sample::select(vec!["+", "-", "*", "/"]))
                .prop_map(|(a, b, op)| format!("({a}) {op} ({b})")),
            (inner.clone(), 1i32..3).prop_map(|(a, n)| format!("({a})^{n}")),
            (inner.clone(), prop::sample::select(vec!["e^", "ln", "atan", "sinh", "cosh", "tanh", "atanh"]))
                .prop_map(|(a, f)| format!("{f}({a})")),
            (inner.clone(), 1i32..4).prop_map(|(a, n)| format!("e^(({a})/{n})")),
        ]
    })
}

/// A function of x and one ln(u) or atan(u), u rational in x: x, small whole numbers, that
/// symbol, + − × ÷ and whole powers. Its derivative has an elementary antiderivative (it).
fn primitive_function() -> impl Strategy<Value = String> {
    let symbol = (
        prop::sample::select(vec!["ln", "atan"]),
        prop::sample::select(vec!["x", "x + 1", "x^2 + 1", "2*x - 3", "1/x", "x/(x + 2)"]),
    )
        .prop_map(|(f, u)| format!("{f}({u})"));
    (symbol, Just(())).prop_flat_map(|(symbol, ())| {
        let leaf =
            prop_oneof![Just("x".to_string()), (1i32..4).prop_map(|n| n.to_string()), Just(symbol.clone())];
        let any = leaf.prop_recursive(3, 12, 2, |inner| {
            prop_oneof![
                (inner.clone(), inner.clone(), prop::sample::select(vec!["+", "-", "*", "/"]))
                    .prop_map(|(a, b, op)| format!("({a}) {op} ({b})")),
                (inner.clone(), 1i32..3).prop_map(|(a, n)| format!("({a})^{n}")),
            ]
        });
        // with the symbol at the top, so it doesn't cancel away (most did: rational, I3c's)
        let s = symbol.clone();
        let with_symbol = prop::sample::select(vec![
            s.clone(),
            format!("({s})^2"),
            format!("x*{s}"),
            format!("1/({s} + 2)"),
            format!("({s})/(x + 1)"),
        ]);
        (any, with_symbol, prop::sample::select(vec!["+", "*", "/"]))
            .prop_map(|(a, b, op)| format!("({a}) {op} ({b})"))
    })
}

/// A random function of x and two lns or atans (I3e2): the second over the first (ln(ln x),
/// atan(x·atan x)) or beside it (ln x·atan x), and kept at the top, as in
/// `primitive_function`.
fn tower_function() -> impl Strategy<Value = String> {
    let kind = || prop::sample::select(vec!["ln", "atan"]);
    let inner = prop::sample::select(vec!["x", "x + 1", "x^2 + 1", "1/x"]);
    let symbols = (kind(), inner, kind(), 0usize..6).prop_map(|(f, u, g, shape)| {
        let s = format!("{f}({u})");
        let v = match shape {
            0 => s.clone(),
            1 => format!("{s} + 2"),
            2 => format!("x*{s}"),
            3 => format!("({s})^2 + 1"),
            4 => format!("1/({s} + 3)"),
            _ => "x - 1".to_string(), // beside the first, not over it
        };
        (s.clone(), format!("{g}({v})"))
    });
    symbols.prop_flat_map(|(s, t)| {
        let leaf = prop_oneof![
            Just("x".to_string()),
            (1i32..4).prop_map(|n| n.to_string()),
            Just(s.clone()),
            Just(t.clone()),
        ];
        let any = leaf.prop_recursive(2, 8, 2, |inner| {
            prop_oneof![
                (inner.clone(), inner.clone(), prop::sample::select(vec!["+", "-", "*", "/"]))
                    .prop_map(|(a, b, op)| format!("({a}) {op} ({b})")),
                (inner.clone(), 1i32..3).prop_map(|(a, n)| format!("({a})^{n}")),
            ]
        });
        let with_symbol = prop::sample::select(vec![
            t.clone(),
            format!("({t})^2"),
            format!("x*{t}"),
            format!("{s}*{t}"),
            format!("1/({t} + 2)"),
            format!("({t})/(x + 1)"),
        ]);
        (any, with_symbol, prop::sample::select(vec!["+", "*", "/"]))
            .prop_map(|(a, b, op)| format!("({a}) {op} ({b})"))
    })
}

/// A random function of x and one e^u, u rational in x (I3f1), with the exp kept at the top
/// as in `primitive_function`, and its powers, negative ones too; or logs and atans of it,
/// whose derivatives have log parts (without them a planted bug in the log part went unseen).
fn exp_function() -> impl Strategy<Value = String> {
    let u = prop::sample::select(vec!["x", "x^2", "2*x - 3", "1/x", "x/(x + 2)", "-x", "x^3 - x"]);
    u.prop_flat_map(|u| {
        let t = format!("e^({u})");
        let leaf = prop_oneof![Just("x".to_string()), (1i32..4).prop_map(|n| n.to_string()), Just(t.clone())];
        let any = leaf.prop_recursive(3, 12, 2, |inner| {
            prop_oneof![
                (inner.clone(), inner.clone(), prop::sample::select(vec!["+", "-", "*", "/"]))
                    .prop_map(|(a, b, op)| format!("({a}) {op} ({b})")),
                (inner.clone(), 1i32..3).prop_map(|(a, n)| format!("({a})^{n}")),
            ]
        });
        let with_exp = prop::sample::select(vec![
            t.clone(),
            format!("({t})^2"),
            format!("x*{t}"),
            format!("1/({t} + 2)"),
            format!("({t})/(x + 1)"),
            format!("1/({t} + x)"),
            format!("x/{t}"),
            // logs and atans of it: their derivatives are over the exp alone, with log parts
            format!("ln({t} + 1)"),
            format!("3*ln({t} + x)"),
            format!("atan({t})"),
            format!("ln(({t})^2 + {t} + 1)/2"),
        ]);
        (any, with_exp, prop::sample::select(vec!["+", "*", "/"]))
            .prop_map(|(a, b, op)| format!("({a}) {op} ({b})"))
    })
}

/// A random function in a two-level tower with an exp in it (I3f2): an exp over a ln, atan or
/// exp, or a ln or atan over an exp, the top kept as in `exp_function`, with its log parts.
fn exp_tower_function() -> impl Strategy<Value = String> {
    let tower = prop::sample::select(vec![
        // (the lower level, the top built from it as {t})
        ("e^x", "e^({t})"),
        ("e^x", "e^({t} + x)"),
        ("ln(x)", "e^({t})"),
        ("ln(x)", "e^(x*{t})"),
        ("ln(x)", "e^(x + {t}/2)"),
        // residue 1 at x = 0: weak normalization
        ("ln(x)", "e^(x + {t})"),
        ("atan(x)", "e^({t})"),
        // an exp over an atan (I3g): a monomial of its own, not a relation
        ("atan(x)", "e^(2*{t} + x)"),
        ("atan(x)", "e^({t} - x)"),
        ("atan(x)", "e^(-{t})"),
        ("atan(x)", "e^({t}/2 + 1/x)"),
        ("atan(x^2 + 1)", "e^({t})"),
        ("e^(x^2)", "e^(1/({t} + 1))"),
        ("e^x", "ln({t} + x)"),
        ("e^x", "atan({t})"),
        ("e^(x^2)", "ln({t} + 1)"),
    ]);
    tower.prop_flat_map(|(low, top)| {
        let t = top.replace("{t}", low);
        let leaf = prop_oneof![
            Just("x".to_string()),
            (1i32..4).prop_map(|n| n.to_string()),
            Just(low.to_string()),
            Just(t.clone()),
        ];
        let any = leaf.prop_recursive(3, 12, 2, |inner| {
            prop_oneof![
                (inner.clone(), inner.clone(), prop::sample::select(vec!["+", "-", "*", "/"]))
                    .prop_map(|(a, b, op)| format!("({a}) {op} ({b})")),
                (inner.clone(), 1i32..3).prop_map(|(a, n)| format!("({a})^{n}")),
            ]
        });
        let with_top = prop::sample::select(vec![
            t.clone(),
            format!("x*{t}"),
            format!("({low})*{t}"),
            format!("{t}/x"),
            format!("1/({t} + 2)"),
            format!("1/({t} + {low})"),
            format!("ln({t} + 1)"),
            format!("atan({t})"),
        ]);
        (any, with_top, prop::sample::select(vec!["+", "*", "/"]))
            .prop_map(|(a, b, op)| format!("({a}) {op} ({b})"))
    })
}

/// Whether `e` divides by an exact 0 anywhere: what is left of `x/(e^u − e^u)` once the
/// denominator cancels (`x/0`). Such an expression has no value at any point, so it is no
/// function to take the derivative of. Both spellings: a division, and a negative power.
fn divides_by_zero(e: &Expr) -> bool {
    let zero = |b: &Expr| matches!(b, Expr::Num(n) if n.is_exact() && n.is_int(0));
    let here = match e {
        Expr::Bin(BinOp::Div, _, b) => zero(b),
        Expr::Bin(BinOp::Pow, b, p) => zero(b) && matches!(&**p, Expr::Num(n) if n.is_negative()),
        Expr::Bin(BinOp::Add | BinOp::Sub | BinOp::Mul, _, _)
        | Expr::Num(_)
        | Expr::Const(_)
        | Expr::Var(_)
        | Expr::Neg(_)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false,
    };
    here || crate::lang::expr::children(e).into_iter().any(divides_by_zero)
}

/// Whether some divisor in `e` is 0 wherever it has a value: 1 − 1^1, or x − e^(ln x), which
/// `simplify` leaves and the tower reads as 0. By floats, so 0 to the rounding its biggest
/// term allows: a check of "it divides by zero" that doesn't use the tower.
fn divisor_is_zero(e: &Expr) -> bool {
    let divisor = if let Expr::Bin(BinOp::Div, _, b) = e {
        Some(&**b)
    } else if let Expr::Bin(BinOp::Pow, b, p) = e
        && matches!(&**p, Expr::Num(n) if n.is_negative())
    {
        Some(&**b)
    } else {
        None
    };
    let zero = |b: &Expr| {
        let value = compile(b, &["x"]).unwrap();
        [-2.9, -1.3, -0.4, 0.7, 1.9, 5.3].into_iter().all(|x| {
            let v = value.eval(&[x]);
            !v.is_finite() || v.abs() <= 1e-12 * magnitude(b, x)
        })
    };
    divisor.is_some_and(zero) || crate::lang::expr::children(e).into_iter().any(divisor_is_zero)
}

/// D of `text` given to the Risch algorithm: never "none", and what's found differentiates
/// back (the property below, for one symbol and for two).
fn never_none_for_a_derivative(text: &str) -> Result<(), TestCaseError> {
    let big_f = parse(text).unwrap();
    // The generator composes text, so it can divide by something that cancels to 0
    // (x/(e^u − e^u), found at 20k cases: the case is a seed). Such an F is no function at
    // all — it simplifies to 0 guarded by {0 ≠ 0} — so its "derivative" is only what is
    // left of it, and Risch proving *that* has no antiderivative is right, not a
    // counterexample. This property has nothing to say about it.
    let whole = simplify(&big_f);
    if divides_by_zero(&whole.expr) || whole.guards.iter().any(|g| guard_decided(g) == Some(false)) {
        return Ok(());
    }
    let Ok(f) = crate::cas::calculus::diff(&big_f, "x") else { return Ok(()) };
    let f = simplify(&f).expr;
    match decided(&f, "x") {
        Ok(None) => {
            prop_assert!(false, "∫ {} was proved to have none: it's the derivative of {}", f, text)
        }
        Ok(Some(found)) => {
            // exactly where D(F) − f reads into a tower (it must be 0 there); floats
            // otherwise. Floats alone failed a right answer: at x = −0.0377 its terms near
            // 10⁹ cancelled, leaving 8 digits (the 20 000-case run, I3e2; the case is a seed)
            let back = crate::cas::calculus::diff(&found, "x").unwrap();
            let difference = Expr::bin(BinOp::Sub, back.clone(), f.clone());
            match to_tower(&difference, "x") {
                Ok((_, t)) => prop_assert!(t.is_zero(), "∫ {} = {}: D of it isn't the integrand", f, found),
                Err(_) => {
                    same_values(&f, &back, &format!("∫ {f} = {found}"));
                }
            }
        }
        Err(Undecided::DivisionByZero) => {
            prop_assert!(divisor_is_zero(&f), "∫ {} (D of {}): no divisor in it is 0 everywhere", f, text);
        }
        Err(why) => prop_assert!(
            matches!(why, Undecided::TooBig | Undecided::Relation),
            "∫ {} (D of {}): {}",
            f,
            text,
            why
        ),
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 4, ..ProptestConfig::default() })]

    /// The Risch algorithm never says "none" for a derivative (I3e1): the strongest check of
    /// its proofs that can be run, since a proof can't be differentiated back. What it finds
    /// differentiates back to the integrand.
    #[test]
    fn derivatives_are_never_proved_to_have_none(text in primitive_function()) {
        never_none_for_a_derivative(&text)?;
    }

    /// The same over towers of two lns or atans (I3e2).
    #[test]
    fn derivatives_in_towers_are_never_proved_to_have_none(text in tower_function()) {
        never_none_for_a_derivative(&text)?;
    }

    /// The same for one exp over ℚ(x) (I3f1).
    #[test]
    fn derivatives_with_one_exp_are_never_proved_to_have_none(text in exp_function()) {
        never_none_for_a_derivative(&text)?;
    }

    /// The same for exps anywhere in a tower of two levels (I3f2).
    #[test]
    fn derivatives_with_exps_in_towers_are_never_proved_to_have_none(text in exp_tower_function()) {
        never_none_for_a_derivative(&text)?;
    }

    /// Whatever is read into a tower is written back with the same values; what isn't is
    /// for a reason these integrands can have (no trig or letters; roots only as e^(ln(u)/n)).
    #[test]
    fn integrands_read_into_a_tower_keep_their_values(text in integrand()) {
        let f = parse(&text).unwrap();
        match to_tower(&f, "x") {
            Ok((levels, t)) => {
                same_values(&f, &to_expr(&levels, &t), &text); // some are defined only past ±3
            }
            Err(Undecided::DivisionByZero) => {
                prop_assert!(divisor_is_zero(&f), "{}: no divisor in it is 0 everywhere", text);
            }
            Err(why) => prop_assert!(
                matches!(
                    why,
                    Undecided::Constant(_)
                        | Undecided::LnOf(_)
                        | Undecided::AtanOf(_)
                        | Undecided::Root
                        | Undecided::Relation
                        | Undecided::TooBig
                ),
                "{}: {}", text, why
            ),
        }
    }
}

#[test]
fn a_divisor_that_is_zero_everywhere_is_told_from_one_that_is_not() {
    for zero in ["x/(1 - 1^1)", "e^ln(x)/(x - e^ln(x))", "1 + (x - x)^(-2)"] {
        assert!(divisor_is_zero(&parse(zero).unwrap()), "{zero}");
    }
    for other in ["1/x", "x/(x - 1)", "1/(e^x - x)", "1/(x - x + 1e-9)", "x^(-2)", "x - x"] {
        assert!(!divisor_is_zero(&parse(other).unwrap()), "{other}");
    }
}

#[test]
fn a_tower_past_max_tower_is_undecided() {
    // nine symbols above x
    let nested = (0..9).fold("x".to_string(), |inner, _| format!("ln({inner} + 2)"));
    assert_eq!(undecided(&nested), Undecided::TooBig);
}

#[test]
fn tall_towers_end_at_the_bounds() {
    // derivatives that grow level by level (`levels::MAX_SIZE`), fractions with common
    // factors at every level (gcds in t₁ … t_k, `MPoly::gcd`): each height read, or past
    // the bounds, quickly. Since the gcd stopped nesting, ln(1/u + x²) is read four deep
    // (three before), in a tenth of the time; the derivatives' bound stops the rest.
    let shapes: [fn(&str) -> String; 3] = [
        |u| format!("1/(e^(1/({u} + 1)) + x)"),
        |u| format!("ln(1/({u}) + x^2)"),
        |u| format!("atan(({u})^2 + 1/x)"),
    ];
    for shape in shapes {
        for n in [1, 5, 9] {
            let text = (0..n).fold("x".to_string(), |u, _| shape(&u));
            match to_tower(&parse(&text).unwrap(), "x") {
                Ok(_) | Err(Undecided::TooBig) => {}
                Err(why) => panic!("{text}: {why}"),
            }
        }
    }
    let four = (0..4).fold("x".to_string(), |u, _| shapes[1](&u));
    let (levels, _) = to_tower(&parse(&four).unwrap(), "x").unwrap_or_else(|why| panic!("{four}: {why}"));
    assert_eq!(levels.top(), 5, "{four}: x and four lns");
}

/// The 2026-12-03 failure: its derivative has terms near 10¹¹ at x = −2.94 that cancel to 0.47,
/// so floats agree to 7 digits only (`same_values` allows for the size of the terms).
#[test]
fn cancelling_terms_are_allowed_for() {
    let text = "(1 + ln(e^(x^2) + 1))*(x + ln(e^(x^2) + 1)^2)/(ln(e^(x^2) + 1) + e^(x^2))";
    never_none_for_a_derivative(text).unwrap();
}
