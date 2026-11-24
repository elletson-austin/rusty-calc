//! Property tests: random inputs, checking rules that must hold for every input.

mod common;

use mathcore::{
    BinOp, Canon, Constant, Definition, Definitions, Expr, Func, Func2, Guard, Number, Problem, Rational,
    compile, diff, free_vars, graph_of, parse, parse_definition, parse_with, simplify,
};
use proptest::prelude::*;

/// Single-letter variable names (not `e`, which reads as Euler's number).
fn var_name() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["a", "b", "s", "t", "x", "y", "z"]).prop_map(String::from)
}

/// Exact whole numbers, decimals and fractions, and approximate numbers.
fn number() -> impl Strategy<Value = Number> {
    prop_oneof![
        (-20i64..20).prop_map(Number::int),
        (-1e6f64..1e6).prop_map(Number::from_f64),
        prop::sample::select(vec![0.5, 0.1, 1e-20, 1e20, 123456.789]).prop_map(Number::from_f64),
        (-50i128..50, 1i128..50).prop_map(|(n, d)| Number::Exact(Rational::new(n, d).unwrap())),
        (-1e6f64..1e6).prop_map(Number::Approx),
        prop::sample::select(vec![0.1, 1e300, 1.0 / 3.0, -2.0]).prop_map(Number::Approx),
    ]
}

/// An exact integer over an exact integer (not 0) reads back as one number, `1/3`.
fn is_integer_fraction(op: BinOp, a: &Expr, b: &Expr) -> bool {
    let integer = |e: &Expr| matches!(e, Expr::Num(n) if n.exact_integer().is_some());
    op == BinOp::Div && integer(a) && integer(b) && !matches!(b, Expr::Num(n) if n.is_int(0))
}

/// Random expression trees: every kind of node, nested a few levels deep.
fn expr() -> impl Strategy<Value = Expr> {
    let leaf = prop_oneof![
        number().prop_map(Expr::Num),
        prop::sample::select(Constant::ALL.to_vec()).prop_map(Expr::Const),
        var_name().prop_map(Expr::Var)
    ];
    leaf.prop_recursive(5, 48, 4, |inner| {
        prop_oneof![
            // "-3" reads back as the number -3, never as Neg(3), so never build that
            inner.clone().prop_filter("Neg(Num)", |e| !matches!(e, Expr::Num(_))).prop_map(Expr::negate),
            (
                prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div, BinOp::Pow]),
                inner.clone(),
                inner.clone()
            )
                .prop_filter("an integer over an integer", |(op, a, b)| !is_integer_fraction(*op, a, b))
                .prop_map(|(op, a, b)| Expr::bin(op, a, b)),
            (prop::sample::select(Func::ALL.to_vec()), inner.clone()).prop_map(|(f, a)| Expr::call(f, a)),
            (prop::sample::select(Func2::ALL.to_vec()), inner.clone(), inner.clone())
                .prop_map(|(f, a, b)| Expr::call2(f, a, b)),
            (inner.clone(), prop::option::of(var_name())).prop_map(|(f, v)| Expr::Diff(Box::new(f), v)),
            (inner.clone(), var_name(), inner.clone(), inner).prop_map(|(f, var, lo, hi)| Expr::Integrate {
                f: Box::new(f),
                var,
                lo: Box::new(lo),
                hi: Box::new(hi)
            }),
        ]
    })
}

/// Polynomial-ish expressions in x and y that are smooth everywhere.
fn smooth_expr() -> impl Strategy<Value = Expr> {
    let leaf = prop_oneof![
        (-5i64..5).prop_map(Expr::int),
        prop::sample::select(vec!["x", "y"]).prop_map(Expr::var),
    ];
    leaf.prop_recursive(4, 24, 2, |inner| {
        prop_oneof![
            inner.clone().prop_map(Expr::negate),
            (prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul]), inner.clone(), inner.clone())
                .prop_map(|(op, a, b)| Expr::bin(op, a, b)),
            (inner.clone(), 0i64..4).prop_map(|(a, n)| Expr::bin(BinOp::Pow, a, Expr::int(n))),
            (prop::sample::select(vec![Func::Sin, Func::Cos, Func::Exp, Func::Atan]), inner)
                .prop_map(|(f, a)| Expr::call(f, a)),
        ]
    })
}

proptest! {
    /// Printing then parsing gives back the very same tree.
    #[test]
    fn printing_round_trips(e in expr()) {
        let text = e.to_string();
        prop_assert_eq!(parse(&text), Ok(e), "printed as {}", text);
    }

    /// Any text at all: parsing returns Ok or Err, and never panics.
    #[test]
    fn parse_never_panics(text in ".{0,40}") {
        let _ = parse(&text);
    }

    /// An expression means the same plot however it's spaced or parenthesized.
    #[test]
    fn meaning_ignores_how_its_written(e in expr()) {
        let text = e.to_string();
        let m = mathcore::meaning(&format!("y = {text}"));
        prop_assert_eq!(&mathcore::meaning(&format!("y={}", text.replace(' ', ""))), &m);
        prop_assert_eq!(&mathcore::meaning(&format!("  y = ({text})  ")), &m);
        prop_assert!(!matches!(m, mathcore::Meaning::Text(_)), "{} reads, so it isn't compared as text", text);
    }

    /// Text shaped like a parametric curve: reading it and sampling it never panic.
    #[test]
    fn parametric_never_panics(text in "\\([xyt0-9.+*/^()|, -]{0,24}\\)( for t from [t0-9.+*/^() -]{0,6} to [t0-9.+*/^() -]{0,6})?") {
        if let Ok(curve) = mathcore::parse_parametric_with(&text, &Definitions::default()) {
            let _ = mathcore::sample_parametric(&curve, 9);
        }
    }

    /// Text made of the characters expressions use, so more of it actually parses;
    /// whatever parses must also compile or fail cleanly, and evaluate without panicking.
    #[test]
    fn whatever_parses_evaluates_without_panicking(text in "[xyt0-9.+*/^()|, -]{1,24}|sin\\(x\\)[+*]diff\\([xy^2*]{1,6}\\)") {
        if let Ok(e) = parse(&text) {
            let names: Vec<String> = free_vars(&e).into_iter().collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            if let Ok(f) = compile(&e, &names) {
                let _ = f.eval(&vec![0.7; names.len()]);
            }
        }
    }

    /// simplify never changes an expression's value (at a point where it's defined, and
    /// where no part is huge: (e^6)^3 and e^18 differ in the last bit, and sin(e^18) turns
    /// that into the 9th digit).
    #[test]
    fn simplify_keeps_the_value(e in smooth_expr(), x in -2.0f64..2.0, y in -2.0f64..2.0) {
        let before = compile(&e, &["x", "y"]).unwrap().eval(&[x, y]);
        let after = compile(&simplify(&e).expr, &["x", "y"]).unwrap().eval(&[x, y]);
        if !no_part_is_huge(&e, x, y) {
            return Ok(());
        }
        prop_assert!((before - after).abs() <= 1e-9 * (1.0 + before.abs()), "{} → {}: {} vs {}", e, simplify(&e), before, after);
    }

    /// The symbolic derivative agrees with a finite difference.
    #[test]
    fn diff_matches_finite_differences(e in smooth_expr(), x in -1.5f64..1.5, y in -1.5f64..1.5) {
        let f = compile(&e, &["x", "y"]).unwrap();
        let dfdx = compile(&diff(&e, "x").unwrap(), &["x", "y"]).unwrap();
        let slope = |h: f64| (f.eval(&[x + h, y]) - f.eval(&[x - h, y])) / (2.0 * h);
        let (numeric, coarser) = (slope(1e-5), slope(2e-5));
        let symbolic = dfdx.eval(&[x, y]);
        prop_assume!(numeric.is_finite() && numeric.abs() < 1e4);
        // Only where the finite difference can be trusted:
        // - f is small enough that rounding it doesn't swamp the step. Rounding costs
        //   |f|·1e-16, amplified by 1/h (x + exp(27) has slope 1 but differences to 0, at
        //   every step size, so the next check can't see it);
        // - two step sizes agree, so f doesn't change faster than the step resolves
        //   (sin(exp(9 + x)) near 0 is off by 0.1%).
        prop_assume!(f.eval(&[x, y]).abs() < 1e6);
        // - no part of f is huge: sin(x + e^20) rounds x + e^20 to the nearest 6e-8
        if !no_part_is_huge(&e, x, y) {
            return Ok(());
        }
        prop_assume!((numeric - coarser).abs() <= 1e-6 * (1.0 + numeric.abs()));
        prop_assert!((numeric - symbolic).abs() <= 1e-4 * (1.0 + symbolic.abs()), "d/dx {} = {}: {} vs {}", e, diff(&e, "x").unwrap(), symbolic, numeric);
    }

    /// With `f(x, y) = e` and constants `a`, `b` defined, `f(a, b)` is e at (a, b):
    /// inlining constants and calls (Python roadmap Step 4b) never changes a value.
    #[test]
    fn definitions_inline_to_the_same_value(e in smooth_expr(), a in -2.0f64..2.0, b in -2.0f64..2.0) {
        let list = [format!("f(x, y) = {e}"), format!("a = {a:?}"), format!("b = {b:?}")];
        let list: Vec<Definition> = list.iter().map(|t| parse_definition(t).unwrap()).collect();
        let defs = Definitions::new(&list).unwrap();
        let direct = compile(&e, &["x", "y"]).unwrap();
        for (call, at) in [("f(a, b)", [a, b]), ("f(b, a)", [b, a])] {
            let expected = direct.eval(&at);
            let inlined = compile(&parse_with(call, &defs).unwrap(), &[]).unwrap().eval(&[]);
            prop_assume!(expected.is_finite());
            prop_assert!((expected - inlined).abs() <= 1e-12 * (1.0 + expected.abs()), "{} with {}: {} vs {}", call, e, inlined, expected);
        }
    }

    /// The graph of `f(x, y) = e` (or `f(y, x) = e`) evaluates like e itself, at every
    /// point: plotting a function by name (Revision R1a) draws the same thing as typing it.
    #[test]
    fn a_functions_graph_is_the_function(e in smooth_expr(), x in -2.0f64..2.0, y in -2.0f64..2.0) {
        let direct = compile(&e, &["x", "y"]).unwrap().eval(&[x, y]);
        prop_assume!(direct.is_finite());
        for params in ["x, y", "y, x"] {
            let def = parse_definition(&format!("f({params}) = {e}")).unwrap();
            let graph = graph_of("f", &Definitions::new(&[def]).unwrap()).unwrap();
            let value = graph.eval(&[x, y]);
            prop_assert!((value - direct).abs() <= 1e-12 * (1.0 + direct.abs()), "f({}) = {}: {} vs {}", params, e, value, direct);
        }
    }

    /// Random lists of definitions (names used before, after, twice, in cycles, with bad
    /// bodies): `resolve_each` gives one entry per definition, each without a problem is
    /// resolved, and with no problems at all it agrees with `Definitions::new`.
    #[test]
    fn resolve_each_accounts_for_every_definition(
        list in prop::collection::vec((0usize..5, prop::collection::vec(0usize..8, 0..3), any::<bool>()), 0..8)
    ) {
        let names = ["qa", "qb", "qc", "qd", "qe"];
        let texts: Vec<String> = list
            .iter()
            .map(|(name, uses, bad)| {
                // what it uses: other names (5, 6, 7 are numbers), and a broken body sometimes
                let terms: Vec<String> = uses.iter().map(|&u| names.get(u).map_or(u.to_string(), |n| n.to_string())).collect();
                let body = if terms.is_empty() { "1".to_string() } else { terms.join(" + ") };
                format!("{} = {}{}", names[*name], body, if *bad { " +" } else { "" })
            })
            .collect();
        let defs: Vec<Definition> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
        let (resolved, problems) = Definitions::resolve_each(&defs);
        prop_assert_eq!(problems.len(), defs.len());
        for (def, problem) in defs.iter().zip(&problems) {
            if matches!(problem, Some(Problem::Duplicate { .. })) {
                continue; // the name stands for its first definition
            }
            prop_assert_eq!(problem.is_none(), resolved.value(def.name()).is_some(), "{:?}: {:?}", texts, problem);
        }
        if problems.iter().all(Option::is_none) {
            prop_assert_eq!(Some(resolved), Definitions::new(&defs).ok());
        } else {
            prop_assert!(Definitions::new(&defs).is_err(), "{:?}", texts);
        }
    }

    /// Mixed partials are equal (Clairaut), for smooth functions.
    #[test]
    fn mixed_partials_commute(e in smooth_expr(), x in -1.5f64..1.5, y in -1.5f64..1.5) {
        let fxy = diff(&diff(&e, "x").unwrap(), "y").unwrap();
        let fyx = diff(&diff(&e, "y").unwrap(), "x").unwrap();
        let a = compile(&fxy, &["x", "y"]).unwrap().eval(&[x, y]);
        let b = compile(&fyx, &["x", "y"]).unwrap().eval(&[x, y]);
        prop_assume!(a.is_finite() && a.abs() < 1e6);
        prop_assert!((a - b).abs() <= 1e-8 * (1.0 + a.abs()), "{}: {} vs {}", e, a, b);
    }
}

// ---- exact fractions (Track C, C1a) ----

/// Small parts, medium parts (where two can be cross-multiplied in i128) and parts anywhere
/// in i128's range (where overflow happens).
fn rational() -> impl Strategy<Value = Rational> {
    let small = (-1000i128..1000, 1i128..1000);
    let medium = (-(1i128 << 60)..(1i128 << 60), 1i128..(1i128 << 60));
    let large = ((i128::MIN + 1)..=i128::MAX, 1i128..=i128::MAX);
    prop_oneof![small, medium, large].prop_map(|(n, d)| Rational::new(n, d).unwrap())
}

/// Parts small enough that cross-multiplying two of them fits in i128.
fn small_rational() -> impl Strategy<Value = Rational> {
    (-(1i128 << 60)..(1i128 << 60), 1i128..(1i128 << 60)).prop_map(|(n, d)| Rational::new(n, d).unwrap())
}

fn gcd(a: i128, b: i128) -> u128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// The exact value of a float, m·2^e, when it fits.
fn exact(x: f64) -> Option<Rational> {
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = (bits & ((1 << 52) - 1)) as i128;
    let (m, e) = if biased == 0 { (fraction, -1074) } else { (fraction | (1 << 52), biased - 1075) };
    let m = if x.is_sign_negative() { -m } else { m };
    match e {
        e if (0..=70).contains(&e) => Rational::integer(m << e),
        e if (-126..0).contains(&e) => Rational::new(m, 1i128 << -e),
        _ => None,
    }
}

fn abs(q: Rational) -> Rational {
    if q.signum() < 0 { -q } else { q }
}

proptest! {
    /// Every fraction is in lowest terms, with a positive denominator, never i128::MIN, and
    /// the value it was made from.
    #[test]
    fn rationals_are_in_lowest_terms(n in i128::MIN..=i128::MAX, d in i128::MIN..=i128::MAX) {
        match Rational::new(n, d) {
            Some(q) => {
                prop_assert!(q.denom() > 0);
                prop_assert_eq!(gcd(q.numer(), q.denom()), 1);
                prop_assert!(q.numer() != i128::MIN);
                prop_assert_eq!(n.signum() * d.signum(), q.numer().signum());
                if let (Some(l), Some(r)) = (n.checked_mul(q.denom()), q.numer().checked_mul(d)) {
                    prop_assert_eq!(l, r);
                }
            }
            // reducing only shrinks the parts, so only a 2^127 can fail to fit
            None => prop_assert!(d == 0 || n == i128::MIN || d == i128::MIN, "{}/{} should be a fraction", n, d),
        }
    }

    /// Arithmetic never panics: it answers, or gives None on overflow.
    #[test]
    fn rational_arithmetic_never_panics(a in rational(), b in rational(), k in -300i32..300) {
        let _ = (a.checked_add(b), a.checked_sub(b), a.checked_mul(b), a.checked_div(b), a.recip(), a.pow(k), -a, a.cmp(&b));
        let _ = (a.to_f64(), a.to_decimal(), a.to_string(), a.to_integer());
    }

    /// The field laws, wherever the results fit.
    #[test]
    fn rationals_follow_the_field_laws(a in rational(), b in rational(), c in rational()) {
        if let (Some(ab), Some(ba)) = (a.checked_add(b), b.checked_add(a)) { prop_assert_eq!(ab, ba); }
        if let (Some(ab), Some(ba)) = (a.checked_mul(b), b.checked_mul(a)) { prop_assert_eq!(ab, ba); }
        if let (Some(l), Some(r)) = (a.checked_add(b).and_then(|ab| ab.checked_add(c)), b.checked_add(c).and_then(|bc| a.checked_add(bc))) {
            prop_assert_eq!(l, r);
        }
        if let (Some(l), Some(r)) = (a.checked_mul(b).and_then(|ab| ab.checked_mul(c)), b.checked_mul(c).and_then(|bc| a.checked_mul(bc))) {
            prop_assert_eq!(l, r);
        }
        if let (Some(l), Some(r)) =
            (b.checked_add(c).and_then(|bc| a.checked_mul(bc)), a.checked_mul(b).zip(a.checked_mul(c)).and_then(|(ab, ac)| ab.checked_add(ac)))
        {
            prop_assert_eq!(l, r);
        }
        prop_assert_eq!(a.checked_add(-a), Some(Rational::ZERO));
        prop_assert_eq!(a.checked_sub(a), Some(Rational::ZERO));
        prop_assert_eq!(a.checked_add(Rational::ZERO), Some(a));
        prop_assert_eq!(a.checked_mul(Rational::ONE), Some(a));
        if !a.is_zero() {
            prop_assert_eq!(a.checked_mul(a.recip().unwrap()), Some(Rational::ONE));
            prop_assert_eq!(a.checked_div(a), Some(Rational::ONE));
        }
        if let Some(diff) = a.checked_sub(b) { prop_assert_eq!(diff.checked_add(b), Some(a)); }
        if let Some(quot) = a.checked_div(b) { prop_assert_eq!(quot.checked_mul(b), Some(a)); }
    }

    /// With medium parts nothing overflows, and the answers match cross-multiplication.
    #[test]
    fn small_rational_arithmetic_matches_cross_multiplying(a in small_rational(), b in small_rational()) {
        let (p, q, r, s) = (a.numer(), a.denom(), b.numer(), b.denom());
        prop_assert_eq!(a.checked_mul(b), Rational::new(p * r, q * s));
        prop_assert_eq!(a.checked_add(b), Rational::new(p * s + r * q, q * s));
        prop_assert_eq!(a.cmp(&b), (p * s).cmp(&(r * q)));
    }

    /// Ordering is by value: a < b exactly when b − a is positive.
    #[test]
    fn rational_order_is_by_value(a in rational(), b in rational()) {
        if let Some(diff) = b.checked_sub(a) {
            prop_assert_eq!(a.cmp(&b), Rational::ZERO.cmp(&diff));
        }
        prop_assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
        prop_assert_eq!(a == b, a.cmp(&b) == std::cmp::Ordering::Equal);
        // and agrees with the floats when they're far enough apart to tell
        let (x, y) = (a.to_f64(), b.to_f64());
        if (x - y).abs() > 1e-9 * (x.abs() + y.abs()) {
            prop_assert_eq!(a.cmp(&b), x.partial_cmp(&y).unwrap());
        }
    }

    /// Integer powers agree with repeated multiplication.
    #[test]
    fn rational_powers_are_repeated_products(a in small_rational(), k in -6i32..6) {
        let mut product = Some(Rational::ONE);
        for _ in 0..k.unsigned_abs() {
            product = product.and_then(|p| p.checked_mul(a));
        }
        let expected = if k < 0 { product.and_then(Rational::recip) } else { product };
        prop_assert_eq!(a.pow(k), expected);
    }

    /// An f64 turns into the decimal it prints as, which turns back into the same f64.
    #[test]
    fn floats_round_trip_through_rationals(x in prop_oneof![-1e30f64..1e30, -1.0f64..1.0, -1e-15f64..1e-15]) {
        let q = Rational::from_f64(x);
        prop_assert!(q.is_some(), "{} should fit", x);
        prop_assert_eq!(q.unwrap().to_f64(), x);
    }

    /// to_f64 is the nearest float: the fraction is no closer to either neighbouring float
    /// (compared exactly, using the floats' exact values).
    #[test]
    fn to_f64_is_the_nearest_float(a in rational()) {
        let x = a.to_f64();
        if let (Some(lo), Some(mid), Some(hi)) = (exact(x.next_down()), exact(x), exact(x.next_up())) {
            let gaps = (a.checked_sub(lo).map(abs), a.checked_sub(mid).map(abs), a.checked_sub(hi).map(abs));
            if let (Some(l), Some(m), Some(h)) = gaps {
                prop_assert!(m <= l && m <= h, "{} → {} isn't the nearest float", a, x);
            }
        }
    }

    /// Decimal text reads back as the same fraction.
    #[test]
    fn decimals_round_trip(a in rational()) {
        if let Some(text) = a.to_decimal() {
            let unsigned = text.strip_prefix('-').unwrap_or(&text);
            let read = Rational::from_decimal(unsigned).map(|q| if text.starts_with('-') { -q } else { q });
            prop_assert_eq!(read, Some(a), "{}", text);
        }
    }

    /// Text from_decimal reads is the value f64 parsing rounds: to_f64 of it is that f64.
    #[test]
    fn decimal_reading_agrees_with_f64(text in "[0-9]{1,20}(\\.[0-9]{0,20})?([eE][+-]?[0-9]{1,2})?") {
        let float: f64 = text.parse().unwrap();
        if let Some(q) = Rational::from_decimal(&text) {
            prop_assert_eq!(q.to_f64(), float, "{}", text);
        }
    }
}

// ---- exact and approximate numbers in expressions (Track C, C1b) ----

/// Every number in the tree approximate, and no constants left.
fn all_approximate(e: &Expr) -> bool {
    match e {
        Expr::Num(n) => !n.is_exact(),
        Expr::Const(_) => false,
        Expr::Var(_) => true,
        Expr::Neg(f) | Expr::Call(_, f) | Expr::Diff(f, _) => all_approximate(f),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => all_approximate(a) && all_approximate(b),
        Expr::Integrate { f, lo, hi, .. } => all_approximate(f) && all_approximate(lo) && all_approximate(hi),
    }
}

proptest! {
    /// Folding two numbers agrees with f64 arithmetic on their values, and is exact
    /// exactly when both are (or approximate after an exact overflow).
    #[test]
    fn number_folding_agrees_with_f64(
        a in number(),
        b in number(),
        op in prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div, BinOp::Pow]),
    ) {
        if let Some(folded) = Number::fold(op, a, b) {
            let (x, y) = (a.to_f64(), b.to_f64());
            let float = match op {
                BinOp::Add => x + y,
                BinOp::Sub => x - y,
                BinOp::Mul => x * y,
                BinOp::Div => x / y,
                BinOp::Pow => x.powf(y),
            };
            let value = folded.to_f64();
            prop_assert!(value.is_finite());
            // exact arithmetic is closer to the truth than f64's, so they agree up to f64's
            // rounding, relative to the sizes involved (cancellation loses digits in f64)
            let scale = x.abs().max(y.abs()).max(float.abs()).max(1e-300);
            let tolerance = if op == BinOp::Pow { 1e-9 * float.abs().max(1.0) } else { 1e-12 * scale };
            prop_assert!((value - float).abs() <= tolerance, "{:?} {:?} {:?} = {:?}, f64 says {}", a, op, b, folded, float);
            if !a.is_exact() || !b.is_exact() {
                prop_assert!(!folded.is_exact(), "approximate in, so approximate out");
            }
        }
    }

    /// A typed number reads as exactly the f64 its text rounds to, and exactly (as a
    /// fraction) when it fits.
    #[test]
    fn literals_read_as_their_value(text in "[0-9]{1,20}(\\.[0-9]{0,20})?([eE][+-]?[0-9]{1,2})?") {
        let float: f64 = text.parse().unwrap();
        match parse(&text) {
            Ok(Expr::Num(n)) => {
                prop_assert_eq!(n.to_f64(), float, "{}", text);
                prop_assert_eq!(n.is_exact(), Rational::from_decimal(&text).is_some(), "{}", text);
            }
            other => prop_assert!(false, "{} read as {:?}", text, other),
        }
    }

    /// approx(e) leaves nothing exact, and has e's value.
    #[test]
    fn approx_keeps_the_value(e in smooth_expr(), x in -2.0f64..2.0, y in -2.0f64..2.0) {
        let approximated = parse(&format!("approx({e})")).unwrap();
        prop_assert!(all_approximate(&approximated), "approx({}) = {}", e, approximated);
        let before = compile(&e, &["x", "y"]).unwrap().eval(&[x, y]);
        let after = compile(&approximated, &["x", "y"]).unwrap().eval(&[x, y]);
        prop_assume!(before.is_finite() && before.abs() < 1e6);
        prop_assert!((before - after).abs() <= 1e-9 * (1.0 + before.abs()), "{} vs {}", before, after);
    }

    /// Simplifying keeps exact numbers exact: an expression with only exact numbers and
    /// constants never gets an approximate one, unless exact arithmetic overflowed.
    #[test]
    fn simplify_keeps_exact_numbers_exact(e in smooth_expr()) {
        let s = simplify(&e);
        prop_assert!(!has_approximate(&s.expr), "{} → {}", e, s);
    }
}

/// Whether every part of `e` at (x, y) is a number below 10^4 in size.
fn no_part_is_huge(e: &Expr, x: f64, y: f64) -> bool {
    let value = compile(e, &["x", "y"]).unwrap().eval(&[x, y]);
    value.abs() < 1e4
        && match e {
            Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => true,
            Expr::Neg(a) | Expr::Call(_, a) => no_part_is_huge(a, x, y),
            Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => no_part_is_huge(a, x, y) && no_part_is_huge(b, x, y),
            Expr::Diff(..) | Expr::Integrate { .. } => true, // not generated here
        }
}

fn has_approximate(e: &Expr) -> bool {
    match e {
        Expr::Num(n) => !n.is_exact(),
        Expr::Const(_) | Expr::Var(_) => false,
        Expr::Neg(f) | Expr::Call(_, f) | Expr::Diff(f, _) => has_approximate(f),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => has_approximate(a) || has_approximate(b),
        Expr::Integrate { f, lo, hi, .. } => has_approximate(f) || has_approximate(lo) || has_approximate(hi),
    }
}

// ---- the canonical form (Track C, C1c) ----

/// Small exact numbers: integers and fractions, so sums and products never overflow i128.
fn small_exact() -> impl Strategy<Value = Number> {
    prop_oneof![
        (-6i64..6).prop_map(Number::int),
        (-6i128..6, 1i128..6).prop_map(|(n, d)| Number::Exact(Rational::new(n, d).unwrap())),
    ]
}

/// Expressions in x and y built from + − × ÷ and whole-number powers (plus a few
/// functions), so the canonical form has like terms and factors to collect, groups, and
/// quotients. `approximate` lets some numbers be approximate.
fn algebraic_expr(approximate: bool) -> impl Strategy<Value = Expr> {
    // functions whose error stays small for any argument: atan flattens out, exp
    // overflows (then skipped); sin(10^15) or ln(a rounding error) would be noise
    expr_with(approximate, vec![Func::Atan, Func::Exp])
}

/// Like `algebraic_expr`, plus functions defined only for some arguments, for the guard
/// properties, which compare where things are defined, not values.
fn partial_expr(approximate: bool) -> impl Strategy<Value = Expr> {
    expr_with(approximate, vec![Func::Atan, Func::Exp, Func::Sqrt, Func::Ln, Func::Asin, Func::Acosh])
}

fn expr_with(approximate: bool, funcs: Vec<Func>) -> impl Strategy<Value = Expr> {
    let numbers = if approximate {
        prop_oneof![4 => small_exact(), 1 => (-4.0f64..4.0).prop_map(Number::Approx)].boxed()
    } else {
        small_exact().boxed()
    };
    let leaf = prop_oneof![
        numbers.prop_map(Expr::Num),
        Just(Expr::Const(Constant::Pi)),
        prop::sample::select(vec!["x", "y"]).prop_map(Expr::var),
    ];
    leaf.prop_recursive(5, 32, 2, move |inner| {
        prop_oneof![
            // "-3" reads as the number -3, never as Neg(3)
            inner.clone().prop_map(|e| match e {
                Expr::Num(n) => Expr::Num(-n),
                e => Expr::negate(e),
            }),
            (
                prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div]),
                inner.clone(),
                inner.clone()
            )
                .prop_map(|(op, a, b)| Expr::bin(op, a, b)),
            (inner.clone(), -3i64..4).prop_map(|(a, n)| Expr::bin(BinOp::Pow, a, Expr::int(n))),
            (inner.clone(), prop::sample::select(vec![1i128, 2, 3])).prop_map(|(a, d)| Expr::bin(
                BinOp::Pow,
                a,
                Expr::Num(Number::Exact(Rational::new(1, d).unwrap()))
            )),
            (prop::sample::select(funcs.clone()), inner).prop_map(|(f, a)| Expr::call(f, a)),
        ]
    })
}

fn canonical(e: &Expr) -> Option<Canon> {
    Canon::of(e)
}

/// Whether every part of `e` has a finite value at (x, y): defined there. The final value
/// alone can hide a hole: atan(1/0) is atan(∞), a finite π/2 (or −π/2 for 1/−0).
fn defined_at(e: &Expr, x: f64, y: f64) -> bool {
    let finite = compile(e, &["x", "y"]).unwrap().eval(&[x, y]).is_finite();
    finite
        && match e {
            Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => true,
            Expr::Neg(a) | Expr::Call(_, a) => defined_at(a, x, y),
            Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => defined_at(a, x, y) && defined_at(b, x, y),
            Expr::Diff(..) | Expr::Integrate { .. } => true, // not generated here
        }
}

proptest! {
    /// The oracle: the canonical form has the input's value, wherever the input is defined
    /// (it may fill a hole: x/x is 1, and recording x ≠ 0 is C1d's guards).
    #[test]
    fn canon_keeps_the_value(e in algebraic_expr(true), x in -2.0f64..2.0, y in -2.0f64..2.0) {
        let Some(c) = canonical(&e) else { return Ok(()) };
        let Some(after) = c.to_expr() else { return Ok(()) };
        let before = compile(&e, &["x", "y"]).unwrap().eval(&[x, y]);
        let value = compile(&after, &["x", "y"]).unwrap().eval(&[x, y]);
        if !(defined_at(&e, x, y) && before.abs() < 1e6) {
            return Ok(()); // undefined there (1/0, a negative to the 1/2): nothing to compare
        }
        prop_assert!((before - value).abs() <= 1e-9 * (1.0 + before.abs()), "{} → {}: {} vs {}", e, after, before, value);
    }

    /// Printing the canonical form and reading it back gives the same canonical form: the
    /// form is idempotent, and its printing is faithful. Every kind of node.
    #[test]
    fn canon_reads_back_as_itself(e in expr()) {
        let Some(c) = canonical(&e) else { return Ok(()) };
        let printed = c.to_expr().expect("small trees print").to_string();
        let again = parse(&printed).map_err(|err| TestCaseError::fail(format!("{e} printed as {printed}: {err}")))?;
        prop_assert_eq!(canonical(&again), Some(c), "{} printed as {}", e, printed);
    }

    /// Sums and products don't care about order: a + b is b + a, and grouping doesn't
    /// matter when the numbers are exact (approximate addition isn't associative).
    #[test]
    fn canon_ignores_order(a in algebraic_expr(true), b in algebraic_expr(true)) {
        let both = |op, a: &Expr, b: &Expr| canonical(&Expr::bin(op, a.clone(), b.clone()));
        prop_assert_eq!(both(BinOp::Add, &a, &b), both(BinOp::Add, &b, &a), "{} + {}", a, b);
        prop_assert_eq!(both(BinOp::Mul, &a, &b), both(BinOp::Mul, &b, &a), "{} * {}", a, b);
    }

    #[test]
    fn canon_ignores_grouping(a in algebraic_expr(false), b in algebraic_expr(false), c in algebraic_expr(false)) {
        for op in [BinOp::Add, BinOp::Mul] {
            let left = Expr::bin(op, Expr::bin(op, a.clone(), b.clone()), c.clone());
            let right = Expr::bin(op, a.clone(), Expr::bin(op, b.clone(), c.clone()));
            let (l, r) = (canonical(&left), canonical(&right));
            if l == r {
                continue;
            }
            // the one exception (C2a, accepted): a sum that cancels back down to a number
            // times one sum, 2(x + 1) + y − y, is 2x + 2 grouped one way and 2·(x + 1) the
            // other. Then the two must be equal expanded, and differ by no more than that.
            let expanded = |c: &Option<Canon>| c.as_ref().and_then(|c| mathcore::expand(&c.to_expr()?).ok());
            if let (Some(el), Some(er)) = (expanded(&l), expanded(&r)) {
                prop_assert_eq!(Canon::of(&el), Canon::of(&er), "{} vs {}", left, right);
                let lone = |c: &Option<Canon>| c.as_ref().and_then(Canon::to_expr).is_some_and(|e| {
                    matches!(e, Expr::Bin(BinOp::Mul | BinOp::Div, ..) | Expr::Neg(_))
                });
                prop_assert!(lone(&l) || lone(&r), "{} vs {}: {:?} vs {:?}", left, right, l, r);
            } else {
                prop_assert_eq!(l, r, "{} vs {}", left, right);
            }
        }
    }

    /// Anything exact minus itself is exactly 0.
    #[test]
    fn canon_cancels_exactly(a in algebraic_expr(false)) {
        let zero = canonical(&Expr::bin(BinOp::Sub, a.clone(), a.clone())).map(|c| c.to_expr());
        prop_assert_eq!(zero, Some(Some(Expr::int(0))), "{} - {}", a, a);
    }
}

// ---- expanding (Track C, C2a) ----

/// Polynomials in x and y with small exact coefficients, made with + − × and small whole
/// powers, nested: no denominators, which `expand` leaves as written.
fn poly_expr() -> impl Strategy<Value = Expr> {
    let leaf = prop_oneof![
        small_exact().prop_map(Expr::Num),
        prop::sample::select(vec!["x", "y"]).prop_map(Expr::var),
    ];
    leaf.prop_recursive(4, 16, 2, |inner| {
        prop_oneof![
            (prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul]), inner.clone(), inner.clone())
                .prop_map(|(op, a, b)| Expr::bin(op, a, b)),
            (inner, 0i64..4).prop_map(|(a, n)| Expr::bin(BinOp::Pow, a, Expr::int(n))),
        ]
    })
}

/// The canonical form of `expand(e)`, or `None` when it's too big to expand.
/// `None` too when a number in it is past i128 (approximate, or a power kept as written):
/// there the canonical form itself isn't consistent yet, as a·a turns approximate while a^2
/// stays a power (ROADMAP "C2a" notes it).
fn expanded(e: &Expr) -> Option<Canon> {
    let x = mathcore::expand(e).ok()?;
    if has_huge_number(&x) {
        return None;
    }
    Some(Canon::of(&x).expect("an expansion has a canonical form"))
}

fn has_huge_number(e: &Expr) -> bool {
    match e {
        Expr::Num(n) => !n.is_exact(),
        Expr::Bin(BinOp::Pow, a, _) if matches!(**a, Expr::Num(_)) => true,
        Expr::Const(_) | Expr::Var(_) => false,
        Expr::Neg(a) | Expr::Call(_, a) | Expr::Diff(a, _) => has_huge_number(a),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => has_huge_number(a) || has_huge_number(b),
        Expr::Integrate { f, lo, hi, .. } => has_huge_number(f) || has_huge_number(lo) || has_huge_number(hi),
    }
}

proptest! {
    /// The oracle: expanding keeps the value, wherever the input is defined.
    #[test]
    fn expand_keeps_the_value(e in algebraic_expr(true), x in -2.0f64..2.0, y in -2.0f64..2.0) {
        let Ok(after) = mathcore::expand(&e) else { return Ok(()) };
        let before = compile(&e, &["x", "y"]).unwrap().eval(&[x, y]);
        let value = compile(&after, &["x", "y"]).unwrap().eval(&[x, y]);
        if !(defined_at(&e, x, y) && no_part_is_huge(&e, x, y)) {
            return Ok(());
        }
        // multiplying out loses digits when big terms cancel: compare to the terms' size
        prop_assert!((before - value).abs() <= 1e-9 * (1.0 + before.abs()) + 1e-12 * magnitude(&after, x, y),
            "{} → {}: {} vs {}", e, after, before, value);
    }

    /// Expanding twice is expanding once, and what's printed reads back as itself.
    #[test]
    fn expand_is_idempotent(e in algebraic_expr(true)) {
        let Ok(once) = mathcore::expand(&e) else { return Ok(()) };
        let twice = mathcore::expand(&once).expect("an expansion expands again");
        prop_assert_eq!(&twice, &once, "{}", e);
        let again = parse(&once.to_string()).unwrap();
        prop_assert_eq!(Canon::of(&again), Canon::of(&once), "{} printed as {}", e, once);
    }

    /// Stronger than the oracle, for polynomials: expanding decides equality exactly, so
    /// algebra's identities hold as equal canonical forms, not just at sample points.
    #[test]
    fn expand_follows_the_algebra(a in poly_expr(), b in poly_expr(), c in poly_expr()) {
        let ex = |text: String| expanded(&parse(&text).unwrap());
        // distributing
        let (left, right) = (ex(format!("({a})*(({b}) + ({c}))")), ex(format!("({a})*({b}) + ({a})*({c})")));
        if let (Some(l), Some(r)) = (left, right) {
            prop_assert_eq!(l, r, "a = {}, b = {}, c = {}", a, b, c);
        }
        // the square of a sum
        let (left, right) = (ex(format!("(({a}) + ({b}))^2")), ex(format!("({a})^2 + 2*({a})*({b}) + ({b})^2")));
        if let (Some(l), Some(r)) = (left, right) {
            prop_assert_eq!(l, r, "a = {}, b = {}", a, b);
        }
        // a difference of squares
        let (left, right) = (ex(format!("(({a}) - ({b}))*(({a}) + ({b}))")), ex(format!("({a})^2 - ({b})^2")));
        if let (Some(l), Some(r)) = (left, right) {
            prop_assert_eq!(l, r, "a = {}, b = {}", a, b);
        }
    }

    /// An expanded polynomial has no sum left inside a product.
    #[test]
    fn an_expanded_polynomial_is_a_plain_sum(e in poly_expr()) {
        let Ok(x) = mathcore::expand(&e) else { return Ok(()) };
        prop_assert!(!has_product_of_sum(&x), "{} → {}", e, x);
    }
}

/// The biggest size of a term of the sum `e` at (x, y): how big the parts that cancelled
/// were.
fn magnitude(e: &Expr, x: f64, y: f64) -> f64 {
    match e {
        Expr::Bin(BinOp::Add | BinOp::Sub, a, b) => magnitude(a, x, y).max(magnitude(b, x, y)),
        _ => compile(e, &["x", "y"]).unwrap().eval(&[x, y]).abs(),
    }
}

/// Whether a sum appears as a factor or a power's base somewhere in `e`.
fn has_product_of_sum(e: &Expr) -> bool {
    let sum = |e: &Expr| matches!(e, Expr::Bin(BinOp::Add | BinOp::Sub, ..));
    match e {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => false,
        Expr::Bin(BinOp::Mul | BinOp::Div | BinOp::Pow, a, b) => {
            sum(a) || sum(b) || has_product_of_sum(a) || has_product_of_sum(b)
        }
        Expr::Neg(a) | Expr::Call(_, a) | Expr::Diff(a, _) => sum(a) || has_product_of_sum(a),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => has_product_of_sum(a) || has_product_of_sum(b),
        Expr::Integrate { f, lo, hi, .. } => {
            has_product_of_sum(f) || has_product_of_sum(lo) || has_product_of_sum(hi)
        }
    }
}

// ---- simplifying with guards (Track C, C1d) ----

/// Points where holes are likely (x/x at 0, 1/(x − 1) at 1): random reals almost never
/// land on one.
fn hole_point() -> impl Strategy<Value = f64> {
    prop::sample::select(vec![0.0, 1.0, -1.0, 2.0, -2.0, 0.5, 3.0])
}

fn guard_holds(guard: &Guard, x: f64, y: f64) -> bool {
    let value = |e: &Expr| compile(e, &["x", "y"]).unwrap().eval(&[x, y]);
    match guard {
        Guard::NonZero(e) => {
            let v = value(e);
            v.is_finite() && v != 0.0
        }
        Guard::Defined(e) => value(e).is_finite(),
    }
}

/// Whether some part of `e` at (x, y) is infinite only because a number got too big
/// (exp(1000), a huge product): overflow, not a hole, which no guard is about.
fn overflows(e: &Expr, x: f64, y: f64) -> bool {
    let value = |e: &Expr| compile(e, &["x", "y"]).unwrap().eval(&[x, y]);
    let finite = |e: &Expr| value(e).is_finite();
    let here = match e {
        Expr::Bin(BinOp::Add | BinOp::Sub | BinOp::Mul, a, b) => finite(a) && finite(b),
        Expr::Bin(BinOp::Pow, a, b) => finite(a) && finite(b) && value(a) != 0.0,
        Expr::Call(Func::Exp, a) | Expr::Neg(a) => finite(a),
        _ => false,
    } && value(e).is_infinite();
    here || match e {
        Expr::Num(_) | Expr::Const(_) | Expr::Var(_) => false,
        Expr::Neg(a) | Expr::Call(_, a) => overflows(a, x, y),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => overflows(a, x, y) || overflows(b, x, y),
        Expr::Diff(..) | Expr::Integrate { .. } => false, // not generated here
    }
}

proptest! {
    /// Holes stay holes: where the input is undefined, the simplified result is too, or
    /// one of its guards fails there.
    #[test]
    fn simplify_keeps_holes(e in partial_expr(true), x in hole_point(), y in hole_point()) {
        if overflows(&e, x, y) {
            return Ok(());
        }
        if defined_at(&e, x, y) {
            return Ok(());
        }
        let s = simplify(&e);
        let guarded = s.guards.iter().all(|g| guard_holds(g, x, y));
        prop_assert!(!guarded || !defined_at(&s.expr, x, y), "{} → {} is defined at ({}, {})", e, s, x, y);
    }

    /// Guards only say what the input already needed: wherever it's defined, they hold.
    #[test]
    fn guards_hold_where_the_input_is_defined(e in partial_expr(false), x in hole_point(), y in hole_point()) {
        if !defined_at(&e, x, y) {
            return Ok(());
        }
        let s = simplify(&e);
        for guard in &s.guards {
            prop_assert!(guard_holds(guard, x, y), "{} → {}: {:?} fails at ({}, {})", e, s, guard, x, y);
        }
    }

    /// The simplified result is the canonical form's printing: simplifying again changes
    /// nothing, and finds no new guards.
    #[test]
    fn simplify_is_idempotent(e in partial_expr(true)) {
        let once = simplify(&e);
        let twice = simplify(&once.expr);
        prop_assert_eq!(&twice.expr, &once.expr, "{}", e);
        prop_assert!(twice.guards.is_empty(), "{} → {} → {}", e, once, twice);
    }

    /// A plot means its simplified form and guards: the printed result is the same plot
    /// exactly when nothing was lost (x + x and 2x are; x/x and 1 aren't).
    #[test]
    fn meaning_is_the_simplified_form(e in partial_expr(true)) {
        let s = simplify(&e);
        let same = mathcore::meaning(&format!("y = {e}")) == mathcore::meaning(&format!("y = {}", s.expr));
        prop_assert_eq!(same, s.guards.is_empty(), "{} → {}", e, s);
    }

    /// The order of a sum's or product's parts doesn't change the plot.
    #[test]
    fn meaning_ignores_order(a in partial_expr(true), b in partial_expr(true)) {
        let m = |text: String| mathcore::meaning(&format!("z = {text}"));
        prop_assert_eq!(m(format!("({a}) + ({b})")), m(format!("({b}) + ({a})")));
        prop_assert_eq!(m(format!("({a})*({b})")), m(format!("({b})*({a})")));
    }
}
