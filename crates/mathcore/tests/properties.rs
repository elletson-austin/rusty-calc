//! Property tests: random inputs, checking rules that must hold for every input.

mod common;

use mathcore::{
    Argument, BinOp, Canon, Condition, Constant, Definition, Definitions, Expr, Func, Func2, Integer,
    Interval, ModP, Number, Poly, PolyFactors, Precision, Problem, Rational, Rel, Space, Type, TypeRule, Var,
    compile, diff, free_vars, graph_of, parse, parse_definition, parse_naming_constants, parse_with,
    result_type, simplify, simplify_keeping_form, solve_equation, solve_linear, zeros_in,
};
use proptest::prelude::*;

/// The default config with its cases divided by `divisor` (at least 1), taken after
/// `PROPTEST_CASES` is read. `proptest!` applies the environment over a test's own config, so
/// `cases: default().cases / 128` in a `proptest_config` was undone at 20,000 cases
/// (organization.md, "Why a few inputs take minutes").
fn divided(divisor: u32) -> ProptestConfig {
    let mut config = ProptestConfig::default();
    config.cases = (config.cases / divisor).max(1);
    config
}

/// `proptest!` for tests that run a share of the cases: `proptest_divided! { 128; fn … }`
/// runs `cases / 128` (`divided`); the rest is `proptest!`'s (shrinking, regressions file).
macro_rules! proptest_divided {
    ($divisor:expr;
     $(
        $(#[$meta:meta])*
        fn $test_name:ident($($parm:pat in $strategy:expr),+ $(,)?) $body:block
    )*) => {
        $(
            $(#[$meta])*
            fn $test_name() {
                let mut config = divided($divisor);
                config.test_name = Some(concat!(module_path!(), "::", stringify!($test_name)));
                proptest::proptest_helper!(@_BODY config ($($parm in $strategy),+) [] $body);
            }
        )*
    };
}

/// Single-letter variable names (not `e`, which reads as Euler's number).
fn var_name() -> impl Strategy<Value = Var> {
    prop::sample::select(vec!["a", "b", "s", "t", "x", "y", "z"]).prop_map(Var::literal)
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

/// Random expression trees: every kind of node, nested a few levels deep; some with
/// conditions, at the top, where they always are once read (C2c′).
fn expr() -> impl Strategy<Value = Expr> {
    let conditions = prop::collection::vec(condition(unguarded_expr()), 1..3);
    prop_oneof![
        4 => unguarded_expr(),
        1 => (unguarded_expr(), conditions).prop_map(|(e, cs)| Expr::guarded(e, cs)),
    ]
}

/// A condition on expressions from `side`, of any kind.
fn condition(side: impl Strategy<Value = Expr> + Clone) -> impl Strategy<Value = Condition> {
    let rel = prop::sample::select(vec![Rel::Less, Rel::LessEq, Rel::Greater, Rel::GreaterEq]);
    prop_oneof![
        side.clone().prop_map(Condition::NonZero),
        side.clone().prop_map(Condition::Defined),
        side.clone().prop_map(Condition::Integer),
        // a whole variable, which Canon reads (C4c): one of the side's, so it's one the
        // property evaluates at
        side.clone().prop_map(|e| match free_vars(&e).into_iter().next() {
            Some(v) => Condition::Integer(Expr::var(&v)),
            None => Condition::Integer(e),
        }),
        (side.clone(), prop::collection::vec((rel, side), 1..3)).prop_map(|(first, rest)| {
            let mut sides = vec![first];
            let mut ops = Vec::new();
            for (op, s) in rest {
                ops.push(op);
                sides.push(s);
            }
            Condition::Compare { sides, ops }
        }),
    ]
}

/// Random expression trees with no conditions: every other kind of node.
fn unguarded_expr() -> impl Strategy<Value = Expr> + Clone {
    let leaf = prop_oneof![
        number().prop_map(Expr::Num),
        // inf is only a bound of an integral: it's in no expression that reads back
        prop::sample::select(vec![Constant::Pi, Constant::E, Constant::I]).prop_map(Expr::Const),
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
            // what reading `integrate(f, t, a, b)` gives: exact where it can be (C3), else
            // the integral, worked out numerically when compiled
            (inner.clone(), var_name(), inner.clone(), inner).prop_map(|(f, var, lo, hi)| {
                let integral = |f: Expr, var, lo, hi| Expr::Integrate {
                    f: Box::new(f),
                    var,
                    lo: Box::new(lo),
                    hi: Box::new(hi),
                };
                match mathcore::definite(&f, var.as_str(), &lo, &hi) {
                    mathcore::Verdict::Found(found) => found.value,
                    // reading refuses these, a divergent one and an integrand with no value
                    // (a division by 0, ln(-1)): no tree
                    mathcore::Verdict::None(_) => f,
                    mathcore::Verdict::CantTell(why)
                        if why.to_string() == "the integrand divides by zero"
                            || why.to_string().starts_with("the integrand has no real value") =>
                    {
                        f
                    }
                    mathcore::Verdict::CantTell(_) => integral(f, var, lo, hi),
                }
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

    /// Antiderivatives are right (C3, decision 7: checked here, not at run time): for an
    /// integrand that has one (f = ∂F/∂x of a random F), whatever `antiderivative` finds
    /// differentiates back to f (Track C's oracle, at a random point).
    #[test]
    fn antiderivatives_differentiate_back(big_f in smooth_expr(), x in -1.5f64..1.5, y in -1.5f64..1.5) {
        let f = diff(&big_f, "x").unwrap();
        let Ok(found) = mathcore::antiderivative(&f, "x") else { return Ok(()) };
        let back = diff(&found.result, "x").unwrap();
        let expected = compile(&f, &["x", "y"]).unwrap().eval(&[x, y]);
        let got = compile(&back, &["x", "y"]).unwrap().eval(&[x, y]);
        prop_assume!(expected.is_finite() && expected.abs() < 1e8);
        prop_assert!((got - expected).abs() <= 1e-8 * (1.0 + expected.abs()), "∫ {} = {}: its derivative is {} at ({}, {}), not {}", f, found.result, got, x, y, expected);
    }
}

proptest_divided! { 4;
    /// Trig powers (I2): every sinᵐcosⁿ, tanᵐsecⁿ and cotᵐcscⁿ of a linear argument, and
    /// every sinᵐ/cosⁿ and cosᵐ/sinⁿ, is found, and differentiates back to itself.
    #[test]
    fn trig_powers_are_found(
        family in 0usize..5, m in 0i64..9, n in 0i64..9, a in 1i64..4, b in -2i64..3, x in 0.1f64..1.4,
    ) {
        check_trig_power(family, m, n, a, b, x)?;
    }
}

proptest! {
    /// An exact definite integral (C3, decision 5) equals the numeric one. The interval is
    /// cut in 8, the 64-node rule on each: one rule on the whole was off by 3e-8 for a
    /// steep atan(e⁴x), where the exact answer agreed with a 40-piece sum to 1e-15.
    #[test]
    fn exact_definite_integrals_match_numeric(f in smooth_expr(), lo in -1.0f64..1.0, width in 0.0f64..1.0, y in -1.5f64..1.5) {
        // a huge part (sin(e^24)) is ill-conditioned: rounded two ways, it differs in the 6th digit
        if !no_part_is_huge(&f, lo, y) {
            return Ok(());
        }
        let at = |s: f64| Expr::Num(Number::from_f64(lo + width * s));
        let Some(exact) = mathcore::definite(&f, "x", &at(0.0), &at(1.0)).into_found() else { return Ok(()) };
        let piece = |k: u32| Expr::Integrate {
            f: Box::new(f.clone()),
            var: Var::literal("x"),
            lo: Box::new(at(f64::from(k) / 8.0)),
            hi: Box::new(at(f64::from(k + 1) / 8.0)),
        };
        let numeric = (0..8).map(piece).reduce(|a, b| Expr::bin(BinOp::Add, a, b)).expect("8 pieces");
        let (a, b) = (compile(&exact, &["y"]).unwrap().eval(&[y]), compile(&numeric, &["y"]).unwrap().eval(&[y]));
        prop_assume!(b.is_finite() && b.abs() < 1e6);
        prop_assert!((a - b).abs() <= 1e-8 * (1.0 + b.abs()), "∫ {} dx: exact {} = {} vs numeric {}", f, exact, a, b);
    }

    /// Dual numbers and `diff` agree (D1, derivatives.md): along any direction u, the dual
    /// pass gives ∂f/∂x·u₁ + ∂f/∂y·u₂ with `diff`'s partials, and the value as `eval` does.
    /// Two independent paths through the chain rule, each the other's oracle.
    #[test]
    fn dual_numbers_agree_with_diff(
        e in smooth_expr(), x in -1.5f64..1.5, y in -1.5f64..1.5, u in -2.0f64..2.0, v in -2.0f64..2.0,
    ) {
        let f = compile(&e, &["x", "y"]).unwrap();
        let partial = |var: &str| compile(&diff(&e, var).unwrap(), &["x", "y"]).unwrap().eval(&[x, y]);
        let symbolic = partial("x") * u + partial("y") * v;
        let (value, dual) = f.eval_jvp(&[x, y], &[u, v]);
        prop_assert_eq!(value.to_bits(), f.eval(&[x, y]).to_bits(), "{}: the value part is eval's", e);
        prop_assume!(symbolic.is_finite() && symbolic.abs() < 1e12);
        // cos((y - 5)^6) is ill-conditioned: rounded two ways, it differs in the 9th digit
        if !no_part_is_huge(&e, x, y) {
            return Ok(());
        }
        // the same calculus, rounded in a different order
        prop_assert!((dual - symbolic).abs() <= 1e-9 * (1.0 + symbolic.abs()), "{}: dual {} vs diff {}", e, dual, symbolic);
    }

    /// Both paths of every derivative operation agree (D2, derivatives.md): at a point
    /// `div F = trace J(p)` and the rest of the operations through J or through each
    /// partial's own formula, and as formulas the two paths print the same.
    #[test]
    fn derivative_paths_agree(
        a in smooth_expr(), b in smooth_expr(), x in -1.5f64..1.5, y in -1.5f64..1.5,
        u in -2.0f64..2.0, v in -2.0f64..2.0,
    ) {
        use mathcore::Path;
        let vars = ["x".to_string(), "y".to_string()];
        let names = ["x", "y"];
        let parts = [a.clone(), b.clone()];
        let same = |p: f64, q: f64| (p.is_nan() && q.is_nan()) || p == q || (p - q).abs() <= 1e-9 * (1.0 + p.abs().max(q.abs()));
        let g = |way| mathcore::gradient_at(&a, &names, &[x, y], way).unwrap();
        let (gd, gj) = (g(Path::Direct), g(Path::Jacobian));
        prop_assert!(gd.iter().zip(&gj).all(|(p, q)| same(*p, *q)), "grad {}: {:?} {:?}", a, gd, gj);
        let dir = |way| mathcore::directional_at(&a, &names, &[x, y], &[u, v], way).unwrap();
        prop_assume!(gd.iter().all(|s| s.is_finite() && s.abs() < 1e6));
        prop_assert!(same(dir(Path::Direct), dir(Path::Jacobian)), "directional {}", a);
        let div = |way| mathcore::divergence_at(&parts, &names, &[x, y], way).unwrap();
        let curl = |way| mathcore::curl_at(&parts, &names, &[x, y], way).unwrap();
        prop_assert!(same(div(Path::Direct), div(Path::Jacobian)), "div ({}, {})", a, b);
        prop_assert!(same(curl(Path::Direct)[0], curl(Path::Jacobian)[0]), "curl ({}, {})", a, b);
        // div F is the trace of J(p): the diagonal of the grid
        let grid = mathcore::jacobian_at(&parts, &names, &[x, y]).unwrap();
        prop_assert!(same(div(Path::Direct), grid[0][0] + grid[1][1]), "trace ({}, {})", a, b);
        // formulas: both paths simplify the same diffs, so print the same
        let text = |list: Result<Vec<Expr>, mathcore::MathError>| list.map(|l| l.iter().map(ToString::to_string).collect::<Vec<_>>());
        prop_assert_eq!(
            text(mathcore::gradient_formula(&a, &vars, Path::Direct)),
            text(mathcore::gradient_formula(&a, &vars, Path::Jacobian)),
            "grad formula {}", a
        );
        prop_assert_eq!(
            mathcore::divergence_formula(&parts, &vars, Path::Direct).map(|e| e.to_string()),
            mathcore::divergence_formula(&parts, &vars, Path::Jacobian).map(|e| e.to_string())
        );
        prop_assert_eq!(
            text(mathcore::curl_formula(&parts, &vars, Path::Direct)),
            text(mathcore::curl_formula(&parts, &vars, Path::Jacobian))
        );
        // hessdet's J path takes f_ba as f_ab, so it prints as the direct path does (it once
        // took f_ba from its own diff and printed another form); and the numbers agree
        prop_assert_eq!(
            mathcore::hessian_det_formula(&a, "x", "y", Path::Direct).map(|e| e.to_string()),
            mathcore::hessian_det_formula(&a, "x", "y", Path::Jacobian).map(|e| e.to_string()),
            "hessdet formula {}", a
        );
        let hd = |way| mathcore::hessian_det_formula(&a, "x", "y", way).map(|e| compile(&e, &names).unwrap().eval(&[x, y]));
        if let (Ok(p), Ok(q)) = (hd(Path::Direct), hd(Path::Jacobian)) {
            prop_assume!(p.is_finite() && p.abs() < 1e9);
            prop_assert!(same(p, q), "hessdet {}: {} {}", a, p, q);
        }
    }

    /// Read with constants as names (G4, the GPU's text), and given their values as inputs,
    /// a text means what it means read with the values put in: directly, through a function
    /// whose body uses them, and through a constant worked out from another (`k = 2*a`).
    #[test]
    fn constants_as_names_mean_their_values(
        e in smooth_expr(),
        a in -2.0f64..2.0,
        b in -2.0f64..2.0,
        x in -2.0f64..2.0,
        y in -2.0f64..2.0,
    ) {
        let list = [format!("f(x, y) = {e} + a*x"), format!("a = {a:?}"), format!("b = {b:?}"), "k = 2*a".into()];
        let list: Vec<Definition> = list.iter().map(|t| parse_definition(t).unwrap()).collect();
        let defs = Definitions::new(&list).unwrap();
        let text = "f(a*x + b, y - k) * b + k";
        let Ok(values) = parse_with(text, &defs) else { return Ok(()) };
        let expected = compile(&values, &["x", "y"]).unwrap().eval(&[x, y]);
        prop_assume!(expected.is_finite());
        let names = parse_naming_constants(text, &defs).unwrap();
        prop_assert!(free_vars(&names).iter().all(|v| ["x", "y", "a", "b", "k"].contains(&v.as_str())));
        let named = compile(&names, &["x", "y", "a", "b", "k"]).unwrap().eval(&[x, y, a, b, 2.0 * a]);
        prop_assert!((expected - named).abs() <= 1e-9 * (1.0 + expected.abs()), "{} with f(x, y) = {}: {} vs {}", text, e, named, expected);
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

    /// A result's type is its rule's in the one table (R3a, R3b), from its operands' types:
    /// ∇, div, curl, the Jacobian, det and transpose of a Jacobian, a matrix product, and a
    /// named result taking its operand's parameters (decision 10). For random bodies, so no
    /// body's shape leaks into a type.
    #[test]
    fn an_operations_result_type_is_its_rule(
        f in smooth_expr(), p in smooth_expr(), q in smooth_expr(),
        three in any::<bool>(), (r, k, c) in (1usize..4, 1usize..4, 1usize..4),
    ) {
        let (params, n) = if three { ("x, y, z", 3) } else { ("x, y", 2) };
        let third = if three { ", 1" } else { "" };
        let matrix = |rows: usize, columns: usize| {
            let row = format!("[{}]", vec!["1"; columns].join(", "));
            format!("[{}]", vec![row; rows].join(", "))
        };
        let lines = [
            format!("f({params}) = {f}"),
            format!("F({params}) = ({p}, {q}{third})"),
            format!("g({params}) = grad(f)"),
            "h = grad(f)".to_string(),
            "dv = div(F)".to_string(),
            "c = curl(F)".to_string(),
            "J = jacobian(F)".to_string(),
            "K = jacobian(f)".to_string(),
            "D = det(J)".to_string(),
            "T = transpose(K)".to_string(),
            format!("A = {}", matrix(r, k)),
            format!("B = {}", matrix(k, c)),
            "C = A*B".to_string(),
        ];
        let parsed: Vec<Definition> = lines.iter().map(|l| parse_definition(l).unwrap()).collect();
        let defs = Definitions::new(&parsed).unwrap();
        let ty = |name: &str| defs.type_of(name).unwrap();
        prop_assert_eq!(ty("f"), Type::map(Space::reals(n), Space::REAL));
        prop_assert_eq!(ty("F"), Type::map(Space::reals(n), Space::reals(n)));
        let rule = |rule: TypeRule, names: &[&str]| {
            let args: Vec<Argument> = names.iter().map(|name| Argument::new(Some(name), ty(name))).collect();
            result_type(rule, &args).unwrap()
        };
        prop_assert_eq!(ty("g"), rule(TypeRule::Grad, &["f"]));
        prop_assert_eq!(ty("h"), rule(TypeRule::Grad, &["f"]));
        prop_assert_eq!(ty("dv"), rule(TypeRule::Div, &["F"]));
        prop_assert_eq!(ty("c"), rule(TypeRule::Curl, &["F"]));
        prop_assert_eq!(ty("J"), rule(TypeRule::Jacobian, &["F"]));
        prop_assert_eq!(ty("K"), rule(TypeRule::Jacobian, &["f"]));
        prop_assert_eq!(ty("D"), rule(TypeRule::Det, &["J"]));
        prop_assert_eq!(ty("T"), rule(TypeRule::Transpose, &["K"]));
        prop_assert_eq!(ty("C"), rule(TypeRule::Product, &["A", "B"]));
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

// ---- exact fractions (Track C, C1a; big since I3a) ----

/// Small parts, medium parts (where two can be cross-multiplied in i128), and parts
/// anywhere in i128's range: what an i128 held before I3a. Polynomials are made of these:
/// their arithmetic still goes past i128 on the way (products of coefficients), and
/// coefficients of thousands of bits would make factoring's searches slow for no new case.
fn i128_rational() -> impl Strategy<Value = Rational> {
    let small = (-1000i128..1000, 1i128..1000).prop_map(|(n, d)| Rational::new(n, d).unwrap());
    let medium =
        (-(1i128 << 60)..(1i128 << 60), 1i128..(1i128 << 60)).prop_map(|(n, d)| Rational::new(n, d).unwrap());
    let large = (i128::MIN..=i128::MAX, 1i128..=i128::MAX).prop_map(|(n, d)| Rational::new(n, d).unwrap());
    prop_oneof![small, medium, large]
}

/// `i128_rational`'s, and big parts past i128 (products of i128s, up to about 500 bits).
fn rational() -> impl Strategy<Value = Rational> {
    let big =
        (big_integer(), big_integer()).prop_filter_map("a denominator isn't 0", |(n, d)| Rational::of(n, d));
    prop_oneof![3 => i128_rational(), 1 => big]
}

/// Parts small enough that cross-multiplying two of them fits in i128.
fn small_rational() -> impl Strategy<Value = Rational> {
    (-(1i128 << 60)..(1i128 << 60), 1i128..(1i128 << 60)).prop_map(|(n, d)| Rational::new(n, d).unwrap())
}

/// An independent gcd, the oracle `Integer::gcd` is checked against (on purpose not the
/// library's own).
fn gcd(a: i128, b: i128) -> u128 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// The numerator and denominator as plain numbers.
fn parts(q: &Rational) -> (i128, i128) {
    (q.numer().to_i128().unwrap(), q.denom().to_i128().unwrap())
}

/// Any i128, as an Integer.
fn integer() -> impl Strategy<Value = Integer> {
    (i128::MIN..=i128::MAX).prop_map(Integer::from)
}

/// Integers past i128 too (I3a): a product of up to four i128s, plus one more, so every
/// size up to about 500 bits comes up, with limbs of every kind (all ones, zeros between).
fn big_integer() -> impl Strategy<Value = Integer> {
    let factor = prop_oneof![i128::MIN..=i128::MAX, Just(-1i128), Just(i128::MAX), Just(1i128 << 64)];
    (prop::collection::vec(factor, 1..=4), i128::MIN..=i128::MAX).prop_map(|(factors, extra)| {
        let product =
            factors.into_iter().fold(Integer::ONE, |p, f| p.checked_mul(&Integer::from(f)).unwrap());
        product.checked_add(&Integer::from(extra)).unwrap()
    })
}

/// Pairs of Integers that share a factor and whose product fits i128, half the time; any
/// two otherwise. Two random i128s almost never share a factor, so without these a wrong
/// gcd or lcm would pass (a planted lcm without the gcd did, 2026-11-24).
fn integer_pair() -> impl Strategy<Value = (Integer, Integer)> {
    let part = || -(1i128 << 40)..(1i128 << 40);
    prop_oneof![
        (integer(), integer()),
        (part(), part(), part()).prop_map(|(g, m, n)| (Integer::from(g * m), Integer::from(g * n))),
        // one limb each, the ends included, where gcd and whole fractions take a short way
        (limb(), limb()).prop_map(|(a, b)| (Integer::from(a), Integer::from(b))),
    ]
}

/// Any i64, its ends and 0 as often as the rest.
fn limb() -> impl Strategy<Value = i64> {
    prop_oneof![any::<i64>(), prop::sample::select(vec![i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX])]
}

/// Big pairs that share a big factor half the time (as `integer_pair`, past i128).
fn big_integer_pair() -> impl Strategy<Value = (Integer, Integer)> {
    prop_oneof![
        (big_integer(), big_integer()),
        (big_integer(), big_integer(), big_integer())
            .prop_map(|(g, m, n)| (g.checked_mul(&m).unwrap(), g.checked_mul(&n).unwrap())),
    ]
}

/// n mod p in 0..p, by Horner's rule on the decimal digits: an oracle for big arithmetic
/// that shares nothing with `Integer`'s limb code but printing.
fn mod_p(n: &Integer, p: u64) -> u64 {
    let text = n.to_string();
    let digits = text.strip_prefix('-').unwrap_or(&text);
    let r = digits.bytes().fold(0u128, |r, d| (r * 10 + u128::from(d - b'0')) % u128::from(p)) as u64;
    if text.starts_with('-') && r != 0 { p - r } else { r }
}

/// The exact value of a float, m·2^e.
fn exact(x: f64) -> Option<Rational> {
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    let fraction = (bits & ((1 << 52) - 1)) as i128;
    let (m, e) = if biased == 0 { (fraction, -1074) } else { (fraction | (1 << 52), biased - 1075) };
    let m = Rational::integer(if x.is_sign_negative() { -m } else { m });
    m.checked_mul(&Rational::integer(2).pow(e)?)
}

fn abs(q: Rational) -> Rational {
    if q.signum() < 0 { -q } else { q }
}

proptest! {
    /// Every fraction is in lowest terms, with a positive denominator, and the value it was
    /// made from.
    #[test]
    fn rationals_are_in_lowest_terms(n in i128::MIN..=i128::MAX, d in i128::MIN..=i128::MAX) {
        match Rational::new(n, d) {
            Some(q) => {
                prop_assert!(q.denom().signum() > 0);
                prop_assert_eq!(q.numer().gcd(q.denom()), Integer::ONE);
                prop_assert_eq!(n.signum() * d.signum(), i128::from(q.signum()));
                // n·den = num·d, past i128 if need be
                let (n, d) = (Integer::from(n), Integer::from(d));
                prop_assert_eq!(n.checked_mul(q.denom()), q.numer().checked_mul(&d));
            }
            None => prop_assert_eq!(d, 0),
        }
    }

    /// Whole numbers add, subtract and multiply as fractions as they do as Integers.
    #[test]
    fn whole_fractions_agree_with_integers((a, b) in integer_pair()) {
        let (p, q) = (Rational::from(a.clone()), Rational::from(b.clone()));
        prop_assert_eq!(p.checked_add(&q), a.checked_add(&b).map(Rational::from));
        prop_assert_eq!(p.checked_sub(&q), a.checked_sub(&b).map(Rational::from));
        prop_assert_eq!(p.checked_mul(&q), a.checked_mul(&b).map(Rational::from));
    }

    /// Integer's gcd is the greatest common divisor of the magnitudes (checked against an
    /// independent one), and its lcm the least common multiple.
    #[test]
    fn integer_gcd_and_lcm_are_right((a, b) in integer_pair()) {
        let (x, y) = (a.to_i128().unwrap(), b.to_i128().unwrap());
        let g = a.gcd(&b);
        prop_assert_eq!(g.to_string(), gcd(x, y).to_string());
        prop_assert_eq!(b.gcd(&a), g.clone(), "symmetric");
        prop_assert!(g.signum() >= 0);
        let l = a.checked_lcm(&b).unwrap();
        if a.is_zero() || b.is_zero() {
            prop_assert!(l.is_zero());
        } else {
            // lcm · gcd = |a · b|
            prop_assert_eq!(l.checked_mul(&g), a.checked_mul(&b).map(|p| p.abs()));
        }
    }

    /// Integer arithmetic matches i128's wherever i128's result fits, and goes past it
    /// where it doesn't (I3a: nothing an i128 holds overflows now).
    #[test]
    fn integer_arithmetic_matches_i128((a, b) in integer_pair()) {
        let (x, y) = (a.to_i128().unwrap(), b.to_i128().unwrap());
        let agrees = |big: Option<Integer>, small: Option<i128>| match small {
            Some(v) => big.and_then(|n| n.to_i128()) == Some(v),
            None => big.is_some_and(|n| n.to_i128().is_none()),
        };
        prop_assert!(agrees(a.checked_add(&b), x.checked_add(y)));
        prop_assert!(agrees(a.checked_sub(&b), x.checked_sub(y)));
        prop_assert!(agrees(a.checked_mul(&b), x.checked_mul(y)));
        if y != 0 {
            // i128's only overflow here is MIN / −1, whose remainder is 0
            prop_assert!(agrees(a.checked_rem(&b), x.checked_rem(y).or(Some(0))));
            prop_assert!(agrees(a.checked_div_rem(&b).map(|(q, _)| q), x.checked_div(y)));
        }
        prop_assert_eq!(a.cmp(&b), x.cmp(&y));
        prop_assert!(agrees(Some(-&a), x.checked_neg()));
        prop_assert_eq!(a.to_string(), x.to_string());
    }
}

proptest_divided! { 4;
    /// Big integers (I3a) follow the laws: division is q·b + r with |r| < |b| and r of a's
    /// sign; adding and multiplying undo; the gcd divides both and leaves nothing common;
    /// they print and read back; and every result agrees, modulo primes, with arithmetic
    /// on the decimal digits (`mod_p`, sharing no code with the limbs).
    #[test]
    fn big_integers_follow_the_laws((a, b) in big_integer_pair()) {
        for p in [2u64, 3, 1_000_000_007, (1 << 61) - 1] {
            let (x, y, p128) = (u128::from(mod_p(&a, p)), u128::from(mod_p(&b, p)), u128::from(p));
            prop_assert_eq!(u128::from(mod_p(&a.checked_add(&b).unwrap(), p)), (x + y) % p128);
            prop_assert_eq!(u128::from(mod_p(&a.checked_sub(&b).unwrap(), p)), (x + p128 - y) % p128);
            prop_assert_eq!(u128::from(mod_p(&a.checked_mul(&b).unwrap(), p)), x * y % p128);
        }
        prop_assert_eq!(a.checked_add(&b).and_then(|s| s.checked_sub(&b)), Some(a.clone()));
        if !b.is_zero() {
            let (q, r) = a.checked_div_rem(&b).unwrap();
            prop_assert_eq!(q.checked_mul(&b).and_then(|qb| qb.checked_add(&r)), Some(a.clone()));
            prop_assert!(r.abs() < b.abs(), "{} rem {} is {}", a, b, r);
            prop_assert!(r.is_zero() || r.signum() == a.signum());
            prop_assert_eq!(a.checked_rem(&b), Some(r));
            prop_assert_eq!(
                a.checked_mul(&b).and_then(|ab| ab.checked_div_rem(&b)),
                Some((a.clone(), Integer::ZERO))
            );
            let g = a.gcd(&b);
            let (ga, gb) = (a.checked_div_rem(&g).unwrap(), b.checked_div_rem(&g).unwrap());
            prop_assert!(ga.1.is_zero() && gb.1.is_zero(), "gcd {} divides both", g);
            prop_assert_eq!(ga.0.gcd(&gb.0), Integer::ONE);
        }
        let text = a.to_string();
        let read = match text.strip_prefix('-') {
            Some(rest) => Integer::from_decimal(rest).map(|n| -n),
            None => Integer::from_decimal(&text),
        };
        prop_assert_eq!(read, Some(a.clone()));
        prop_assert_eq!(a.cmp(&b), a.checked_sub(&b).unwrap().cmp(&Integer::ZERO));
        let square = a.checked_mul(&a).unwrap();
        prop_assert_eq!(square.sqrt_exact(), Some(a.abs()));
        let twelve_squares = square.checked_mul(&Integer::from(12i64)).unwrap();
        if let Some((k, m)) = twelve_squares.square_part() {
            prop_assert_eq!(k.checked_mul(&k).and_then(|k2| k2.checked_mul(&m)), Some(twelve_squares));
        }
    }
}

proptest! {
    /// Arithmetic never panics: it answers, or gives None past the bound.
    #[test]
    fn rational_arithmetic_never_panics(a in rational(), b in rational(), k in -300i32..300) {
        let _ = (a.checked_add(&b), a.checked_sub(&b), a.checked_mul(&b), a.checked_div(&b), a.recip(), a.pow(k), -&a, a.cmp(&b));
        let _ = (a.to_f64(), a.to_decimal(), a.to_string(), a.to_integer());
    }

    /// The field laws, wherever the results are within the bound.
    #[test]
    fn rationals_follow_the_field_laws(a in rational(), b in rational(), c in rational()) {
        if let (Some(ab), Some(ba)) = (a.checked_add(&b), b.checked_add(&a)) { prop_assert_eq!(ab, ba); }
        if let (Some(ab), Some(ba)) = (a.checked_mul(&b), b.checked_mul(&a)) { prop_assert_eq!(ab, ba); }
        if let (Some(l), Some(r)) = (a.checked_add(&b).and_then(|ab| ab.checked_add(&c)), b.checked_add(&c).and_then(|bc| a.checked_add(&bc))) {
            prop_assert_eq!(l, r);
        }
        if let (Some(l), Some(r)) = (a.checked_mul(&b).and_then(|ab| ab.checked_mul(&c)), b.checked_mul(&c).and_then(|bc| a.checked_mul(&bc))) {
            prop_assert_eq!(l, r);
        }
        if let (Some(l), Some(r)) =
            (b.checked_add(&c).and_then(|bc| a.checked_mul(&bc)), a.checked_mul(&b).zip(a.checked_mul(&c)).and_then(|(ab, ac)| ab.checked_add(&ac)))
        {
            prop_assert_eq!(l, r);
        }
        prop_assert_eq!(a.checked_add(&-&a), Some(Rational::ZERO));
        prop_assert_eq!(a.checked_sub(&a), Some(Rational::ZERO));
        prop_assert_eq!(a.checked_add(&Rational::ZERO), Some(a.clone()));
        prop_assert_eq!(a.checked_mul(&Rational::ONE), Some(a.clone()));
        if !a.is_zero() {
            prop_assert_eq!(a.checked_mul(&a.recip().unwrap()), Some(Rational::ONE));
            prop_assert_eq!(a.checked_div(&a), Some(Rational::ONE));
        }
        if let Some(diff) = a.checked_sub(&b) { prop_assert_eq!(diff.checked_add(&b), Some(a.clone())); }
        if let Some(quot) = a.checked_div(&b) { prop_assert_eq!(quot.checked_mul(&b), Some(a.clone())); }
    }

    /// With medium parts the answers match cross-multiplication in i128.
    #[test]
    fn small_rational_arithmetic_matches_cross_multiplying(a in small_rational(), b in small_rational()) {
        let ((p, q), (r, s)) = (parts(&a), parts(&b));
        prop_assert_eq!(a.checked_mul(&b), Rational::new(p * r, q * s));
        prop_assert_eq!(a.checked_add(&b), Rational::new(p * s + r * q, q * s));
        prop_assert_eq!(a.cmp(&b), (p * s).cmp(&(r * q)));
    }

    /// Ordering is by value: a < b exactly when b − a is positive.
    #[test]
    fn rational_order_is_by_value(a in rational(), b in rational()) {
        if let Some(diff) = b.checked_sub(&a) {
            prop_assert_eq!(a.cmp(&b), Rational::ZERO.cmp(&diff));
        }
        prop_assert_eq!(a.cmp(&b), b.cmp(&a).reverse());
        prop_assert_eq!(a == b, a.cmp(&b) == std::cmp::Ordering::Equal);
        // and agrees with the floats when they're far enough apart to tell
        let (x, y) = (a.to_f64(), b.to_f64());
        if x.is_finite() && y.is_finite() && (x - y).abs() > 1e-9 * (x.abs() + y.abs()) {
            prop_assert_eq!(a.cmp(&b), x.partial_cmp(&y).unwrap());
        }
    }

    /// Integer powers agree with repeated multiplication.
    #[test]
    fn rational_powers_are_repeated_products(a in rational(), k in -6i32..6) {
        let mut product = Some(Rational::ONE);
        for _ in 0..k.unsigned_abs() {
            product = product.and_then(|p| p.checked_mul(&a));
        }
        let expected = if k < 0 { product.and_then(|p| p.recip()) } else { product };
        prop_assert_eq!(a.pow(k), expected);
    }

    /// An f64 turns into the decimal it prints as, which turns back into the same f64:
    /// every finite f64 since I3a, the largest and the subnormals too.
    #[test]
    fn floats_round_trip_through_rationals(
        x in prop_oneof![-1e30f64..1e30, -1.0f64..1.0, -1e-15f64..1e-15, prop::num::f64::NORMAL | prop::num::f64::SUBNORMAL]
    ) {
        let q = Rational::from_f64(x);
        prop_assert!(q.is_some(), "{} should be a fraction", x);
        prop_assert_eq!(q.unwrap().to_f64(), x);
    }

    /// to_f64 is the nearest float: the fraction is no closer to either neighbouring float
    /// (compared exactly, using the floats' exact values).
    #[test]
    fn to_f64_is_the_nearest_float(a in rational()) {
        let x = a.to_f64();
        if let (Some(lo), Some(mid), Some(hi)) = (exact(x.next_down()), exact(x), exact(x.next_up())) {
            let gaps = (a.checked_sub(&lo).map(abs), a.checked_sub(&mid).map(abs), a.checked_sub(&hi).map(abs));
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
    fn decimal_reading_agrees_with_f64(text in "[0-9]{1,60}(\\.[0-9]{0,60})?([eE][+-]?[0-9]{1,3})?") {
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
        // approx() keeps the polynomial exact: its roots are found from exact coefficients
        Expr::RootSum { body, .. } => all_approximate(body),
        Expr::Sum { .. } | Expr::Piecewise { .. } => mathcore::children(e).into_iter().all(all_approximate),
        Expr::Guarded(v, _) => all_approximate(v),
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
        if let Some(folded) = Number::fold(op, &a, &b) {
            let (x, y) = (a.to_f64(), b.to_f64());
            let float = match op {
                BinOp::Add => x + y,
                BinOp::Sub => x - y,
                BinOp::Mul => x * y,
                BinOp::Div => x / y,
                BinOp::Pow => x.powf(y),
            };
            let value = folded.to_f64();
            if !value.is_finite() {
                // an exact number past f64 (I3a: 1000^300), where f64 overflows too
                prop_assert!(folded.is_exact() && !float.is_finite(), "{:?} {:?} {:?} = {:?}", a, op, b, folded);
                return Ok(());
            }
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

    /// A perfect kth power to the power p/k folds exactly, to what the root then power
    /// gives: ((n/d)^k)^(p/k) = (n/d)^p, undefined (`None`) where 0 meets a negative power.
    #[test]
    fn a_perfect_power_to_a_fractional_power_is_exact(
        n in 0i128..40, d in 1i128..40, k in 2i128..7, p in -4i128..5,
    ) {
        let base = Number::Exact(Rational::new(n, d).unwrap());
        let power = Number::fold(BinOp::Pow, &base, &Number::int(k as i64)).unwrap();
        let exponent = Number::Exact(Rational::new(p, k).unwrap());
        let root = Number::fold(BinOp::Pow, &power, &exponent);
        let expected = Number::fold(BinOp::Pow, &base, &Number::int(p as i64));
        prop_assert_eq!(root, expected);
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
            Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => true, // not generated here
        }
}

fn has_approximate(e: &Expr) -> bool {
    match e {
        Expr::Num(n) => !n.is_exact(),
        Expr::Const(_) | Expr::Var(_) => false,
        Expr::Neg(f) | Expr::Call(_, f) | Expr::Diff(f, _) => has_approximate(f),
        Expr::Bin(_, a, b) | Expr::Call2(_, a, b) => has_approximate(a) || has_approximate(b),
        Expr::Integrate { f, lo, hi, .. } => has_approximate(f) || has_approximate(lo) || has_approximate(hi),
        Expr::RootSum { poly, body, .. } => has_approximate(poly) || has_approximate(body),
        Expr::Sum { .. } | Expr::Piecewise { .. } => mathcore::children(e).into_iter().any(has_approximate),
        Expr::Guarded(v, _) => has_approximate(v),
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
            Expr::Diff(..)
            | Expr::Integrate { .. }
            | Expr::RootSum { .. }
            | Expr::Sum { .. }
            | Expr::Piecewise { .. }
            | Expr::Guarded(..) => true, // not generated here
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
        // a canonical form is relative to the whole-number guards it was built under:
        // sec(π·s) {s in Z} is (−1)^s, which only means the atom (−1)ˢ where s ∈ ℤ is
        // known. The form holds the value; the guards travel apart (simplify's pieces),
        // so reading it back says them again (`parity_forms_need_their_guard_to_read_back`)
        let again = Expr::guarded(again, whole_guards(&e));
        // reading works out an integral it can (C3): when canonicalizing made one exact (its
        // integrand 0/0 became 0), the reading is that integral's value, not the node
        if integrals(&again) < integrals(&c.to_expr().expect("small trees print")) {
            return Ok(());
        }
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
    fn powers_of_a_positive_base_ignore_grouping(
        two in (0usize..15, 0usize..15),
        picks in prop::collection::vec((any::<bool>(), 0usize..4, -3i128..5, 1i128..4, -2i64..3), 2..6),
        split in 1usize..5,
        turn in 0usize..5,
    ) {
        // b^(x·j + n/d)^k for bases, some with
        // parts in common: grouped and ordered two ways they're one form, which reads back
        // and, round 34, bases that are powers themselves (of π, e, or of a smaller number)
        let bases = [
            "pi", "e", "2", "2/3", "(2*pi)", "(pi^(1/3))", "(3*2^(1/2))", "(pi^(1/2))",
            "(e^2)", "(1/pi)", "4", "8", "(1/4)", "sqrt(2)", "(e^x)",
        ];
        let factors: Vec<String> = picks
            .iter()
            .map(|&(b, j, n, d, k)| {
                let x = ["", "", "x + ", "-x + "][j];
                format!("({}^({x}({n})/{d}))^({k})", bases[if b { two.0 } else { two.1 }])
            })
            .collect();
        let split = split.min(factors.len() - 1);
        let mut turned = factors.clone();
        turned.rotate_left(turn % factors.len());
        let whole = parse(&factors.join("*")).unwrap();
        let form = canonical(&whole);
        prop_assert!(form.is_some(), "{}", whole);
        let grouped = format!("({})*({})", factors[..split].join("*"), factors[split..].join("*"));
        for other in [grouped, turned.join("*")] {
            prop_assert_eq!(&form, &canonical(&parse(&other).unwrap()), "{} vs {}", whole, other);
        }
        let printed = form.as_ref().and_then(Canon::to_expr).unwrap();
        prop_assert_eq!(&form, &canonical(&printed), "{} reads back as {}", whole, printed);
        for x in [-1.3, 0.4, 2.1] {
            let at = |e: &Expr| compile(e, &["x", "y"]).unwrap().eval(&[x, 0.7]);
            let (written, value) = (at(&whole), at(&printed));
            prop_assert!((written - value).abs() <= 1e-9 * written.abs(), "{whole} is {written}, {printed} {value}");
        }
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
/// stays a power (docs/design/cas/c2-polynomials.md, "C2a as built", notes it).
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
        Expr::RootSum { poly, body, .. } => has_huge_number(poly) || has_huge_number(body),
        Expr::Sum { .. } | Expr::Piecewise { .. } => mathcore::children(e).into_iter().any(has_huge_number),
        Expr::Guarded(v, _) => has_huge_number(v),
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
/// were. Through a product or quotient of sums too (−4·(a sum)/645, an antiderivative's
/// derivative): the sizes multiply, divided by the divisor's value.
fn magnitude(e: &Expr, x: f64, y: f64) -> f64 {
    let value = || compile(e, &["x", "y"]).unwrap().eval(&[x, y]).abs();
    match e {
        Expr::Bin(BinOp::Add | BinOp::Sub, a, b) => magnitude(a, x, y).max(magnitude(b, x, y)),
        Expr::Neg(a) | Expr::Guarded(a, _) => magnitude(a, x, y),
        Expr::Bin(BinOp::Mul, a, b) => magnitude(a, x, y) * magnitude(b, x, y),
        Expr::Bin(BinOp::Div, a, b) => magnitude(a, x, y) / value_at(b, x, y).abs(),
        // digits lost inside a call carry through it: atan' ≤ 1, so at most one to one; an
        // error δ in exp's argument makes the value off by a factor 1 + δ
        Expr::Call(Func::Atan, a) => value().max(magnitude(a, x, y)),
        Expr::Call(Func::Exp, a) => value() * magnitude(a, x, y).max(1.0),
        // through a power a^p: an error δ in a moves a^p by about |p|·|a|^(p−1)·δ, which
        // a fractional power of a base near 0 makes large
        Expr::Bin(BinOp::Pow, a, p) if matches!(**p, Expr::Num(_)) => {
            let (base, p) = (value_at(a, x, y).abs(), value_at(p, x, y));
            let spread = p.abs() * base.powf(p - 1.0) * magnitude(a, x, y);
            if spread.is_finite() { value().max(spread) } else { value() }
        }
        _ => value(),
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
        Expr::RootSum { poly, body, .. } => has_product_of_sum(poly) || has_product_of_sum(body),
        Expr::Sum { .. } | Expr::Piecewise { .. } => {
            mathcore::children(e).into_iter().any(has_product_of_sum)
        }
        Expr::Guarded(v, _) => has_product_of_sum(v),
    }
}

// ---- simplifying with guards (Track C, C1d) ----

/// Points where holes are likely (x/x at 0, 1/(x − 1) at 1): random reals almost never
/// land on one.
fn hole_point() -> impl Strategy<Value = f64> {
    prop::sample::select(vec![0.0, 1.0, -1.0, 2.0, -2.0, 0.5, 3.0])
}

fn guard_holds(guard: &Condition, x: f64, y: f64) -> bool {
    let value = |e: &Expr| compile(e, &["x", "y"]).unwrap().eval(&[x, y]);
    match guard {
        Condition::NonZero(e) => {
            let v = value(e);
            v.is_finite() && v != 0.0
        }
        Condition::Defined(e) => value(e).is_finite(),
        Condition::Integer(e) => {
            let v = value(e);
            v.is_finite() && v == v.trunc()
        }
        Condition::NotInteger(e) => {
            let v = value(e);
            v.is_finite() && v != v.trunc()
        }
        Condition::Compare { sides, ops } => sides.windows(2).zip(ops).all(|(pair, op)| {
            let (a, b) = (value(&pair[0]), value(&pair[1]));
            match op {
                Rel::Less => a < b,
                Rel::LessEq => a <= b,
                Rel::Greater => a > b,
                Rel::GreaterEq => a >= b,
            }
        }),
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
        Expr::Diff(..)
        | Expr::Integrate { .. }
        | Expr::RootSum { .. }
        | Expr::Sum { .. }
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => false, // not generated here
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

// ---- polynomials in one variable (Track C, C2b) ----

/// Small fractions, for coefficients whose products stay far from i128's edge.
fn coefficient() -> impl Strategy<Value = Rational> {
    prop_oneof![
        3 => (-9i128..10).prop_map(Rational::integer),
        1 => (-9i128..10, 1i128..6).prop_map(|(n, d)| Rational::new(n, d).unwrap()),
    ]
}

/// Polynomials of degree up to 6 with small coefficients (zero included).
fn small_poly() -> impl Strategy<Value = Poly> {
    prop::collection::vec(coefficient(), 0..8).prop_map(|c| Poly::new(c).unwrap())
}

/// Polynomials with coefficients anywhere in i128's range: where overflow happens.
fn wide_poly() -> impl Strategy<Value = Poly> {
    prop::collection::vec(prop_oneof![coefficient(), i128_rational()], 0..6)
        .prop_map(|c| Poly::new(c).unwrap())
}

/// A polynomial with planted roots: c · ∏ (a·x − b)^k, times an irreducible quadratic
/// x² + bx + c (b² < 4c) or not, with the planted roots b/a and their multiplicities
/// (a root planted twice has the multiplicities added).
fn planted_poly() -> impl Strategy<Value = (Poly, Vec<(Rational, usize)>)> {
    let linear = (1i128..4, -5i128..6, 1usize..4);
    let quadratic = prop::option::of((-2i128..3, 2i128..5));
    (prop::collection::vec(linear, 1..4), quadratic, prop_oneof![Just(1i128), -6i128..7])
        .prop_filter("a nonzero content", |(_, _, c)| *c != 0)
        .prop_map(|(factors, quadratic, c)| {
            let int = |n: i128| Rational::integer(n);
            let mut p = Poly::constant(int(c));
            let mut roots: Vec<(Rational, usize)> = Vec::new();
            for (a, b, k) in factors {
                let root = Rational::new(b, a).unwrap();
                for _ in 0..k {
                    p = p.checked_mul(&Poly::new(vec![int(-b), int(a)]).unwrap()).unwrap();
                }
                match roots.iter_mut().find(|(r, _)| *r == root) {
                    Some((_, m)) => *m += k,
                    None => roots.push((root, k)),
                }
            }
            if let Some((b, c)) = quadratic {
                p = p.checked_mul(&Poly::new(vec![int(c), int(b), int(1)]).unwrap()).unwrap();
            }
            (p, roots)
        })
}

/// Whether `d` divides `p` exactly (true when that can't be worked out: nothing to check).
fn divides(d: &Poly, p: &Poly) -> bool {
    p.div_rem(d).is_none_or(|(_, r)| r.is_zero())
}

/// An independent gcd, the oracle `Poly::gcd` is checked against: Euclid's algorithm over
/// the fractions, each remainder made primitive (how `Poly::gcd` worked before O4b).
/// `None` on overflow.
fn euclid_gcd(a: &Poly, b: &Poly) -> Option<Poly> {
    let (mut a, mut b) = (a.primitive()?.1, b.primitive()?.1);
    while !b.is_zero() {
        let (_, rem) = a.div_rem(&b)?;
        (a, b) = (b, rem.primitive()?.1);
    }
    Some(a)
}

fn has_degree_0(p: &Poly) -> bool {
    p.degree() == Some(0)
}

proptest! {
    /// Adding, multiplying and differentiating agree with the values, at any point.
    #[test]
    fn poly_arithmetic_matches_values(a in small_poly(), b in small_poly(), t in coefficient()) {
        let (at, bt) = (a.eval(&t).unwrap(), b.eval(&t).unwrap());
        prop_assert_eq!(a.checked_add(&b).unwrap().eval(&t).unwrap(), at.checked_add(&bt).unwrap());
        prop_assert_eq!(a.checked_sub(&b).unwrap().eval(&t).unwrap(), at.checked_sub(&bt).unwrap());
        prop_assert_eq!(a.checked_mul(&b).unwrap().eval(&t).unwrap(), at.checked_mul(&bt).unwrap());
        prop_assert_eq!((-a.clone()).eval(&t).unwrap(), -at);
        // the product rule, exactly
        let (da, db) = (a.derivative().unwrap(), b.derivative().unwrap());
        let rule = da.checked_mul(&b).unwrap().checked_add(&a.checked_mul(&db).unwrap()).unwrap();
        prop_assert_eq!(a.checked_mul(&b).unwrap().derivative().unwrap(), rule);
    }

    /// Division: a = b·q + r, with r zero or of lower degree than b.
    #[test]
    fn div_rem_divides(a in small_poly(), b in small_poly()) {
        let Some((q, r)) = a.div_rem(&b) else {
            prop_assert!(b.is_zero(), "only dividing by 0 fails with small coefficients");
            return Ok(());
        };
        prop_assert_eq!(b.checked_mul(&q).unwrap().checked_add(&r).unwrap(), a.clone());
        prop_assert!(r.is_zero() || r.degree() < b.degree(), "{:?} rem {:?} = {:?}", a, b, r);
    }

    /// p = content · primitive part, and the primitive part has whole coprime coefficients
    /// and a positive lead.
    #[test]
    fn primitive_parts_are_primitive(p in small_poly()) {
        let (c, q) = p.primitive().unwrap();
        prop_assert_eq!(q.checked_scale(&c).unwrap(), p.clone());
        if !p.is_zero() {
            prop_assert!(q.coeffs().iter().all(|c| c.is_integer()), "{:?}", q);
            prop_assert_eq!(q.coeffs().iter().fold(0, |g, c| gcd(g as i128, c.numer().to_i128().unwrap())), 1);
            prop_assert!(q.lead().unwrap().signum() > 0);
        }
    }

    /// The gcd divides both, is primitive, and is a multiple of any common factor planted.
    #[test]
    fn gcd_is_the_greatest_common_divisor(a in small_poly(), b in small_poly(), r in small_poly()) {
        let (ar, br) = (a.checked_mul(&r).unwrap(), b.checked_mul(&r).unwrap());
        // small inputs always have an answer (O4b: modulo primes, nothing grows on the way)
        let g = ar.gcd(&br).unwrap_or_else(|| panic!("gcd({:?}, {:?}) gave up", ar, br));
        prop_assert!(divides(&g, &ar) && divides(&g, &br), "gcd({:?}, {:?}) = {:?}", ar, br, g);
        prop_assert_eq!(&g.primitive().unwrap().1, &g, "primitive");
        if !ar.is_zero() || !br.is_zero() {
            prop_assert!(divides(&r, &g), "{:?} divides both, but not their gcd {:?}", r, g);
        }
        prop_assert_eq!(br.gcd(&ar), Some(g), "symmetric");
    }

    /// The gcd is what Euclid's algorithm over the fractions gives (the oracle: the way it
    /// was worked out before O4b), wherever that fits, also for wider inputs.
    #[test]
    fn gcd_agrees_with_euclid(a in small_poly(), b in small_poly(), r in small_poly(), w in wide_poly()) {
        for (x, y) in [(a.checked_mul(&r).unwrap(), b.checked_mul(&r).unwrap()), (w.clone(), a.clone()), (w.clone(), r.clone())] {
            if let Some(expected) = euclid_gcd(&x, &y) {
                prop_assert_eq!(x.gcd(&y), Some(expected), "gcd({:?}, {:?})", x, y);
            }
        }
    }

    /// Square-free parts multiply back to p exactly, have no repeated roots, and share none.
    #[test]
    fn square_free_parts_multiply_back((p, _) in planted_poly(), q in small_poly()) {
        for p in [p.clone(), p.checked_mul(&q).unwrap()] {
            let Some(sf) = p.square_free() else { continue };
            let mut product = Poly::constant(sf.content);
            for (i, s) in sf.parts.iter().enumerate() {
                for _ in 0..=i {
                    product = product.checked_mul(s).unwrap();
                }
                let ds = s.derivative().unwrap();
                prop_assert!(s.gcd(&ds).is_none_or(|g| has_degree_0(&g)), "{:?} has a repeated root", s);
                for t in &sf.parts[..i] {
                    prop_assert!(s.gcd(t).is_none_or(|g| has_degree_0(&g)), "{:?} and {:?} share a root", s, t);
                }
                prop_assert_eq!(&s.primitive().unwrap().1, s, "primitive");
            }
            prop_assert_eq!(product, p.clone());
            prop_assert!(sf.parts.last().is_none_or(|s| !has_degree_0(s)), "the last part isn't 1");
        }
    }

    /// Every planted root is in the square-free part of its multiplicity, and only there.
    #[test]
    fn square_free_finds_planted_multiplicities((p, roots) in planted_poly()) {
        let sf = p.square_free().unwrap();
        for (root, k) in roots {
            for (i, s) in sf.parts.iter().enumerate() {
                let is_root = s.eval(&root).unwrap().is_zero();
                prop_assert_eq!(is_root, i + 1 == k, "{} (×{}) in part {} of {:?}: {:?}", root, k, i + 1, p, sf);
            }
        }
    }

    /// A polynomial written as a canonical form reads back as itself, and prints as text
    /// that reads back as the same canonical form.
    #[test]
    fn polys_round_trip_through_canon(p in small_poly(), x in prop::sample::select(vec!["x", "t", "sin(x)", "pi"])) {
        let x = Canon::of(&parse(x).unwrap()).unwrap();
        let c = p.to_canon(&x).unwrap();
        prop_assert_eq!(Poly::of(&c, &x), Some(p.clone()));
        let printed = c.to_expr().unwrap();
        prop_assert_eq!(Canon::of(&printed), Some(c), "{}", printed);
    }

    /// Subresultants and resultants (I3b) are their definitions by determinants (the oracle
    /// has no subresultant algorithm in it); the last of the sequence is the gcd, up to a
    /// constant; and over `ModP` the same generic code gives the resultant over ℚ, reduced.
    #[test]
    fn subresultants_are_their_determinants(a in small_poly(), b in small_poly()) {
        let (Some(m), Some(n)) = (a.degree(), b.degree()) else { return Ok(()) };
        let (a, b) = if m >= n { (a, b) } else { (b, a) };
        let found = a.subresultants(&b).unwrap();
        prop_assert_eq!(&found.resultant, &common::resultant_by_sylvester(&a, &b));
        prop_assert_eq!(&found.sequence[..2], &[a.clone(), b.clone()]);
        for w in found.sequence.windows(2).skip(1) {
            let j = w[0].degree().unwrap() - 1;
            prop_assert_eq!(&w[1], &common::subresultant_by_determinants(&a, &b, j), "S_{}", j);
        }
        prop_assert_eq!(found.sequence.last().unwrap().monic(), a.gcd(&b).unwrap().monic());
        // modulo a prime: whole coefficients first (the primitive parts)
        let (a, b) = (a.primitive().unwrap().1, b.primitive().unwrap().1);
        let prime = 2_147_483_647;
        let modulo = |q: &Poly| Poly::new(q.coeffs().iter().map(|c| ModP::of(c.numer(), prime)).collect()).unwrap();
        let over_q = a.resultant(&b).unwrap();
        prop_assert_eq!(modulo(&a).resultant(&modulo(&b)), Some(ModP::of(over_q.numer(), prime)));
        // a gcd modulo p has at least the true gcd's degree
        let (gcd, gcd_mod) = (a.gcd(&b).unwrap(), modulo(&a).monic_gcd(&modulo(&b)).unwrap());
        prop_assert!(gcd_mod.degree() >= gcd.degree());
    }

    /// With coefficients anywhere in i128's range, nothing panics, and whatever is worked
    /// out is right where it can be checked.
    #[test]
    fn poly_overflow_is_none_never_wrong(a in wide_poly(), b in wide_poly(), t in rational()) {
        let _ = (a.checked_add(&b), a.checked_mul(&b), a.derivative(), a.eval(&t), a.primitive());
        if let Some((q, r)) = a.div_rem(&b)
            && let Some(back) = b.checked_mul(&q).and_then(|bq| bq.checked_add(&r))
        {
            prop_assert_eq!(back, a.clone());
        }
        if let Some(g) = a.gcd(&b) {
            prop_assert!(divides(&g, &a) && divides(&g, &b));
        }
        if let Some(sf) = a.square_free() {
            let mut product = Some(Poly::constant(sf.content.clone()));
            for (i, s) in sf.parts.iter().enumerate() {
                for _ in 0..=i {
                    product = product.and_then(|p| p.checked_mul(s));
                }
            }
            prop_assert!(product.is_none_or(|p| p == a), "{:?}: {:?}", a, sf);
        }
    }
}

// ---- factoring (Track C, C2c) ----

/// content · ∏ fᵢ^kᵢ (`None` on overflow).
fn multiply_back(f: &PolyFactors) -> Option<Poly> {
    let mut product = Poly::constant(f.content.clone());
    for (g, k) in &f.factors {
        for _ in 0..*k {
            product = product.checked_mul(g)?;
        }
    }
    Some(product)
}

/// A product of planted linear forms in x and y, c · ∏ (a·x + b·y)^k, multiplied out, and the
/// forms' count: what the homogeneous step must split back into linear factors.
fn planted_forms() -> impl Strategy<Value = Expr> {
    let form = (1i64..4, -4i64..5, 1u32..3);
    (prop::collection::vec(form, 1..4), prop_oneof![Just(1i64), -5i64..6])
        .prop_filter("a nonzero content", |(_, c)| *c != 0)
        .prop_map(|(forms, c)| {
            let mut text = format!("{c}");
            for (a, b, k) in forms {
                text += &format!("*({a}*x + ({b})*y)^{k}");
            }
            mathcore::expand(&parse(&text).unwrap()).unwrap()
        })
}

/// Whether every sum in `e` is of degree at most 1 in x and y: no power of a variable and
/// no product of two variables inside a sum.
fn sums_are_linear(e: &Expr, in_sum: bool) -> bool {
    let has_var = |e: &Expr| !free_vars(e).is_empty();
    match e {
        Expr::Bin(BinOp::Add | BinOp::Sub, a, b) => sums_are_linear(a, true) && sums_are_linear(b, true),
        Expr::Bin(BinOp::Pow, a, _) if in_sum => !has_var(a),
        Expr::Bin(BinOp::Mul, a, b) if in_sum => {
            !(has_var(a) && has_var(b)) && sums_are_linear(a, true) && sums_are_linear(b, true)
        }
        Expr::Bin(_, a, b) => sums_are_linear(a, false) && sums_are_linear(b, false),
        Expr::Neg(a) => sums_are_linear(a, in_sum),
        _ => true,
    }
}

proptest! {
    /// The factors multiply back to p exactly; each is primitive, of degree at least 1, and
    /// different from the others; a factor of degree 2 or more has no planted root.
    #[test]
    fn poly_factors_multiply_back((p, roots) in planted_poly(), q in small_poly()) {
        for p in [p.clone(), p.checked_mul(&q).unwrap()] {
            let f = p.factor().unwrap();
            prop_assert_eq!(multiply_back(&f), Some(p.clone()), "{:?}", f);
            for (i, (g, k)) in f.factors.iter().enumerate() {
                prop_assert!(*k >= 1 && g.degree().is_some_and(|d| d >= 1), "{:?}", f);
                prop_assert_eq!(&g.primitive().unwrap().1, g, "primitive");
                prop_assert!(f.factors[..i].iter().all(|(h, _)| h != g), "twice: {:?}", f);
                if g.degree() >= Some(2) {
                    for (root, _) in &roots {
                        prop_assert!(!g.eval(root).unwrap().is_zero(), "{} is a root of {:?}", root, g);
                    }
                }
            }
        }
    }

    /// Every planted root is found as a linear factor, with its multiplicity.
    #[test]
    fn poly_factor_finds_planted_roots((p, roots) in planted_poly()) {
        let f = p.factor().unwrap();
        for (root, k) in roots {
            let found = f.factors.iter().find(|(g, _)| g.degree() == Some(1) && g.eval(&root).unwrap().is_zero());
            prop_assert_eq!(found.map(|(_, j)| *j as usize), Some(k), "{} (×{}) in {:?}", root, k, f);
        }
    }
}

proptest_divided! { 4;
    // a quarter of the cases: factoring degree-6 polynomials with i128-wide coefficients is
    // slow (the user, 2026-12-11: complex inputs, fewer cases; organization.md)

    /// With coefficients anywhere in i128's range, factoring answers, and what it answers
    /// multiplies back to p wherever that can be worked out.
    #[test]
    fn poly_factor_overflow_is_never_wrong(a in wide_poly()) {
        if let Some(f) = a.factor()
            && let Some(back) = multiply_back(&f)
        {
            prop_assert_eq!(back, a.clone(), "{:?}", f);
        }
    }
}

proptest! {
    /// The oracle: factoring keeps the value, wherever the input is defined.
    #[test]
    fn factor_keeps_the_value(e in algebraic_expr(false), x in -2.0f64..2.0, y in -2.0f64..2.0) {
        let Ok(after) = mathcore::factor(&e) else { return Ok(()) };
        if !(defined_at(&e, x, y) && no_part_is_huge(&e, x, y)) {
            return Ok(());
        }
        let before = compile(&e, &["x", "y"]).unwrap().eval(&[x, y]);
        let value = compile(&after, &["x", "y"]).unwrap().eval(&[x, y]);
        let size = magnitude(&e, x, y).max(mathcore::expand(&e).map_or(0.0, |x2| magnitude(&x2, x, y)));
        prop_assert!((before - value).abs() <= 1e-9 * (1.0 + before.abs()) + 1e-12 * size,
            "{} → {}: {} vs {}", e, after, before, value);
    }

    /// Stronger than the oracle, for polynomials: multiplying the factors out gives exactly
    /// the input multiplied out.
    #[test]
    fn factoring_then_expanding_is_expanding(e in poly_expr()) {
        let Ok(f) = mathcore::factor(&e) else { return Ok(()) };
        if let (Some(a), Some(b)) = (expanded(&f), expanded(&e)) {
            prop_assert_eq!(a, b, "{} → {}", e, f);
        }
    }

    /// Factoring twice is factoring once, and what's printed reads back as itself.
    #[test]
    fn factor_is_idempotent(e in poly_expr()) {
        let Ok(once) = mathcore::factor(&e) else { return Ok(()) };
        let twice = mathcore::factor(&once).expect("a factoring factors again");
        prop_assert_eq!(&twice, &once, "{}", e);
        let again = parse(&once.to_string()).unwrap();
        prop_assert_eq!(Canon::of(&again), Canon::of(&once), "{} printed as {}", e, once);
    }

    /// Planted linear factors of a polynomial in x and y come back as linear factors (the
    /// homogeneous step), and multiply back to the input.
    #[test]
    fn planted_linear_forms_are_found(e in planted_forms()) {
        let f = mathcore::factor(&e).unwrap();
        prop_assert!(sums_are_linear(&f, false), "{} → {}", e, f);
        prop_assert_eq!(expanded(&f), expanded(&e), "{} → {}", e, f);
    }
}

// ---- the domain in the tree (Track C, C2c′) ----

/// Like `partial_expr`, with conditions anywhere inside (as parsing never leaves them,
/// before lifting).
fn nested_guarded() -> impl Strategy<Value = Expr> {
    let side = || partial_expr(false).boxed();
    side().prop_recursive(2, 24, 2, move |inner| {
        prop_oneof![
            (inner.clone(), condition(side())).prop_map(|(e, c)| Expr::Guarded(Box::new(e), vec![c])),
            (prop::sample::select(vec![BinOp::Add, BinOp::Mul, BinOp::Div]), inner.clone(), inner)
                .prop_map(|(op, a, b)| Expr::bin(op, a, b)),
        ]
    })
}

fn value_at(e: &Expr, x: f64, y: f64) -> f64 {
    compile(e, &["x", "y"]).unwrap().eval(&[x, y])
}

proptest! {
    /// Moving conditions to the top never fills a hole, and where the result has a value
    /// it's the same value: the domain of a whole is where every part is defined. (Lifting
    /// can make a hole where there was none: NaN^0 is 1 in floats, but x^0 {x ≠ 0} has no
    /// value at 0.)
    #[test]
    fn lifting_keeps_the_value(e in nested_guarded(), x in hole_point(), y in hole_point()) {
        let lifted = mathcore::lift_guards(&e);
        let (before, after) = (value_at(&e, x, y), value_at(&lifted, x, y));
        if before.is_nan() {
            prop_assert!(after.is_nan(), "{} → {}: {} vs {}", e, lifted, before, after);
        }
        if !after.is_nan() {
            prop_assert!(same(before, after), "{} → {}: {} vs {}", e, lifted, before, after);
        }
    }

    /// `expand` and `factor` keep the input's holes (C2 decision 11): where the input has
    /// no value at a point, neither has the result.
    #[test]
    fn expand_and_factor_keep_holes(e in partial_expr(false), x in hole_point(), y in hole_point()) {
        let before = value_at(&e, x, y);
        if before.is_finite() || overflows(&e, x, y) {
            return Ok(());
        }
        for (name, result) in [("expand", mathcore::expand(&e)), ("factor", mathcore::factor(&e))] {
            let Ok(result) = result else { continue };
            // judged by every part, as `simplify_keeps_holes` is: ln(0) is −∞ in floats, so
            // −1/ln(x) at 0 comes out 0, but ln(0) has no value
            prop_assert!(!defined_at(&result, x, y), "{}({}) = {} fills the hole at ({}, {})", name, e, result, x, y);
        }
    }
}

/// The same number: both NaN, equal (infinities included), or within rounding.
fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a == b || (a - b).abs() <= 1e-12 * (1.0 + a.abs())
}

proptest! {
    /// Factoring a fraction of polynomials adds no conditions of its own: its numerator and
    /// denominator are kept apart, so the only ones are what Canon cancelled reading the
    /// input, which `simplify` records too. (Another would mean a piece was compared as
    /// written, not in lowest terms.)
    #[test]
    fn factoring_a_fraction_adds_no_conditions(a in poly_expr(), b in poly_expr()) {
        let e = Expr::bin(BinOp::Div, a, b);
        let Ok(f) = mathcore::factor(&e) else { return Ok(()) };
        let Expr::Guarded(_, conditions) = &f else { return Ok(()) };
        // what simplify records, or what expanding finds (factor expands; simplify doesn't yet)
        let mut guards = simplify(&e).guards;
        if let Ok(Expr::Guarded(_, more)) = mathcore::expand(&e) {
            guards.extend(more);
        }
        prop_assert!(conditions.iter().all(|c| guards.contains(c)), "factor({}) = {}, simplified {:?}", e, f, guards);
    }
}

// ---- cancelling and the smaller form (Track C, C2d) ----

/// A polynomial in x as an expression (`None` for 0).
fn poly_in_x(p: &Poly) -> Option<Expr> {
    let x = Canon::of(&Expr::var("x")).unwrap();
    (!p.is_zero()).then(|| p.to_canon(&x).unwrap().to_expr().unwrap())
}

proptest_divided! { 4;
    /// A planted common factor cancels exactly: a·r/(b·r) simplifies to what a/b does (the
    /// same canonical form, multiplied out), whatever r is.
    #[test]
    fn a_planted_common_factor_cancels(a in small_poly(), b in small_poly(), r in small_poly()) {
        // r multiplied into both, so only the gcd can find it (as separate factors, Canon
        // cancels equal ones by itself)
        let (Some(ar_p), Some(br_p)) = (a.checked_mul(&r), b.checked_mul(&r)) else { return Ok(()) };
        // (before O4b this skipped inputs whose gcd overflowed; small ones never do now)
        let (Some(ar), Some(br)) = (poly_in_x(&ar_p), poly_in_x(&br_p)) else { return Ok(()) };
        let (Some(a), Some(b)) = (poly_in_x(&a), poly_in_x(&b)) else { return Ok(()) };
        let planted = Expr::bin(BinOp::Div, ar, br);
        let plain = Expr::bin(BinOp::Div, a, b);
        let (s1, s2) = (simplify(&planted).expr, simplify(&plain).expr);
        prop_assert_eq!(expanded(&s1), expanded(&s2), "{} → {}, but {} → {}", planted, s1, plain, s2);
    }
}

proptest! {
    /// Simplifying never gives something bigger than the canonical form as it is.
    #[test]
    fn the_smaller_form_is_never_bigger(e in partial_expr(true)) {
        let (small, kept) = (simplify(&e).expr, simplify_keeping_form(&e).expr);
        prop_assert!(mathcore::size(&small) <= mathcore::size(&kept), "{}: {} vs {}", e, small, kept);
    }
}

proptest! {
    /// The oracle for `simplify` with division (cancelling can't change a value): where the
    /// input is defined, the simplified result has the same value. Multiplying out loses
    /// digits, so the allowance follows the terms' size.
    #[test]
    fn simplify_keeps_the_value_of_fractions(e in algebraic_expr(true), x in -2.0f64..2.0, y in -2.0f64..2.0) {
        if !(defined_at(&e, x, y) && no_part_is_huge(&e, x, y)) {
            return Ok(());
        }
        let after = simplify(&e).expr;
        let (before, value) = (value_at(&e, x, y), value_at(&after, x, y));
        let size = magnitude(&e, x, y).max(magnitude(&after, x, y));
        prop_assert!((before - value).abs() <= 1e-9 * (1.0 + before.abs()) + 1e-12 * size,
            "{} → {}: {} vs {}", e, after, before, value);
    }
}

// ---- partial fractions and the linear solver (Track C, C2e) ----

/// A denominator made of planted factors: c · ∏ (a·x − b)^k, times an irreducible quadratic
/// x² + bx + c (b² < 4c) or not; as the expanded polynomial, and as the product of its
/// factors written out (where Canon meets each factor as one group).
fn planted_denominator() -> impl Strategy<Value = (Poly, Expr)> {
    let linear = (1i128..4, -4i128..5, 1u32..3);
    let quadratic = prop::option::of((-2i128..3, 2i128..5));
    (prop::collection::vec(linear, 1..4), quadratic, prop_oneof![Just(1i128), -4i128..5])
        .prop_filter("a nonzero content", |(_, _, c)| *c != 0)
        .prop_map(|(factors, quadratic, c)| {
            let int = |n: i128| Rational::integer(n);
            let mut q = Poly::constant(int(c));
            let mut written = Expr::int(c as i64);
            let mut times = |f: Poly, k: u32, written: &mut Expr| {
                for _ in 0..k {
                    q = q.checked_mul(&f).unwrap();
                }
                let f = poly_in_x(&f).unwrap();
                *written =
                    Expr::bin(BinOp::Mul, written.clone(), Expr::bin(BinOp::Pow, f, Expr::int(i64::from(k))));
            };
            for (a, b, k) in factors {
                times(Poly::new(vec![int(-b), int(a)]).unwrap(), k, &mut written);
            }
            if let Some((b, c)) = quadratic {
                times(Poly::new(vec![int(c), int(b), int(1)]).unwrap(), 1, &mut written);
            }
            (q, written)
        })
}

proptest! {
    /// Exact, stronger than the oracle: the parts add back up to the input. Multiplied by
    /// q (written as its factors, so each part's denominator cancels) and multiplied out,
    /// they give back p exactly.
    #[test]
    fn partial_fractions_add_back_up((q, factors) in planted_denominator(), p in small_poly()) {
        let (Some(top), Some(bottom)) = (poly_in_x(&p), poly_in_x(&q)) else { return Ok(()) };
        let f = Expr::bin(BinOp::Div, top.clone(), bottom);
        let parts = match mathcore::apart(&f, Some("x")) {
            Ok(parts) => parts,
            Err(e) => return Err(TestCaseError::fail(format!("apart({f}): {e}"))),
        };
        // part by part, so each denominator meets its factor in the product before anything is
        // multiplied out (the whole sum times q would spread q into terms that can't meet it)
        let mut back = Expr::int(0);
        for part in terms_of(&parts) {
            let times_q = mathcore::expand(&Expr::bin(BinOp::Mul, part, factors.clone())).unwrap();
            back = Expr::bin(BinOp::Add, back, times_q);
        }
        prop_assert_eq!(expanded(&back), expanded(&top), "apart({}) = {}; times {}", f, parts, factors);
    }

    /// A planted solution comes back: for a random A and u, solving A·v = A·u gives v = u
    /// when A is invertible, and whatever it gives solves the system.
    #[test]
    fn linear_systems_give_back_a_planted_solution(
        a in prop::collection::vec(prop::collection::vec(coefficient(), 4), 4),
        u in prop::collection::vec(coefficient(), 4),
        n in 0usize..5,
    ) {
        let a: Vec<Vec<Rational>> = a.into_iter().take(n).map(|row| row.into_iter().take(n).collect()).collect();
        let u: Vec<Rational> = u.into_iter().take(n).collect();
        let times = |v: &[Rational]| -> Vec<Rational> {
            a.iter().map(|row| row.iter().zip(v).fold(Rational::ZERO, |s, (x, y)| s.checked_add(&x.checked_mul(y).unwrap()).unwrap())).collect()
        };
        let b = times(&u);
        if let Some(v) = solve_linear(&a, &b) {
            prop_assert_eq!(times(&v), b.clone(), "solves the system");
            prop_assert_eq!(v, u.clone(), "an invertible A has one solution");
        }
        // made strictly diagonally dominant, A is invertible: it must solve
        let mut d = a.clone();
        for (i, row) in d.iter_mut().enumerate() {
            let size = row.iter().fold(Rational::ONE, |s, x| s.checked_add(&if x.signum() < 0 { -x } else { x.clone() }).unwrap());
            row[i] = row[i].checked_add(&size).unwrap();
        }
        let db: Vec<Rational> = d.iter().map(|row| row.iter().zip(&u).fold(Rational::ZERO, |s, (x, y)| s.checked_add(&x.checked_mul(y).unwrap()).unwrap())).collect();
        prop_assert_eq!(solve_linear(&d, &db), Some(u.clone()), "{:?}", d);
        // the same equations in reverse order: still invertible, but row swaps needed
        let (rd, rdb): (Vec<Vec<Rational>>, Vec<Rational>) = (d.iter().rev().cloned().collect(), db.iter().rev().cloned().collect());
        prop_assert_eq!(solve_linear(&rd, &rdb), Some(u.clone()), "{:?}", rd);
    }

    /// `apart`'s system for r/((x − a₁)⋯(x − aₙ)) with many distinct roots, where the
    /// numbers on the way overflowed before O4c: the solution is the cover-up rule's,
    /// Aₖ = r(aₖ)/∏_{j≠k}(aₖ − aⱼ).
    #[test]
    fn many_distinct_roots_solve_by_the_cover_up_rule(
        roots in prop::sample::subsequence((-10i128..=10).collect::<Vec<_>>(), 12..=17),
        numerator in prop::collection::vec(coefficient(), 0..6),
    ) {
        let int = |n: i128| Rational::integer(n);
        let linear = |a: i128| Poly::new(vec![int(-a), int(1)]).unwrap();
        let without = |k: usize| roots.iter().enumerate().filter(|&(j, _)| j != k)
            .fold(Poly::constant(int(1)), |q, (_, &a)| q.checked_mul(&linear(a)).unwrap());
        let r = Poly::new(numerator).unwrap();
        let n = roots.len();
        let columns: Vec<Poly> = (0..n).map(without).collect();
        let at = |p: &Poly, i: usize| p.coeffs().get(i).cloned().unwrap_or(Rational::ZERO);
        let rows: Vec<Vec<Rational>> = (0..n).map(|i| columns.iter().map(|c| at(c, i)).collect()).collect();
        let rhs: Vec<Rational> = (0..n).map(|i| at(&r, i)).collect();
        let expected: Vec<Rational> = (0..n)
            .map(|k| r.eval(&int(roots[k])).unwrap().checked_div(&columns[k].eval(&int(roots[k])).unwrap()).unwrap())
            .collect();
        prop_assert_eq!(solve_linear(&rows, &rhs), Some(expected), "roots {:?}, numerator {:?}", roots, r);
    }
}

/// The terms of a printed sum, each with its sign (`a - b` is `a` and `-b`).
fn terms_of(e: &Expr) -> Vec<Expr> {
    match e {
        Expr::Guarded(value, _) => terms_of(value), // the value's terms (the guard is checked elsewhere)
        Expr::Bin(BinOp::Add, a, b) => [terms_of(a), terms_of(b)].concat(),
        Expr::Bin(BinOp::Sub, a, b) => {
            let mut all = terms_of(a);
            all.extend(terms_of(b).into_iter().map(Expr::negate));
            all
        }
        other => vec![other.clone()],
    }
}

// ---- guards with no variables, decided exactly (O2) ----

/// Numbers with no variables: small exact numbers, π and e, combined by + − × ÷ and small
/// whole powers. Some have a sign Canon knows exactly (2π, −1/e²), most don't (π − 3).
fn constant_expr() -> impl Strategy<Value = Expr> {
    let leaf = prop_oneof![
        2 => small_exact().prop_map(Expr::Num),
        1 => Just(Expr::Const(Constant::Pi)),
        1 => Just(Expr::Const(Constant::E)),
    ];
    leaf.prop_recursive(3, 12, 2, |inner| {
        prop_oneof![
            (
                prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div]),
                inner.clone(),
                inner.clone()
            )
                .prop_map(|(op, a, b)| Expr::bin(op, a, b)),
            (inner, -3i64..4).prop_map(|(a, k)| Expr::bin(BinOp::Pow, a, Expr::int(k))),
        ]
    })
}

proptest! {
    /// A guard with no variables is dropped only when it holds: `c/c` loses `{c ≠ 0}` only
    /// when c isn't 0, and `sqrt(c) − sqrt(c)` loses `{c ≥ 0}` only when c ≥ 0. Checked in
    /// f64, away from 0, where f64 can't be wrong about the sign.
    #[test]
    fn dropped_guards_hold(c in constant_expr()) {
        let Ok(value) = compile(&c, &[]).map(|f| f.eval(&[])) else { return Ok(()) };
        prop_assume!(value.is_finite() && (value == 0.0 || value.abs() > 1e-9));
        let quotient = simplify(&Expr::bin(BinOp::Div, c.clone(), c.clone())).to_expr();
        if quotient == Expr::int(1) {
            prop_assert!(value != 0.0, "{c}/{c} lost its guard, but {c} is {value}");
        }
        let root = Expr::call(Func::Sqrt, c.clone());
        let difference = simplify(&Expr::bin(BinOp::Sub, root.clone(), root)).to_expr();
        if difference == Expr::int(0) {
            prop_assert!(value >= 0.0, "sqrt({c}) − sqrt({c}) lost its guard, but {c} is {value}");
        }
    }
}

/// How many `integrate(…)` nodes `e` has.
/// The `{n in Z}` guards at the top of `e`, the ones Canon reads (C4c).
fn whole_guards(e: &Expr) -> Vec<Condition> {
    let Expr::Guarded(_, conditions) = e else { return Vec::new() };
    conditions.iter().filter(|c| matches!(c, Condition::Integer(Expr::Var(_)))).cloned().collect()
}

fn integrals(e: &Expr) -> usize {
    let here = usize::from(matches!(e, Expr::Integrate { .. }));
    here + mathcore::children(e).into_iter().map(integrals).sum::<usize>()
}

// ---- solving (C4) ----------------------------------------------------------------

/// A polynomial with planted roots (see `planted_poly`) times, maybe, a quadratic
/// x² + bx + c with real roots (b² ≥ 4c): rational ones when b² − 4c is a square, two
/// irrational ones otherwise. Also how many non-real roots there are: 2 when
/// `planted_poly` planted its irreducible quadratic, found from the degree.
/// Up to four operations undoing takes (C4d), each written around `u`, at most one of them
/// periodic, and x₀ = a/b in [−2, 2].
fn undoable_chain() -> impl Strategy<Value = (Vec<String>, (i64, i64))> {
    let constant = prop_oneof![(-3i64..=-1), (1i64..=3)];
    let op = (0usize..19, constant).prop_map(|(k, c)| match k {
        0 => format!("u + {c}"),
        1 => format!("{c} - u"),
        2 => format!("{c}*u"),
        3 => format!("u/{c}"),
        4 => "-u".to_string(),
        5 => "e^u".to_string(),
        6 => "2^u".to_string(),
        7 => "ln(u)".to_string(),
        8 => "sqrt(u)".to_string(),
        9 => "u^2".to_string(),
        10 => "u^3".to_string(),
        11 => "abs(u)".to_string(),
        12 => "atan(u)".to_string(),
        13 => "sinh(u)".to_string(),
        14 => "cbrt(u)".to_string(),
        15 => format!("{c}/u"),
        16 => "sin(u)".to_string(),
        17 => "cos(u)".to_string(),
        k => {
            assert_eq!(k, 18, "an op for each k");
            "tan(u)".to_string()
        }
    });
    let periodic = |op: &String| ["sin", "cos", "tan"].iter().any(|f| op.starts_with(f));
    (prop::collection::vec(op, 1..=4), (-8i64..=8, 1i64..=4))
        .prop_filter("one periodic step at most", move |(ops, _)| {
            ops.iter().filter(|op| periodic(op)).count() <= 1
        })
}

fn solvable_poly() -> impl Strategy<Value = (Poly, Vec<Rational>, Option<(i128, i128)>, usize)> {
    let real_quadratic = (-6i128..7, -9i128..10).prop_filter("real roots", |(b, c)| b * b >= 4 * c);
    (planted_poly(), prop::option::of(real_quadratic)).prop_map(|((p, roots), quadratic)| {
        let linear: usize = roots.iter().map(|(_, k)| k).sum();
        let non_real = p.degree().unwrap() - linear; // 0, or 2 for the irreducible quadratic
        let p = match quadratic {
            Some((b, c)) => {
                let int = |n: i128| Rational::integer(n);
                p.checked_mul(&Poly::new(vec![int(c), int(b), int(1)]).unwrap()).unwrap()
            }
            None => p,
        };
        (p, roots.into_iter().map(|(r, _)| r).collect(), quadratic, non_real)
    })
}

proptest! {
    /// `solve` finds every planted root and nothing else: each root it gives is exact (it
    /// makes the polynomial exactly 0), they're in order, none repeats, and the count of
    /// real and non-real roots matches what was planted.
    #[test]
    fn solve_finds_planted_roots((p, planted, quadratic, non_real) in solvable_poly()) {
        let x = Canon::of(&Expr::var("x")).unwrap();
        let Some(f) = p.to_canon(&x).and_then(|c| c.to_expr()) else { return Ok(()) };
        let found = common::solutions(solve_equation(&f, &Expr::int(0), "x"), "x");
        prop_assert!(found.unsolved.is_empty(), "{f}: {found}");
        // the non-real ones too (C4b): exact, through i² = −1
        for root in found.roots.iter().chain(&found.non_real) {
            let at = mathcore::substitute(&f, "x", root).unwrap();
            prop_assert_eq!(simplify(&mathcore::expand(&at).unwrap()).expr, Expr::int(0), "{}: {} isn't a root", f, root);
        }
        let values: Vec<f64> = found.roots.iter().map(|r| compile(r, &[]).unwrap().eval(&[])).collect();
        prop_assert!(values.windows(2).all(|w| w[0] < w[1]), "{f}: {found} isn't in order");
        // the rational roots planted, the extra quadratic's when they're rational, and
        // how many irrational ones it adds
        let int = |n: i128| Rational::integer(n);
        let mut real = planted.clone();
        let mut irrational = 0;
        if let Some((b, c)) = quadratic {
            match Integer::from(b * b - 4 * c).sqrt_exact() {
                Some(k) => {
                    for k in [-Rational::from(k.clone()), Rational::from(k)] {
                        real.push(int(-b).checked_add(&k).unwrap().checked_div(&int(2)).unwrap());
                    }
                }
                None => irrational = 2,
            }
        }
        real.sort();
        real.dedup();
        for r in &real {
            prop_assert!(found.roots.contains(&Expr::Num(Number::Exact(r.clone()))), "{f}: {r} missing from {found}");
        }
        prop_assert_eq!(found.roots.len(), real.len() + irrational, "{}: {}", f, found);
        prop_assert_eq!(found.non_real.len(), non_real, "{}: {}", f, found);
    }
}

proptest! {
    // about a third of the chains leave f64's comfortable range on the way, or a domain
    #![proptest_config(ProptestConfig { max_global_rejects: 1 << 20, ..ProptestConfig::default() })]

    /// Undoing (C4d): for f a chain of operations on x and a planted x₀, `solve(f(x) =
    /// f(x₀), x)` gives roots that all make the equation hold (each family at n = 0), and
    /// x₀ is among them (a family's at some whole n).
    #[test]
    fn solve_undoes_to_a_planted_root((ops, (a, b)) in undoable_chain()) {
        let (mut f, mut at) = ("x".to_string(), format!("({a}/{b})"));
        let x0 = a as f64 / b as f64;
        let mut value = x0;
        for op in &ops {
            // sin and cos at a multiple of π/2 are ±1 or 0, the edge of what asin and acos
            // take, where f64's rounding (not the solver) decides: unit tests cover those
            let periodic = ["sin", "cos", "tan"].iter().any(|w| op.starts_with(w));
            prop_assume!(!periodic || (2.0 * value).sin().abs() > 1e-3);
            // and u², |u|, √u and u³ at 0, where the cases meet: an undecided sign of
            // ln((e^-6)^(1/3)) + 2 (0, as Canon can't tell) leaves t^(1/3) of a rounding
            let even = ["u^2", "abs(u)", "sqrt(u)", "u^3"].contains(&op.as_str());
            prop_assume!(!even || value.abs() > 1e-3);
            f = op.replace('u', &format!("({f})"));
            at = op.replace('u', &format!("({at})"));
            // every value on the way of a size f64 keeps well (e^sinh(-8) is 0 in f64), and
            // small enough that a family meets x0 at |n| ≤ 12
            value = compile(&parse(&at).unwrap(), &[]).unwrap().eval(&[]);
            prop_assume!(value.is_finite() && value.abs() < 30.0 && (value == 0.0 || value.abs() > 1e-4));
        }
        let (lhs, rhs) = (parse(&f).unwrap(), parse(&at).unwrap());
        let target = compile(&rhs, &[]).unwrap().eval(&[]);
        let found = common::solutions(solve_equation(&lhs, &rhs, "x"), "x");
        let g = compile(&lhs, &["x"]).unwrap();
        let close = |a: f64, b: f64, scale: f64| (a - b).abs() <= 1e-7 * (1.0 + scale);
        // x0 among the values, their conditions aside: one undecided, ln(tan(atan(1))) ≥ 0,
        // may fail in f64 by rounding though it holds
        let planted = common::root_values(&found, 12, true).iter().any(|(_, value)| close(*value, x0, x0.abs()));
        let families = found.families.len() * 25;
        let values = common::root_values(&found, 12, false);
        let (roots, families) = values.split_at(values.len() - families);
        for (root, value) in roots {
            // NaN: a condition kept, since it couldn't be decided, fails here (|x| = −√1)
            prop_assert!(value.is_nan() || close(g.eval(&[*value]), target, target.abs()), "{} = {}: {} = {} isn't a root", f, at, root, value);
        }
        for (i, (root, value)) in families.iter().enumerate() {
            // checked at n = 0 only: at other n, sin(2πn) is 2.4e-16 and the like, which a
            // root after it magnifies (cbrt(sqrt(2.4e-16)) is 2.5e-3) or a domain's edge
            // turns into NaN (sqrt of −2.4e-16); tests/solve.rs checks chosen families at
            // n = −2..=2. A family's condition may fail at n = 0: NaN is let through. So is a
            // root past f64's range: sin(−2/ln(ln x)) = sin(−2/ln(ln 7)) has, at n = 0,
            // x = e^e^14.5, a true root that f64 holds as inf.
            let there = g.eval(&[*value]);
            let at_zero = i % 25 == 12;
            let loose = (there - target).abs() <= 1e-4 * (1.0 + target.abs());
            prop_assert!(!at_zero || !value.is_finite() || there.is_nan() || loose,"{} = {}: {} = {} isn't a root", f, at, root, value);
        }
        prop_assert!(planted, "{} = {}: {} misses x0 = {}", f, at, found, x0);
    }
}

/// Coefficients in the parameters a, b, c for `symbolic_coefficients_give_the_real_roots`.
const COEFFICIENTS: [&str; 12] =
    ["a", "b", "c", "a + b", "a*b", "2*a - c", "3", "1", "a*c + 1", "b - 1", "-2", "0"];

proptest! {
    /// Symbolic coefficients (C4f): for `p2*x^2 + p1*x + p0 = 0` with the coefficients
    /// expressions in a, b, c, the answer's roots, at whole values of the parameters (where
    /// a guard fails a root is NaN), are real roots of the equation; and where the leading
    /// coefficient isn't 0, they are all of them, each once.
    #[test]
    fn symbolic_coefficients_give_the_real_roots(
        picks in prop::collection::vec(0..COEFFICIENTS.len(), 3),
        params in prop::collection::vec(-4i32..=4, 3),
    ) {
        let [p2, p1, p0] = [COEFFICIENTS[picks[0]], COEFFICIENTS[picks[1]], COEFFICIENTS[picks[2]]];
        // x must occur
        prop_assume!(p2 != "0" || p1 != "0");
        let (lhs, rhs) = (parse(&format!("({p2})*x^2 + ({p1})*x + ({p0})")).unwrap(), parse("0").unwrap());
        let found = common::solutions(solve_equation(&lhs, &rhs, "x"), "x");
        let params: Vec<f64> = params.iter().map(|&v| f64::from(v)).collect();
        let value = |text: &str| compile(&parse(text).unwrap(), &["a", "b", "c"]).unwrap().eval(&params);
        let (a2, a1, a0) = (value(p2), value(p1), value(p0));
        let mut values: Vec<f64> = found
            .roots
            .iter()
            .map(|root| compile(root, &["a", "b", "c"]).unwrap().eval(&params))
            .filter(|v| !v.is_nan())
            .collect();
        values.sort_by(f64::total_cmp);
        values.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        for v in &values {
            let residual = a2 * v * v + a1 * v + a0;
            prop_assert!(residual.abs() < 1e-9 * (1.0 + v.abs().powi(2)), "{p2}, {p1}, {p0} at {params:?}: x = {v} gives {residual}");
        }
        if a2 != 0.0 || (p2 == "0" && a1 != 0.0) {
            let mut real: Vec<f64> = if a2 == 0.0 {
                vec![-a0 / a1]
            } else {
                let d = a1 * a1 - 4.0 * a2 * a0;
                if d < 0.0 { vec![] } else { vec![(-a1 - d.sqrt()) / (2.0 * a2), (-a1 + d.sqrt()) / (2.0 * a2)] }
            };
            real.sort_by(f64::total_cmp);
            real.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            prop_assert_eq!(values.len(), real.len(), "{}, {}, {} at {:?}: {} against {:?}", p2, p1, p0, params, found, real);
            for (v, r) in values.iter().zip(&real) {
                prop_assert!((v - r).abs() < 1e-9 * (1.0 + r.abs()), "{p2}, {p1}, {p0} at {params:?}: {v} against {r}");
            }
        }
    }
}

proptest! {
    /// Degree 3 and up with parameters (C4h): for `(x - r)*(p2*x^2 + p1*x + p0) = 0`, with
    /// the coefficients expressions in a, b, c, the answer's roots, at whole values of the
    /// parameters (NaN where a guard fails), are real roots of the cubic, and r is among
    /// them: it is a factor in x for every value of the parameters, so it's found, with no
    /// guard it could fail. With `x*` in front instead of `x - r` (low coefficients 0) the
    /// same holds for the root 0.
    #[test]
    fn a_rational_factor_in_x_is_found_with_parameters(
        lead in 0..COEFFICIENTS.len() - 1, // the last, "0", is left out
        picks in prop::collection::vec(0..COEFFICIENTS.len(), 2),
        params in prop::collection::vec(-4i32..=4, 3),
        r in -5i32..=5,
    ) {
        let [p2, p1, p0] = [COEFFICIENTS[lead], COEFFICIENTS[picks[0]], COEFFICIENTS[picks[1]]];
        let text = format!("(x - ({r}))*(({p2})*x^2 + ({p1})*x + ({p0}))");
        let found = common::solutions(solve_equation(&parse(&text).unwrap(), &parse("0").unwrap(), "x"), "x");
        let params: Vec<f64> = params.iter().map(|&v| f64::from(v)).collect();
        let value = |text: &str| compile(&parse(text).unwrap(), &["a", "b", "c"]).unwrap().eval(&params);
        let (a2, a1, a0) = (value(p2), value(p1), value(p0));
        let values: Vec<f64> = found
            .roots
            .iter()
            .map(|root| compile(root, &["a", "b", "c"]).unwrap().eval(&params))
            .filter(|v| !v.is_nan())
            .collect();
        for v in &values {
            let residual = (v - f64::from(r)) * (a2 * v * v + a1 * v + a0);
            prop_assert!(residual.abs() < 1e-9 * (1.0 + v.abs().powi(3)), "{text} at {params:?}: x = {v} gives {residual}");
        }
        // r's only guard is that the equation isn't 0 = 0 (a content in the parameters, which
        // is 0 exactly where the quadratic is), so it's there unless the quadratic vanishes
        prop_assert!(
            (a2 == 0.0 && a1 == 0.0 && a0 == 0.0) || values.iter().any(|v| (v - f64::from(r)).abs() < 1e-9),
            "{text} at {params:?}: {} has no root {r}", found
        );
    }
}

proptest! {
    /// Exact complex numbers (C4b): whatever products, powers and quotients of a + b·i are
    /// built from, Canon works them out to the one a + b·i that complex arithmetic gives,
    /// and that prints and reads back as itself.
    #[test]
    fn gaussian_arithmetic_is_exact((a, b, c, d) in (-9i128..10, -9i128..10, -9i128..10, -9i128..10), k in -6i64..7) {
        let int = |n: i128| Rational::integer(n);
        let z = |re: &Rational, im: &Rational| {
            let i = Expr::Const(Constant::I);
            Expr::bin(BinOp::Add, Expr::Num(Number::Exact(re.clone())), Expr::bin(BinOp::Mul, Expr::Num(Number::Exact(im.clone())), i))
        };
        let canon = |e: &Expr| Canon::of(e).unwrap();
        let (u, w) = (z(&int(a), &int(b)), z(&int(c), &int(d)));
        // (a + bi)(c + di) = (ac − bd) + (ad + bc)i
        let product = z(&int(a * c - b * d), &int(a * d + b * c));
        prop_assert_eq!(canon(&Expr::bin(BinOp::Mul, u.clone(), w.clone())), canon(&product));
        // (a + bi)/(c + di) = ((ac + bd) + (bc − ad)i)/(c² + d²)
        if c != 0 || d != 0 {
            let norm = int(c * c + d * d);
            let quotient = z(&int(a * c + b * d).checked_div(&norm).unwrap(), &int(b * c - a * d).checked_div(&norm).unwrap());
            prop_assert_eq!(canon(&Expr::bin(BinOp::Div, u.clone(), w.clone())), canon(&quotient));
        }
        // a power is the product of its factors, i's powers reduced as it goes
        if a != 0 || b != 0 {
            let power = canon(&Expr::bin(BinOp::Pow, u.clone(), Expr::int(k)));
            let mut repeated = Expr::int(1);
            for _ in 0..k.unsigned_abs() {
                repeated = Expr::bin(if k < 0 { BinOp::Div } else { BinOp::Mul }, repeated, u.clone());
            }
            prop_assert_eq!(&power, &canon(&repeated));
            let printed = power.to_expr().unwrap();
            prop_assert_eq!(&canon(&printed), &power, "{} doesn't read back", printed);
            prop_assert!(!printed.to_string().contains('^'), "{} isn't worked out", printed);
        }
    }


    /// √q for an exact q ≥ 0 squares back to q, however it's written.
    #[test]
    fn square_roots_square_back(q in coefficient()) {
        let q = if q.signum() < 0 { -q } else { q };
        let root = Expr::call(Func::Sqrt, Expr::Num(Number::Exact(q.clone())));
        let squared = Expr::bin(BinOp::Mul, root.clone(), root.clone());
        prop_assert_eq!(simplify(&squared).expr, Expr::Num(Number::Exact(q.clone())));
        let cubed = Expr::bin(BinOp::Pow, root.clone(), Expr::int(3));
        let expected = Expr::bin(BinOp::Mul, Expr::Num(Number::Exact(q)), root);
        prop_assert_eq!(simplify(&cubed).expr, simplify(&expected).expr);
    }
}

// ---- linear systems (C4e) ----------------------------------------------------------

/// A linear system with a planted whole solution: the unknowns (1 to 4 of x, y, z, t), the
/// rows of whole coefficients (1 to 4 of them), and the planted values. Sometimes a last
/// row is the sum of the first two, so the rank falls short and unknowns go free. Never one
/// equation in one unknown: that's `solve_equation`'s.
fn planted_system() -> impl Strategy<Value = (Vec<String>, Vec<Vec<i64>>, Vec<i64>)> {
    let sizes = (1usize..=4, 1usize..=4, any::<bool>()).prop_filter("a system", |(n, m, _)| n + m > 2);
    sizes.prop_flat_map(|(n, m, dependent)| {
        let unknowns: Vec<String> = ["x", "y", "z", "t"][..n].iter().map(|s| s.to_string()).collect();
        let rows = prop::collection::vec(prop::collection::vec(-5i64..=5, n), m);
        let planted = prop::collection::vec(-6i64..=6, n);
        (Just(unknowns), rows, planted).prop_map(move |(unknowns, mut rows, planted)| {
            if dependent && rows.len() >= 2 {
                let sum = rows[0].iter().zip(&rows[1]).map(|(a, b)| a + b).collect();
                rows.push(sum);
            }
            (unknowns, rows, planted)
        })
    })
}

proptest! {
    /// `solve` on a system with a planted solution (typed as text, so reading it is tested
    /// too): never "no solutions"; its values make every equation exactly 0 whatever the
    /// free unknowns are; as many unknowns are free as the nullspace has dimensions; and
    /// with the free unknowns at their planted values, the others are theirs. With the
    /// dependent row's right side moved by 1, nothing solves it.
    #[test]
    fn systems_give_back_a_planted_solution((unknowns, rows, planted) in planted_system()) {
        let left = |row: &[i64]| -> String {
            row.iter().zip(&unknowns).map(|(c, x)| format!("({c})*{x}")).collect::<Vec<_>>().join(" + ")
        };
        let right = |row: &[i64]| -> i64 { row.iter().zip(&planted).map(|(c, u)| c * u).sum() };
        let equations: Vec<String> = rows.iter().map(|row| format!("{} = {}", left(row), right(row))).collect();
        let text = format!("solve({}, {})", equations.join(", "), unknowns.join(", "));
        let answer = mathcore::solve_with(&text, &Definitions::default()).unwrap_or_else(|e| panic!("{text}: {e}"));
        let Some(mathcore::Solved::System(mathcore::SystemSolutions::Solved { values, free, conditions })) = answer.found().cloned() else {
            return Err(TestCaseError::fail(format!("{text}: {answer}")));
        };
        prop_assert!(conditions.is_empty(), "{}", text);
        for row in &rows {
            let mut at = parse(&format!("{} - ({})", left(row), right(row))).unwrap();
            for (x, value) in &values {
                at = mathcore::substitute(&at, x, value).unwrap();
            }
            prop_assert_eq!(simplify(&mathcore::expand(&at).unwrap()).expr, Expr::int(0), "{}: {:?}", text, values);
        }
        let exact: Vec<Vec<Rational>> =
            rows.iter().map(|row| row.iter().map(|&c| Rational::integer(i128::from(c))).collect()).collect();
        prop_assert_eq!(free.len(), mathcore::nullspace(&exact, unknowns.len()).unwrap().len(), "{}", text);
        for (x, value) in &values {
            let mut at = value.clone();
            for f in &free {
                let k = unknowns.iter().position(|u| u == f).unwrap();
                at = mathcore::substitute(&at, f, &Expr::int(planted[k])).unwrap();
            }
            let k = unknowns.iter().position(|u| u == x).unwrap();
            prop_assert_eq!(simplify(&at).expr, Expr::int(planted[k]), "{}: {} = {}", text, x, value);
        }
        if rows.len() >= 3 && rows[rows.len() - 1] == rows[0].iter().zip(&rows[1]).map(|(a, b)| a + b).collect::<Vec<_>>() {
            let mut moved = equations.clone();
            let last = rows.len() - 1;
            moved[last] = format!("{} = {}", left(&rows[last]), right(&rows[last]) + 1);
            let text = format!("solve({}, {})", moved.join(", "), unknowns.join(", "));
            let answer = mathcore::solve_with(&text, &Definitions::default()).unwrap_or_else(|e| panic!("{text}: {e}"));
            prop_assert_eq!(answer.to_string(), "no solutions", "{}", text);
        }
    }
}

/// Entries of a system with the parameters a and b: how it's typed, and its value there.
type Entry = (&'static str, fn(i128, i128) -> i128);
const PARAMETER_ENTRIES: [Entry; 10] = [
    ("0", |_, _| 0),
    ("1", |_, _| 1),
    ("-2", |_, _| -2),
    ("a", |a, _| a),
    ("b", |_, b| b),
    ("a + b", |a, b| a + b),
    ("a - b", |a, b| a - b),
    ("a*b", |a, b| a * b),
    ("a + 1", |a, _| a + 1),
    ("a*b - 3", |a, b| a * b - 3),
];

proptest! {
    /// C4g: a square system with parameters a, b (entries from `PARAMETER_ENTRIES`, typed
    /// as text). Wherever the answer's guards hold at whole values of a and b, and the
    /// system there has one solution (`solve_linear`), the answer is solved, has no free
    /// unknowns, and its values at those a and b are that solution. "No solutions" is never
    /// given for a system with such an a and b (an error, for a parameter condition solve
    /// can't write, may be).
    #[test]
    fn parameters_in_systems_agree_with_the_substituted_system(
        n in 2usize..=3,
        entries in prop::collection::vec(0usize..PARAMETER_ENTRIES.len(), 12),
        values in prop::collection::vec((-4i128..=4, -4i128..=4), 4),
    ) {
        let unknowns = ["x", "y", "z"][..n].to_vec();
        let at = |k: usize| entries[k];
        let equations: Vec<String> = (0..n)
            .map(|i| {
                let left = (0..n).map(|j| format!("({})*{}", PARAMETER_ENTRIES[at(i * 3 + j)].0, unknowns[j]));
                format!("{} = {}", left.collect::<Vec<_>>().join(" + "), PARAMETER_ENTRIES[at(9 + i)].0)
            })
            .collect();
        let text = format!("solve({}, {})", equations.join(", "), unknowns.join(", "));
        let answer = mathcore::solve_with(&text, &Definitions::default());
        for (a, b) in values {
            let value = |k: usize| Rational::integer((PARAMETER_ENTRIES[at(k)].1)(a, b));
            let rows: Vec<Vec<Rational>> = (0..n).map(|i| (0..n).map(|j| value(i * 3 + j)).collect()).collect();
            let rhs: Vec<Rational> = (0..n).map(|i| value(9 + i)).collect();
            let Some(solution) = solve_linear(&rows, &rhs) else { continue };
            // a unique solution here: the answer, if it holds here, is it
            let Some(found) = common::system_of(&answer) else { continue };
            // a special value of a parameter (C4i) has its own answer, checked below
            let is_special = found.cases().iter().any(|case| {
                let at = if case.parameter == "a" { a } else { b };
                case.value == Expr::int(i64::try_from(at).unwrap())
            });
            if is_special {
                continue;
            }
            let Some(mathcore::SystemSolutions::Solved { values: found, free, conditions }) = found.main().found() else {
                // "no solutions" for a system with one at (a, b): only if a guard of the
                // answer fails here is that allowed; but no guard exists on this answer
                return Err(TestCaseError::fail(format!("{text}: no solutions, yet a = {a}, b = {b} has one")));
            };
            let put = |e: &Expr| -> Expr {
                let e = mathcore::substitute(e, "a", &Expr::int(i64::try_from(a).unwrap())).unwrap();
                simplify(&mathcore::substitute(&e, "b", &Expr::int(i64::try_from(b).unwrap())).unwrap()).expr
            };
            let holds = conditions.iter().all(|c| match c {
                Condition::NonZero(e) => put(e) != Expr::int(0),
                other => panic!("{text}: unexpected condition {other}"),
            });
            if !holds {
                continue;
            }
            prop_assert!(free.is_empty(), "{}: free {:?}", text, free);
            for (x, v) in found {
                let k = unknowns.iter().position(|u| u == x).unwrap();
                prop_assert_eq!(put(v), Expr::Num(Number::Exact(solution[k].clone())),
                    "{} at a = {}, b = {}: {} = {}", text, a, b, x, v);
            }
        }
    }
}

/// Entries of a system with one parameter a: how it's typed, and its value there.
type OneParameter = (&'static str, fn(i128) -> i128);
const A_ENTRIES: [OneParameter; 7] = [
    ("0", |_| 0),
    ("1", |_| 1),
    ("-2", |_| -2),
    ("a", |a| a),
    ("a + 1", |a| a + 1),
    ("a - 2", |a| a - 2),
    ("a*a - 1", |a| a * a - 1),
];

proptest! {
    /// C4i: a square system with one parameter a (entries from `A_ENTRIES`). At each whole
    /// value of a, the system with that value typed in agrees with the answer: where a is a
    /// special value the case's answer is that system's, exactly; elsewhere the main answer
    /// is "no solutions" exactly when the system has none, and where its guards hold the
    /// values are the system's (the free unknowns at 7, 11, 13). An error for the symbolic
    /// system (a parameter condition solve can't state) is allowed.
    #[test]
    fn special_cases_agree_with_the_substituted_system(
        n in 2usize..=3,
        entries in prop::collection::vec(0usize..A_ENTRIES.len(), 12),
        values in prop::collection::vec(-3i128..=3, 5),
    ) {
        let unknowns = ["x", "y", "z"][..n].to_vec();
        let typed = |k: usize, a: Option<i128>| -> String {
            match a {
                Some(a) => format!("({})", (A_ENTRIES[entries[k]].1)(a)),
                None => format!("({})", A_ENTRIES[entries[k]].0),
            }
        };
        let text = |a: Option<i128>| -> String {
            let equations: Vec<String> = (0..n)
                .map(|i| {
                    let left = (0..n).map(|j| format!("{}*{}", typed(i * 3 + j, a), unknowns[j]));
                    format!("{} = {}", left.collect::<Vec<_>>().join(" + "), typed(9 + i, a))
                })
                .collect();
            format!("solve({}, {})", equations.join(", "), unknowns.join(", "))
        };
        let symbolic = text(None);
        let Some(answer) = common::system_of(&mathcore::solve_with(&symbolic, &Definitions::default())) else {
            return Ok(());
        };
        for a in values {
            let numeric = text(Some(a));
            let Some(there) = common::system_of(&mathcore::solve_with(&numeric, &Definitions::default())) else {
                continue;
            };
            let special = answer.cases().iter().find(|case| {
                case.parameter == "a" && case.value == Expr::int(i64::try_from(a).unwrap())
            });
            if let Some(case) = special {
                prop_assert_eq!(case.answer.to_string(), there.to_string(), "{} at a = {}", symbolic, a);
                continue;
            }
            let put = |e: &Expr, free: &[String]| -> Expr {
                let mut e = mathcore::substitute(e, "a", &Expr::int(i64::try_from(a).unwrap())).unwrap();
                for (k, f) in free.iter().enumerate() {
                    e = mathcore::substitute(&e, f, &Expr::int([7, 11, 13][k])).unwrap();
                }
                simplify(&e).expr
            };
            match answer.main().found() {
                None => {
                    prop_assert!(matches!(there, mathcore::Verdict::None(_)), "{} at a = {}: {}", symbolic, a, there);
                }
                Some(mathcore::SystemSolutions::Solved { values: found, free, conditions }) => {
                    let holds = conditions.iter().all(|c| match c {
                        Condition::NonZero(e) => put(e, &[]) != Expr::int(0),
                        other => panic!("{symbolic}: unexpected condition {other}"),
                    });
                    if !holds {
                        continue;
                    }
                    let Some(mathcore::SystemSolutions::Solved { values: expected, free: expected_free, .. }) = there.found() else {
                        return Err(TestCaseError::fail(format!("{symbolic} at a = {a}: {there}")));
                    };
                    prop_assert_eq!(free, expected_free, "{} at a = {}", symbolic, a);
                    for ((x, v), (y, w)) in found.iter().zip(expected) {
                        prop_assert_eq!(x, y);
                        prop_assert_eq!(put(v, free), put(w, free), "{} at a = {}: {}", symbolic, a, x);
                    }
                }
                Some(mathcore::SystemSolutions::Cases { .. }) => unreachable!("main is never Cases"),
            }
        }
    }
}
// ---- the Risch algorithm (I3c): a 128th of the cases, each a whole integration ----

proptest_divided! { 128;
    // about 1 s a case in release (degree up to 6 over degree up to 6): 2 in the fast tier,
    // 156 in the 20 000 run (the user, 2026-12-11: complex inputs, fewer cases;
    // organization.md, "Property test times")

    /// Every rational function (I3c2: with `rootsum` where ln and atan don't reach) is
    /// integrated, and the answer, root sums and all, differentiates back.
    #[test]
    fn every_rational_function_is_integrated(numerator in small_poly(), denominator in small_poly(), x in -2.0f64..2.0) {
        if denominator.degree().is_none_or(|d| d == 0) {
            return Ok(());
        }
        let (Some(top), Some(bottom)) = (poly_in_x(&numerator), poly_in_x(&denominator)) else { return Ok(()) };
        let f = Expr::bin(BinOp::Div, top, bottom);
        let found = mathcore::antiderivative(&f, "x");
        prop_assert!(found.is_ok(), "∫ {}: {:?}", f, found.err());
        let back = diff(&found.unwrap().result, "x").unwrap();
        let expected = compile(&f, &["x"]).unwrap().eval(&[x]);
        let got = compile(&back, &["x"]).unwrap().eval(&[x]);
        if !(expected.is_finite() && expected.abs() < 1e4) {
            return Ok(()); // near a pole, where evaluating any formula loses digits
        }
        // root sums are evaluated by numeric roots: 950 random ones were within 1.1e-11. A
        // polynomial part's coefficients can grow like 25ᵏ, and evaluating them cancels:
        // ∫ x⁶/(−x²/4 − 6x + 7) has terms near 3·10⁹, and its derivative at x = 1 was off by
        // 8.7e-7 (2e-6 relative) though exact. So the rounding allowed grows with the terms'
        // size (`magnitude`), 1e-12 of it, ~4500 machine epsilons; a wrong formula is off by f.
        let scale = magnitude(&back, x, 0.0);
        let allowed = 1e-6 * (1.0 + expected.abs()) + if scale.is_finite() { 1e-12 * scale } else { 0.0 };
        prop_assert!((got - expected).abs() <= allowed, "∫ {}: {} vs {} (terms' size {})", f, got, expected, scale);
    }

    /// Rational functions (I3c): every one whose denominator splits over ℚ into linear and
    /// quadratic factors is integrated, and the answer differentiates back.
    #[test]
    fn rational_functions_are_integrated(
        numerator in small_poly(),
        pieces in prop::collection::vec((-3i128..4, 0i128..5, prop::bool::ANY, 1u32..4), 1..3),
        x in -2.0f64..2.0,
    ) {
        // Q = Π (x − r)^k or (x² + b·x + c)^k: every residue is rational or quadratic over ℚ,
        // so I3c must find ∫ P/Q (with no RootSum), and it must differentiate back
        let mut q = Poly::constant(Rational::ONE);
        // Q at x from its factors: the expanded Q loses digits near a repeated root
        // ((x² − 3x + 2)³(x² − 3x + 1)³ at x = 1.93 is off by 2e-8, over the tolerance)
        let mut q_at_x = 1.0;
        for (r, c, quadratic, k) in pieces {
            let factor_at_x = if quadratic { x * x + r as f64 * x + c as f64 } else { x - r as f64 };
            let factor = if quadratic { vec![c, r, 1] } else { vec![-r, 1] };
            let factor = Poly::new(factor.into_iter().map(Rational::integer).collect()).unwrap();
            for _ in 0..k {
                q = q.checked_mul(&factor).unwrap();
                q_at_x *= factor_at_x;
            }
        }
        let (Some(top), Some(bottom)) = (poly_in_x(&numerator), poly_in_x(&q)) else { return Ok(()) };
        let p_at_x = compile(&top, &["x"]).unwrap().eval(&[x]);
        let f = Expr::bin(BinOp::Div, top, bottom);
        let found = mathcore::antiderivative(&f, "x");
        prop_assert!(found.is_ok(), "∫ {}: {:?}", f, found.err());
        let back = diff(&found.unwrap().result, "x").unwrap();
        let expected = p_at_x / q_at_x;
        let got = compile(&back, &["x"]).unwrap().eval(&[x]);
        if !(expected.is_finite() && expected.abs() < 1e4) {
            return Ok(()); // near a pole, where evaluating any formula loses digits
        }
        prop_assert!((got - expected).abs() <= 1e-7 * (1.0 + expected.abs()), "∫ {}: {} vs {}", f, got, expected);
    }
}

// ---- whole numbers (C4c) ----

/// Random trees in whole multiples of π·n and π·k (n, k ∈ ℤ) and x: what Canon's rules for
/// whole numbers read (sin(π·n) = 0, cos(x + π·n) = (−1)ⁿ·cos(x), (−1)^(2n) = 1), nested.
fn whole_multiples_expr() -> impl Strategy<Value = Expr> {
    let leaf = prop_oneof![
        (-3i64..=3, prop::sample::select(vec!["n", "k"]))
            .prop_map(|(c, v)| common::p(&format!("{c}*pi*{v}"))),
        Just(Expr::Const(Constant::Pi)),
        Just(Expr::var("x")),
        (-3i64..=3).prop_map(Expr::int),
    ];
    leaf.prop_recursive(3, 24, 2, |inner| {
        prop_oneof![
            (prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul]), inner.clone(), inner.clone())
                .prop_map(|(op, a, b)| Expr::bin(op, a, b)),
            (prop::sample::select(vec![Func::Sin, Func::Cos, Func::Tan, Func::Sec]), inner.clone())
                .prop_map(|(f, a)| Expr::Call(f, Box::new(a))),
            inner.prop_map(|a| Expr::bin(BinOp::Pow, Expr::int(-1), a)),
        ]
    })
}

proptest! {
    /// Canon's rules for whole numbers keep the value at every whole n and k, and the
    /// result reads back as itself (C4c).
    #[test]
    fn whole_number_rules_keep_the_value(e in whole_multiples_expr(), x in -1.0f64..1.0) {
        let whole = |v: &str| Condition::Integer(Expr::var(v));
        let e = Expr::guarded(e, vec![whole("n"), whole("k")]);
        let s = simplify(&e).to_expr();
        let again = simplify(&parse(&s.to_string()).unwrap()).to_expr();
        prop_assert_eq!(&again, &s, "{} → {}", e, s);
        let inputs = ["n", "k", "x"];
        let (before, after) = (compile(&e, &inputs).unwrap(), compile(&s, &inputs).unwrap());
        for n in -2..=2 {
            for k in -2..=2 {
                let point = [f64::from(n), f64::from(k), x];
                let (b, a) = (before.eval(&point), after.eval(&point));
                if !b.is_finite() || b.abs() > 1e6 {
                    continue; // undefined there, or near a pole where digits are lost
                }
                prop_assert!((b - a).abs() <= 1e-6 * (1.0 + b.abs()), "{} → {} at {:?}: {} vs {}", e, s, point, b, a);
            }
        }
    }
}

proptest! {
    /// 7b: the Taylor polynomial of a polynomial of degree d, to an order n >= d, is that
    /// polynomial: the same after `expand`, and the same value anywhere, whatever the point.
    #[test]
    fn taylor_of_a_polynomial_is_itself(
        coefficients in prop::collection::vec(-6i64..=6, 1..=5),
        extra in 0usize..3,
        a in -3i64..=3,
        x in -4.0f64..4.0,
    ) {
        let text = coefficients
            .iter()
            .enumerate()
            .map(|(k, c)| format!("({c})*x^{k}"))
            .collect::<Vec<_>>()
            .join(" + ");
        let n = coefficients.len() - 1 + extra;
        let f = parse(&text).unwrap();
        let t = parse(&format!("taylor({text}, x, {a}, {n})")).unwrap();
        let (cf, ct) = (compile(&f, &["x"]).unwrap(), compile(&t, &["x"]).unwrap());
        let (fx, tx) = (cf.eval(&[x]), ct.eval(&[x]));
        prop_assert!((fx - tx).abs() <= 1e-9 * (1.0 + fx.abs()), "{} vs {} for {}", fx, tx, t);
        prop_assert_eq!(
            mathcore::expand(&t).unwrap().to_string(),
            mathcore::expand(&f).unwrap().to_string()
        );
    }
}

proptest! {
    /// 7c: every numeric root `solve` reports lies in the range and makes the two sides
    /// agree; the answer says it is approximate and names the range.
    #[test]
    fn numeric_roots_are_roots_in_range(
        a in 1i64..=4,
        b in prop::sample::select(vec![-4i64, -3, -2, -1, 0, 1, 3, 4]),
        c in -3i64..=3,
        half_width in 2i64..=12,
    ) {
        let equation = format!("sin({a}*x) + x/2 = {b}*x/4 + {c}");
        let text = format!("solve({equation}, x, -{half_width}, {half_width})");
        let answer = mathcore::solve_with(&text, &Definitions::default()).unwrap();
        // (b = 2 would cancel the x/2: sin(a*x) = c is exact, and comes first)
        let named = format!("-{half_width} ≤ x ≤ {half_width}");
        prop_assert!(answer.to_string().contains(&named), "{}", answer);
        // V1: a range proven empty says so
        if let mathcore::Verdict::None(_) = &answer {
            return Ok(());
        }
        prop_assert!(answer.to_string().contains("approximate"), "{}", answer);
        // none found is can't tell (O9a, decision 4), never "none"
        if let mathcore::Verdict::CantTell(why) = &answer {
            prop_assert!(why.to_string().starts_with("no roots found in"), "{}: {}", text, why);
            return Ok(());
        }
        let Some(mathcore::Solved::Numeric(found)) = answer.found().cloned() else {
            return Err(TestCaseError::fail(format!("{text}: not numeric: {answer}")));
        };
        prop_assert!(!found.roots.is_empty(), "{}: found, yet no roots", text);
        let f = compile(&parse(&format!("sin({a}*x) + x/2 - ({b}*x/4 + {c})")).unwrap(), &["x"]).unwrap();
        for r in &found.roots {
            prop_assert!(r.abs() <= half_width as f64, "{}: {} out of range", text, r);
            prop_assert!(f.eval(&[*r]).abs() < 1e-6, "{}: f({}) = {}", text, r, f.eval(&[*r]));
        }
    }
}

// ---- Step 7: sums, products and piecewise functions ----

/// A sum, a product or a piecewise function over random parts, with conditions of every kind.
fn analysis_expr() -> impl Strategy<Value = Expr> {
    let kind = prop::sample::select(vec![mathcore::SumKind::Sum, mathcore::SumKind::Product]);
    let sum = (kind, unguarded_expr(), var_name(), unguarded_expr(), unguarded_expr()).prop_map(
        |(kind, f, var, lo, hi)| Expr::Sum { kind, f: Box::new(f), var, lo: Box::new(lo), hi: Box::new(hi) },
    );
    let piece = (condition(unguarded_expr()), unguarded_expr());
    let piecewise = (prop::collection::vec(piece, 1..4), prop::option::of(unguarded_expr()))
        .prop_map(|(pieces, otherwise)| Expr::Piecewise { pieces, otherwise: otherwise.map(Box::new) });
    prop_oneof![sum, piecewise]
}

/// Both NaN, or equal.
fn same_value(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a == b
}

/// `0 < 1` and `1 < 0`.
fn comparison(holds: bool) -> Condition {
    let (a, b) = if holds { (0, 1) } else { (1, 0) };
    Condition::Compare { sides: vec![Expr::int(a), Expr::int(b)], ops: vec![Rel::Less] }
}

proptest! {
    /// Printing then parsing gives back the very same sum, product or piecewise tree, also
    /// with others around it.
    #[test]
    fn analysis_nodes_print_and_read_back(e in analysis_expr(), around in unguarded_expr()) {
        let text = e.to_string();
        prop_assert_eq!(parse(&text), Ok(e.clone()), "printed as {}", text);
        let wrapped = Expr::bin(BinOp::Add, around, Expr::negate(e));
        let text = wrapped.to_string();
        prop_assert_eq!(parse(&text), Ok(wrapped), "printed as {}", text);
    }

    /// A sum is the sum of its terms, a product the product of its terms, in order.
    #[test]
    fn a_sum_is_its_terms(
        c in -5i32..5, a in -6i32..6, len in 0i32..8, x in -3.0f64..3.0, product in any::<bool>()
    ) {
        let b = a + len - 1; // len 0 is the empty range
        let name = if product { "product" } else { "sum" };
        let body = format!("{c} + n*x/4 - n^2/9");
        let whole = compile(&parse(&format!("{name}({body}, n, {a}, {b})")).unwrap(), &["x"]).unwrap().eval(&[x]);
        let term = compile(&parse(&body).unwrap(), &["n", "x"]).unwrap();
        let mut expected = if product { 1.0 } else { 0.0 };
        for n in a..=b {
            let t = term.eval(&[f64::from(n), x]);
            expected = if product { expected * t } else { expected + t };
        }
        prop_assert!(same_value(whole, expected), "{} {}..{}: {} vs {}", name, a, b, whole, expected);
    }

    /// A range splits anywhere: Σₐᵇ = Σₐ^(m−1) + Σₘᵇ, and the same for a product.
    #[test]
    fn a_range_splits_at_any_point(a in -5i32..5, len in 1i32..9, cut in 0i32..9, x in -2.0f64..2.0) {
        let b = a + len - 1;
        let m = a + cut.min(len); // a ..= b + 1
        let at = |text: String| compile(&parse(&text).unwrap(), &["x"]).unwrap().eval(&[x]);
        let body = "1 + n*x/7";
        for (name, product) in [("sum", false), ("product", true)] {
            let whole = at(format!("{name}({body}, n, {a}, {b})"));
            let low = at(format!("{name}({body}, n, {a}, {})", m - 1));
            let high = at(format!("{name}({body}, n, {m}, {b})"));
            let parts = if product { low * high } else { low + high };
            prop_assert!(
                (whole - parts).abs() <= 1e-9 * (1.0 + whole.abs()),
                "{} {}..{} at {}: {} vs {}", name, a, b, m, whole, parts
            );
        }
    }

    /// The bounds are floored: a sum at x is the sum at ⌊x⌋.
    #[test]
    fn a_sum_is_a_staircase(x in -3.0f64..30.0) {
        let f = compile(&parse("sum(1/n^2, n, 1, x)").unwrap(), &["x"]).unwrap();
        prop_assert!(same_value(f.eval(&[x]), f.eval(&[x.floor()])));
    }

    /// A piecewise function whose condition always holds is its value; one whose condition
    /// never holds is its otherwise, or has no value.
    #[test]
    fn a_condition_that_always_holds_is_no_condition(
        e in unguarded_expr(), other in prop::option::of(unguarded_expr()), x in -4.0f64..4.0
    ) {
        let inputs = ["a", "b", "s", "t", "x", "y", "z"];
        let point = [x, -x, x / 2.0, 1.0, x, 2.0, -1.5];
        let piecewise = |holds: bool| Expr::Piecewise {
            pieces: vec![(comparison(holds), e.clone())],
            otherwise: other.clone().map(Box::new),
        };
        let Ok(plain) = compile(&e, &inputs) else { return Ok(()) };
        let (Ok(always), Ok(never)) = (compile(&piecewise(true), &inputs), compile(&piecewise(false), &inputs)) else {
            return Ok(()); // an i somewhere: nothing to evaluate
        };
        prop_assert!(same_value(always.eval(&point), plain.eval(&point)));
        let expected = match &other {
            Some(o) => compile(o, &inputs).map_or(f64::NAN, |f| f.eval(&point)),
            None => f64::NAN,
        };
        prop_assert!(same_value(never.eval(&point), expected));
    }

    /// The first piece that holds wins, however the pieces after it read.
    #[test]
    fn the_first_piece_that_holds_wins(
        first in unguarded_expr(), later in unguarded_expr(), x in -4.0f64..4.0
    ) {
        let inputs = ["a", "b", "s", "t", "x", "y", "z"];
        let point = [x, -x, x / 2.0, 1.0, x, 2.0, -1.5];
        let chain = Expr::Piecewise {
            pieces: vec![(comparison(true), first.clone()), (comparison(true), later)],
            otherwise: None,
        };
        let (Ok(chain), Ok(first)) = (compile(&chain, &inputs), compile(&first, &inputs)) else { return Ok(()) };
        prop_assert!(same_value(chain.eval(&point), first.eval(&point)));
    }

    /// A sum's derivative is the sum of the terms' derivatives (D1's duals, termwise),
    /// and the dual value is the plain one.
    #[test]
    fn dual_numbers_add_the_terms_derivatives(a in 1i32..4, len in 1i32..6, x in 0.2f64..2.0) {
        let b = a + len - 1;
        let f = compile(&parse(&format!("sum(x^n/n, n, {a}, {b})")).unwrap(), &["x"]).unwrap();
        let (value, slope) = f.eval_jvp(&[x], &[1.0]);
        let (mut v, mut s) = (0.0, 0.0);
        for n in a..=b {
            v += x.powi(n) / f64::from(n);
            s += x.powi(n - 1);
        }
        prop_assert!((value - v).abs() <= 1e-9 * (1.0 + v.abs()) && (slope - s).abs() <= 1e-9 * (1.0 + s.abs()));
    }
}

proptest_divided! { 4;
    /// Step 9b: the curl of a gradient is zero, and the divergence of a curl is zero.
    #[test]
    fn curl_of_grad_and_div_of_curl_vanish(
        a in -3i32..4, b in -3i32..4, c in -3i32..4, p in 1u32..4, q in 1u32..4,
        x in -2.0f64..2.0, y in -2.0f64..2.0, z in -2.0f64..2.0
    ) {
        let list: Vec<_> = [
            format!("f(x, y, z) = {a}*x^{p}*y + {b}*sin(y*z) + {c}*z^{q}*exp(x)"),
            format!("F(x, y, z) = ({a}*y*z^{q}, {b}*x^{p} + sin(z), {c}*x*y*exp(z))"),
            "g(x, y, z) = curl(grad(f))".to_string(),
            "h(x, y, z) = div(curl(F))".to_string(),
        ]
        .iter()
        .map(|t| mathcore::parse_definition(t).unwrap())
        .collect();
        let defs = mathcore::Definitions::new(&list).unwrap();
        let at = [x, y, z];
        let (g, h) = (mathcore::vector_field("g", &defs).unwrap(), mathcore::parse_with("h(x, y, z)", &defs).unwrap());
        let scale = 1.0 + x.abs().powi(4) + y.abs().powi(4) + z.abs().powi(4);
        for part in g.at(&at) {
            prop_assert!(part.abs() <= 1e-9 * scale, "{part}");
        }
        let h = compile(&h, &["x", "y", "z"]).unwrap().eval(&at);
        prop_assert!(h.abs() <= 1e-9 * scale, "{h}");
    }
}

proptest! {
    /// 7b: the Taylor polynomial of a fraction of polynomials (power-series division, exact)
    /// agrees with f near the point: the error is O(h^(n+1)), so tiny at order 14.
    #[test]
    fn taylor_of_a_fraction_matches_it_near_the_point(
        top in prop::collection::vec(-4i64..=4, 1..=4),
        k in 1i64..=4,
        shift in -2i64..=2,
        a in -2i64..=2,
        h in -0.1f64..0.1,
    ) {
        let numerator = top
            .iter()
            .enumerate()
            .map(|(i, c)| format!("({c})*x^{i}"))
            .collect::<Vec<_>>()
            .join(" + ");
        // 1 + k(x - shift)^2 has no real root; its complex roots are 1/sqrt(k) >= 0.5 away
        let text = format!("({numerator})/(1 + {k}*(x - ({shift}))^2)");
        let f = compile(&parse(&text).unwrap(), &["x"]).unwrap();
        let t = compile(&parse(&format!("taylor({text}, x, {a}, 14)")).unwrap(), &["x"]).unwrap();
        let x = a as f64 + h;
        let (fx, tx) = (f.eval(&[x]), t.eval(&[x]));
        prop_assert!((fx - tx).abs() <= 1e-6 * (1.0 + fx.abs()), "{} vs {} for {} at {}", fx, tx, text, x);
    }
}

proptest! {
    /// Exact numbers of any size print with every digit (Todos.md, "exact integers past ~15
    /// digits print as floats": since I3a none goes through f64): what is printed reads back as
    /// the same expression, and the sum and product of two big integers, worked out, print and
    /// read back as the exact sum and product (checked by subtracting them again).
    #[test]
    fn big_exact_numbers_print_and_read_back_exactly(
        a in "[1-9][0-9]{14,70}",
        b in "[1-9][0-9]{0,40}",
        c in "[1-9][0-9]{14,40}",
    ) {
        for text in [
            a.clone(),
            format!("-{a}"),
            format!("{a}/{b}*x"),
            format!("x^2 + {a}*x - {c}"),
            format!("{a}/{c}"),
        ] {
            let e = parse(&text).unwrap();
            prop_assert_eq!(parse(&e.to_string()).unwrap(), e.clone(), "{} printed as {}", text, e);
        }
        for op in ["+", "*"] {
            let worked = simplify(&parse(&format!("{a} {op} {c}")).unwrap()).expr;
            let back = parse(&worked.to_string()).unwrap();
            prop_assert_eq!(&back, &worked);
            // undoing the operation lands on a exactly
            let undo = if op == "+" { "-" } else { "/" };
            let restored = simplify(&parse(&format!("({worked}) {undo} {c}")).unwrap()).expr;
            prop_assert_eq!(restored, parse(&a).unwrap());
        }
    }
}

// Constrained extrema (docs/design/constrained-extrema.md): each reported point is on the
// curve and satisfies Lagrange's condition, and λ is what ∇f = λ∇g says.
proptest_divided! { 4;
    #[test]
    fn constrained_points_are_on_the_curve_with_parallel_gradients(
        c in prop::array::uniform6(-3i32..4),
        r in 0.5f64..4.0,
    ) {
        let f = format!("z = {}x^2 + {}x*y + {}y^2 + {}x + {}y", c[0], c[1], c[2], c[3], c[4]);
        let constraint = format!("x^2 + y^2 = {}", r * r);
        let surface = mathcore::parse_equation(&f).unwrap();
        let search = mathcore::ConstrainedSurface::new(&surface, &constraint, &mathcore::Definitions::default()).unwrap();
        let found = search.find((-6.0, 6.0), (-6.0, 6.0)).unwrap();
        let fx = compile(&diff(&surface.expr, "x").unwrap(), &["x", "y"]).unwrap();
        let fy = compile(&diff(&surface.expr, "y").unwrap(), &["x", "y"]).unwrap();
        for p in &found.points {
            let [x, y] = p.at;
            prop_assert!((x * x + y * y - r * r).abs() <= 1e-9 * (1.0 + r * r), "{p:?} off the circle");
            // h = f_x·g_y − f_y·g_x with ∇g = (2x, 2y)
            let h = fx.eval(&p.at) * 2.0 * y - fy.eval(&p.at) * 2.0 * x;
            let scale = (fx.eval(&p.at) * 2.0 * y).abs() + (fy.eval(&p.at) * 2.0 * x).abs();
            prop_assert!(h.abs() <= 1e-9 * (1.0 + scale), "h = {h} at {p:?} for {f}");
            prop_assert_eq!(p.value, surface.eval(&p.at));
            prop_assert!((fx.eval(&p.at) - p.lambda * 2.0 * x).abs() <= 1e-7 * (1.0 + scale));
        }
    }
}

// Exact constrained extrema (docs/design/constrained-extrema.md, "Exact extrema"): wherever the
// exact method answers, each point is on the curve and has h = f_x·g_y − f_y·g_x = 0 (to 1e-9,
// evaluated in floats from the exact coordinates), the answer is deterministic, and λ is what
// ∇f = λ∇g says.
proptest_divided! { 4;
    #[test]
    fn exact_constrained_points_are_on_the_curve_with_parallel_gradients(
        c in prop::array::uniform6(-3i32..4),
        k in prop::array::uniform3(-2i32..3),
        r in 1i32..5,
    ) {
        let f = format!("z = {}x^2 + {}x*y + {}y^2 + {}x + {}y", c[0], c[1], c[2], c[3], c[4]);
        // a conic (circle, ellipse, hyperbola or a line pair) so that resultants have work
        let constraint = format!("x^2 + {}x*y + {}y^2 + {}x = {r}", k[0], k[1].abs() + 1, k[2]);
        let surface = mathcore::parse_equation(&f).unwrap();
        let search = mathcore::ConstrainedSurface::new(&surface, &constraint, &mathcore::Definitions::default()).unwrap();
        if let Some(found) = search.exact().ok().and_then(mathcore::Verdict::into_found) {
            prop_assert_eq!(&search.exact().unwrap().into_found(), &Some(found.clone()));
            let g = parse(&format!("x^2 + {}x*y + {}y^2 + {}x - {r}", k[0], k[1].abs() + 1, k[2])).unwrap();
            let names = ["x", "y"];
            let value = |e: &mathcore::Expr, at: &[f64]| compile(e, &names).unwrap().eval(at);
            let (fx, fy) = (diff(&surface.expr, "x").unwrap(), diff(&surface.expr, "y").unwrap());
            let (gx, gy) = (diff(&g, "x").unwrap(), diff(&g, "y").unwrap());
            for p in &found.points {
                prop_assert!(p.indices.is_empty(), "{}: a family in a polynomial", f);
                let at: Vec<f64> = p.at.iter().map(|c| compile(c, &[]).unwrap().eval(&[])).collect();
                let scale = 1.0 + at.iter().map(|v| v.abs().powi(3)).sum::<f64>();
                prop_assert!(value(&g, &at).abs() < 1e-9 * scale, "{} on {}: g at {:?}", f, constraint, at);
                let h = value(&fx, &at) * value(&gy, &at) - value(&fy, &at) * value(&gx, &at);
                prop_assert!(h.abs() < 1e-9 * scale * scale, "{} on {}: h = {} at {:?}", f, constraint, h, at);
                for o in &p.outcomes {
                    if let mathcore::ConstrainedKind::Regular { lambda, .. } = &o.kind {
                        let l = compile(lambda, &[]).unwrap().eval(&[]);
                        prop_assert!((value(&fx, &at) - l * value(&gx, &at)).abs() < 1e-8 * scale * (1.0 + l.abs()));
                        prop_assert!((value(&fy, &at) - l * value(&gy, &at)).abs() < 1e-8 * scale * (1.0 + l.abs()));
                    }
                }
            }
        }
    }
}

// Critical points (docs/design/critical-points.md): what the search reports is where ∇f = 0,
// inside the range it was given.
proptest_divided! { 4;
    /// A cubic surface's reported points lie in the range, the gradient there is small next
    /// to the surface's size, and f at the point is the surface's value.
    #[test]
    fn critical_points_are_in_the_range_with_a_small_gradient(
        c in prop::array::uniform8(-3i32..4),
        lo in -6.0f64..-1.0,
        hi in 1.0f64..6.0,
    ) {
        let text = format!(
            "z = {}x^3 + {}y^3 + {}x^2*y + {}x*y^2 + {}x^2 + {}y^2 + {}x + {}y",
            c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]
        );
        let surface = mathcore::parse_equation(&text).unwrap();
        let search = mathcore::CriticalSurface::new(&surface).unwrap();
        let found = search.find((lo, hi), (lo, hi)).unwrap();
        let [a, b] = [surface.inputs[0].name(), surface.inputs[1].name()];
        let fx = compile(&diff(&surface.expr, a).unwrap(), &[a, b]).unwrap();
        let fy = compile(&diff(&surface.expr, b).unwrap(), &[a, b]).unwrap();
        for p in &found.points {
            prop_assert!((lo..=hi).contains(&p.at[0]) && (lo..=hi).contains(&p.at[1]), "{p:?} outside");
            let g = fx.eval(&p.at).abs().max(fy.eval(&p.at).abs());
            prop_assert!(g <= 1e-6 * (1.0 + 6.0 * hi * hi), "gradient {g} at {p:?} for {text}");
            prop_assert_eq!(p.value, surface.eval(&p.at));
        }
        prop_assert!(found.points.len() <= mathcore::MAX_CRITICAL_POINTS);
    }
}

proptest! {
    /// a(x - p)² + c(y - q)² + k, a and c of one sign: exactly one point, at (p, q), a
    /// minimum for positive a and a maximum for negative.
    #[test]
    fn a_shifted_bowl_has_its_one_extremum_at_its_centre(
        a in 1i32..6, c in 1i32..6, up in any::<bool>(), p in -4.0f64..4.0, q in -4.0f64..4.0, k in -5i32..5,
    ) {
        let sign = if up { 1 } else { -1 };
        let text = format!("z = {}(x - {p})^2 + {}(y - {q})^2 + {k}", sign * a, sign * c);
        let found = mathcore::CriticalSurface::new(&mathcore::parse_equation(&text).unwrap())
            .unwrap()
            .find((-10.0, 10.0), (-10.0, 10.0))
            .unwrap();
        prop_assert_eq!(found.points.len(), 1, "{}", text);
        let point = found.points[0].clone();
        prop_assert!((point.at[0] - p).abs() < 1e-6 && (point.at[1] - q).abs() < 1e-6, "{point:?} for {text}");
        let want = if up { mathcore::Extremum::Min } else { mathcore::Extremum::Max };
        prop_assert_eq!(point.verdict.found(), Some(&want));
        prop_assert!((point.value - f64::from(k)).abs() < 1e-6);
    }
}

// Step 9d: matrices (docs/design/vectors-matrices.md). Whole-number entries, so every answer
// is exact and can be compared as text.
mod matrices {
    use mathcore::{Definitions, parse_matrix, parse_with};
    use proptest::prelude::*;

    fn text(rows: &[Vec<i64>]) -> String {
        let rows: Vec<String> = rows
            .iter()
            .map(|r| format!("[{}]", r.iter().map(|e| format!("({e})")).collect::<Vec<_>>().join(", ")))
            .collect();
        format!("[{}]", rows.join(", "))
    }

    fn square(n: usize) -> impl Strategy<Value = Vec<Vec<i64>>> {
        prop::collection::vec(prop::collection::vec(-5i64..=5, n), n)
    }

    /// The determinant by cofactor expansion along the first row.
    fn cofactor(m: &[Vec<i64>]) -> i64 {
        if m.len() == 1 {
            return m[0][0];
        }
        (0..m.len())
            .map(|c| {
                let minor: Vec<Vec<i64>> = m[1..]
                    .iter()
                    .map(|r| r.iter().enumerate().filter(|(j, _)| *j != c).map(|(_, e)| *e).collect())
                    .collect();
                let sign = if c % 2 == 0 { 1 } else { -1 };
                sign * m[0][c] * cofactor(&minor)
            })
            .sum()
    }

    fn number(expr: &str) -> String {
        parse_with(expr, &Definitions::default()).unwrap_or_else(|e| panic!("{expr}: {e}")).to_string()
    }

    fn matrix(expr: &str) -> String {
        parse_matrix(expr, &Definitions::default())
            .unwrap_or_else(|e| panic!("{expr}: {e}"))
            .expect("a matrix")
            .to_string()
    }

    proptest! {
        /// det is the cofactor expansion, for 1×1 to 4×4.
        #[test]
        fn the_determinant_is_the_cofactor_expansion(rows in (1usize..=4).prop_flat_map(square)) {
            prop_assert_eq!(number(&format!("det({})", text(&rows))), cofactor(&rows).to_string());
        }

        /// det(AB) = det(A) det(B), det(Aᵀ) = det(A), (Aᵀ)ᵀ = A, (AB)ᵀ = BᵀAᵀ.
        #[test]
        fn determinant_and_transpose_rules(a in square(3), b in square(3)) {
            let (ta, tb) = (text(&a), text(&b));
            prop_assert_eq!(number(&format!("det({ta}*{tb})")), (cofactor(&a) * cofactor(&b)).to_string());
            prop_assert_eq!(number(&format!("det(transpose({ta}))")), cofactor(&a).to_string());
            prop_assert_eq!(matrix(&format!("transpose(transpose({ta}))")), matrix(&ta));
            prop_assert_eq!(
                matrix(&format!("transpose({ta}*{tb})")),
                matrix(&format!("transpose({tb})*transpose({ta})"))
            );
        }

        /// Where det ≠ 0 the inverse undoes the matrix (both ways), the rank is full and rref
        /// is the identity; where det = 0 there is no inverse and the rank is lower.
        #[test]
        fn the_inverse_undoes_the_matrix(a in square(3)) {
            let ta = text(&a);
            let identity = "[[1, 0, 0], [0, 1, 0], [0, 0, 1]]";
            if cofactor(&a) == 0 {
                let inverse = parse_matrix(&format!("inverse({ta})"), &Definitions::default());
                prop_assert!(inverse.is_err());
                let rank: i64 = number(&format!("rank({ta})")).parse().unwrap();
                prop_assert!(rank < 3);
            } else {
                prop_assert_eq!(matrix(&format!("{ta}*inverse({ta})")), identity);
                prop_assert_eq!(matrix(&format!("inverse({ta})*{ta}")), identity);
                prop_assert_eq!(number(&format!("rank({ta})")), "3");
                prop_assert_eq!(matrix(&format!("rref({ta})")), identity);
            }
        }

        /// Powers add: A^m·A^n = A^(m+n) (A^0 the identity), and where det ≠ 0 the
        /// negative powers undo the positive ones: A^-1 = inverse(A), A^-n·A^n = I.
        #[test]
        fn matrix_powers_add_and_negative_powers_undo(a in square(3), m in 0u32..=4, n in 0u32..=4) {
            let ta = text(&a);
            prop_assert_eq!(
                matrix(&format!("{ta}^{m}*{ta}^{n}")),
                matrix(&format!("{ta}^{}", m + n))
            );
            prop_assert_eq!(matrix(&format!("{ta}^0")), "[[1, 0, 0], [0, 1, 0], [0, 0, 1]]");
            if cofactor(&a) != 0 {
                let identity = "[[1, 0, 0], [0, 1, 0], [0, 0, 1]]";
                prop_assert_eq!(matrix(&format!("{ta}^-1")), matrix(&format!("inverse({ta})")));
                prop_assert_eq!(matrix(&format!("{ta}*{ta}^-1")), identity);
                prop_assert_eq!(matrix(&format!("{ta}^-{n}*{ta}^{n}")), identity);
            }
        }
    }
}

proptest! {
    /// Step 9f: for a random integer 2×2 matrix, each eigenpair `eigen` finds satisfies A·v = λ·v
    /// (numerically), the real eigenvalues are as many as the discriminant of the characteristic
    /// polynomial says, and when there are two they add up to the trace and multiply to the
    /// determinant.
    #[test]
    fn eigenpairs_satisfy_a_v_equals_lambda_v(a in -9i64..10, b in -9i64..10, c in -9i64..10, d in -9i64..10) {
        let text = format!("eigen([[{a}, {b}], [{c}, {d}]])");
        let found = mathcore::eigen_call(&text, &Definitions::default()).unwrap().unwrap();
        let found = found.into_found().unwrap();
        let (trace, det) = ((a + d) as f64, (a * d - b * c) as f64);
        let discriminant = trace * trace - 4.0 * det;
        let lines = found.lines().unwrap();
        if discriminant < 0.0 {
            prop_assert!(lines.is_empty());
            prop_assert_eq!(found.non_real.len(), 2);
        } else if discriminant == 0.0 {
            prop_assert_eq!(lines.len(), 1);
        } else {
            prop_assert_eq!(lines.len(), 2);
            prop_assert!((lines[0].value + lines[1].value - trace).abs() < 1e-9);
            prop_assert!((lines[0].value * lines[1].value - det).abs() < 1e-9);
        }
        for line in &lines {
            prop_assert!(!line.directions.is_empty());
            for v in &line.directions {
                let scale = 1.0 + v.iter().map(|x| x.abs()).fold(0.0, f64::max) * (1.0 + line.value.abs());
                let av = [a as f64 * v[0] + b as f64 * v[1], c as f64 * v[0] + d as f64 * v[1]];
                for i in 0..2 {
                    prop_assert!((av[i] - line.value * v[i]).abs() < 1e-9 * scale, "{text}: {line:?}");
                }
                prop_assert!(v.iter().any(|x| *x != 0.0));
            }
        }
    }
}

// ---- O8f: variable names are `Var`s ----

/// Every variable name an expression holds, free or bound.
fn names_in(expr: &Expr, out: &mut Vec<Var>) {
    match expr {
        Expr::Var(v) => out.push(v.clone()),
        Expr::Integrate { var, .. } | Expr::RootSum { var, .. } | Expr::Sum { var, .. } => {
            out.push(var.clone())
        }
        Expr::Diff(_, Some(var)) => out.push(var.clone()),
        Expr::Num(_)
        | Expr::Const(_)
        | Expr::Neg(_)
        | Expr::Bin(..)
        | Expr::Call(..)
        | Expr::Call2(..)
        | Expr::Diff(_, None)
        | Expr::Piecewise { .. }
        | Expr::Guarded(..) => {}
    }
    for child in mathcore::children(expr) {
        names_in(child, out);
    }
}

proptest! {
    /// What the reader builds only holds valid names: each goes through `Var::new` and comes
    /// back the same, and for any text the reader accepts, so does each free variable.
    #[test]
    fn var_names_of_a_parsed_expression_are_valid(e in expr(), text in "[a-zA-Zα-ω0-9 +*/^()'.,=-]{0,16}") {
        let printed = e.to_string();
        let reread = parse(&printed).expect("printed text reads back");
        let mut names = Vec::new();
        names_in(&reread, &mut names);
        for name in names {
            prop_assert_eq!(Var::new(name.as_str()), Ok(name.clone()), "{}", printed);
        }
        if let Ok(parsed) = parse(&text) {
            for name in free_vars(&parsed) {
                prop_assert!(Var::is_valid(&name), "{}: {}", text, name);
            }
        }
    }

    /// Any text at all is a `Var` or an error, never a panic; a name admitted is letters and
    /// primes only.
    #[test]
    fn var_new_never_panics(text in "\\PC{0,8}") {
        if let Ok(v) = Var::new(&text) {
            prop_assert_eq!(v.as_str(), text.as_str());
            prop_assert!(text.chars().next().is_some_and(char::is_alphabetic));
            prop_assert!(!text.chars().any(|c| c.is_whitespace() || c.is_ascii_digit()));
        }
    }
}

/// A polynomial surface from a coefficient for each x^i·y^j, i + j ≤ 4.
fn polynomial_surface(coefficients: &[i64]) -> String {
    let mut terms = Vec::new();
    let mut at = 0;
    for i in 0..=4 {
        for j in 0..=(4 - i) {
            let c = coefficients[at % coefficients.len()];
            at += 1;
            if c != 0 {
                terms.push(format!("({c})*x^{i}*y^{j}"));
            }
        }
    }
    if terms.is_empty() { "0".to_string() } else { terms.join(" + ") }
}

proptest_divided! { 8;
    // an eighth of the cases: quartic surfaces' exact search is slow (the user, 2026-12-11:
    // complex inputs, fewer cases; organization.md, "Property test times")

    /// Exact critical points are critical: wherever the exact method answers for a random
    /// polynomial surface, each point makes both partials 0 (to 1e-9, evaluated in floats from
    /// the exact coordinates), and the answer is deterministic.
    #[test]
    fn exact_critical_points_make_the_gradient_zero(coefficients in prop::collection::vec(-3i64..4, 15)) {
        let text = polynomial_surface(&coefficients);
        let f = parse(&text).unwrap();
        let surface = mathcore::parse_equation(&format!("z = {text}")).unwrap();
        let search = mathcore::CriticalSurface::new(&surface).unwrap();
        if let Some(found) = search.exact().ok().and_then(mathcore::Verdict::into_found) {
            prop_assert_eq!(&search.exact().unwrap().into_found(), &Some(found.clone()));
            let fx = compile(&diff(&f, "x").unwrap(), &["x", "y"]).unwrap();
            let fy = compile(&diff(&f, "y").unwrap(), &["x", "y"]).unwrap();
            for p in &found.points {
                prop_assert!(p.indices.is_empty(), "{}: a family in a polynomial", text);
                let at: Vec<f64> = p.at.iter().map(|c| compile(c, &[]).unwrap().eval(&[])).collect();
                let scale = 1.0 + at.iter().map(|v| v.abs().powi(3)).sum::<f64>();
                prop_assert!(fx.eval(&at).abs() < 1e-9 * scale, "{}: f_x at {:?}", text, at);
                prop_assert!(fy.eval(&at).abs() < 1e-9 * scale, "{}: f_y at {:?}", text, at);
            }
        }
    }
}

proptest! {
    /// A planted minimum: p(x − a)² + q(y − b)² has its one critical point at (a, b),
    /// exactly, a minimum.
    #[test]
    fn a_planted_exact_minimum_is_found(a in -9i64..10, b in -9i64..10, p in 1i64..5, q in 1i64..5) {
        let surface = mathcore::parse_equation(&format!("z = {p}*(x - ({a}))^2 + {q}*(y - ({b}))^2")).unwrap();
        let found = mathcore::CriticalSurface::new(&surface).unwrap().exact().unwrap().into_found().unwrap();
        prop_assert_eq!(found.points.len(), 1);
        prop_assert_eq!(&found.points[0].at, &[Expr::int(a), Expr::int(b)]);
        prop_assert_eq!(found.points[0].outcomes[0].verdict.found(), Some(&mathcore::Extremum::Min));
    }
}

proptest! {
    /// A `gradient` line's arrows are ∇f (R3d2): the field `gradient_field` makes (dual
    /// numbers at each point, D1) is what `diff`'s partials give there, for a graph over
    /// any two axes, its components along the graph's inputs.
    #[test]
    fn a_gradient_fields_arrows_are_the_partials_at_each_point(
        f in smooth_expr(), x in -1.5f64..1.5, y in -1.5f64..1.5, sideways in any::<bool>(),
    ) {
        // a graph over two inputs (a gradient field is of no other), sideways: x = f(y, z)
        let a = Expr::bin(BinOp::Add, f, Expr::bin(BinOp::Mul, Expr::var("x"), Expr::var("y")));
        // ill-conditioned otherwise, as in `dual_numbers_agree_with_diff`
        if !no_part_is_huge(&a, x, y) {
            return Ok(());
        }
        let moved = [("x".to_string(), Expr::var("y")), ("y".to_string(), Expr::var("z"))].into_iter().collect();
        let text = if sideways { format!("x = {}", mathcore::substitute_all(&a, &moved).unwrap()) } else { format!("z = {a}") };
        let eq = mathcore::parse_equation(&text).unwrap();
        let field = mathcore::gradient_field(&eq).unwrap();
        prop_assert_eq!(field.axes(), &eq.inputs[..]);
        let names: Vec<&str> = eq.inputs.iter().map(|a| a.name()).collect();
        let by_diff = mathcore::gradient_at(&eq.expr, &names, &[x, y], mathcore::Path::Direct).unwrap();
        let at = field.at(&[x, y]);
        for (d, f) in by_diff.iter().zip(at) {
            prop_assume!(d.is_finite() && d.abs() < 1e6);
            prop_assert!((d - f).abs() <= 1e-9 * (1.0 + d.abs()), "{}: diff {:?}, field {:?}", text, by_diff, at);
        }
    }
}

// ---- C4j: nested cases of an equation in two parameters ----

/// Coefficients of an equation with parameters a and b: how it's typed, and its value there.
type TwoParameters = (&'static str, fn(i128, i128) -> i128);
const AB_ENTRIES: [TwoParameters; 8] = [
    ("0", |_, _| 0),
    ("1", |_, _| 1),
    ("a", |a, _| a),
    ("b", |_, b| b),
    ("a - b", |a, b| a - b),
    ("a + b - 1", |a, b| a + b - 1),
    ("a*b", |a, b| a * b),
    ("a*b - 2", |a, b| a * b - 2),
];

/// What `answer` says at (a, b), as the printed answer of the equation typed with those
/// numbers, or `None` where it says nothing (a guard that fails with no case for it). It
/// goes through the cases like a reader: the main answer where its guards hold, else the
/// case whose parameter has that value (and whose own guard holds), inside it again.
fn says_at(answer: &mathcore::Solutions, a: i128, b: i128, depth: usize) -> Option<String> {
    let put = |e: &Expr| -> Expr {
        let e = mathcore::substitute(e, "a", &Expr::int(i64::try_from(a).unwrap())).unwrap();
        simplify(&mathcore::substitute(&e, "b", &Expr::int(i64::try_from(b).unwrap())).unwrap()).expr
    };
    let holds = |guards: &[Condition]| {
        guards.iter().all(|c| match c {
            Condition::NonZero(e) => put(e) != Expr::int(0),
            other => panic!("unexpected condition {other}"),
        })
    };
    assert!(depth <= 4, "cases nest deeper than MAX_LEVELS");
    assert!(answer.intervals.is_empty(), "a polynomial in x has no intervals: {answer}");
    if answer.everything.is_some() {
        return Some("every x".to_string());
    }
    if !answer.roots.is_empty() {
        let mut shown = Vec::new();
        for root in &answer.roots {
            match root {
                Expr::Guarded(value, guards) if holds(guards) => {
                    shown.push(format!("x = {}", put(value.as_ref())))
                }
                Expr::Guarded(..) => {
                    shown.clear();
                    break;
                }
                other => shown.push(format!("x = {}", put(other))),
            }
        }
        if !shown.is_empty() {
            return Some(shown.join(" or "));
        }
    }
    for case in &answer.cases {
        let (value, guards) = match &case.value {
            Expr::Guarded(value, guards) => (value.as_ref(), guards.as_slice()),
            other => (other, &[][..]),
        };
        let here = if case.parameter == "a" { a } else { b };
        if holds(guards) && put(value) == Expr::int(i64::try_from(here).unwrap()) {
            return says_at(&common::solutions(Ok(case.answer.clone()), "x"), a, b, depth + 1);
        }
    }
    // no root and no case that applies: "no solutions" only if nothing guarded was left out
    answer.roots.is_empty().then(|| "no solutions".to_string())
}

proptest_divided! { 8;
    /// C4j: `p*x + q = r` (one unknown, coefficients in a and b from `AB_ENTRIES`). At each
    /// whole (a, b), reading the answer through its main roots and its nested cases gives
    /// what the equation typed with those numbers gives (`every x`, `no solutions`, or its
    /// root); where the answer says nothing (a guard with no case) is allowed.
    #[test]
    fn nested_cases_agree_with_the_substituted_equation(
        entries in prop::collection::vec(0usize..AB_ENTRIES.len(), 3),
        points in prop::collection::vec((-3i128..=3, -3i128..=3), 6),
    ) {
        let typed = |k: usize, at: Option<(i128, i128)>| match at {
            Some((a, b)) => format!("({})", (AB_ENTRIES[entries[k]].1)(a, b)),
            None => format!("({})", AB_ENTRIES[entries[k]].0),
        };
        let text = |at: Option<(i128, i128)>| {
            format!("solve({}*x + {} = {}, x)", typed(0, at), typed(1, at), typed(2, at))
        };
        let symbolic = text(None);
        let Some(answer) = common::equation_of(&mathcore::solve_with(&symbolic, &Definitions::default()), "x") else {
            return Ok(());
        };
        for (a, b) in points {
            let numeric = text(Some((a, b)));
            let Some(there) = common::equation_of(&mathcore::solve_with(&numeric, &Definitions::default()), "x") else {
                continue;
            };
            let expected = if there.everything.is_some() {
                "every x".to_string()
            } else if there.roots.is_empty() {
                "no solutions".to_string()
            } else {
                there.roots.iter().map(|r| format!("x = {}", simplify(r).expr)).collect::<Vec<_>>().join(" or ")
            };
            if let Some(said) = says_at(&answer, a, b, 1) {
                prop_assert_eq!(said, expected, "{} at a = {}, b = {}: {}", symbolic, a, b, answer);
            }
        }
    }
}

/// One case of `trig_powers_are_found`. Near a pole the derivative of the answer is a sum of
/// huge terms that cancel (`magnitude`): ∫ cos²u/sin u = (cos u − ln|csc u + cot u|)/3 has
/// the derivative (csc²u + csc u·cot u)/(csc u + cot u) = csc u, and at u = 3x + 2 within
/// 6·10⁻⁵ of π the numerator is 2.6·10⁸ over a divisor of 3·10⁻⁵, so ~10¹³ with rounding of
/// ~10⁻³ in a value of 1.9·10⁴: 1·10⁻⁷ relative (the 20 000-case run, 2026-12-03).
fn check_trig_power(family: usize, m: i64, n: i64, a: i64, b: i64, x: f64) -> Result<(), TestCaseError> {
    let (f, g) = [("sin", "cos"), ("tan", "sec"), ("cot", "csc"), ("sin", "1/cos"), ("cos", "1/sin")][family];
    let u = format!("({a}x + {b})");
    let text = format!("{f}{u}^{m} * ({g}{u})^{n}");
    let integrand = parse(&text).unwrap();
    let found = mathcore::antiderivative(&integrand, "x");
    prop_assert!(found.is_ok(), "∫ {}: not found", text);
    let back = diff(&found.unwrap().result, "x").unwrap();
    let expected = compile(&integrand, &["x"]).unwrap().eval(&[x]);
    let got = compile(&back, &["x"]).unwrap().eval(&[x]);
    // near a pole (sec⁸ at π/2), skipped, not rejected: proptest gives up after 1024
    if !(expected.is_finite() && expected.abs() < 1e6) {
        return Ok(());
    }
    let noise = 1e-14 * magnitude(&back, x, 0.0);
    prop_assert!(
        (got - expected).abs() <= 1e-7 * (1.0 + expected.abs()) + noise,
        "∫ {}: derivative {} vs {}",
        text,
        got,
        expected
    );
    Ok(())
}

/// The case of the 20 000-case run that failed (family 4, m = 2, n = 1, a = 3, b = 2): the
/// cancellation near a pole of csc is allowed for, by the size of the terms that cancelled.
#[test]
fn trig_powers_near_a_pole_are_compared_by_the_size_of_their_terms() {
    check_trig_power(4, 2, 1, 3, 2, 0.380_548_721_402_129_7).unwrap();
}

/// Two answers that count as the same number.
fn same_partial(p: f64, q: f64) -> bool {
    (p.is_nan() && q.is_nan()) || p == q || (p - q).abs() <= 1e-9 * (1.0 + p.abs().max(q.abs()))
}

/// The divergence, then the curl's components, of `parts` at `point`: built once for many
/// points (the Direct path), and by duals (the Jacobian path).
fn div_and_curl(parts: &[Expr], names: &[&str], point: &[f64]) -> (Vec<f64>, Vec<f64>) {
    use mathcore::{CompiledPartials, Path};
    let div = CompiledPartials::divergence(parts, names).unwrap();
    let curl = CompiledPartials::curl(parts, names).unwrap();
    let mut built = div.at(point);
    built.extend(curl.at(point));
    let mut duals = vec![mathcore::divergence_at(parts, names, point, Path::Jacobian).unwrap()];
    duals.extend(mathcore::curl_at(parts, names, point, Path::Jacobian).unwrap());
    (built, duals)
}

/// Compares the two paths component by component, leaving out the ill-conditioned ones: those
/// where either path's own answer moves when the point moves by a few units in the last place,
/// so that no two ways of rounding need agree (the cosine of e³⁰ ≈ 10¹³). Returns how many
/// components were compared and how many left out.
fn check_div_and_curl(
    parts: &[Expr],
    names: &[&str],
    point: &[f64],
) -> Result<(usize, usize), TestCaseError> {
    let (built, duals) = div_and_curl(parts, names, point);
    prop_assert_eq!(built.len(), duals.len(), "{:?}", parts);
    let mut steady = vec![true; built.len()];
    for ulps in [-16.0, -4.0, -1.0, 1.0, 4.0, 16.0] {
        let near: Vec<f64> = point.iter().map(|v| v * (1.0 + ulps * f64::EPSILON)).collect();
        let (near_built, near_duals) = div_and_curl(parts, names, &near);
        for (k, steady) in steady.iter_mut().enumerate() {
            *steady &= same_partial(built[k], near_built[k]) && same_partial(duals[k], near_duals[k]);
        }
    }
    for k in (0..built.len()).filter(|&k| steady[k]) {
        // component 0 is the divergence, the others the curl's
        prop_assert!(
            same_partial(built[k], duals[k]),
            "{:?} at {:?}, component {}: {} {}",
            parts,
            point,
            k,
            built[k],
            duals[k]
        );
    }
    let compared = steady.iter().filter(|s| **s).count();
    Ok((compared, built.len() - compared))
}

/// The failure of round 25's 20 000-case run: F = (0, sin(exp((−5x)²)), 0) near x = 1.0991
/// has the cosine of e³⁰ ≈ 10¹³ in its curl, which is left out; the same field at x = 0.5 is
/// compared in full.
#[test]
fn an_ill_conditioned_curl_is_left_out_and_a_well_conditioned_one_compared() {
    let f = [Expr::int(0), parse("sin(exp((-5*x)^2))").unwrap(), Expr::int(0)];
    let names = ["x", "y", "z"];
    // the divergence (0) and the x and y curls (0) are steady, the z curl is not
    assert_eq!(check_div_and_curl(&f, &names, &[1.0991, 0.3, 0.2]).unwrap(), (3, 1));
    assert_eq!(check_div_and_curl(&f, &names, &[0.5, 0.3, 0.2]).unwrap(), (4, 0));
    assert_eq!(check_div_and_curl(&f[..2], &names[..2], &[1.0991, 0.3]).unwrap(), (1, 1));
    assert_eq!(check_div_and_curl(&f[..2], &names[..2], &[0.5, 0.3]).unwrap(), (2, 0));
}

proptest! {
    /// div and curl built once for many points (`CompiledPartials`, the Direct path) give the
    /// same numbers as duals (the Jacobian path) at random points, where rounding decides
    /// neither (`check_div_and_curl`).
    #[test]
    fn compiled_div_and_curl_agree_with_duals(
        a in smooth_expr(), b in smooth_expr(), c in smooth_expr(),
        x in -1.5f64..1.5, y in -1.5f64..1.5, z in -1.5f64..1.5,
    ) {
        let plane = [a.clone(), b.clone()];
        let space = [a, b, c];
        check_div_and_curl(&plane, &["x", "y"], &[x, y])?;
        check_div_and_curl(&space, &["x", "y", "z"], &[x, y, z])?;
    }
}

proptest! {
    /// R3f: a list whose components use u or v is a surface ℝ² → ℝ³ over its uv square:
    /// its sampled grid's corners are its points at the square's corners, u along the
    /// columns and v along the rows, whatever the ranges.
    #[test]
    fn a_parametric_surface_is_sampled_over_its_uv_square(
        a in -5i32..=5, b in -5i32..=5, c in -5i32..=5,
        u0 in -10i32..10, du in 1i32..10, v0 in -10i32..10, dv in 1i32..10,
    ) {
        let text = format!(
            "({a}*u + v, sin({b}*v) + u, {c}*u*v) for u from {u0} to {}, v from {v0} to {}",
            u0 + du,
            v0 + dv
        );
        let defs = mathcore::Definitions::default();
        let Ok(mathcore::Tuple::Surface(surface)) = mathcore::parse_tuple_with(&text, &defs) else {
            return Err(TestCaseError::fail(format!("{text} isn't a surface")));
        };
        prop_assert_eq!(mathcore::formula_type(&text, &defs).unwrap().to_string(), "ℝ² → ℝ³");
        let n = 5;
        let grid = mathcore::sample_parametric_surface(&surface, n);
        let (u1, v1) = (f64::from(u0 + du), f64::from(v0 + dv));
        let (u0, v0) = (f64::from(u0), f64::from(v0));
        for (row, col, u, v) in [(0, 0, u0, v0), (0, n - 1, u1, v0), (n - 1, 0, u0, v1), (n - 1, n - 1, u1, v1)] {
            let expected = [
                f64::from(a) * u + v,
                (f64::from(b) * v).sin() + u,
                f64::from(c) * u * v,
            ];
            let got = grid.get(row, col);
            for k in 0..3 {
                prop_assert!((got[k] - expected[k]).abs() <= 1e-9 * (1.0 + expected[k].abs()), "{}: {:?} vs {:?}", text, got, expected);
            }
        }
    }
}

/// I3i: the evaluated rootsum over a tower differentiates to its integrand, at random points
/// (the complex logs' branches never make the answer jump).
fn tower_rootsum_derivative() -> &'static (mathcore::Compiled, mathcore::Compiled) {
    static CELL: std::sync::OnceLock<(mathcore::Compiled, mathcore::Compiled)> = std::sync::OnceLock::new();
    CELL.get_or_init(|| {
        let f = parse("(2*ln(x) + 3*x - 2*ln(x)^2 - 3*x*ln(x))/(ln(x)^3 - x^2*ln(x) - x^3)").unwrap();
        let found = mathcore::antiderivative(&f, "x").unwrap().result;
        (compile(&diff(&found, "x").unwrap(), &["x"]).unwrap(), compile(&f, &["x"]).unwrap())
    })
}

proptest! {
    #[test]
    fn rootsum_over_a_tower_differentiates_to_its_integrand(x in 0.05f64..8.0) {
        let (d_f, f) = tower_rootsum_derivative();
        let (got, want) = (d_f.eval(&[x]), f.eval(&[x]));
        prop_assume!(want.is_finite() && want.abs() < 1e6);
        prop_assert!((got - want).abs() <= 1e-8 * (1.0 + want.abs()), "x = {}: {} vs {}", x, got, want);
    }
}

proptest! {
    /// R3g: a function of a matrix takes its size from the call: `f(M)` is its body with M
    /// in for A, for any square M of any size, and a variable in M (`s`) stays M's; a
    /// function giving a matrix (`Q(s)`), called, is its entries at the argument.
    #[test]
    fn a_shaped_call_is_its_body_with_the_argument_put_in(
        n in 1usize..=4, entries in proptest::collection::vec(-9i32..=9, 16), k in -5i32..=5,
    ) {
        let rows: Vec<String> = (0..n)
            .map(|r| {
                let row: Vec<String> = (0..n)
                    .map(|c| if r == c && r == 0 { format!("s + {}", entries[0]) } else { entries[r * 4 + c].to_string() })
                    .collect();
                format!("[{}]", row.join(", "))
            })
            .collect();
        let m = format!("[{}]", rows.join(", "));
        let lines = ["f(A, s) = s*A[1, 1] + det(A)", "Q(s) = [[s, 1], [0, s^2]]"];
        let parsed: Vec<_> = lines.iter().map(|l| mathcore::parse_definition(l).unwrap()).collect();
        let defs = mathcore::Definitions::new(&parsed).unwrap();
        prop_assert_eq!(defs.type_of("f").unwrap().to_string(), "ℝ^(n×n) × ℝ → ℝ");
        let called = mathcore::parse_with(&format!("f({m}, {k})"), &defs).unwrap();
        let written = mathcore::parse_with(&format!("{k}*({m})[1, 1] + det({m})"), &mathcore::Definitions::default());
        // compared by value at a few s: both are polynomials in s
        let written = written.unwrap();
        for s in [-1.5, 0.0, 2.0] {
            let at = |e: &mathcore::Expr| mathcore::compile(e, &["s"]).unwrap().eval(&[s]);
            prop_assert!((at(&called) - at(&written)).abs() <= 1e-9 * (1.0 + at(&written).abs()), "{}", m);
        }
        let q = mathcore::parse_matrix(&format!("Q({k})"), &defs).unwrap().unwrap();
        let entry = |r: usize, c: usize| mathcore::compile(&q.rows()[r][c], &[]).unwrap().eval(&[]);
        prop_assert_eq!([entry(0, 0), entry(0, 1), entry(1, 0), entry(1, 1)], [f64::from(k), 1.0, 0.0, f64::from(k * k)]);
    }
}

// ---- intervals with rational ends (docs/design/cas/c3-integration.md, "Intervals as built") ----

/// An enclosure is narrow and holds `want` (an f64 result, good to a few ulps).
fn encloses(name: &str, got: Option<Interval>, want: f64, bits: u64, at: f64) -> Result<(), TestCaseError> {
    let Some(got) = got else { return Err(TestCaseError::fail(format!("{name}: no enclosure"))) };
    let (lo, hi) = (got.lo().to_f64(), got.hi().to_f64());
    // f64's error in `want`, and in the argument it was given (at, rounded from the fraction)
    let slack = 1e-12 * (1.0 + want.abs()) + 4e-16 * at.abs();
    prop_assert!(lo <= hi, "{name}: {lo} > {hi}");
    prop_assert!(lo - slack <= want && want <= hi + slack, "{name}: {want} not in [{lo}, {hi}]");
    let exact_width = got.hi().checked_sub(got.lo()).map_or(f64::INFINITY, |w| w.to_f64());
    let narrow = exact_width <= 2f64.powi(-(bits as i32) + 6) * (1.0 + want.abs());
    prop_assert!(narrow, "{name}: [{lo}, {hi}] is wide for {bits} bits");
    Ok(())
}

proptest_divided! { 8;
    /// The enclosure of f(r) for a fraction r (and for a short interval from r) holds the f64
    /// value of f, and is narrow: sin, cos, atan far from 0, exp and ln in range.
    #[test]
    fn interval_enclosures_hold_the_f64_values(
        n in -400_000i128..400_000, d in 1i128..1000, m in 1i128..400_000, bits in 64u64..128,
    ) {
        let at = Precision::new(bits);
        let r = Rational::new(n, d).unwrap();
        let x = r.to_f64();
        let point = Interval::point(r.clone());
        encloses("sin", at.sin(&point), x.sin(), bits, x)?;
        encloses("cos", at.cos(&point), x.cos(), bits, x)?;
        encloses("atan", at.atan(&point), x.atan(), bits, x)?;
        // a short interval from r: holds the value at its middle
        let short = Interval::new(r.clone(), r.checked_add(&Rational::new(1, 100).unwrap()).unwrap()).unwrap();
        let middle = x + 0.005;
        for (name, got, want) in [
            ("sin of an interval", at.sin(&short), middle.sin()),
            ("cos of an interval", at.cos(&short), middle.cos()),
            ("atan of an interval", at.atan(&short), middle.atan()),
        ] {
            let got = got.expect("an enclosure");
            let (lo, hi) = (got.lo().to_f64(), got.hi().to_f64());
            prop_assert!(lo - 1e-12 <= want && want <= hi + 1e-12, "{name}: {want} not in [{lo}, {hi}]");
        }
        // exp for |r| ≤ 40, ln for r > 0
        let small = Rational::new(n % 4000, d + 100).unwrap();
        encloses("exp", at.exp(&Interval::point(small.clone())), small.to_f64().exp(), bits, 0.0)?;
        let positive = Rational::new(m, d).unwrap();
        encloses("ln", at.ln(&Interval::point(positive.clone())), positive.to_f64().ln(), bits, 0.0)?;
        encloses("sqrt", at.sqrt(&Interval::point(positive.clone())), positive.to_f64().sqrt(), bits, 0.0)?;
    }

    /// Identities that hold exactly must hold in the enclosures: they contain the exact value
    /// (a rigorous enclosure never misses it): sin² + cos² = 1, eʳ·e⁻ʳ = 1, ln(eʳ) = r,
    /// (√r)² = r, tan(atan r) = r.
    #[test]
    fn interval_enclosures_keep_the_exact_identities(
        n in -3000i128..3000, d in 1i128..100, bits in 64u64..128,
    ) {
        let at = Precision::new(bits);
        let r = Rational::new(n, d).unwrap();
        let a = Interval::point(r.clone());
        let (s, c) = (at.sin(&a).unwrap(), at.cos(&a).unwrap());
        let sum = at.add(&at.pow(&s, 2).unwrap(), &at.pow(&c, 2).unwrap()).unwrap();
        prop_assert!(sum.contains(&Rational::ONE), "sin² + cos² of {r}");
        let small = Rational::new(n % 600, d + 10).unwrap();
        let b = Interval::point(small.clone());
        let product = at.mul(&at.exp(&b).unwrap(), &at.exp(&b.neg()).unwrap()).unwrap();
        prop_assert!(product.contains(&Rational::ONE), "e^r·e^-r of {small}");
        prop_assert!(at.ln(&at.exp(&b).unwrap()).unwrap().contains(&small), "ln(e^r) of {small}");
        let square = Rational::new(n * n, d).unwrap();
        let root = at.sqrt(&Interval::point(square.clone())).unwrap();
        prop_assert!(at.pow(&root, 2).unwrap().contains(&square), "(√r)² of {square}");
        // atan undoes tan within (−π/2, π/2): tan = sin/cos of a number in (−1, 1)
        let unit = Rational::new(n % 1000, 1000).unwrap();
        let u = Interval::point(unit.clone());
        let t = at.div(&at.sin(&u).unwrap(), &at.cos(&u).unwrap()).unwrap();
        prop_assert!(at.atan(&t).unwrap().contains(&unit), "atan(tan r) of {unit}");
    }

    /// More bits, a narrower enclosure that still holds the narrower one's value.
    #[test]
    fn interval_enclosures_narrow_with_more_bits(n in -2000i128..2000, d in 1i128..50) {
        let r = Interval::point(Rational::new(n, d).unwrap());
        let (coarse, fine) = (Precision::new(64), Precision::new(192));
        for (a, b) in [
            (coarse.sin(&r).unwrap(), fine.sin(&r).unwrap()),
            (coarse.atan(&r).unwrap(), fine.atan(&r).unwrap()),
            (coarse.exp(&Interval::point(Rational::new(n % 50, d).unwrap())).unwrap(),
             fine.exp(&Interval::point(Rational::new(n % 50, d).unwrap())).unwrap()),
        ] {
            let (wa, wb) = (a.hi().checked_sub(a.lo()).unwrap(), b.hi().checked_sub(b.lo()).unwrap());
            prop_assert!(wb < wa || wa == Rational::ZERO, "{wb} vs {wa}");
        }
    }
}

proptest! {
    /// The exact definite integral of a rational function (C3, decision 5) equals
    /// quadrature, and is given whenever the denominator has no real root near [a, b]: a
    /// product of quadratics and linears, some with roots, on a random interval.
    #[test]
    fn exact_definite_integrals_of_rational_functions(
        factors in prop::collection::vec((-3i64..4, -3i64..4, any::<bool>()), 1..3),
        top in prop::collection::vec(-4i64..5, 1..4),
        lo in -12i64..12, width in 1i64..10,
    ) {
        let x = || Expr::var("x");
        // x² + bx + c, or x + c
        let factor = |&(b, c, square): &(i64, i64, bool)| {
            let linear = Expr::bin(BinOp::Add, x(), Expr::int(c));
            if !square {
                return linear;
            }
            let squared = Expr::bin(BinOp::Pow, x(), Expr::int(2));
            Expr::bin(BinOp::Add, squared, Expr::bin(BinOp::Add, Expr::bin(BinOp::Mul, Expr::int(b), x()), Expr::int(c)))
        };
        let denominator = factors.iter().map(factor).reduce(|a, b| Expr::bin(BinOp::Mul, a, b)).expect("one factor");
        let numerator = top
            .iter()
            .enumerate()
            .map(|(k, &c)| Expr::bin(BinOp::Mul, Expr::int(c), Expr::bin(BinOp::Pow, x(), Expr::int(k as i64))))
            .reduce(|a, b| Expr::bin(BinOp::Add, a, b))
            .expect("one term");
        let f = Expr::bin(BinOp::Div, numerator.clone(), denominator.clone());
        let bound = |n: i64| Expr::Num(Number::Exact(Rational::new(n.into(), 4).unwrap()));
        let found = mathcore::definite(&f, "x", &bound(lo), &bound(lo + width)).into_found();
        // the smallest |denominator| on a fine grid, and whether it changes sign
        let (a, w) = (lo as f64 / 4.0, width as f64 / 4.0);
        let d = compile(&denominator, &["x"]).unwrap();
        let values: Vec<f64> = (0..=4000).map(|i| d.eval(&[a + w * f64::from(i) / 4000.0])).collect();
        let smallest = values.iter().fold(f64::INFINITY, |m, v| m.min(v.abs()));
        let changes = values.windows(2).any(|p| p[0] * p[1] < 0.0);
        if changes || values.contains(&0.0) {
            // exact only where the numerator cancels every pole: then f stays small all
            // round each root of the denominator, found here by bisection
            let n = compile(&numerator, &["x"]).unwrap();
            let at = |i: usize| a + w * i as f64 / 4000.0;
            let holes = (0..4000).filter(|&i| values[i] == 0.0 || values[i] * values[i + 1] < 0.0).all(|i| {
                let (mut lo, mut hi) = (at(i), at(i + 1));
                for _ in 0..60 {
                    let middle = 0.5 * (lo + hi);
                    if values[i] != 0.0 && d.eval(&[middle]) * values[i] > 0.0 { lo = middle } else { hi = middle }
                }
                n.eval(&[lo]).abs() < 1e-6
            });
            prop_assert!(found.is_none() || holes, "∫ {} over a pole: {:?}", f, found.map(|e| e.to_string()));
            return Ok(());
        }
        // away from 0 it has no real root (a double root could hide between grid points)
        if smallest < 0.05 {
            return Ok(());
        }
        let exact = found.ok_or_else(|| TestCaseError::fail(format!("∫ {f} from {a} by {w}: not exact")))?;
        let piece = |k: u32| Expr::Integrate {
            f: Box::new(f.clone()),
            var: Var::literal("x"),
            lo: Box::new(Expr::Num(Number::from_f64(a + w * f64::from(k) / 16.0))),
            hi: Box::new(Expr::Num(Number::from_f64(a + w * f64::from(k + 1) / 16.0))),
        };
        let numeric: f64 = (0..16).map(|k| compile(&piece(k), &[]).unwrap().eval(&[])).sum();
        let value = compile(&exact, &[]).unwrap().eval(&[]);
        prop_assert!((value - numeric).abs() <= 1e-7 * (1.0 + numeric.abs()), "∫ {} from {} by {}: exact {} = {} vs {}", f, a, w, exact, value, numeric);
    }
}

// ---- the unwound log (I3i, mixed generators; docs/design/cas/i3-risch.md) ----

/// Simpson's rule with n (even) intervals.
fn simpson(f: &mathcore::Compiled, a: f64, b: f64, n: u32) -> f64 {
    let h = (b - a) / f64::from(n);
    let mut sum = f.eval(&[a]) + f.eval(&[b]);
    for i in 1..n {
        sum += f64::from(2 + 2 * (i % 2)) * f.eval(&[a + h * f64::from(i)]);
    }
    sum * h / 3.0
}

proptest_divided! { 4;
    /// A rootsum whose ln mixes ln x, x and atan x changes over [a, b] by the integral of its
    /// derivative (which has no ln, so no branch): the logs' arguments are followed, never
    /// cut. Skipped where the integral doesn't settle (a singularity in [a, b]).
    #[test]
    fn an_unwound_rootsum_changes_by_the_integral_of_its_derivative(
        b in -3i32..=3, c in -3i32..=3, d in -3i32..=3, e in -2i32..=2,
        a in 0.1f64..5.0, width in 0.05f64..3.0,
    ) {
        let text = format!(
            "rootsum(z^3 - z - 1, z, z*ln(ln(x) + z*({b}*x + {c}*atan(x) + {d}) + {e}*z^2*x))"
        );
        let found = parse(&text).unwrap();
        // refused only where it can't be told: nowhere off 0
        let Ok(big_f) = compile(&found, &["x"]) else { return Ok(()) };
        let derivative = compile(&diff(&found, "x").unwrap(), &["x"]).unwrap();
        let end = a + width;
        let (coarse, fine) = (simpson(&derivative, a, end, 1000), simpson(&derivative, a, end, 2000));
        let unsettled = (coarse - fine).abs();
        if unsettled.is_nan() || unsettled > 1e-9 * (1.0 + fine.abs()) {
            return Ok(());
        }
        let change = big_f.eval(&[end]) - big_f.eval(&[a]);
        prop_assert!((change - fine).abs() <= 1e-6 * (1.0 + fine.abs()), "{}: {} vs {} on [{}, {}]", text, change, fine, a, end);
    }
}

// Equilibria (docs/design/equilibria.md): every equilibrium found makes F = 0, exactly for
// the exact ones and to rounding for the numeric search's; the answer is deterministic.

/// c0 + c1·x + c2·y + c3·x² + c4·x·y + c5·y², from six coefficients.
fn quadratic_rate(c: &[i64]) -> String {
    let monomials = ["1", "x", "y", "x^2", "x*y", "y^2"];
    let terms: Vec<String> =
        c.iter().zip(monomials).filter(|(c, _)| **c != 0).map(|(c, m)| format!("({c})*{m}")).collect();
    if terms.is_empty() { "0".to_string() } else { terms.join(" + ") }
}

proptest_divided! { 8;
    // an eighth of the cases: the exact solve of two quadratics is the slow part

    /// Exact equilibria are equilibria: each point of a random quadratic system's exact answer,
    /// put in both rates, simplifies to exactly 0 (and evaluates within rounding of 0).
    #[test]
    fn exact_equilibria_make_the_field_zero_exactly(c in prop::collection::vec(-3i64..4, 12)) {
        let (p, q) = (quadratic_rate(&c[..6]), quadratic_rate(&c[6..]));
        let text = format!("x' = {p}, y' = {q}");
        let system = mathcore::parse_ode_with(&text, &Definitions::default()).unwrap();
        let Ok(equilibria) = mathcore::Equilibria::new(&system) else { return Ok(()) };
        if let Some(found) = equilibria.exact().ok().and_then(mathcore::Verdict::into_found) {
            prop_assert_eq!(&equilibria.exact().unwrap().into_found(), &Some(found.clone()));
            for point in &found.points {
                prop_assert!(point.indices.is_empty(), "{}: a family in a polynomial system", text);
                let values: std::collections::BTreeMap<String, Expr> =
                    [("x".to_string(), point.at[0].clone()), ("y".to_string(), point.at[1].clone())].into();
                // exactly 0 where the point is rational; where it has radicals `simplify`
                // can't always show it (√(√2 + 1)² stays), so it's 0 to rounding there
                let rational = point.at.iter().all(|c| matches!(simplify(c).expr, Expr::Num(Number::Exact(_))));
                for rate in system.rates() {
                    let there = simplify(&mathcore::substitute_all(rate, &values).unwrap()).expr;
                    let float = compile(&there, &[]).unwrap().eval(&[]);
                    if rational {
                        prop_assert_eq!(&there, &Expr::int(0), "{}: {} at {:?}", text, rate, point.at);
                    } else {
                        prop_assert!(float.abs() < 1e-9, "{}: {} at {:?} is {} (≈ {})", text, rate, point.at, there, float);
                    }
                }
            }
        }
    }
}

proptest_divided! { 4;
    /// The numeric search's equilibria are in the range, and F is near 0 there: within the
    /// search's own test (1e-7 of 1 + |F| at its seed, `find_critical.rs`), which a bound on
    /// |F| over the square stands for (|c| times the largest monomial, plus sin's 1/7).
    #[test]
    fn found_equilibria_are_in_the_range_where_the_field_is_zero(
        c in prop::collection::vec(-3i64..4, 12), lo in -6.0f64..0.0, width in 1.0f64..12.0,
    ) {
        let (p, q) = (quadratic_rate(&c[..6]), quadratic_rate(&c[6..]));
        let text = format!("x' = {p} + sin(x)/7, y' = {q}");
        let system = mathcore::parse_ode_with(&text, &Definitions::default()).unwrap();
        let Ok(equilibria) = mathcore::Equilibria::new(&system) else { return Ok(()) };
        let range = (lo, lo + width);
        let found = equilibria.find(&[range, range]).unwrap();
        let (fp, fq) = (compile(&system.rates()[0], &["x", "y"]).unwrap(), compile(&system.rates()[1], &["x", "y"]).unwrap());
        let largest = range.0.abs().max(range.1.abs()).max(1.0).powi(2);
        let bound = |c: &[i64]| 1.0 + c.iter().map(|c| c.unsigned_abs() as f64).sum::<f64>() * largest + 1.0 / 7.0;
        for point in &found.points {
            let [x, y] = point.at[..] else { unreachable!() };
            prop_assert!(x >= range.0 && x <= range.1 && y >= range.0 && y <= range.1, "{}: {:?}", text, point.at);
            let tolerance = 1.01e-7 * (bound(&c[..6]) + bound(&c[6..]));
            prop_assert!(fp.eval(&point.at).abs() <= tolerance, "{}: x' at {:?}", text, point.at);
            prop_assert!(fq.eval(&point.at).abs() <= tolerance, "{}: y' at {:?}", text, point.at);
        }
    }
}

proptest! {
    /// A field's value at a point is a vector (R3g's follow-up): `F(a, b)`'s parts are its
    /// components `F(a, b).x`, `F(a, b).y`, each the body with a and b put in.
    #[test]
    fn a_fields_call_is_the_vector_of_its_component_calls(
        a in -9i32..=9, b in -9i32..=9, c in -5i32..=5,
    ) {
        let lines = [format!("F(x, y) = ({c}*x + y^2, x*y - {c})")];
        let parsed: Vec<_> = lines.iter().map(|l| mathcore::parse_definition(l).unwrap()).collect();
        let defs = mathcore::Definitions::new(&parsed).unwrap();
        let value = mathcore::parse_shaped(&format!("F({a}, {b})"), &defs).unwrap().expect("a vector");
        prop_assert_eq!(value.tag(), mathcore::Tag::Vector);
        let number = |e: &mathcore::Expr| mathcore::compile(e, &[]).unwrap().eval(&[]);
        for (part, axis) in value.parts().iter().zip(["x", "y"]) {
            let component = mathcore::parse_with(&format!("F({a}, {b}).{axis}"), &defs).unwrap();
            prop_assert_eq!(number(part), number(&component));
        }
        let (a, b, c) = (f64::from(a), f64::from(b), f64::from(c));
        prop_assert_eq!(number(&value.parts()[0]), c * a + b * b);
        prop_assert_eq!(number(&value.parts()[1]), a * b - c);
    }
}

proptest! {
    /// A function of a matrix giving a square matrix (`g(A) = transpose(A)*A + t*A`) takes
    /// its size from the call: `g(M, t)` is the matrix its body writes with M in for A, for
    /// any square M of size 1 to 4.
    #[test]
    fn a_matrix_functions_call_is_its_body_with_the_matrix_put_in(
        n in 1usize..=4, entries in proptest::collection::vec(-9i32..=9, 16), t in -5i32..=5,
    ) {
        let rows: Vec<String> = (0..n)
            .map(|r| format!("[{}]", (0..n).map(|c| entries[r * 4 + c].to_string()).collect::<Vec<_>>().join(", ")))
            .collect();
        let m = format!("[{}]", rows.join(", "));
        let parsed = [mathcore::parse_definition("g(A, t) = transpose(A)*A + t*A").unwrap()];
        let defs = mathcore::Definitions::new(&parsed).unwrap();
        prop_assert_eq!(defs.type_of("g").unwrap().to_string(), "ℝ^(n×n) × ℝ → ℝ^(n×n)");
        let called = mathcore::parse_matrix(&format!("g({m}, {t})"), &defs).unwrap().unwrap();
        let none = mathcore::Definitions::default();
        let written = mathcore::parse_matrix(&format!("transpose({m})*{m} + {t}*{m}"), &none).unwrap().unwrap();
        let number = |e: &mathcore::Expr| mathcore::compile(e, &[]).unwrap().eval(&[]);
        prop_assert_eq!(called.row_count(), n);
        for (a, b) in called.rows().iter().flatten().zip(written.rows().iter().flatten()) {
            prop_assert_eq!(number(a), number(b));
        }
    }
}

// ---- a polynomial times trig powers, and sec·csc (I2, i2-trig-powers.md) ----

/// A whole number from −n to n but 0 (built, not filtered: rejects add up over 20 000
/// cases).
fn nonzero(n: i64) -> impl Strategy<Value = i64> {
    (-n..n).prop_map(|a| if a < 0 { a } else { a + 1 })
}

/// ∫ f is found, and its derivative is f at a few points (skipped near a pole; the noise of
/// terms that cancel is allowed for, as in `check_trig_power`).
fn found_and_differentiates_back(text: &str) -> Result<(), TestCaseError> {
    let integrand = parse(text).unwrap();
    let found = mathcore::antiderivative(&integrand, "x");
    prop_assert!(found.is_ok(), "∫ {}: not found", text);
    let back = diff(&found.unwrap().result, "x").unwrap();
    let (f, g) = (compile(&integrand, &["x"]).unwrap(), compile(&back, &["x"]).unwrap());
    for x in [0.13, 0.71, 1.29, -2.4, 3.8] {
        let (expected, got) = (f.eval(&[x]), g.eval(&[x]));
        if !(expected.is_finite() && expected.abs() < 1e6) {
            continue;
        }
        let noise = 1e-14 * magnitude(&back, x, 0.0);
        prop_assert!(
            (got - expected).abs() <= 1e-7 * (1.0 + expected.abs()) + noise,
            "∫ {}: derivative {} vs {} at {}",
            text,
            got,
            expected,
            x
        );
    }
    Ok(())
}

proptest_divided! { 8;
    /// Every polynomial (degree < 4) times sinᵐ(ax + c)·cosⁿ(bx) (m, n < 5, a and b
    /// fractions of either sign) is found: at most 13 waves, within `trig_sum`'s bound.
    #[test]
    fn polynomials_times_trig_powers_are_found(
        coefficients in proptest::collection::vec(-3i64..4, 1..5),
        m in 0i64..5, n in 0i64..5,
        a in nonzero(4), b in nonzero(4), over in 1i64..4, c in -2i64..3,
    ) {
        let terms: Vec<String> = coefficients.iter().enumerate().map(|(k, c)| format!("({c})*x^{k}")).collect();
        let p = terms.join(" + ");
        let text = format!("({p}) * sin(({a})*x/{over} + ({c}))^{m} * cos(({b})*x)^{n}");
        found_and_differentiates_back(&text)?;
    }
}

proptest_divided! { 4;
    /// Every cscᵐsecⁿ (m, n from 1 to 8) of a linear argument is found.
    #[test]
    fn sec_csc_powers_are_found(m in 1i64..9, n in 1i64..9, a in 1i64..4, b in -2i64..3) {
        found_and_differentiates_back(&format!("csc({a}x + ({b}))^{m} * sec({a}x + ({b}))^{n}"))?;
    }
}

// ---- trig identities (C5; docs/design/cas/c5-trig-identities.md) ----

/// Polynomials in x and the sines and cosines of x and 2y, with whole coefficients, as
/// text: sums, products and squares, three deep.
fn trig_polynomial() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        Just("sin(x)".to_owned()),
        Just("cos(x)".to_owned()),
        Just("sin(2*y)".to_owned()),
        Just("cos(2*y)".to_owned()),
        Just("x".to_owned()),
        (1i32..=3).prop_map(|n| n.to_string()),
    ];
    leaf.prop_recursive(3, 16, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} + {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} - {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("{a}*{b}")),
            inner.prop_map(|a| format!("({a})^2")),
        ]
    })
}

proptest! {
    /// p + q·(sin²x + cos²x − 1) simplified has p + q·0's value, simplifying it again changes
    /// nothing, and q·(sin²x + cos²x − 1) alone is 0.
    #[test]
    fn trig_identities_keep_the_value(
        p in trig_polynomial(), q in trig_polynomial(), x in -3.0f64..3.0, y in -3.0f64..3.0,
    ) {
        let zero = format!("({q})*(sin(x)^2 + cos(x)^2 - 1)");
        prop_assert_eq!(simplify(&parse(&zero).unwrap()).to_string(), "0", "{}", zero);
        let text = format!("{p} + {zero}");
        let before = compile(&parse(&text).unwrap(), &["x", "y"]).unwrap().eval(&[x, y]);
        let once = simplify(&parse(&text).unwrap()).expr;
        let after = compile(&once, &["x", "y"]).unwrap().eval(&[x, y]);
        let scale = compile(&parse(&p).unwrap(), &["x", "y"]).unwrap().eval(&[x, y]).abs();
        prop_assert!((before - after).abs() <= 1e-6 * (1.0 + scale), "{} → {}: {} vs {}", text, once, before, after);
        prop_assert_eq!(&simplify(&once).expr, &once, "{}", text);
    }
}

proptest! {
    /// A sum of fractions times logs of positive fractions, combined or left apart, keeps
    /// its value, and simplifying it again changes nothing.
    #[test]
    fn combined_logs_keep_the_value(
        terms in prop::collection::vec((-6i32..=6, 1i32..=6, 1i32..=40, 1i32..=40), 1..6),
    ) {
        let text = terms
            .iter()
            .map(|(a, b, p, q)| format!("({a}/{b})*ln({p}/{q})"))
            .collect::<Vec<_>>()
            .join(" + ");
        let expected: f64 = terms
            .iter()
            .map(|&(a, b, p, q)| f64::from(a) / f64::from(b) * (f64::from(p) / f64::from(q)).ln())
            .sum();
        let once = simplify(&parse(&text).unwrap()).expr;
        let found = compile(&once, &[]).unwrap().eval(&[]);
        prop_assert!((found - expected).abs() <= 1e-9 * (1.0 + expected.abs()), "{} → {}: {} vs {}", text, once, found, expected);
        prop_assert_eq!(&simplify(&once).expr, &once, "{}", text);
    }
}

/// Sums and products of x and square roots, squared.
fn root_polynomial() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        Just("sqrt(x)".to_owned()),
        Just("sqrt(x + y)".to_owned()),
        Just("sqrt(sqrt(x) + 1)".to_owned()),
        Just("y^(1/2)".to_owned()),
        Just("x".to_owned()),
        (1i32..=3).prop_map(|n| n.to_string()),
    ];
    leaf.prop_recursive(3, 16, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} + {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("{a}*{b}")),
            inner.clone().prop_map(|a| format!("({a})^2")),
            inner.prop_map(|a| format!("sqrt({a})^2")),
        ]
    })
}

proptest! {
    /// Squares of roots written without the root (C5): the same value wherever the input has
    /// one, the conditions hold there, and simplifying again changes nothing.
    #[test]
    fn squared_roots_keep_the_value(p in root_polynomial(), x in 0.0f64..3.0, y in 0.0f64..3.0) {
        let text = format!("sqrt({p})^2 - {p}/2");
        let before = compile(&parse(&text).unwrap(), &["x", "y"]).unwrap().eval(&[x, y]);
        let once = simplify(&parse(&text).unwrap());
        let after = compile(&once.to_expr(), &["x", "y"]).unwrap().eval(&[x, y]);
        prop_assert!((before - after).abs() <= 1e-9 * (1.0 + before.abs()), "{} → {}: {} vs {}", text, once, before, after);
        prop_assert_eq!(&simplify(&once.expr).expr, &once.expr, "{}", text);
    }
}

proptest_divided! { 4;
    /// (ax + b) times an even power of tan or sec of a linear argument, by parts: the
    /// answer's derivative is the integrand.
    #[test]
    fn polynomial_trig_parts_differentiate_back(
        a in 1i32..=4, b in -3i32..=3, k in 1i32..=3, c in -2i32..=2,
        f in prop::sample::select(vec!["sec(U)^2", "tan(U)^2", "csc(U)^2", "cot(U)^2", "sec(U)^4", "tan(U)^4"]),
        x in 0.1f64..0.5,
    ) {
        let text = format!("({a}*x + {b})*{}", f.replace('U', &format!("({k}*x + {c}/7)")));
        let integrand = parse(&text).unwrap();
        let found = mathcore::antiderivative(&integrand, "x").unwrap().result;
        let slope = compile(&diff(&found, "x").unwrap(), &["x"]).unwrap().eval(&[x]);
        let value = compile(&integrand, &["x"]).unwrap().eval(&[x]);
        prop_assume!(value.is_finite() && value.abs() < 1e3);
        prop_assert!((slope - value).abs() <= 1e-6 * (1.0 + value.abs()), "{} → {}: {} vs {}", text, found, slope, value);
    }
}

/// Sums, products and quotients of sines, cosines and tangents at angles that are each
/// other's doubles and negatives.
fn angle_expression() -> impl Strategy<Value = String> {
    let call = (
        prop::sample::select(vec!["sin", "cos", "tan"]),
        prop::sample::select(vec!["x", "-x", "2*x", "-2*x", "4*x", "1 - x", "x - 1", "2 - 2*x", "-x/2"]),
    )
        .prop_map(|(f, u)| format!("{f}({u})"));
    let leaf = prop_oneof![5 => call, 1 => (1i32..=3).prop_map(|n| n.to_string())];
    leaf.prop_recursive(3, 12, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} + {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} - {b})")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("{a}*{b}")),
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("{a}/{b}")),
            inner.prop_map(|a| format!("({a})^2")),
        ]
    })
}

proptest! {
    /// Parity and double angles (C5) keep the value, and simplifying again changes nothing.
    #[test]
    fn parity_and_double_angles_keep_the_value(text in angle_expression(), x in 0.1f64..0.7) {
        let parsed = parse(&text).unwrap();
        let before = compile(&parsed, &["x"]).unwrap().eval(&[x]);
        let once = simplify(&parsed).expr;
        let after = compile(&once, &["x"]).unwrap().eval(&[x]);
        if before.is_finite() && before.abs() < 1e6 {
            prop_assert!((before - after).abs() <= 1e-6 * (1.0 + before.abs()), "{} → {}: {} vs {}", text, once, before, after);
        }
        prop_assert_eq!(&simplify(&once).expr, &once, "{}", text);
    }
}

// ---- binding (O9f C) --------------------------------------------------------------

/// Small polynomials in `names` and whole numbers.
fn polynomial_in(names: &'static [&'static str]) -> impl Strategy<Value = Expr> + Clone {
    let leaf = prop_oneof![
        1 => (-2i64..3).prop_map(Expr::int),
        3 => prop::sample::select(names.to_vec()).prop_map(Expr::var),
    ];
    leaf.prop_recursive(3, 8, 2, |inner| {
        (prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul]), inner.clone(), inner)
            .prop_map(|(op, a, b)| Expr::bin(op, a, b))
    })
}

/// What a binder of t binds: a polynomial in x, y, t and u, sometimes plus a sum over u
/// inside it (u being the first name a renaming picks).
fn bound_body() -> impl Strategy<Value = Expr> {
    let plain = polynomial_in(&["x", "y", "t", "u"]);
    let inner = polynomial_in(&["x", "t", "u"]).prop_map(|f| Expr::Sum {
        kind: mathcore::SumKind::Sum,
        f: Box::new(f),
        var: Var::literal("u"),
        lo: Box::new(Expr::int(0)),
        hi: Box::new(Expr::int(2)),
    });
    (plain, prop::option::of(inner)).prop_map(|(a, b)| match b {
        Some(b) => Expr::bin(BinOp::Add, a, b),
        None => a,
    })
}

/// What's put in for x and, sometimes, for u: polynomials that use the bound variable's
/// name t, and the name it's likely renamed to.
fn put_in() -> impl Strategy<Value = (Expr, Option<Expr>)> {
    let value = || polynomial_in(&["t", "u", "y"]);
    (value(), prop::option::of(value()))
}

/// Substituting into `binder` (which binds t; free x, y, u) means evaluating it where x
/// and u have the values put in: nothing put in is captured by a binder.
fn check_no_capture(
    binder: &Expr,
    x: &Expr,
    u: Option<&Expr>,
    at: [f64; 3],
) -> std::result::Result<(), TestCaseError> {
    let names = ["t", "u", "y"];
    let put = match u {
        Some(u) => mathcore::substitute_all(
            binder,
            &[("x".to_string(), x.clone()), ("u".to_string(), u.clone())].into(),
        ),
        None => mathcore::substitute(binder, "x", x),
    }
    .unwrap();
    let value = |e: &Expr| compile(e, &names).unwrap().eval(&at);
    let (x_at, u_at) = (value(x), u.map_or(at[1], value));
    let expected = compile(binder, &["x", "u", "y"]).unwrap().eval(&[x_at, u_at, at[2]]);
    let found = value(&put);
    prop_assert!(
        (found - expected).abs() <= 1e-6 * (1.0 + expected.abs()),
        "{binder} with x = {x}, u = {u:?} gave {put}: {found}, not {expected}"
    );
    Ok(())
}

fn point() -> impl Strategy<Value = [f64; 3]> {
    [-1.2f64..1.2, -1.2f64..1.2, -1.2f64..1.2]
}

proptest! {
    /// Substitution into an integral never captures.
    #[test]
    fn substituting_into_an_integral_never_captures(
        f in bound_body(), hi in polynomial_in(&["x", "u", "y"]), (x, u) in put_in(), at in point()
    ) {
        let binder = Expr::Integrate {
            f: Box::new(f),
            var: Var::literal("t"),
            lo: Box::new(Expr::int(0)),
            hi: Box::new(hi.clone()),
        };
        // the bound goes into quadrature: keep the range where it's accurate
        let value = |e: &Expr| compile(e, &["t", "u", "y"]).unwrap().eval(&at);
        let (x_at, u_at) = (value(&x), u.as_ref().map_or(at[1], value));
        let limit = compile(&hi, &["x", "u", "y"]).unwrap().eval(&[x_at, u_at, at[2]]);
        prop_assume!(limit.abs() < 10.0);
        check_no_capture(&binder, &x, u.as_ref(), at)?;
    }

    /// Substitution into a sum never captures.
    #[test]
    fn substituting_into_a_sum_never_captures(f in bound_body(), (x, u) in put_in(), at in point()) {
        let binder = Expr::Sum {
            kind: mathcore::SumKind::Sum,
            f: Box::new(f),
            var: Var::literal("t"),
            lo: Box::new(Expr::int(0)),
            hi: Box::new(Expr::int(3)),
        };
        check_no_capture(&binder, &x, u.as_ref(), at)?;
    }

    /// Substitution into a root sum never captures. (No sum inside: a root sum's body
    /// can't be evaluated with one.)
    #[test]
    fn substituting_into_a_root_sum_never_captures(
        body in polynomial_in(&["x", "y", "t", "u"]), (x, u) in put_in(), at in point()) {
        let t = Expr::var("t");
        let binder = Expr::RootSum {
            poly: Box::new(Expr::bin(BinOp::Sub, Expr::bin(BinOp::Pow, t, Expr::int(2)), Expr::int(2))),
            var: Var::literal("t"),
            body: Box::new(body),
        };
        check_no_capture(&binder, &x, u.as_ref(), at)?;
    }
}

// ---- O9a: one answer type ----

proptest! {
    /// O9a stage 3: a solve answer's pieces, joined, are its printed answer (the words live
    /// in one home, `cas/words.rs`; the app sets the same pieces as math), and a found answer
    /// lists something or says it is only some.
    #[test]
    fn solve_pieces_are_the_printed_answer(
        picks in prop::array::uniform3(0usize..COEFFICIENTS.len()),
        system in any::<bool>(),
    ) {
        let [p2, p1, p0] = picks.map(|k| COEFFICIENTS[k]);
        let text = if system {
            format!("solve(({p2})*x + ({p1})*y = 1, x - y = {p0}, x, y)")
        } else {
            format!("solve(({p2})*x^2 + ({p1})*x + ({p0}) = 0, x)")
        };
        let Ok(answer) = mathcore::solve_with(&text, &Definitions::default()) else { return Ok(()) };
        let joined: String = mathcore::solved_pieces(&answer).iter().map(ToString::to_string).collect();
        prop_assert_eq!(&joined, &answer.to_string(), "{}", text);
        if let mathcore::Verdict::Found(found) = &answer
            && let mathcore::Solved::Equation(s) = &found.value
            && found.coverage == mathcore::Coverage::All
        {
            let listed = !(s.roots.is_empty() && s.families.is_empty() && s.non_real.is_empty())
                || !s.intervals.is_empty()
                || s.everything.is_some()
                || !s.cases.is_empty();
            prop_assert!(listed, "{}: found nothing, yet all of them", text);
        }
    }
}

// Equilibria in space (equilibria.md, "as built": three variables).

/// The kind a linear system's origin has, from whole numbers alone (det ≠ 0): T, M and D of
/// λ³ − T λ² + M λ − D, by Routh–Hurwitz, and the cubic's discriminant for a complex pair.
fn kind_of_linear(t: i64, m: i64, d: i64) -> mathcore::EquilibriumKind {
    use mathcore::EquilibriumKind::{FocusNode, ImaginaryPair, Node, SaddleFocus, SpaceSaddle};
    use mathcore::Stability::{Stable, Unstable};
    use mathcore::UnstableDimension::{One, Two};
    if m > 0 && t * m == d {
        return ImaginaryPair;
    }
    let positive = match d < 0 {
        true if t < 0 && t * m - d < 0 => 0,
        true => 2,
        false if t > 0 && t * m - d > 0 => 3,
        false => 1,
    };
    let (a, b, c) = (-t, m, -d);
    let pair = a * a * b * b - 4 * b * b * b - 4 * a * a * a * c - 27 * c * c + 18 * a * b * c < 0;
    match (positive, pair) {
        (0, false) => Node(Stable),
        (0, true) => FocusNode(Stable),
        (3, false) => Node(Unstable),
        (3, true) => FocusNode(Unstable),
        (1, false) => SpaceSaddle(One),
        (1, true) => SaddleFocus(One),
        (_, false) => SpaceSaddle(Two),
        (_, true) => SaddleFocus(Two),
    }
}

proptest_divided! { 4;
    /// A linear system in space, x′ = A·x with det A ≠ 0: the search finds the origin, its
    /// kind is the one the whole numbers give, the eigenvalues add up to the trace and
    /// multiply to the determinant, and each direction has J·v = λ·v.
    #[test]
    fn linear_equilibria_in_space_have_the_kind_and_eigenpairs_of_their_matrix(
        a in prop::collection::vec(-3i64..4, 9),
    ) {
        let m = |i: usize, j: usize| a[3 * i + j];
        let minor = |i: usize, j: usize| m(i, i) * m(j, j) - m(i, j) * m(j, i);
        let t = m(0, 0) + m(1, 1) + m(2, 2);
        let principal = minor(0, 1) + minor(0, 2) + minor(1, 2);
        let d = m(0, 0) * (m(1, 1) * m(2, 2) - m(1, 2) * m(2, 1))
            - m(0, 1) * (m(1, 0) * m(2, 2) - m(1, 2) * m(2, 0))
            + m(0, 2) * (m(1, 0) * m(2, 1) - m(1, 1) * m(2, 0));
        if d == 0 {
            return Ok(()); // no isolated equilibrium
        }
        let rate = |i: usize| format!("({})*x + ({})*y + ({})*z", m(i, 0), m(i, 1), m(i, 2));
        let text = format!("x' = {}, y' = {}, z' = {}", rate(0), rate(1), rate(2));
        let system = mathcore::parse_ode_with(&text, &Definitions::default()).unwrap();
        let equilibria = mathcore::Equilibria::new(&system).unwrap();
        let found = equilibria.find(&[(-2.0, 3.0); 3]).unwrap();
        prop_assert_eq!(found.points.len(), 1, "{}", text);
        let at = &found.points[0].at;
        prop_assert!(at.iter().all(|c| c.abs() < 1e-9), "{}: {:?}", text, at);
        prop_assert_eq!(found.points[0].kind, kind_of_linear(t, principal, d), "{}", text);

        // the exact answer is the origin too, with the same kind from its signs
        let exact = equilibria.exact().unwrap().into_found().expect("a linear system");
        prop_assert_eq!(exact.points.len(), 1, "{}", text);
        prop_assert!(exact.points[0].at.iter().all(|c| *c == Expr::int(0)), "{}", text);
        prop_assert_eq!(exact.points[0].outcomes[0].kind, found.points[0].kind, "{}", text);

        let values = equilibria.eigenvalues_at(at);
        let sum: f64 = values.iter().map(|v| v.0).sum();
        prop_assert!((sum - t as f64).abs() < 1e-6, "{}: {:?}", text, values);
        let product = values.iter().fold((1.0f64, 0.0f64), |(re, im), &(a, b)| {
            (re * a - im * b, re * b + im * a)
        });
        prop_assert!((product.0 - d as f64).abs() < 1e-6 && product.1.abs() < 1e-6, "{}: {:?}", text, values);

        let j = equilibria.jacobian_at(at);
        let directions = equilibria.directions(at);
        prop_assert!(!directions.is_empty(), "{}: a cubic has a real root", text);
        for direction in directions {
            let v = &direction.vector;
            prop_assert!((v.iter().map(|x| x * x).sum::<f64>() - 1.0).abs() < 1e-9);
            for (row, x) in j.iter().zip(v) {
                let jv: f64 = row.iter().zip(v).map(|(a, b)| a * b).sum();
                prop_assert!((jv - direction.value * x).abs() < 1e-6, "{}: {:?}", text, direction);
            }
        }
    }
}

proptest_divided! { 32;
    // a 32nd of the cases (round 25): each is two searches from 9³ seeds

    /// The numeric search's equilibria in space are in the box, and F is near 0 there, within
    /// the search's own test (as in the plane).
    #[test]
    fn found_equilibria_in_space_are_in_the_box_where_the_field_is_zero(
        c in prop::collection::vec(-3i64..4, 12),
    ) {
        let text = format!(
            "x' = ({})*x^2 + ({})*y + ({})*z + ({}), y' = ({})*x + ({})*y*z + ({}) + sin(z)/7, \
             z' = ({})*z + ({})*x*y + ({})*y^2 + ({})*x + ({})",
            c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8], c[9], c[10], c[11]
        );
        let system = mathcore::parse_ode_with(&text, &Definitions::default()).unwrap();
        let equilibria = mathcore::Equilibria::new(&system).unwrap();
        let ranges = [(-4.0, 4.0); 3];
        let found = equilibria.find(&ranges).unwrap();
        prop_assert_eq!(&equilibria.find(&ranges).unwrap(), &found);
        // each rate is at most four terms of |c| ≤ 3 times a monomial ≤ 16, plus sin's 1/7
        let tolerance = 1.01e-7 * (1.0 + 4.0 * 3.0 * 16.0 + 1.0);
        for point in &found.points {
            prop_assert!(point.at.iter().all(|v| (-4.0..=4.0).contains(v)), "{}: {:?}", text, point.at);
            for rate in system.rates() {
                let value = compile(rate, &["x", "y", "z"]).unwrap().eval(&point.at);
                prop_assert!(value.abs() <= tolerance, "{}: {} at {:?}", text, value, point.at);
            }
        }
    }
}

// Three unknowns (docs/design/critical-points.md, "Three variables"): wherever ∇f = 0 is
// solved exactly, each point makes the three partials 0.
proptest_divided! { 16;
    #[test]
    fn exact_stationary_points_in_space_make_the_gradient_zero(
        c in prop::array::uniform6(-3i32..4),
        cross in prop::array::uniform3(-1i32..2),
        cubic in -2i32..3,
    ) {
        let text = format!(
            "({})*x^2 + ({})*y^2 + ({})*z^2 + ({})*x + ({})*y + ({})*z + ({})*x*y + ({})*x*z + ({})*y*z + ({cubic})*x*y*z",
            c[0], c[1], c[2], c[3], c[4], c[5], cross[0], cross[1], cross[2],
        );
        let f = parse(&text).unwrap();
        let names = ["x", "y", "z"];
        let partials: Vec<mathcore::Expr> = names.iter().map(|v| diff(&f, v).unwrap()).collect();
        if let Ok(found) = mathcore::solve_stationary3(&partials, names) {
            prop_assert_eq!(&mathcore::solve_stationary3(&partials, names).unwrap(), &found);
            for p in &found.points {
                let at: Vec<f64> = p.iter().map(|c| compile(c, &[]).unwrap().eval(&[])).collect();
                let scale = 1.0 + at.iter().map(|v| v.abs().powi(2)).sum::<f64>();
                for g in &partials {
                    let value = compile(g, &names).unwrap().eval(&at);
                    prop_assert!(value.abs() < 1e-9 * scale, "{}: {} = {} at {:?}", text, g, value, at);
                }
            }
        }
    }
}

// The second derivative test in three variables: a quadratic with a planted critical point
// and Hessian R·diag(a, b, c)·Rᵀ for a rotation R has the eigenvalues a, b, c.
proptest_divided! { 4;
    #[test]
    fn a_planted_critical_point_in_space_is_classified_by_its_eigenvalues(
        eigenvalues in prop::array::uniform3(-3i32..4),
        at in prop::array::uniform3(-3i32..4),
    ) {
        let [a, b, c] = eigenvalues;
        let [p, q, r] = at;
        // u, v, w are the offsets turned by the orthogonal directions (1, 2, 2), (2, 1, -2),
        // (2, -2, 1), each of length 3
        let u = format!("((x - ({p})) + 2*(y - ({q})) + 2*(z - ({r})))");
        let v = format!("(2*(x - ({p})) + (y - ({q})) - 2*(z - ({r})))");
        let w = format!("(2*(x - ({p})) - 2*(y - ({q})) + (z - ({r})))");
        let text = format!("({a})*{u}^2 + ({b})*{v}^2 + ({c})*{w}^2");
        let search = mathcore::CriticalVolume::new(&parse(&text).unwrap(), ["x", "y", "z"]).unwrap();
        let answer = search.exact().unwrap();
        if eigenvalues.contains(&0) {
            // a line, a plane or all of space: never one point's verdict
            prop_assert!(answer.found().is_none(), "{}: {:?}", text, answer);
            return Ok(());
        }
        let found = answer.into_found().unwrap();
        prop_assert_eq!(found.points.len(), 1);
        let expected = if eigenvalues.iter().all(|&e| e > 0) {
            mathcore::Extremum::Min
        } else if eigenvalues.iter().all(|&e| e < 0) {
            mathcore::Extremum::Max
        } else {
            mathcore::Extremum::Saddle
        };
        prop_assert_eq!(&found.points[0].at, &[Expr::int(p.into()), Expr::int(q.into()), Expr::int(r.into())]);
        prop_assert_eq!(found.points[0].outcomes[0].verdict.found(), Some(&expected));
        let numeric = search.find([(-5.0, 5.0); 3]).unwrap();
        prop_assert_eq!(numeric.points.len(), 1, "{}: {:?}", text, numeric);
        prop_assert_eq!(numeric.points[0].verdict.found(), Some(&expected));
    }
}

// Lagrange in three variables (docs/design/constrained-extrema.md, "Three variables").
proptest_divided! { 16;
    /// A linear function on an ellipsoid has one minimum and one maximum: exactly, on the
    /// surface, with ∇f = λ∇g; and the numeric search finds the same two.
    #[test]
    fn a_linear_function_on_an_ellipsoid_has_a_min_and_a_max(
        c in prop::array::uniform3(prop_oneof![-3i32..0, 1i32..4]),
        q in prop::array::uniform3(1i32..4),
    ) {
        let f = format!("({})*x + ({})*y + ({})*z", c[0], c[1], c[2]);
        let g = format!("{}x^2 + {}y^2 + {}z^2 = 1", q[0], q[1], q[2]);
        let search = mathcore::ConstrainedVolume::read(&f, &g, &mathcore::Definitions::default()).unwrap().unwrap();
        let found = search.exact().unwrap().into_found().unwrap();
        prop_assert_eq!(found.points.len(), 2, "{} on {}: {:?}", f, g, found);
        let mut verdicts = Vec::new();
        for p in &found.points {
            let at: Vec<f64> = p.at.iter().map(|c| compile(c, &[]).unwrap().eval(&[])).collect();
            let on: f64 = (0..3).map(|i| f64::from(q[i]) * at[i] * at[i]).sum();
            prop_assert!((on - 1.0).abs() < 1e-9, "{} on {}: {:?}", f, g, at);
            let mathcore::ConstrainedKind::Regular { lambda, verdict } = &p.outcomes[0].kind else {
                return Err(TestCaseError::fail("singular on an ellipsoid"));
            };
            let l = compile(lambda, &[]).unwrap().eval(&[]);
            for i in 0..3 {
                prop_assert!((f64::from(c[i]) - l * 2.0 * f64::from(q[i]) * at[i]).abs() < 1e-8);
            }
            verdicts.push((verdict.found().copied(), at));
        }
        let value = |at: &[f64]| (0..3).map(|i| f64::from(c[i]) * at[i]).sum::<f64>();
        verdicts.sort_by(|a, b| value(&a.1).total_cmp(&value(&b.1)));
        prop_assert_eq!(verdicts[0].0, Some(mathcore::CurveExtremum::Min));
        prop_assert_eq!(verdicts[1].0, Some(mathcore::CurveExtremum::Max));
        let numeric = search.find([(-3.0, 3.0); 3]).unwrap();
        prop_assert_eq!(numeric.points.len(), 2, "{} on {}: {:?}", f, g, numeric);
        for p in &numeric.points {
            let same = verdicts.iter().find(|v| (0..3).all(|i| (v.1[i] - p.at[i]).abs() < 1e-6));
            prop_assert!(same.is_some_and(|v| v.0 == p.verdict.found().copied()), "{:?}", numeric);
        }
    }
}

// ---- sums of rational terms (cas/rational.rs) ----

/// The denominators a random rational term is over: a few, so that terms share them.
const DENOMINATORS: [&str; 5] = ["x - 1", "x + 1", "x + y", "x^2 - 1", "x*y - 2"];

/// (a·x + b·y + c)/d, d one of `DENOMINATORS` to a power.
fn rational_term() -> impl Strategy<Value = Expr> {
    (-3i64..4, -3i64..4, -3i64..4, 0..DENOMINATORS.len(), 1u32..3).prop_map(|(a, b, c, d, k)| {
        parse(&format!("({a}*x + {b}*y + {c})/({})^{k}", DENOMINATORS[d])).unwrap()
    })
}

// ---- the other Pythagorean pairs, and roots of powers ----

/// Sums and products of x and the functions of one pair, at angles that are each other's
/// negatives.
fn pair_expression() -> impl Strategy<Value = String> {
    let pair = prop::sample::select(vec![("tan", "sec"), ("cot", "csc"), ("sinh", "cosh")]);
    pair.prop_flat_map(|(s, c)| {
        let call = (prop::sample::select(vec![s, c]), prop::sample::select(vec!["x", "-x", "2*x"]))
            .prop_map(|(f, u)| format!("{f}({u})"));
        let leaf = prop_oneof![
            4 => call.clone(),
            3 => call.prop_map(|f| format!("{f}^2")),
            1 => (1i32..=3).prop_map(|n| n.to_string()),
        ];
        leaf.prop_recursive(3, 12, 2, |inner| {
            prop_oneof![
                (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} + {b})")),
                (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} - {b})")),
                (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("{a}*{b}")),
                inner.prop_map(|a| format!("({a})^2")),
            ]
        })
    })
}

proptest! {
    /// A sum of rational terms, one of them planted to cancel (p·d/d written in two parts),
    /// simplifies to the same value wherever the sum is defined.
    #[test]
    fn a_rational_sum_keeps_its_value(
        terms in prop::collection::vec(rational_term(), 1..4),
        d in 0..DENOMINATORS.len(),
        c in -3i64..4,
        x in -3.0f64..3.0,
        y in -3.0f64..3.0,
    ) {
        let d = DENOMINATORS[d];
        let planted = parse(&format!("(({d})*x - {c})/({d}) + {c}/({d})")).unwrap();
        let e = terms.into_iter().fold(planted, |sum, t| Expr::bin(BinOp::Add, sum, t));
        // away from every pole, where the floats are good for a few digits
        let poles = [x - 1.0, x + 1.0, x + y, x * y - 2.0];
        if poles.iter().any(|p| p.abs() < 0.1) {
            return Ok(());
        }
        let after = simplify(&e).expr;
        let (before, value) = (value_at(&e, x, y), value_at(&after, x, y));
        let size = magnitude(&e, x, y).max(magnitude(&after, x, y));
        prop_assert!((before - value).abs() <= 1e-9 * (1.0 + before.abs()) + 1e-11 * size,
            "{} → {}: {} vs {}", e, after, before, value);
    }

    /// 1 + tan² = sec², 1 + cot² = csc², cosh² − sinh² = 1 and the parity of sec, csc, cot
    /// keep the value, the conditions hold there, and simplifying again changes nothing.
    #[test]
    fn pythagorean_pairs_keep_the_value(text in pair_expression(), x in 0.1f64..0.7) {
        let parsed = parse(&text).unwrap();
        let before = compile(&parsed, &["x"]).unwrap().eval(&[x]);
        let once = simplify(&parsed);
        let after = compile(&once.to_expr(), &["x"]).unwrap().eval(&[x]);
        if before.is_finite() && before.abs() < 1e4 {
            prop_assert!((before - after).abs() <= 1e-6 * (1.0 + before.abs()), "{} → {}: {} vs {}", text, once, before, after);
        }
        prop_assert_eq!(&simplify(&once.expr).expr, &once.expr, "{}", text);
    }
}

/// Sums and products of square and cube roots of powers, and of the roots' own powers.
fn root_of_power() -> impl Strategy<Value = String> {
    let leaf = (
        prop::sample::select(vec!["sqrt", "cbrt"]),
        prop::sample::select(vec!["x", "x + 1", "2*x - 1", "x*y"]),
        1i32..=7,
        prop::sample::select(vec![1i32, 2, 3, 4, 6, -1, -3]),
    )
        .prop_map(|(f, u, m, k)| format!("{f}(({u})^{m})^({k})"));
    let leaf = prop_oneof![5 => leaf, 1 => Just("x".to_owned()), 1 => Just("sqrt(x)".to_owned())];
    leaf.prop_recursive(2, 6, 2, |inner| {
        prop_oneof![
            (inner.clone(), inner.clone()).prop_map(|(a, b)| format!("({a} + {b})")),
            (inner.clone(), inner).prop_map(|(a, b)| format!("{a}*{b}")),
        ]
    })
}

proptest! {
    /// √(u³) = u√u and (∛u)³ = u: the same value wherever the input has one (negative x
    /// too, for cube roots), no value gained where it had none, and simplifying again
    /// changes nothing.
    #[test]
    fn roots_of_powers_keep_the_value(text in root_of_power(), x in -2.0f64..2.0, y in -2.0f64..2.0) {
        let parsed = parse(&text).unwrap();
        let before = compile(&parsed, &["x", "y"]).unwrap().eval(&[x, y]);
        let once = simplify(&parsed);
        let after = compile(&once.to_expr(), &["x", "y"]).unwrap().eval(&[x, y]);
        if before.is_finite() && before.abs() < 1e6 {
            prop_assert!((before - after).abs() <= 1e-7 * (1.0 + before.abs()), "{} → {} at {}, {}: {} vs {}", text, once, x, y, before, after);
        } else if before.is_nan() {
            prop_assert!(!after.is_finite(), "{} → {} at {}, {}: {}", text, once, x, y, after);
        }
        prop_assert_eq!(&simplify(&once.expr).expr, &once.expr, "{}", text);
    }
}

proptest_divided! {
    16;

    /// f a function of the circle's own equation is constant on it: the extrema form a
    /// curve and none is listed. f = x on the same circle has its two points and no curve.
    #[test]
    fn a_function_constant_on_the_constraint_has_no_points_only_a_curve(
        a in -4i32..=4, b in -4i32..=4, r in 1i32..=4, k in -3i32..=3, c in -5i32..=5,
    ) {
        let defs = mathcore::Definitions::default();
        let circle = format!("(x - ({a}))^2 + (y - ({b}))^2");
        let g = format!("{circle} = {}", r * r);
        let found = |f: String| {
            let surface = mathcore::parse_equation(&format!("z = {f}")).unwrap();
            let search = mathcore::ConstrainedSurface::new(&surface, &g, &defs).unwrap();
            search.find((-10.0, 10.0), (-10.0, 10.0)).unwrap()
        };
        let flat = found(format!("{k}*({circle}) + x*({circle} - {}) + ({c})", r * r));
        prop_assert!(flat.points.is_empty(), "{:?}", flat.points);
        prop_assert_eq!(flat.curves.len(), 1, "{:?}", flat.curves);
        prop_assert!((flat.curves[0] - f64::from(k * r * r + c)).abs() < 1e-6, "{:?}", flat.curves);
        let apart = found("x + 0*y".to_string());
        prop_assert!(apart.curves.is_empty() && apart.points.len() == 2, "{:?}", apart);
    }
}

// ---- common factors in several variables, and nested fractions (cas/rational.rs) ----

const FACTORS: [&str; 6] = ["x - y", "x + y", "x*y - 2", "x^2 + y", "y - 1", "x + 2*y + 1"];

proptest! {
    /// (a·c)/(b·c) with both sides multiplied out simplifies to the same value wherever
    /// it's defined: c cancels, and nothing else changes.
    #[test]
    fn a_cancelled_fraction_in_two_variables_keeps_its_value(
        a in 0..FACTORS.len(),
        b in 0..FACTORS.len(),
        c in 0..FACTORS.len(),
        x in -3.0f64..3.0,
        y in -3.0f64..3.0,
    ) {
        let (a, b, c) = (FACTORS[a], FACTORS[b], FACTORS[c]);
        let side = |f: &str| mathcore::expand(&parse(&format!("({f})*({c})")).unwrap()).unwrap();
        let e = Expr::bin(BinOp::Div, side(a), side(b));
        if value_at(&parse(b).unwrap(), x, y).abs() < 0.1 || value_at(&parse(c).unwrap(), x, y).abs() < 0.1 {
            return Ok(());
        }
        let after = simplify(&e);
        let (before, value) = (value_at(&e, x, y), value_at(&after.to_expr(), x, y));
        prop_assert!((before - value).abs() <= 1e-9 * (1.0 + before.abs()), "{} → {}: {} vs {}", e, after, before, value);
        // c cancels, and where it is no longer below the bar a condition says so
        let expected = simplify(&parse(&format!("({a})/({b})")).unwrap()).expr;
        if a != b {
            prop_assert!(mathcore::size(&after.expr) <= mathcore::size(&e), "{} → {}", e, after);
            prop_assert!((value - value_at(&expected, x, y)).abs() <= 1e-9 * (1.0 + value.abs()), "{} → {}", e, after);
        }
        prop_assert!(!after.guards.is_empty() || (b == c && a != b), "{} → {}", e, after);
    }

    /// A fraction inside a fraction keeps its value wherever the written one has one, and
    /// is defined nowhere more.
    #[test]
    fn a_nested_fraction_keeps_its_value(
        a in 0..FACTORS.len(),
        b in 0..FACTORS.len(),
        c in -2i64..3,
        shape in 0usize..4,
        x in -3.0f64..3.0,
        y in -3.0f64..3.0,
    ) {
        let (a, b) = (FACTORS[a], FACTORS[b]);
        let text = match shape {
            0 => format!("1/({c} + ({a})/({b}))"),
            1 => format!("({c} + 1/({a}))/({c} - 1/({b}))"),
            2 => format!("1/(1/({a}) + 1/({b}))"),
            _ => format!("x/(y + 1/(1 + ({c})/({a})))"),
        };
        let e = parse(&text).unwrap();
        let before = value_at(&e, x, y);
        let small = [a, b].iter().any(|f| value_at(&parse(f).unwrap(), x, y).abs() < 0.1);
        if small || !before.is_finite() || before.abs() > 1e3 {
            return Ok(());
        }
        let after = simplify(&e);
        let value = value_at(&after.to_expr(), x, y);
        prop_assert!((before - value).abs() <= 1e-7 * (1.0 + before.abs()), "{} → {}: {} vs {}", text, after, before, value);
    }
}

// ---- powers of sinh and cosh (cas/trig_integrals.rs) ----

proptest_divided! { 4;
    /// Every sinhᵐcoshⁿ of a linear argument is found, and differentiates back to itself.
    #[test]
    fn sinh_cosh_powers_are_found(
        m in 0i64..9, n in 0i64..9, a in 1i64..3, b in -2i64..3, x in -0.8f64..0.8,
    ) {
        let f = parse(&format!("sinh({a}*x + {b})^{m}*cosh({a}*x + {b})^{n}")).unwrap();
        let found = mathcore::antiderivative(&f, "x").unwrap();
        let back = diff(&found.result, "x").unwrap();
        let expected = compile(&f, &["x"]).unwrap().eval(&[x]);
        let got = compile(&back, &["x"]).unwrap().eval(&[x]);
        // the terms of the answer are far larger than the integrand where it's small
        let size = (f64::from(a as i32) * x.abs() + f64::from(b.unsigned_abs() as u32)).cosh().powi((m + n) as i32);
        prop_assert!((got - expected).abs() <= 1e-8 * (1.0 + expected.abs()) + 1e-11 * size,
            "∫ {} = {}: {} vs {}", f, found.result, got, expected);
    }
}

// ---- polynomials times roots of a linear argument (cas/integrate/one_base.rs) ----

proptest! {
    /// ∫ P(x)·(ax + b)^(k/2) is found and differentiates back to itself.
    #[test]
    fn polynomials_times_half_powers_are_found(
        c in prop::collection::vec(-3i64..4, 1..5),
        a in prop::sample::select(vec![-3i64, -2, -1, 1, 2, 3]),
        b in -3i64..4,
        k in prop::sample::select(vec![-3i64, -1, 1, 3, 5]),
        written in 0usize..2,
        t in 0.2f64..2.0,
    ) {
        let terms: Vec<String> = c.iter().enumerate().map(|(n, c)| format!("({c})*x^{n}")).collect();
        let root = match written {
            0 => format!("({a}*x + ({b}))^({k}/2)"),
            _ => format!("sqrt(({a}*x + ({b}))^({k}))"),
        };
        let f = parse(&format!("({})*{root}", terms.join(" + "))).unwrap();
        // where ax + b = t > 0
        let x = (t - f64::from(b as i32)) / f64::from(a as i32);
        let found = mathcore::antiderivative(&f, "x").unwrap();
        let back = diff(&found.result, "x").unwrap();
        let expected = compile(&f, &["x"]).unwrap().eval(&[x]);
        let got = compile(&back, &["x"]).unwrap().eval(&[x]);
        prop_assert!((got - expected).abs() <= 1e-7 * (1.0 + expected.abs()),
            "∫ {} = {}: {} vs {} at {}", f, found.result, got, expected, x);
    }
}

proptest! {
    /// Roots in x that depend on the parameters (C4l): for `(u*x - v)*(x^2 + w)*(x - r)` with
    /// u, v, w, r expressions in a, b, c, multiplied out, every root the answer gives (at
    /// whole values of the parameters; NaN where a guard fails) makes the polynomial 0, and
    /// v/u is among them wherever u isn't 0 and the polynomial isn't 0 for every x: the
    /// factor is found by exact division, so no guard can fail there.
    #[test]
    fn factors_with_parameters_in_both_coefficients_are_found(
        u in 0..COEFFICIENTS.len() - 1, // the last, "0", is left out
        picks in prop::collection::vec(0..COEFFICIENTS.len(), 3),
        params in prop::collection::vec(-4i32..=4, 3),
    ) {
        let [u, v, w, r] = [COEFFICIENTS[u], COEFFICIENTS[picks[0]], COEFFICIENTS[picks[1]], COEFFICIENTS[picks[2]]];
        let text = format!("(({u})*x - ({v}))*(x^2 + ({w}))*(x - ({r}))");
        let expanded = mathcore::expand(&parse(&text).unwrap()).unwrap();
        let found = common::solutions(solve_equation(&expanded, &parse("0").unwrap(), "x"), "x");
        let params: Vec<f64> = params.iter().map(|&v| f64::from(v)).collect();
        let value = |text: &str| compile(&parse(text).unwrap(), &["a", "b", "c"]).unwrap().eval(&params);
        let (vu, vv, vw, vr) = (value(u), value(v), value(w), value(r));
        let values: Vec<f64> = found
            .roots
            .iter()
            .map(|root| compile(root, &["a", "b", "c"]).unwrap().eval(&params))
            .filter(|v| !v.is_nan())
            .collect();
        for x in &values {
            let residual = (vu * x - vv) * (x * x + vw) * (x - vr);
            prop_assert!(residual.abs() < 1e-8 * (1.0 + x.abs().powi(4)), "{text} at {params:?}: x = {x} gives {residual}");
        }
        let zero_everywhere = vu == 0.0 && vv == 0.0;
        if vu != 0.0 && !zero_everywhere {
            prop_assert!(
                values.iter().any(|x| (x - vv / vu).abs() < 1e-8 * (1.0 + (vv / vu).abs())),
                "{text} at {params:?}: no root {} in {}", vv / vu, found
            );
        }
    }
}

proptest! {
    /// Roots that are themselves cubics in one parameter (C4l, the round that added degree
    /// 3 and up to `mfactor`'s search): for `(x - (a³ + p))·(x - (k·a³ + q))`, multiplied
    /// out, every root solve gives (at whole values of a; NaN where a guard fails) makes
    /// the polynomial 0, and both planted roots are among them. Finding either needs its
    /// value at x = 0, (a³ + p)·(k·a³ + q), split into its two cubic-in-a factors first —
    /// which only this round's extension of `partial_factors` (degree 3, not only
    /// Kronecker's search in x) does; without it the pair is left as one quadratic factor,
    /// solved by the discriminant formula instead (still correct, just not what this checks).
    #[test]
    fn a_product_of_cubics_in_one_parameter_is_found(
        k in 1i32..=3, p in -4i32..=4, q in -4i32..=4, a in -3i32..=3,
    ) {
        let text = format!("(x - (a^3 + ({p})))*(x - ({k}*a^3 + ({q})))");
        let expanded = mathcore::expand(&parse(&text).unwrap()).unwrap();
        let found = common::solutions(solve_equation(&expanded, &parse("0").unwrap(), "x"), "x");
        let a = f64::from(a);
        let (c1, c2) = (a.powi(3) + f64::from(p), f64::from(k) * a.powi(3) + f64::from(q));
        let values: Vec<f64> = found
            .roots
            .iter()
            .map(|root| compile(root, &["a"]).unwrap().eval(&[a]))
            .filter(|v| !v.is_nan())
            .collect();
        for x in &values {
            let residual = (x - c1) * (x - c2);
            prop_assert!(residual.abs() < 1e-6 * (1.0 + x.abs().powi(2)), "{text} at a = {a}: x = {x} gives {residual}");
        }
        for root in [c1, c2] {
            prop_assert!(
                values.iter().any(|x| (x - root).abs() < 1e-6 * (1.0 + root.abs())),
                "{text} at a = {a}: no root near {root} in {}", found
            );
        }
    }
}

proptest! {
    /// (a·x + b·y + c)² + k is critical all along a line: no point is listed, and the
    /// reason says the value there. A degenerate point on its own stays a point.
    #[test]
    fn a_line_of_critical_points_is_said_not_listed(
        a in -4i32..5, b in 1i32..5, c in -5.0f64..5.0, k in -5i32..5,
    ) {
        let text = format!("z = ({a}x + {b}y + {c})^2 + {k}");
        let surface = mathcore::parse_equation(&text).unwrap();
        let search = mathcore::CriticalSurface::new(&surface).unwrap();
        let found = search.find((-10.0, 10.0), (-10.0, 10.0)).unwrap();
        prop_assert!(found.points.is_empty(), "{text}: {:?}", found.points);
        let why = found.curves.reason("z", true).map(|why| why.to_string());
        prop_assert_eq!(why, Some(format!("the critical points form a curve: z ≈ {k} all along it")), "{}", text);
        let alone = format!("z = ({a}x + {b}y)^4 + (x - {c})^4 + {k}");
        let surface = mathcore::parse_equation(&alone).unwrap();
        let found = mathcore::CriticalSurface::new(&surface).unwrap().find((-10.0, 10.0), (-10.0, 10.0)).unwrap();
        prop_assert!(found.curves.reason("z", false).is_none(), "{alone}: {:?}", found.curves);
    }
}

proptest! {
    /// (a·x + b·y + c·z + d)² + k is critical all along a plane in 3-space (round 27, front
    /// S): no point is listed, and the reason says the value there, the plane's two flat
    /// directions worded like the 2D "region" (`constrained/curves.rs`'s wording, reused
    /// for a surface too since the search can't always tell the two apart).
    #[test]
    fn a_plane_of_critical_points_in_space_is_said_not_listed(
        a in -4i32..5, b in 1i32..5, c in -4i32..5, d in -5.0f64..5.0, k in -5i32..5,
    ) {
        let text = format!("({a}x + {b}y + {c}z + ({d}))^2 + {k}");
        let e = parse(&text).unwrap();
        let search = mathcore::CriticalVolume::new(&e, ["x", "y", "z"]).unwrap();
        let found = search.find([(-10.0, 10.0); 3]).unwrap();
        prop_assert!(found.points.is_empty(), "{text}: {:?}", found.points);
        let why = found.shapes.reason("f", true).map(|why| why.to_string());
        prop_assert_eq!(why, Some(format!("the critical points fill a region: f ≈ {k} all over it")), "{}", text);
    }

    /// (x − a)² + (y − b)² + k is critical all along a line, the vertical through (a, b), z
    /// free: no point is listed, and the reason says it is a curve. A degenerate point on
    /// its own (x⁴, y⁴, z⁴ all at once) stays a point, not claimed as part of it.
    #[test]
    fn a_line_of_critical_points_in_space_is_said_not_listed(
        a in -5.0f64..5.0, b in -5.0f64..5.0, k in -5i32..5,
    ) {
        let text = format!("(x - ({a}))^2 + (y - ({b}))^2 + {k}");
        let e = parse(&text).unwrap();
        let search = mathcore::CriticalVolume::new(&e, ["x", "y", "z"]).unwrap();
        let found = search.find([(-10.0, 10.0); 3]).unwrap();
        prop_assert!(found.points.is_empty(), "{text}: {:?}", found.points);
        let why = found.shapes.reason("f", true).map(|why| why.to_string());
        prop_assert_eq!(why, Some(format!("the critical points form a curve: f ≈ {k} all along it")), "{}", text);
        let alone = format!("(x - ({a}))^4 + (y - ({b}))^4 + z^4 + {k}");
        let e2 = parse(&alone).unwrap();
        let search2 = mathcore::CriticalVolume::new(&e2, ["x", "y", "z"]).unwrap();
        let found2 = search2.find([(-10.0, 10.0); 3]).unwrap();
        prop_assert!(found2.shapes.reason("f", false).is_none(), "{alone}: {:?}", found2.shapes);
    }
}

/// A smooth expression in one variable, `x` (`smooth_expr` above, without `y`): matrix
/// entries for `jacobis_formula_agrees_with_the_expanded_determinant`, below.
fn smooth_expr_in_x() -> impl Strategy<Value = Expr> {
    let leaf = prop_oneof![(-5i64..5).prop_map(Expr::int), Just(Expr::var("x"))];
    leaf.prop_recursive(2, 8, 2, |inner| {
        prop_oneof![
            inner.clone().prop_map(Expr::negate),
            (prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul]), inner.clone(), inner.clone())
                .prop_map(|(op, a, b)| Expr::bin(op, a, b)),
            (inner.clone(), 0i64..3).prop_map(|(a, n)| Expr::bin(BinOp::Pow, a, Expr::int(n))),
            (prop::sample::select(vec![Func::Sin, Func::Cos, Func::Exp]), inner)
                .prop_map(|(f, a)| Expr::call(f, a)),
        ]
    })
}

proptest! {
    /// Jacobi's formula, d/dt det A = tr(adj(A)·A′) (the open item in derivatives.md): for a
    /// random 2×2 or 3×3 matrix of smooth functions of x (standing for t), it agrees with
    /// expanding the determinant first and differentiating that formula directly, at a
    /// point. The two symbolic routes needn't print alike ("hessdet's J path form" in
    /// derivatives.md), so this is `matrix.rs`'s example-based check, randomized.
    #[test]
    fn jacobis_formula_agrees_with_the_expanded_determinant(
        two_by_two in prop::bool::ANY, entries in prop::collection::vec(smooth_expr_in_x(), 9), t in -1.3f64..1.3,
    ) {
        let n = if two_by_two { 2 } else { 3 };
        let rows: Vec<Vec<Expr>> = entries[..n * n].chunks(n).map(<[Expr]>::to_vec).collect();
        let Ok(matrix) = mathcore::Matrix::new(rows) else { return Ok(()) };
        // `determinant` is pub(crate): the text path through `det(…)` is the public one
        let Ok(det_formula) = parse_with(&format!("det({matrix})"), &Definitions::default()) else {
            return Ok(());
        };
        let Ok(direct) = diff(&det_formula, "x") else { return Ok(()) };
        let Ok(jacobi) = matrix.determinant_derivative("x", "A") else { return Ok(()) };
        let (Ok(direct_fn), Ok(jacobi_fn)) = (compile(&direct, &["x"]), compile(&jacobi, &["x"])) else {
            return Ok(());
        };
        let (a, b) = (direct_fn.eval(&[t]), jacobi_fn.eval(&[t]));
        prop_assume!(a.is_finite() && b.is_finite() && a.abs() < 1e8);
        prop_assert!((a - b).abs() <= 1e-6 * (1.0 + a.abs()), "t = {}: direct {} vs Jacobi {}", t, a, b);
    }
}

proptest! {
    /// `cas/sums.rs` (Step 7a's closed forms, built now): `sum(body, k, lo, n)` with `n`
    /// symbolic simplifies to a closed form (no `Sum` node left for every body here); at a
    /// concrete n it matches `sum(body, k, lo, n)` counted the old way (literal bounds,
    /// still an atom, evaluated term by term). Covers a body free of the index, Σk, Σk²,
    /// Σk³ (Faulhaber), Σ(coef)^k including coef = 1 (geometric, the r = 1 case), and a
    /// linear combination of two of these. `offset` ranges below 0 too (n < lo, an empty
    /// range, which 7a counts as 0): the closed form's own telescoping identity isn't the
    /// counted definition there unless it's cut at lo (round 28's finding).
    #[test]
    fn a_sums_closed_form_matches_counting(
        body_choice in 0..5i32, coef in 1i32..4, lo in 0i64..4, offset in -6i64..7,
    ) {
        let hi = lo + offset;
        let body = match body_choice {
            0 => "k".to_string(),
            1 => "k^2".to_string(),
            2 => "k^3".to_string(),
            3 => format!("{coef}^k"),
            4 => format!("k + {coef}*k^2"),
            _ => unreachable!("body_choice is 0..5"),
        };
        let symbolic = parse(&format!("sum({body}, k, {lo}, n)")).unwrap();
        let closed = simplify(&symbolic).expr;
        prop_assert!(!closed.to_string().contains("sum("), "{body} from {lo} to n: no closed form, stayed {closed}");
        let closed_value = compile(&closed, &["n"]).unwrap().eval(&[hi as f64]);
        let counted = parse(&format!("sum({body}, k, {lo}, {hi})")).unwrap();
        let counted_value = compile(&counted, &[]).unwrap().eval(&[]);
        prop_assert!(
            (closed_value - counted_value).abs() < 1e-6 * (1.0 + counted_value.abs()),
            "sum({body}, k, {lo}, n) at n = {hi}: closed form gives {closed_value}, counting gives {counted_value}"
        );
    }

    /// Bounds are floored at each point (analysis.md, decision 1), so the closed form is the
    /// same staircase between whole numbers, with the free variable in either bound: the
    /// parsed sum, still counted by the evaluator, against its simplified form.
    #[test]
    fn a_sums_closed_form_floors_its_bounds(
        body in prop::sample::select(vec!["3", "k", "k^2", "2^k", "k + 2*k^2"]),
        moving_start in any::<bool>(), fixed in 0i64..5, n in -6.0f64..9.0,
    ) {
        let bounds = if moving_start { format!("n, {fixed}") } else { format!("{fixed}, n") };
        let sum = parse(&format!("sum({body}, k, {bounds})")).unwrap();
        let closed = simplify(&sum).expr;
        prop_assert!(!closed.to_string().contains("sum("), "no closed form, stayed {closed}");
        let counted = compile(&sum, &["n"]).unwrap().eval(&[n]);
        let value = compile(&closed, &["n"]).unwrap().eval(&[n]);
        prop_assert!(
            (value - counted).abs() < 1e-6 * (1.0 + counted.abs()),
            "{sum} at n = {n}: {closed} gives {value}, counting gives {counted}"
        );
    }

    /// A body this doesn't recognize (`sin(k)`, outside the scope: not a whole-number power
    /// of the index or a base to its power) is left as the sum, not guessed at.
    #[test]
    fn a_sum_with_no_closed_form_stays_a_sum(lo in 0i64..4) {
        let symbolic = parse(&format!("sum(sin(k), k, {lo}, n)")).unwrap();
        let closed = simplify(&symbolic).expr;
        prop_assert!(closed.to_string().contains("sum("), "sin(k) from {lo} to n: expected no closed form, got {closed}");
    }
}

// ---- trig substitution (cas/integrate/trig_substitution.rs) -------------------

proptest! {
    /// ∫ P(x)·√(a(x − m)² + k)^h, h odd, perhaps over a power of x − r, is found for all
    /// three signs of a and k (sin, tan, sec), and differentiates back to the integrand on
    /// every piece of its domain: both ends of √(u² − s²), and both sides of r.
    #[test]
    fn roots_of_quadratics_differentiate_back(
        c in prop::collection::vec(-3i64..4, 1..5),
        form in 0usize..3,
        a in 1i64..4, k in 1i64..5, m in -2i64..3,
        h in prop::sample::select(vec![-5i64, -3, -1, 1, 3, 5]),
        pole in 0i64..3, r in -3i64..4,
        at in prop::collection::vec(0.02f64..0.98, 4),
    ) {
        let (a_sign, k_sign) = [(-1, 1), (1, 1), (1, -1)][form];
        let (a_of, k_of) = (a_sign * a, k_sign * k);
        let terms: Vec<String> = c.iter().enumerate().map(|(n, c)| format!("({c})*x^{n}")).collect();
        let q = format!("(({a_of})*(x - ({m}))^2 + ({k_of}))");
        let text = format!("({})*sqrt({q})^({h})/(x - ({r}))^{pole}", terms.join(" + "));
        let f = parse(&text).unwrap();
        let found = mathcore::antiderivative(&f, "x").map_err(|e| TestCaseError::fail(e.message))?;
        let back = diff(&found.result, "x").unwrap();
        let (f_at, back_at) = (compile(&f, &["x"]).unwrap(), compile(&back, &["x"]).unwrap());
        let value = compile(&found.result, &["x"]).unwrap();
        let s = (f64::from(k as i32) / f64::from(a as i32)).sqrt();
        for u in &at {
            for side in [-1.0, 1.0] {
                // inside (−s, s), anywhere, or outside it
                let from_m = match form {
                    0 => side * u * s,
                    1 => side * u * 4.0,
                    _ => side * (s + 0.01 + u * 3.0),
                };
                let x = f64::from(m as i32) + from_m;
                if pole > 0 && (x - f64::from(r as i32)).abs() < 0.05 {
                    continue;
                }
                let expected = f_at.eval(&[x]);
                let got = back_at.eval(&[x]);
                prop_assert!(expected.is_finite() && value.eval(&[x]).is_finite(),
                    "∫ {} = {} has no value at {}", f, found.result, x);
                prop_assert!((got - expected).abs() <= 1e-6 * (1.0 + expected.abs()),
                    "∫ {} = {}: {} vs {} at {}", f, found.result, got, expected, x);
            }
        }
    }
}

// ---- roots written as powers --------------------------------------------------------

proptest! {
    /// ((w^m)^(1/n))^k, n = 2 or 3, beside a term or under a call: simplifying keeps the
    /// value, gives one exactly where the input has one, and does nothing the second time.
    #[test]
    fn a_root_written_as_a_power_keeps_its_value_and_domain(
        w in prop::sample::select(vec!["x", "x + 1", "-x", "sin(x)", "ln(x)", "sqrt(x)", "x^2 - 1"]),
        m in 1i64..10, n in 2i64..4, k in 1i64..5,
        around in prop::sample::select(vec!["#", "1 + #", "sin(#)", "x*#", "sqrt(#)", "# - x"]),
        // small: at w = 8, sin(w^14) has no digits left
        x in prop::sample::select(vec![-2.0f64, -1.5, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5]),
    ) {
        let text = around.replace('#', &format!("((({w})^{m})^(1/{n}))^{k}"));
        let before = parse(&text).unwrap();
        let once = simplify(&before);
        let twice = simplify(&once.expr);
        prop_assert_eq!(&twice.expr, &once.expr, "{}", text);
        prop_assert!(twice.guards.is_empty(), "{} → {} → {}", text, once, twice);
        let value = |e: &Expr| compile(e, &["x"]).unwrap().eval(&[x]);
        let (a, b) = (value(&before), value(&once.to_expr()));
        // at a zero of w, rounding decides which side of a domain's end a float is on
        if value(&parse(w).unwrap()).abs() < 1e-9 {
            return Ok(());
        }
        prop_assert_eq!(a.is_finite(), b.is_finite(), "{} → {} at {}: {} vs {}", text, once, x, a, b);
        if a.is_finite() {
            prop_assert!((a - b).abs() <= 1e-7 * (1.0 + a.abs()), "{} → {} at {}: {} vs {}", text, once, x, a, b);
        }
    }
}

// ---- V1: the roots in a range, proven (cas/certify.rs) ----

fn whole_range(lo: i64, hi: i64) -> mathcore::Interval {
    let whole = |k: i64| mathcore::Rational::integer(k.into());
    mathcore::Interval::new(whole(lo), whole(hi)).expect("a range runs up")
}

/// Boxes run up and no two hold the same stretch.
fn disjoint(boxes: &[mathcore::Interval]) -> bool {
    boxes.windows(2).all(|pair| pair[0].hi() <= pair[1].lo())
}

proptest_divided! { 8;
    /// A polynomial with planted roots, of any multiplicity and beside a factor with none,
    /// is always decided: as many boxes as it has different roots in the range, each
    /// holding its own.
    #[test]
    fn proven_polynomial_roots_are_the_planted_ones(
        planted in prop::collection::vec((-12i64..=12, 1i64..=4, 1u32..=3), 1..5),
        rootless in prop::option::of(1i64..=5),
        lo in -6i64..=0,
        hi in 1i64..=6,
    ) {
        let mut factors: Vec<String> =
            planted.iter().map(|(n, d, m)| format!("({d}*x - ({n}))^{m}")).collect();
        factors.extend(rootless.map(|c| format!("(x^2 + {c})")));
        let text = factors.join("*");
        let range = whole_range(lo, hi);
        let found = mathcore::roots_in(&parse(&text).unwrap(), "x", &range, &range);
        let boxes = found.map_err(|why| TestCaseError::fail(format!("{text}: {why}")))?;
        let mut inside: Vec<mathcore::Rational> = planted
            .iter()
            .filter_map(|&(n, d, _)| mathcore::Rational::new(n.into(), d.into()))
            .filter(|q| range.contains(q))
            .collect();
        inside.sort();
        inside.dedup();
        prop_assert_eq!(boxes.len(), inside.len(), "{} in {}..{}: {:?}", text, lo, hi, boxes);
        prop_assert!(disjoint(&boxes), "{}: {:?}", text, boxes);
        for (root, holds) in inside.iter().zip(&boxes) {
            prop_assert!(holds.contains(root), "{}: {} isn't in {:?}", text, root, holds);
        }
    }

    /// When a smooth function's roots are claimed to be all of them, no root that sampling
    /// sees is outside the boxes, each box has a sign change, and they are disjoint.
    #[test]
    fn a_proven_search_misses_no_sampled_sign_change(
        first in certified_part(),
        second in certified_part(),
        a in -3i64..=3,
        c in -3i64..=3,
        half_width in 1i64..=6,
    ) {
        let text = format!("{first} + ({a})*{second} + ({c})/2");
        let range = whole_range(-half_width, half_width);
        let e = parse(&text).unwrap();
        let Ok(boxes) = mathcore::roots_in(&e, "x", &range, &range) else { return Ok(()) };
        prop_assert!(disjoint(&boxes), "{}: {:?}", text, boxes);
        let f = compile(&e, &["x"]).unwrap();
        // (a polynomial is replaced by its square-free part: an even root has no sign change)
        let polynomial = !["sin", "cos", "e^", "ln", "sqrt", "1/", "tan", "abs"].iter().any(|n| text.contains(n));
        for held in boxes.iter().filter(|_| !polynomial) {
            let (l, h) = (f.eval(&[held.lo().to_f64()]), f.eval(&[held.hi().to_f64()]));
            // (rounding decides nothing this near 0)
            if l.abs() > 1e-9 && h.abs() > 1e-9 {
                prop_assert!(l * h < 0.0, "{}: no sign change over {:?}: {} {}", text, held, l, h);
            }
        }
        let xs = mathcore::linspace(-half_width as f64, half_width as f64, 2000);
        for pair in xs.windows(2) {
            let (mut a, mut b) = (pair[0], pair[1]);
            let (fa, fb) = (f.eval(&[a]), f.eval(&[b]));
            if !(fa.abs() > 1e-9 && fb.abs() > 1e-9 && fa * fb < 0.0) {
                continue;
            }
            for _ in 0..60 {
                let m = 0.5 * (a + b);
                if (f.eval(&[m]) < 0.0) == (fa < 0.0) { a = m } else { b = m }
            }
            // a pole changes sign too, and is no root
            if f.eval(&[a]).abs() > 1e-6 {
                continue;
            }
            prop_assert!(
                boxes.iter().any(|held| held.lo().to_f64() <= b && a <= held.hi().to_f64()),
                "{}: the root at {} is in no box of {:?}", text, a, boxes
            );
        }
    }
}

/// A cubic c₃x³ + c₂x² + c₁x + c₀, its constant at times far smaller than the rest (a root
/// near 0, which a formula can lose to cancellation). The reducible ones are skipped.
fn planted_cubic() -> impl Strategy<Value = Vec<Rational>> {
    let constant = prop_oneof![
        3 => (-30i128..31).prop_map(Rational::integer),
        1 => (-9i128..10, 1u32..13).prop_map(|(n, k)| Rational::new(n, 10i128.pow(k)).unwrap()),
    ];
    let whole = || (-30i128..31).prop_map(Rational::integer);
    (constant, whole(), whole(), (1i128..5).prop_map(Rational::integer))
        .prop_map(|(c0, c1, c2, c3)| vec![c0, c1, c2, c3])
}

proptest! {
    /// The cubic formula (C4m): an irreducible cubic has as many real roots as its
    /// discriminant says (one or three, the rest listed as non-real), in increasing order,
    /// each within 1e-11 of a sign change of the polynomial (checked exactly), and each
    /// printed text reads back as itself.
    #[test]
    fn solve_finds_a_cubics_roots(c in planted_cubic()) {
        let p = Poly::new(c.clone()).unwrap();
        let irreducible = p.factor().is_some_and(|f| f.factors.len() == 1 && f.factors[0].0.degree() == Some(3));
        if !irreducible {
            return Ok(());
        }
        let x = Canon::of(&Expr::var("x")).unwrap();
        let f = p.to_canon(&x).and_then(|c| c.to_expr()).unwrap();
        let found = common::solutions(solve_equation(&f, &Expr::int(0), "x"), "x");
        prop_assert!(found.unsolved.is_empty(), "{f}: {found}");
        // the discriminant 18abcd − 4b³d + b²c² − 4ac³ − 27a²d²
        let [d, c_, b, a] = [0, 1, 2, 3].map(|i| c[i].to_f64());
        let discriminant = 18.0 * a * b * c_ * d - 4.0 * b.powi(3) * d + b * b * c_ * c_
            - 4.0 * a * c_.powi(3) - 27.0 * a * a * d * d;
        let real = if discriminant > 0.0 { 3 } else { 1 };
        prop_assert_eq!((found.roots.len(), found.non_real.len()), (real, 3 - real), "{}: {}", f, found);
        let mut last = f64::NEG_INFINITY;
        for root in &found.roots {
            let value = compile(root, &[]).unwrap().eval(&[]);
            prop_assert!(value > last, "{f}: {found} isn't in order");
            last = value;
            let near = |v: f64| p.eval(&Rational::from_f64(v).unwrap()).unwrap().signum();
            let step = value.abs() * 1e-11;
            prop_assert!(near(value - step) * near(value + step) <= 0, "{}: {} = {}", f, root, value);
        }
        for root in found.roots.iter().chain(&found.non_real) {
            let shown = root.to_string();
            prop_assert_eq!(parse(&shown).unwrap().to_string(), shown);
        }
    }
}

/// (t − r₁)(t − r₂)… multiplied out, as coefficients from the constant up.
fn with_roots(roots: &[i64]) -> Vec<i64> {
    let mut c = vec![1i64];
    for &r in roots {
        c.insert(0, 0);
        for i in 0..c.len() - 1 {
            c[i] -= r * c[i + 1];
        }
    }
    c
}

/// Σ cᵢ·power(i), written out.
fn written(c: &[i64], power: impl Fn(usize) -> String) -> String {
    let terms: Vec<String> = c.iter().enumerate().map(|(i, c)| format!("({c})*{}", power(i))).collect();
    terms.join(" + ")
}

proptest! {
    /// C4n: an equation planted as a polynomial in e^x has x = ln(t) for each positive
    /// planted t and no other, each making it hold.
    #[test]
    fn solve_finds_planted_roots_in_e_to_the_x(
        roots in prop::collection::btree_set(-4i64..7, 1..4),
        negative in any::<bool>(),
    ) {
        let roots: Vec<i64> = roots.into_iter().collect();
        // in e^(-x) too: t = e^x still, 1/t standing for t
        let sign = if negative { "-" } else { "" };
        let f = written(&with_roots(&roots), |i| format!("e^({sign}{i}*x)"));
        let f = parse(&f).unwrap();
        let found = common::solutions(solve_equation(&f, &Expr::int(0), "x"), "x");
        let mut expected: Vec<f64> = roots.iter().filter(|r| **r > 0)
            .map(|r| (*r as f64).ln() * if negative { -1.0 } else { 1.0 }).collect();
        expected.sort_by(f64::total_cmp);
        let mut got: Vec<f64> = found.roots.iter().map(|r| compile(r, &[]).unwrap().eval(&[])).collect();
        got.sort_by(f64::total_cmp);
        prop_assert!(found.unsolved.is_empty() && found.families.is_empty(), "{f}: {found}");
        prop_assert_eq!(got.len(), expected.len(), "{}: {}", f, found);
        for (g, e) in got.iter().zip(&expected) {
            prop_assert!((g - e).abs() < 1e-9, "{f}: {found}");
        }
    }

    /// C4n: planted as a polynomial in sin(x): every family member makes it hold, and each
    /// planted value in [−1, 1] (here halves) has its angle among them.
    #[test]
    fn solve_finds_planted_roots_in_sin_x(halves in prop::collection::btree_set(-4i64..5, 1..4)) {
        let halves: Vec<i64> = halves.into_iter().collect();
        // (2s − h₁)(2s − h₂)…, in s = sin(x)
        let c = with_roots(&halves);
        let f = written(&c, |i| format!("2^{i}*sin(x)^{i}"));
        let f = parse(&f).unwrap();
        let found = common::solutions(solve_equation(&f, &Expr::int(0), "x"), "x");
        prop_assert!(found.unsolved.is_empty(), "{f}: {found}");
        let reachable: Vec<f64> = halves.iter().filter(|h| h.abs() <= 2).map(|h| *h as f64 / 2.0).collect();
        prop_assert_eq!(found.families.is_empty(), reachable.is_empty(), "{}: {}", f, found);
        let values: Vec<f64> = common::root_values(&found, 1, false).into_iter().map(|(_, v)| v).collect();
        for v in &values {
            let s = v.sin();
            // a double root of sin(x) = ±1 is flat: asin loses half the digits
            prop_assert!(reachable.iter().any(|r| (s - r).abs() < 1e-7), "{f}: {found}: sin({v}) = {s}");
        }
        for r in &reachable {
            prop_assert!(values.iter().any(|v| (v.sin() - r).abs() < 1e-7), "{f}: {found} misses {r}");
        }
    }
}

/// One smooth term, or one with poles or a domain.
fn certified_part() -> impl Strategy<Value = String> {
    (0usize..10, 1i64..=4, -3i64..=3).prop_map(|(kind, k, b)| match kind {
        0 => format!("sin({k}*x + ({b}))"),
        1 => format!("cos({k}*x)"),
        2 => format!("e^(x/{k})"),
        3 => format!("ln(x^2 + {k})"),
        4 => format!("sqrt(x^2 + {k})"),
        5 => format!("(x - ({b})/2)^{k}"),
        6 => format!("1/(x - ({b}) - 1/3)"),
        7 => format!("tan(x/{k})"),
        8 => format!("abs(x - ({b})/3)"),
        _ => format!("x*atan({k}*x)"),
    })
}

// ---- Decimals beside long roots (decimals.rs) ----

/// `-1.87939` or `0.341164 - 1.16154i` read back as (real part, coefficient of i).
fn read_decimal(text: &str) -> (f64, f64) {
    let Some(rest) = text.strip_suffix('i') else { return (text.parse().unwrap(), 0.0) };
    let Some((a, sign, b)) = rest
        .split_once(" + ")
        .map(|(a, b)| (a, 1.0, b))
        .or_else(|| rest.split_once(" - ").map(|(a, b)| (a, -1.0, b)))
    else {
        return (0.0, rest.parse().unwrap());
    };
    (a.parse().unwrap(), sign * b.parse::<f64>().unwrap())
}

proptest! {
    /// Every root of a cubic that isn't a fraction and is written long has a decimal, and the
    /// polynomial changes by no more there than six digits of the root allow.
    #[test]
    fn decimals_beside_a_cubics_roots_are_its_roots(
        c in (-30i64..31, -30i64..31, -30i64..31, prop::sample::select(vec![-7i64, -2, -1, 1, 3, 12])),
    ) {
        let (c0, c1, c2, c3) = c;
        let f = parse(&format!("({c3})*x^3 + ({c2})*x^2 + ({c1})*x + ({c0})")).unwrap();
        let found = common::solutions(solve_equation(&f, &Expr::int(0), "x"), "x");
        let long = |root: &Expr, nodes: usize| mathcore::size(root) >= nodes;
        for (roots, nodes) in [(&found.roots, 8), (&found.non_real, 16)] {
            for root in roots.iter().filter(|root| long(root, nodes)) {
                prop_assert!(found.decimals.iter().any(|(r, _)| r == root), "{f}: {root} has none");
            }
        }
        let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        let at = |c: [i64; 4], z: (f64, f64)| c.iter().fold((0.0, 0.0), |sum, &c| {
            let up = mul(sum, z);
            (up.0 + c as f64, up.1)
        });
        for (root, decimal) in &found.decimals {
            let z = read_decimal(decimal);
            let value = at([c3, c2, c1, c0], z);
            let slope = at([0, 3 * c3, 2 * c2, c1], z);
            let size = z.0.hypot(z.1);
            // half a unit in the sixth digit of each part, times |f′|, and the curve's bend
            let off = 1e-5 * size;
            let bend = off * off * (3.0 * (c3 as f64).abs() * size + (c2 as f64).abs() + 1.0) * 2.0;
            let allowed = off * slope.0.hypot(slope.1) + bend + 1e-9;
            prop_assert!(value.0.hypot(value.1) <= allowed, "{f}: {root} ≈ {decimal}: f there is {value:?}");
        }
    }
}

// ---- V1 at a domain's edge: a function that has no value over part of the range ----

proptest_divided! { 8;
    /// A polynomial with planted roots beside a square root's domain x ≥ e, as a factor or
    /// a divisor: decided unless it divides and a root of it is on the edge, with a box for
    /// each root inside the domain and the range, and none for one outside.
    #[test]
    fn planted_roots_beside_a_square_roots_domain(
        first in -12i64..=12,
        second in -12i64..=12,
        edge in -8i64..=8,
        divided in any::<bool>(),
        half_width in 1i64..=7,
    ) {
        prop_assume!(first != second);
        // the roots are first/2 and second/2, the edge is edge/2
        let factors = format!("(2*x - ({first}))*(2*x - ({second}))");
        let root = format!("sqrt(x - ({edge})/2)");
        let text = if divided { format!("{factors}/{root}") } else { format!("{factors}*({root} + 1)") };
        let range = whole_range(-half_width, half_width);
        let found = mathcore::roots_in(&parse(&text).unwrap(), "x", &range, &range);
        let inside = |n: i64| n.abs() <= 2 * half_width;
        let on_the_domain = |n: i64| n > edge || (n == edge && !divided);
        let mut roots: Vec<i64> =
            [first, second].into_iter().filter(|&n| on_the_domain(n) && inside(n)).collect();
        roots.sort();
        // a zero of the factors on the edge: a root of the product, a pole of the quotient
        if divided && [first, second].contains(&edge) && inside(edge) {
            prop_assert!(found.is_err(), "{}: {:?}", text, found);
            return Ok(());
        }
        let boxes = found.map_err(|why| TestCaseError::fail(format!("{text}: {why}")))?;
        prop_assert_eq!(boxes.len(), roots.len(), "{} to {}: {:?}", text, half_width, boxes);
        for (n, holds) in roots.iter().zip(&boxes) {
            let root = mathcore::Rational::new(i128::from(*n), 2).unwrap();
            prop_assert!(holds.contains(&root), "{}: {} isn't in {:?}", text, root, holds);
        }
    }

    /// A polynomial in ln x with planted roots ln x = a, b: the roots are e^a and e^b.
    #[test]
    fn planted_roots_in_ln_x(a in -5i64..=4, b in -5i64..=4, reach in 3i64..=12) {
        prop_assume!(a != b);
        let text = format!("(ln(x) - ({a})/2)*(ln(x) - ({b})/2)");
        let range = whole_range(-reach, reach);
        let found = mathcore::roots_in(&parse(&text).unwrap(), "x", &range, &range);
        let boxes = found.map_err(|why| TestCaseError::fail(format!("{text}: {why}")))?;
        let mut roots: Vec<f64> =
            [a, b].iter().map(|&k| (k as f64 / 2.0).exp()).filter(|&r| r <= reach as f64).collect();
        roots.sort_by(f64::total_cmp);
        prop_assert_eq!(boxes.len(), roots.len(), "{} to {}: {:?}", text, reach, boxes);
        for (root, held) in roots.iter().zip(&boxes) {
            let slack = 1e-12 * root;
            prop_assert!(
                held.lo().to_f64() - slack <= *root && *root <= held.hi().to_f64() + slack,
                "{}: {} isn't in {:?}", text, root, held
            );
        }
    }

    /// A half circle against a line, whose slope is infinite at the circle's edges: the
    /// roots are the quadratic's where the line is above 0.
    #[test]
    fn a_half_circle_against_a_line(a in 1i64..=12, m in -6i64..=6, c in -8i64..=8) {
        let text = format!("sqrt({a} - x^2) - ({m})*x/2 - ({c})/3");
        let range = whole_range(-6, 6);
        let found = mathcore::roots_in(&parse(&text).unwrap(), "x", &range, &range);
        // (1 + s²)x² + 2st·x + t² − a = 0 with s = m/2, t = c/3, in whole numbers × 36
        let (lead, half, last) = (36 + 9 * m * m, 6 * m * c, 4 * c * c - 36 * a);
        let discriminant = half * half - lead * last;
        // a tangent, or a root at an edge of the circle (where the line is 0)
        let edge = 9 * m * m * a == 4 * c * c;
        if discriminant == 0 || edge {
            return Ok(());
        }
        let boxes = found.map_err(|why| TestCaseError::fail(format!("{text}: {why}")))?;
        let mut roots = Vec::new();
        if discriminant > 0 {
            for sign in [-1.0, 1.0] {
                let x = (-half as f64 + sign * (discriminant as f64).sqrt()) / lead as f64;
                if m as f64 * x / 2.0 + c as f64 / 3.0 > 0.0 {
                    roots.push(x);
                }
            }
        }
        prop_assert_eq!(boxes.len(), roots.len(), "{}: {:?} {:?}", text, roots, boxes);
        for (root, held) in roots.iter().zip(&boxes) {
            prop_assert!(
                held.lo().to_f64() - 1e-9 <= *root && *root <= held.hi().to_f64() + 1e-9,
                "{}: {} isn't in {:?}", text, root, held
            );
        }
    }

    /// Functions with domains, edges and jumps: when the roots are claimed to be all of
    /// them, none that a fine float scan sees is outside the boxes, and each box holds one.
    #[test]
    fn a_proven_search_over_a_domain_misses_nothing(
        first in domain_part(),
        second in domain_part(),
        times in any::<bool>(),
        a in -3i64..=3,
        c in -4i64..=4,
        half_width in 1i64..=5,
    ) {
        let joined = if times { "*" } else { "+" };
        let text = format!("{first} {joined} ({a})*{second} + ({c})/3");
        let range = whole_range(-half_width, half_width);
        let e = parse(&text).unwrap();
        let Ok(boxes) = mathcore::roots_in(&e, "x", &range, &range) else { return Ok(()) };
        prop_assert!(disjoint(&boxes), "{}: {:?}", text, boxes);
        let f = compile(&e, &["x"]).unwrap();
        let held = |x: f64| boxes.iter().any(|b| b.lo().to_f64() - 1e-9 <= x && x <= b.hi().to_f64() + 1e-9);
        let width = half_width as f64;
        // evenly, and crowding the whole and half numbers, where the edges are
        let mut xs = mathcore::linspace(-width, width, 4000);
        for k in -2 * half_width..=2 * half_width {
            let at = k as f64 / 2.0;
            xs.push(at);
            xs.extend((1..40).flat_map(|i| [at - 0.5f64.powi(i), at + 0.5f64.powi(i)]));
        }
        xs.retain(|x| x.abs() <= width);
        xs.sort_by(f64::total_cmp);
        for pair in xs.windows(2) {
            let (mut low, mut high) = (pair[0], pair[1]);
            let (at_low, at_high) = (f.eval(&[low]), f.eval(&[high]));
            if !(at_low.abs() > 1e-9 && at_high.abs() > 1e-9 && at_low * at_high < 0.0) {
                continue;
            }
            for _ in 0..60 {
                let m = 0.5 * (low + high);
                if (f.eval(&[m]) < 0.0) == (at_low < 0.0) { low = m } else { high = m }
            }
            // a jump or a pole changes sign with no root
            if f.eval(&[low]).abs() < 1e-7 {
                prop_assert!(held(low), "{}: a root near {} isn't in {:?}", text, low, boxes);
            }
        }
        // (a polynomial is replaced by its square-free part: an even root has no sign change;
        // x^(3/3) is x, so its square is one too)
        let polynomial =
            [&first, &second].iter().all(|part| part.starts_with("(x - ") || *part == "x^(3/3)");
        for held in boxes.iter().filter(|_| !polynomial) {
            // a root's box has f near 0 somewhere in it, and a value
            let (l, h) = (held.lo().to_f64(), held.hi().to_f64());
            let (at_l, at_h) = (f.eval(&[l]), f.eval(&[h]));
            if at_l.abs() > 1e-9 && at_h.abs() > 1e-9 {
                prop_assert!(at_l * at_h < 0.0, "{}: no sign change over {:?}: {} {}", text, held, at_l, at_h);
            }
        }
    }
}

fn domain_part() -> impl Strategy<Value = String> {
    (0usize..14, 1i64..=4, -3i64..=3).prop_map(|(kind, k, b)| match kind {
        0 => format!("ln(x - ({b})/2)"),
        1 => format!("sqrt(x - ({b}))"),
        2 => format!("sqrt({k} - x^2)"),
        3 => format!("asin(x/{k})"),
        4 => format!("acos(x/{k})"),
        5 => "x^x".to_string(),
        6 => format!("x^({k}/3)"),
        7 => format!("cbrt(x - ({b}))"),
        8 => format!("floor(x/{k})"),
        9 => format!("sign(x - ({b})/2)*x"),
        10 => "x*ln(x)".to_string(),
        11 => format!("cos({k}*x)"),
        12 => format!("(x - ({b})/2)"),
        _ => format!("ln({k} - x)"),
    })
}

proptest! {
    /// The decimals beside an exact critical point are its coordinates, worked out in floating
    /// point, to six digits; a short point has none.
    #[test]
    fn decimals_beside_a_points_coordinates_are_its_coordinates(
        c in (-19i64..20, 10i64..13),
        d in (-9i64..10, 1i64..8),
    ) {
        let text = format!("z = x^4/4 - 3*x^2/2 + ({}/{})*x + y^2/2 - ({}/{})*y", c.0, c.1, d.0, d.1);
        let search = mathcore::CriticalSurface::new(&mathcore::parse_equation(&text).unwrap()).unwrap();
        let found = search.exact().unwrap().into_found().unwrap();
        for point in &found.points {
            let long = point.at.iter().any(|e| mathcore::size(e) >= 8);
            let decimals = mathcore::long_decimals(&point.at);
            prop_assert_eq!(decimals.is_some(), long, "{}: {:?}", text, point.at);
            for (exact, decimal) in point.at.iter().zip(decimals.unwrap_or_default()) {
                let value = compile(exact, &[]).unwrap().eval(&[]);
                let printed: f64 = decimal.parse().unwrap();
                prop_assert!((printed - value).abs() <= 6e-6 * value.abs() + 1e-12, "{exact} = {value}, not {decimal}");
            }
        }
    }
}

// ---- eigen: vectors found modulo a factor of the characteristic polynomial --------------

/// A block diagonal matrix of 1×1, 2×2 and 3×3 blocks of small integers (a block may come
/// twice, for repeated factors), `size` × `size`, after changes of basis that keep its
/// eigenvalues.
fn planted_eigen_matrix(size: usize) -> impl Strategy<Value = Vec<Vec<i64>>> {
    let block = (1usize..=3).prop_flat_map(|k| prop::collection::vec(prop::collection::vec(-3i64..4, k), k));
    let changes = prop::collection::vec((0..size, 0..size, -1i64..2), 0..4);
    (prop::collection::vec(block, size), any::<bool>(), changes).prop_map(move |(blocks, twice, changes)| {
        let mut m = vec![vec![0; size]; size];
        let mut at = 0;
        let mut blocks = blocks.into_iter();
        let mut next = blocks.next();
        let mut again = twice;
        while let Some(block) = next {
            let k = block.len().min(size - at);
            for i in 0..k {
                m[at + i][at..at + k].copy_from_slice(&block[i][..k]);
            }
            at += k;
            if at == size {
                break;
            }
            next = if again { Some(block) } else { blocks.next() };
            again = false;
        }
        for (i, j, c) in changes {
            if i == j {
                continue;
            }
            let from = m[j].clone();
            for (entry, add) in m[i].iter_mut().zip(from) {
                *entry += c * add;
            }
            for row in &mut m {
                row[j] -= c * row[i];
            }
        }
        m
    })
}

/// The rank of a matrix of floats, by elimination; a pivot below `tolerance` is 0.
fn numeric_rank(mut m: Vec<Vec<f64>>, tolerance: f64) -> usize {
    let columns = m.first().map_or(0, Vec::len);
    let mut rank = 0;
    for col in 0..columns {
        let Some(pivot) = (rank..m.len()).max_by(|&i, &j| m[i][col].abs().total_cmp(&m[j][col].abs())) else {
            break;
        };
        if m[pivot][col].abs() <= tolerance {
            continue;
        }
        m.swap(rank, pivot);
        let row = m[rank].clone();
        for other in m.iter_mut().skip(rank + 1) {
            let factor = other[col] / row[col];
            for (entry, p) in other.iter_mut().zip(&row) {
                *entry -= factor * p;
            }
        }
        rank += 1;
    }
    rank
}

/// Every listed (λ, v) of `a` has A·v ≈ λ·v and v ≠ 0; the vectors of λ are independent and
/// as many as A − λI says; n different real eigenvalues add up to the trace.
fn eigenpairs_hold(a: &[Vec<i64>]) -> Result<(), TestCaseError> {
    let n = a.len();
    let rows: Vec<String> = a.iter().map(|row| format!("{row:?}")).collect();
    let text = format!("eigen([{}])", rows.join(", "));
    let found = mathcore::eigen_call(&text, &Definitions::default()).unwrap().unwrap();
    let found = found.into_found().expect("a matrix of whole numbers");
    let lines = found.lines().unwrap();
    for line in &lines {
        let size = 1.0 + line.value.abs();
        // A − λI, whose rank says how many independent eigenvectors there are
        let shifted: Vec<Vec<f64>> = (0..n)
            .map(|i| (0..n).map(|j| a[i][j] as f64 - if i == j { line.value } else { 0.0 }).collect())
            .collect();
        let nullity = n - numeric_rank(shifted.clone(), 1e-7 * size);
        prop_assert_eq!(line.directions.len(), nullity, "{}: {}", &text, &found);
        for v in &line.directions {
            let length = v.iter().fold(0.0f64, |s, x| s.max(x.abs()));
            prop_assert!(length > 1e-6, "{text}: a zero vector: {found}");
            for row in &shifted {
                let off: f64 = row.iter().zip(v).map(|(m, x)| m * x).sum();
                prop_assert!(off.abs() <= 1e-6 * size * length, "{text}: A·v − λ·v = {off}: {found}");
            }
        }
        let scaled: Vec<Vec<f64>> = line
            .directions
            .iter()
            .map(|v| {
                let length = v.iter().fold(0.0f64, |s, x| s.max(x.abs()));
                v.iter().map(|x| x / length).collect()
            })
            .collect();
        prop_assert_eq!(numeric_rank(scaled, 1e-7), line.directions.len(), "{}: {}", &text, &found);
    }
    if lines.len() == n {
        let sum: f64 = lines.iter().map(|l| l.value).sum();
        let trace: i64 = (0..n).map(|i| a[i][i]).sum();
        prop_assert!((sum - trace as f64).abs() < 1e-7, "{text}: {found}");
    }
    Ok(())
}

proptest_divided! { 8;
    #[test]
    fn eigenpairs_of_any_three_by_three(a in prop::collection::vec(prop::collection::vec(-4i64..5, 3), 3)) {
        eigenpairs_hold(&a)?;
    }

    #[test]
    fn eigenpairs_of_symmetric_three_by_threes(c in prop::collection::vec(-4i64..5, 6)) {
        let a = vec![vec![c[0], c[1], c[2]], vec![c[1], c[3], c[4]], vec![c[2], c[4], c[5]]];
        eigenpairs_hold(&a)?;
    }

    #[test]
    fn eigenpairs_of_blocks(a in prop_oneof![planted_eigen_matrix(3), planted_eigen_matrix(4), planted_eigen_matrix(6)]) {
        eigenpairs_hold(&a)?;
    }
}

// ---- rational functions of sin and cos (cas/integrate/trig_rational.rs) ----

proptest_divided! { 4;
    /// A quotient of small polynomials in sin, cos and tan of one linear angle is found, and
    /// its antiderivative differentiates back to it, on both sides of 0.
    #[test]
    fn rational_trig_integrals_differentiate_back(
        n in prop::array::uniform3(-3i32..=3), d in prop::array::uniform3(-3i32..=3),
        forms in (0usize..6, 0usize..6), a in 1i32..=3, b in -2i32..=2, x in -4.0f64..4.0,
    ) {
        let angle = format!("({a}*x + {b})");
        let powers = ["sin(U)", "cos(U)", "tan(U)", "sin(U)^2", "cos(U)^2", "sin(U)*cos(U)"];
        let one = powers[forms.0].replace('U', &angle);
        let two = powers[forms.1].replace('U', &angle);
        let text = format!(
            "(({}) + ({})*{one} + ({})*{two})/(({}) + ({})*{one} + ({})*{two})",
            n[0], n[1], n[2], d[0], d[1], d[2]
        );
        // a denominator of 0 isn't read
        let Ok(f) = parse(&text) else { return Ok(()) };
        let expected = compile(&f, &["x"]).unwrap().eval(&[x]);
        prop_assume!(expected.is_finite() && expected.abs() < 1e2);
        let found = mathcore::antiderivative(&f, "x");
        prop_assert!(found.is_ok(), "{text}: {found:?}");
        let found = found.unwrap().result;
        let got = compile(&diff(&found, "x").unwrap(), &["x"]).unwrap().eval(&[x]);
        // near a jump of tan(u/2) the two large terms of the derivative cancel
        let half = ((f64::from(a) * x + f64::from(b)) / 2.0).cos().abs();
        prop_assume!(half > 0.05 && (f64::from(a) * x + f64::from(b)).cos().abs() > 0.05);
        prop_assert!((got - expected).abs() <= 1e-6 * (1.0 + expected.abs()), "{} → {}: {} vs {}", text, found, got, expected);
    }
}

// ---- polynomials times exponentials and waves (cas/integrate/closed_forms.rs) ----

proptest_divided! { 4;
    /// p(x)·e^(ax + c)·sin or cos(bx + d) is found, and differentiates back to itself.
    #[test]
    fn exponential_waves_differentiate_back(
        p in prop::collection::vec(-3i32..=3, 1..5),
        a in prop::sample::select(vec![-3i32, -2, -1, 1, 2, 3]),
        b in prop::sample::select(vec![-3i32, -2, -1, 1, 2, 3]),
        shift in -2i32..=2, wave in prop::sample::select(vec!["sin", "cos"]), x in -2.0f64..2.0,
    ) {
        let terms: Vec<String> = p.iter().enumerate().map(|(n, c)| format!("({c})*x^{n}")).collect();
        let text = format!("({})*e^(({a})*x/2 + {shift})*{wave}(({b})*x + {shift}/3)", terms.join(" + "));
        let f = parse(&text).unwrap();
        let found = mathcore::antiderivative(&f, "x");
        prop_assert!(found.is_ok(), "{text}: {found:?}");
        let found = found.unwrap().result;
        let expected = compile(&f, &["x"]).unwrap().eval(&[x]);
        let got = compile(&diff(&found, "x").unwrap(), &["x"]).unwrap().eval(&[x]);
        prop_assert!((got - expected).abs() <= 1e-7 * (1.0 + expected.abs()), "{} → {}: {} vs {}", text, found, got, expected);
    }
}

// ---- roots made rational (cas/integrate/radicals.rs) ----

proptest_divided! { 4;
    /// A rational function of the root of a quotient of lines, and of x², over the root of a
    /// quadratic: what is found differentiates back to itself.
    #[test]
    fn rationalized_roots_differentiate_back(
        a in -3i32..=3, b in -3i32..=3, c in -2i32..=2, d in -3i32..=3,
        p in -3i32..=3, q in 1i32..=3, form in 0usize..5, x in -3.0f64..3.0,
    ) {
        if c == 0 && d == 0 {
            return Ok(()); // a division by 0
        }
        let root = format!("sqrt((({a})*x + ({b}))/(({c})*x + ({d})))");
        let text = match form {
            0 => root,
            1 => format!("1/({q} + {root})"),
            2 => format!("(x + ({p}))/({q} + {root})"),
            3 => format!("1/((x^2 + {q})*sqrt(({a})*x^2 + ({b})))"),
            _ => format!("(x^2 + ({p}))/((x^2 + {q})*sqrt(({a})*x^2 + ({b})))"),
        };
        let Ok(f) = parse(&text) else { return Ok(()) };
        let Ok(found) = mathcore::antiderivative(&f, "x") else { return Ok(()) };
        let found = found.result;
        let expected = compile(&f, &["x"]).unwrap().eval(&[x]);
        let got = compile(&diff(&found, "x").unwrap(), &["x"]).unwrap().eval(&[x]);
        // near the ends of the domain the answer's terms are huge and cancel
        let near = compile(&f, &["x"]).unwrap().eval(&[x + 0.02]) + compile(&f, &["x"]).unwrap().eval(&[x - 0.02]);
        if !(expected.is_finite() && near.is_finite() && expected.abs() < 30.0) {
            return Ok(()); // outside the domain, or beside its end
        }
        prop_assert!((got - expected).abs() <= 1e-5 * (1.0 + expected.abs()), "{} → {}: {} vs {}", text, found, got, expected);
    }
}

// ---- What C4n left (c4-solving.md, "What C4n left") ----

/// Solve `text` = 0: every listed root and family member (n = −30..=30) makes it hold, and
/// when nothing is left unsolved, every root in [−7, 7] that a scan finds (a change of sign
/// between two points where it's small) is listed. `planted` are roots it must list.
fn solve_lists_the_roots(text: &str, planted: &[f64]) -> Result<(), TestCaseError> {
    let f = parse(text).unwrap();
    let answer = solve_equation(&f, &Expr::int(0), "x");
    // "can't tell" claims nothing
    if matches!(answer, Ok(mathcore::Verdict::CantTell(_))) {
        return Ok(());
    }
    let found = common::solutions(answer, "x");
    let held = common::roots_hold(&found, &f);
    prop_assert!(held.is_ok(), "{text}: {found}: {held:?}");
    if found.everything.is_some() {
        return Ok(());
    }
    let values: Vec<f64> = common::root_values(&found, 30, false).into_iter().map(|(_, v)| v).collect();
    let spans = common::span_values(&found);
    let listed = |x: f64, within: f64| {
        values.iter().any(|v| (v - x).abs() < within * (1.0 + x.abs()))
            || spans.iter().any(|(lo, hi)| lo - within <= x && x <= hi + within)
    };
    for &x in planted {
        prop_assert!(listed(x, 1e-6), "{text}: {found} misses the planted {x}");
    }
    if !found.unsolved.is_empty() {
        return Ok(());
    }
    let g = compile(&f, &["x"]).unwrap();
    let step = 14.0 / 4001.0;
    for i in 0..4001 {
        let (mut lo, mut hi) = (-7.0 + f64::from(i) * step, -7.0 + f64::from(i + 1) * step);
        let (a, b) = (g.eval(&[lo]), g.eval(&[hi]));
        if a.is_nan() || b.is_nan() || a.signum() == b.signum() {
            continue;
        }
        for _ in 0..60 {
            let mid = (lo + hi) / 2.0;
            if g.eval(&[mid]).signum() == a.signum() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        // not a pole
        if g.eval(&[lo]).abs() < 1e-6 {
            // the scan finds a triple root only to about its cube root of the rounding
            prop_assert!(listed(lo, 1e-4), "{text}: {found} misses {lo}");
        }
    }
    Ok(())
}

proptest! {
    /// Bases that are powers of one number: planted as a polynomial in 2^x, written with
    /// 2^x, 4^x and 8^x.
    #[test]
    fn solve_finds_planted_roots_in_powers_of_two(
        roots in prop::collection::btree_set(-2i64..5, 1..4),
        other in -3i64..4,
    ) {
        let roots: Vec<i64> = roots.into_iter().collect();
        // t = 2^x at 2^r, and one more t that may be negative
        let mut ts: Vec<i64> = roots.iter().map(|r| 1i64 << (r + 2)).collect();
        ts.push(other);
        let c = with_roots(&ts);
        // t stands for 4·2^x = 2^(x+2)
        let name = ["1", "2^(x+2)", "4^(x+2)", "8^(x+2)", "4^(x+2)*4^(x+2)"];
        let text = written(&c, |i| name[i].to_string());
        let planted: Vec<f64> = roots.iter().map(|r| *r as f64).collect();
        solve_lists_the_roots(&text, &planted)?;
    }

    /// A polynomial in tan(x) or ln(x) with planted values.
    #[test]
    fn solve_finds_planted_roots_in_tan_and_ln(
        ts in prop::collection::btree_set(-3i64..4, 1..4),
        tan in any::<bool>(),
    ) {
        let ts: Vec<i64> = ts.into_iter().collect();
        let name = if tan { "tan(x)" } else { "ln(x)" };
        let text = written(&with_roots(&ts), |i| format!("{name}^{i}"));
        let planted: Vec<f64> = ts.iter().map(|&t| if tan { (t as f64).atan() } else { (t as f64).exp() }).collect();
        solve_lists_the_roots(&text, &planted)?;
    }

    /// Sines and cosines of several multiples of x: what holds is listed.
    #[test]
    fn solve_lists_every_root_of_multiple_angles(
        k in 2i64..5,
        (a, b) in (-2i64..3, -2i64..3),
        (first, second) in (any::<bool>(), any::<bool>()),
        c in -1i64..2,
    ) {
        let name = |sine: bool| if sine { "sin" } else { "cos" };
        let text = format!("({a})*{}({k}*x) + ({b})*{}(x) + ({c})", name(first), name(second));
        solve_lists_the_roots(&text, &[])?;
        // all in cos(x) is one polynomial: never "can't tell"
        if !first && !second {
            let answer = solve_equation(&parse(&text).unwrap(), &Expr::int(0), "x");
            prop_assert!(!matches!(answer, Ok(mathcore::Verdict::CantTell(_))), "{text}");
        }
    }

    /// Two factors in different multiples of x.
    #[test]
    fn solve_lists_every_root_of_two_waves(
        (j, k) in (1i64..4, 1i64..4),
        (first, second) in (any::<bool>(), any::<bool>()),
        (p, q) in (-1i64..2, -1i64..2),
    ) {
        let name = |sine: bool| if sine { "sin" } else { "cos" };
        let text = format!("({}({j}*x) - ({p}))*({}({k}*x) - ({q})/2)", name(first), name(second));
        solve_lists_the_roots(&text, &[])?;
    }

    /// a·sin(x) + b·cos(x) = c.
    #[test]
    fn solve_lists_every_root_of_a_sin_and_a_cos(
        a in prop::sample::select(vec![-5i64, -4, -3, -2, -1, 1, 2, 3, 4, 5]),
        b in prop::sample::select(vec![-5i64, -4, -3, -2, -1, 1, 2, 3, 4, 5]),
        c in -7i64..8,
    ) {
        let text = format!("({a})*sin(x) + ({b})*cos(x) - ({c})");
        solve_lists_the_roots(&text, &[])?;
        let f = parse(&text).unwrap();
        let found = common::solutions(solve_equation(&f, &Expr::int(0), "x"), "x");
        prop_assert_eq!(found.families.is_empty(), c * c > a * a + b * b, "{}: {}", text, found);
        // c = 0 is tan(x) = −b/a, one family of period π
        let families = if c == 0 { 1 } else if c * c < a * a + b * b { 2 } else { usize::from(c * c == a * a + b * b) };
        prop_assert_eq!(found.families.len(), families, "{}: {}", text, found);
    }

    /// Factors in x, ln, e^x, sin with planted roots.
    #[test]
    fn solve_finds_planted_roots_in_products(
        parts in prop::sample::subsequence(
            vec![("x", Some(0.0)), ("x - 2", Some(2.0)), ("ln(x) - 1", Some(std::f64::consts::E)),
                 ("e^x - 3", Some(1.098_612_288_668_109_8)), ("sin(x)", None), ("ln(x)", Some(1.0)),
                 ("x + 3", Some(-3.0)), ("cos(x) - 1", None), ("e^x + 1", None)],
            2..4,
        ),
    ) {
        let text: Vec<String> = parts.iter().map(|(p, _)| format!("({p})")).collect();
        let text = text.join("*");
        // a root of one factor where the whole is defined
        let ln = text.contains("ln(x)");
        let planted: Vec<f64> = parts.iter().filter_map(|(_, r)| *r).filter(|&r| !ln || r > 0.0).collect();
        solve_lists_the_roots(&text, &planted)?;
    }

    /// g(x^k) for a g of degree 2 or 3.
    #[test]
    fn solve_finds_the_roots_of_a_polynomial_in_a_power(
        (low, middle, high) in (1i64..7, prop::collection::vec(-6i64..7, 1..3), 1i64..7),
        (below, above) in (any::<bool>(), any::<bool>()),
        k in 2usize..5,
    ) {
        let c: Vec<i64> = [vec![if below { -low } else { low }], middle, vec![if above { -high } else { high }]]
            .concat();
        let text = written(&c, |i| format!("x^{}", i * k));
        // (g(x^k) may split into factors that are no polynomial in a power: listed unsolved)
        solve_lists_the_roots(&text, &[])?;
    }
}

proptest! {
    /// Logs of numbers beside other factors (x·ln 2 + x·ln 3 = x·ln 6), and logs below 1
    /// turned over (ln(1/3) = −ln 3): the same value, no log of a number below 1 left, at
    /// most one log for each set of other factors, and simplifying again changes nothing.
    #[test]
    fn logs_beside_other_factors_keep_the_value(
        terms in prop::collection::vec((-6i32..=6, 1i32..=4, 1i32..=30, 1i32..=30, 0usize..6), 1..7),
        x in 0.3f64..2.5,
        y in 0.3f64..2.5,
    ) {
        const OTHERS: [&str; 6] = ["1", "x", "x*y", "pi", "sin(x)", "(x + 1)/y"];
        let others = [1.0, x, x * y, std::f64::consts::PI, x.sin(), (x + 1.0) / y];
        let text = terms
            .iter()
            .map(|(a, b, p, q, i)| format!("({a}/{b})*({})*ln({p}/{q})", OTHERS[*i]))
            .collect::<Vec<_>>()
            .join(" + ");
        let sizes: Vec<f64> = terms
            .iter()
            .map(|&(a, b, p, q, i)| f64::from(a) / f64::from(b) * others[i] * (f64::from(p) / f64::from(q)).ln())
            .collect();
        let (expected, scale) = (sizes.iter().sum::<f64>(), sizes.iter().map(|t| t.abs()).sum::<f64>());
        let once = simplify(&parse(&text).unwrap()).expr;
        let found = compile(&once, &["x", "y"]).unwrap().eval(&[x, y]);
        prop_assert!((found - expected).abs() <= 1e-9 * (1.0 + scale), "{} → {}: {} vs {}", text, once, found, expected);
        prop_assert!(!once.to_string().contains("ln(1/"), "{} → {}", text, once);
        prop_assert_eq!(&simplify(&once).expr, &once, "{}", text);
    }

    /// A whole number prints as its digits or, when it's round, in scientific notation, never
    /// longer than its digits; and it reads back as itself.
    #[test]
    fn whole_numbers_print_in_full_or_round(n in any::<i128>(), zeros in 0u32..40) {
        let lead = if n % 1_000_000 == 0 { 7 } else { n % 1_000_000 };
        for digits in [n.to_string(), format!("{lead}{}", "0".repeat(zeros as usize))] {
            let printed = simplify(&parse(&digits).unwrap()).expr.to_string();
            let trailing = digits.len() - digits.trim_end_matches('0').len();
            let whole = digits.trim_start_matches('-').len();
            let short = whole > 16 && 2 * trailing > whole;
            prop_assert_eq!(printed == digits, !short, "{} printed as {}", digits, printed);
            prop_assert!(printed.len() <= digits.len());
            prop_assert_eq!(simplify(&parse(&printed).unwrap()).expr.to_string(), printed);
        }
    }
}

// ---- the evaluator over the complex numbers (docs/design/complex.md) --------------------

/// `text` in z and w, compiled over the complex numbers.
fn over_c(text: &str) -> mathcore::CompiledComplex {
    mathcore::compile_complex(&parse(text).unwrap(), &["z", "w"]).unwrap()
}

/// A complex number with parts that keep exp and the powers in range.
fn complex_point() -> impl Strategy<Value = mathcore::Complex> {
    (-3.0f64..3.0, -3.0f64..3.0).prop_map(|(re, im)| mathcore::Complex { re, im })
}

fn modulus(z: mathcore::Complex) -> f64 {
    z.re.hypot(z.im)
}

proptest! {
    /// The identities of the principal branches, at any point.
    #[test]
    fn complex_identities(z in complex_point(), w in complex_point()) {
        prop_assume!(modulus(z) > 0.05 && modulus(w) > 0.05);
        let same = |a: &str, b: &str| -> Result<(), TestCaseError> {
            let (x, y) = (over_c(a).eval(&[z, w]), over_c(b).eval(&[z, w]));
            let off = modulus(mathcore::Complex { re: x.re - y.re, im: x.im - y.im });
            prop_assert!(off <= 1e-8 * (1.0 + modulus(x)), "{} = {:?}, {} = {:?} at {:?}, {:?}", a, x, b, y, z, w);
            Ok(())
        };
        same("e^ln(z)", "z")?;
        same("sqrt(z)^2", "z")?;
        same("cbrt(z)^3", "z")?;
        same("abs(z*w)", "abs(z)*abs(w)")?;
        same("e^(i*z)", "cos(z) + i*sin(z)")?;
        same("sin(z)^2 + cos(z)^2", "1")?;
        same("cosh(z)^2 - sinh(z)^2", "1")?;
        same("tan(z)*cos(z)", "sin(z)")?;
        same("tanh(z)*cosh(z)", "sinh(z)")?;
        same("z^3", "z*z*z")?;
        same("z^(-2)", "1/(z*z)")?;
        same("sin(asin(z))", "z")?;
        same("cos(acos(z))", "z")?;
        same("tan(atan(z))", "z")?;
        same("sinh(asinh(z))", "z")?;
        same("cosh(acosh(z))", "z")?;
        same("tanh(atanh(z))", "z")?;
        same("sec(asec(z))", "z")?;
        same("coth(acoth(z))", "z")?;
    }

    /// Away from the branch cuts the functions are differentiable: the difference quotient
    /// along i is i times the one along 1 (Cauchy–Riemann), and both are `diff`'s formula
    /// (but acosh's, 1/√(z² − 1), which is the derivative only where Re z > 0).
    #[test]
    fn complex_functions_satisfy_cauchy_riemann(
        z in (0.1f64..2.0, 0.1f64..2.0, any::<bool>(), any::<bool>()),
        f in prop::sample::select(vec![
            "sin(z)", "cos(z)", "tan(z)", "sinh(z)", "cosh(z)", "tanh(z)", "e^z", "ln(z)", "sqrt(z)",
            "asin(z)", "acos(z)", "atan(z)", "asinh(z)", "acosh(z)", "atanh(z)", "z^z", "1/(z^2 + 4i)",
        ]),
    ) {
        // the cuts are on the axes: keep off them
        let z = mathcore::Complex {
            re: if z.2 { z.0 } else { -z.0 },
            im: if z.3 { z.1 } else { -z.1 },
        };
        let value = over_c(f);
        let at = |dre: f64, dim: f64| value.eval(&[mathcore::Complex { re: z.re + dre, im: z.im + dim }, z]);
        let h = 1e-6;
        let (e, w, n, s) = (at(h, 0.0), at(-h, 0.0), at(0.0, h), at(0.0, -h));
        let along_re = mathcore::Complex { re: (e.re - w.re) / (2.0 * h), im: (e.im - w.im) / (2.0 * h) };
        let along_im = mathcore::Complex { re: (n.im - s.im) / (2.0 * h), im: -(n.re - s.re) / (2.0 * h) };
        let d = mathcore::compile_complex(&diff(&parse(f).unwrap(), "z").unwrap(), &["z"]).unwrap().eval(&[z]);
        let scale = 1.0 + modulus(d);
        let d = if f == "acosh(z)" && z.re < 0.0 { along_re } else { d };
        for quotient in [along_re, along_im] {
            let off = modulus(mathcore::Complex { re: quotient.re - d.re, im: quotient.im - d.im });
            prop_assert!(off <= 1e-4 * scale, "{} at {:?}: {:?}, not {:?}", f, z, quotient, d);
        }
    }

    /// At real inputs the complex evaluator gives the real one's answer, to the bit,
    /// wherever that one has a finite answer.
    #[test]
    fn complex_evaluator_agrees_on_the_real_line(
        e in expr(),
        x in -5.0f64..5.0,
        y in -5.0f64..5.0,
    ) {
        let names: Vec<String> = free_vars(&e).into_iter().collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let Ok(real) = compile(&e, &names) else { return Ok(()) };
        // an i under |…| is worked out by the complex evaluator itself
        if mathcore::mentions(&e, Constant::I) || real.cost() > 1e5 {
            return Ok(());
        }
        let args: Vec<f64> = (0..names.len()).map(|k| if k % 2 == 0 { x } else { y }).collect();
        let expected = real.eval(&args);
        if !expected.is_finite() {
            return Ok(());
        }
        let complex: Vec<_> = args.iter().map(|&re| mathcore::Complex { re, im: 0.0 }).collect();
        let found = mathcore::compile_complex(&e, &names).unwrap().eval(&complex);
        prop_assert!(found.im == 0.0 && found.re == expected, "{}: {:?}, not {}", e, found, expected);
    }
}

// V2: planted zeros of two equations are all found, each in its own box.
proptest_divided! { 16;
    #[test]
    fn planted_zeros_in_the_plane_are_all_proven(
        a in prop::collection::btree_set(-12i64..=12, 1..4),
        b in prop::collection::btree_set(-12i64..=12, 1..4),
        shift in -20i64..=20,
        tilt in -2i64..=2,
    ) {
        // f = Π (x − a/3), times sin(x − s) sometimes; g = Π (y − x·tilt/8 − b/3)
        let third = |n: i64| format!("({n}/3)");
        let mut f: Vec<String> = a.iter().map(|&n| format!("(x - {})", third(n))).collect();
        let wave = f64::from(i32::try_from(shift).unwrap()) / 7.0;
        let mut xs: Vec<f64> = a.iter().map(|&n| n as f64 / 3.0).collect();
        if shift != 0 {
            f.push(format!("sin(x - {shift}/7)"));
            let waves: Vec<f64> = (-3..=3).map(|k| wave + f64::from(k) * std::f64::consts::PI)
                .filter(|v| v.abs() < 6.0)
                .collect();
            // apart from the other factor's zeros, and from the edge
            prop_assume!(waves.iter().all(|w| (6.0 - w.abs()) > 0.01 && xs.iter().all(|x| (x - w).abs() > 0.02)));
            xs.extend(waves);
        }
        let g: Vec<String> =
            b.iter().map(|&n| format!("(y - x*({tilt}/8) - {})", third(n))).collect();
        let (f, g) = (parse(&f.join("*")).unwrap(), parse(&g.join("*")).unwrap());
        let mut planted = Vec::new();
        for &x in &xs {
            for &n in &b {
                planted.push([x, n as f64 / 3.0 + x * tilt as f64 / 8.0]);
            }
        }
        // the box is wide enough in y for every one
        let side = |n: i64| Interval::new(Rational::integer(-i128::from(n)), Rational::integer(n.into())).unwrap();
        let range = [side(6), side(7)];
        let boxes = zeros_in([&f, &g], ["x", "y"], None, &range, &range, &[]);
        let boxes = boxes.map_err(|why| TestCaseError::fail(format!("{f}, {g}: {why}")))?;
        prop_assert_eq!(boxes.len(), planted.len(), "{}, {}: {:?}", f, g, boxes);
        for p in &planted {
            let holds = boxes.iter().filter(|held| {
                (0..2).all(|i| held[i].lo().to_f64() - 1e-9 <= p[i] && p[i] <= held[i].hi().to_f64() + 1e-9)
            });
            prop_assert_eq!(holds.count(), 1, "{}, {}: {:?} in {:?}", f, g, p, boxes);
        }
    }
}

// ---- integrals improper at an end (cas/integrate/ends.rs) ----

/// A planted term (c/1)·t^(n/d)·ln(t)^k·(g₀ + g₁t + g₂t²).
type Planted = (i32, i32, i32, u32, [i32; 3]);

fn planted_term() -> impl Strategy<Value = Planted> {
    let c = prop_oneof![-3i32..0, 1i32..4];
    (c, -4i32..5, prop_oneof![Just(1i32), Just(1), Just(2), Just(3)], 0u32..3, [-2i32..3, -2i32..3, -2i32..3])
}

proptest_divided! { 16;
    /// F is planted, f = F′, and ∫₀¹ f is F(1) − lim F at 0: a value, or divergence. Where
    /// the exact way answers it must say which, with the planted value.
    #[test]
    fn improper_integrals_match_a_planted_antiderivative(terms in prop::collection::vec(planted_term(), 1..3)) {
        let text = terms
            .iter()
            .map(|(c, n, d, k, g)| format!("{c}*t^({n}/{d})*ln(t)^{k}*({} + {}*t + {}*t^2)", g[0], g[1], g[2]))
            .collect::<Vec<_>>()
            .join(" + ");
        let planted = parse(&text).unwrap();
        // the monomials of F, alike ones added: (exponent in sixths, power of ln) → coefficient
        let mut monomials = std::collections::BTreeMap::<(i32, u32), i32>::new();
        for (c, n, d, k, g) in &terms {
            for (j, gj) in g.iter().enumerate() {
                *monomials.entry((n * (6 / d) + 6 * i32::try_from(j).unwrap(), *k)).or_insert(0) += c * gj;
            }
        }
        monomials.retain(|_, c| *c != 0);
        let diverges = monomials.keys().any(|&(e, k)| e < 0 || (e == 0 && k > 0));
        let limit = f64::from(monomials.get(&(0, 0)).copied().unwrap_or(0));
        let at_one: i32 = monomials.iter().filter(|((_, k), _)| *k == 0).map(|(_, c)| *c).sum();
        let f = simplify(&diff(&planted, "t").unwrap()).expr;
        let bound = |n: i32| Expr::int(i64::from(n));
        match mathcore::definite(&f, "t", &bound(0), &bound(1)) {
            mathcore::Verdict::Found(found) => {
                prop_assert!(!diverges, "∫ {}: {} though F = {} diverges", f, found.value, text);
                let value = compile(&found.value, &[]).unwrap().eval(&[]);
                let expected = f64::from(at_one) - limit;
                prop_assert!((value - expected).abs() <= 1e-9 * (1.0 + expected.abs()), "∫ {}: {} vs {}", f, value, expected);
                // and against the integrand, away from the end
                let part = Expr::Integrate {
                    f: Box::new(f.clone()),
                    var: Var::literal("t"),
                    lo: Box::new(parse("1/4").unwrap()),
                    hi: Box::new(bound(1)),
                };
                let numeric = compile(&part, &[]).unwrap().eval(&[]);
                let near = compile(&planted, &["t"]).unwrap().eval(&[0.25]) - limit;
                prop_assert!((value - numeric - near).abs() <= 1e-7 * (1.0 + value.abs() + numeric.abs()), "∫ {}", f);
            }
            mathcore::Verdict::None(proof) => {
                prop_assert!(diverges, "∫ {}: {} though F = {} converges", f, proof, text);
            }
            mathcore::Verdict::CantTell(_) => {}
        }
    }
}

// ---- solve: a written range, and the newer ways (c4-solving.md) ----

/// `solve(text)`, printed.
fn solve_text(text: &str) -> String {
    mathcore::solve_with(text, &Definitions::default()).unwrap().to_string()
}

proptest_divided! { 16;
    /// The roots listed in a written range are the planted ones in it, the ends counting.
    #[test]
    fn a_written_range_keeps_exactly_the_roots_in_it(
        roots in prop::collection::btree_set(-9i64..10, 1..4),
        lo in -10i64..10,
        width in 1i64..12,
    ) {
        let product: Vec<String> = roots.iter().map(|r| format!("(x - ({r}))")).collect();
        let hi = lo + width;
        let said = solve_text(&format!("solve({} = 0, x, {lo}, {hi})", product.join("*")));
        let inside: Vec<String> =
            roots.iter().filter(|r| (lo..=hi).contains(r)).map(|r| format!("x = {r}")).collect();
        let expected = if inside.is_empty() {
            format!("no roots in {lo} ≤ x ≤ {hi}")
        } else {
            inside.join(" or ")
        };
        prop_assert_eq!(said, expected);
    }

    /// A family's members in a range: as many as a count by numbers finds, each once.
    #[test]
    fn a_family_in_a_range_gives_each_member_once(k in 1i64..6, lo in -5i64..5, width in 1i64..8) {
        let hi = lo + width;
        let said = solve_text(&format!("solve(sin({k}*x) = 0, x, {lo}, {hi})"));
        // πn/k in [lo, hi]; π is irrational, so only n = 0 sits on an end
        let count = (-200i64..=200)
            .filter(|&n| {
                let x = std::f64::consts::PI * n as f64 / k as f64;
                (lo as f64..=hi as f64).contains(&x)
            })
            .count();
        let listed = if said.starts_with("no roots") { 0 } else { said.split(" or ").count() };
        prop_assert_eq!(listed, count, "{}", said);
    }

    /// A sum that rises has the planted root and no other.
    #[test]
    fn a_rising_sum_gives_its_planted_root(a in 2i64..6, b in 2i64..6, n in 0u32..4) {
        let d = a.pow(n) + b.pow(n);
        // one base written two ways is a polynomial in a power, which has its own method
        prop_assert_eq!(solve_text(&format!("solve({a}^x + {b}^x = {d}, x)")), format!("x = {n}"));
    }

    /// ln(x) + ln(x + k) = ln(p·(p + k)) has x = p: the other root of the product is negative.
    #[test]
    fn gathered_logs_give_the_planted_root(p in 1i64..20, k in 1i64..20) {
        let said = solve_text(&format!("solve(ln(x) + ln(x + {k}) = ln({}), x)", p * (p + k)));
        prop_assert_eq!(said, format!("x = {p}"));
    }

    /// |x − a| = m·x + c against the two lines, each on its own side of a.
    #[test]
    fn absolute_values_split_by_sign(a in -9i64..10, m in 2i64..6, c in -30i64..31) {
        let said = solve_text(&format!("solve(abs(x - ({a})) = {m}*x + ({c}), x)"));
        // x ≥ a: x − a = mx + c; x < a: a − x = mx + c
        let right = Rational::new(i128::from(-a - c), i128::from(m - 1)).unwrap();
        let left = Rational::new(i128::from(a - c), i128::from(m + 1)).unwrap();
        let end = Rational::integer(i128::from(a));
        let mut roots = Vec::new();
        if left < end {
            roots.push(left);
        }
        if right >= end {
            roots.push(right);
        }
        roots.sort();
        let found = mathcore::solve_with(
            &format!("solve(abs(x - ({a})) = {m}*x + ({c}), x)"),
            &Definitions::default(),
        );
        let values: Vec<Rational> = match common::equation_of(&found, "x") {
            Some(s) => s.roots.iter().map(|r| Canon::of(r).unwrap().to_expr().unwrap()).map(|r| {
                match simplify(&r).expr {
                    Expr::Num(Number::Exact(q)) => q,
                    other => panic!("{other} from {said}"),
                }
            }).collect(),
            None => Vec::new(),
        };
        prop_assert_eq!(values, roots, "{}", said);
    }

    /// The roots a complex quadratic lists make it hold.
    #[test]
    fn complex_quadratic_roots_hold(
        (a, b, c, d) in (-9i64..10, -9i64..10, -9i64..10, -9i64..10),
    ) {
        prop_assume!(b != 0 || d != 0);
        let equation = format!("x^2 + ({a} + ({b})*i)*x + ({c} + ({d})*i)");
        let found = mathcore::solve_with(&format!("solve({equation} = 0, x)"), &Definitions::default());
        let solutions = common::equation_of(&found, "x").expect("a quadratic has roots");
        let listed: Vec<&Expr> = solutions.roots.iter().chain(&solutions.non_real).collect();
        prop_assert!(!listed.is_empty() && listed.len() <= 2);
        for root in listed {
            let at_root = mathcore::substitute(&parse(&equation).unwrap(), "x", root).unwrap();
            let value = mathcore::compile_complex(&at_root, &[]).unwrap().eval(&[]);
            prop_assert!(value.re.hypot(value.im) < 1e-9, "{}: {} gives {:?}", equation, root, value);
        }
    }
}

// ---- a map over a real grid (maps/diagram.rs) ----

proptest! {
    /// The diagram's dots are each point's own run from step `skip` on, and it counts the
    /// runs that end early.
    #[test]
    fn a_diagram_is_every_points_orbit(
        lo in -1.0..3.0f64,
        width in 0.1..2.0f64,
        n in 2usize..12,
        x0 in -1.0..1.5f64,
        steps in 1usize..40,
        skip in 0usize..40,
    ) {
        let skip = skip % steps;
        let defs = |lines: &[String]| {
            let read: Vec<_> = lines.iter().map(|l| mathcore::parse_definition(l).unwrap()).collect();
            mathcore::Definitions::new(&read).unwrap()
        };
        let grid = defs(&[format!("r = grid({lo}, {}, {n})", lo + width)]);
        let row = "x -> r*x*(1 - x) {-1 <= x <= 1}";
        let map = mathcore::parse_map_with(row, &grid).unwrap();
        let run = mathcore::parse_run_with(&map, &format!("{x0} steps {steps} skip {skip}"), &grid).unwrap();
        let mut dots = Vec::new();
        let early = run.diagram().unwrap().walk(|r, x| dots.push((r, x)));
        let (mut wanted, mut ended) = (Vec::new(), 0);
        let points = grid.grid("r").unwrap();
        for i in 0..points.across() {
            let r = points.point(i, 0)[0];
            let one = defs(&[format!("r = {r}")]);
            let map = mathcore::parse_map_with(row, &one).unwrap();
            let single = mathcore::parse_run_with(&map, &format!("{x0} steps {steps}"), &one).unwrap();
            let orbit = single.orbit();
            ended += usize::from(orbit.len() <= steps);
            wanted.extend(orbit.iter().skip(skip).map(|&x| (r, x)));
        }
        prop_assert_eq!(dots.len(), wanted.len());
        prop_assert_eq!(early, ended);
        for (a, b) in dots.iter().zip(&wanted) {
            // the one run has r written in exactly, the other reads it: a rounding apart at
            // most on the way, which chaos hasn't the steps to grow far
            prop_assert_eq!(a.0, b.0);
            prop_assert!((a.1 - b.1).abs() <= 1e-3, "{:?} {:?}", a, b);
        }
    }
}

proptest! {
    /// A value over a grid is its formula at each point, with constants written out.
    #[test]
    fn a_value_over_a_grid_is_the_formula_at_each_point(
        a in -3i32..4, b in -3i32..4, x in -2.0..2.0f64, y in -2.0..2.0f64,
    ) {
        let lines = [
            format!("a = {a}"),
            "c = grid(-2 - 2i, 2 + 2i, 9)".to_string(),
            format!("u = c^2 + a*c + {b}"),
            "w = u/(c - 3) + exp(u)".to_string(),
        ];
        let read: Vec<_> = lines.iter().map(|l| mathcore::parse_definition(l).unwrap()).collect();
        let defs = mathcore::Definitions::new(&read).unwrap();
        let coloring = mathcore::coloring_of("w", &defs).unwrap().unwrap();
        let [re, im] = coloring.at([x, y]);
        let z = mathcore::Complex { re: x, im: y };
        let real = |v: i32| mathcore::Complex { re: f64::from(v), im: 0.0 };
        let u = z * z + real(a) * z + real(b);
        let written = mathcore::compile_complex(&parse("q/(z - 3) + exp(q)").unwrap(), &["q", "z"]).unwrap();
        let want = written.eval(&[u, z]);
        prop_assert!((re - want.re).hypot(im - want.im) <= 1e-9 * (1.0 + want.re.hypot(want.im)));
    }
}

// Definite integrals across singularities and jumps (cas/integrate/pieces.rs): an exact
// answer agrees with a quadrature of each piece between the integers, where every point of
// these integrands is, and "diverges" is said exactly of those with a pole in [a, b].

/// ∫ f from a to b by the tanh-sinh rule, for an f smooth between them.
fn tanh_sinh(f: &mathcore::Compiled, a: f64, b: f64) -> f64 {
    let step = 1.0 / 64.0;
    let mut sum = 0.0;
    for k in -320..=320 {
        let s = f64::from(k) * step;
        let u = std::f64::consts::FRAC_PI_2 * s.sinh();
        let weight = std::f64::consts::FRAC_PI_2 * s.cosh() / u.cosh().powi(2);
        let from_end = (b - a) / (1.0 + (2.0 * u.abs()).exp());
        let x = if u < 0.0 { a + from_end } else { b - from_end };
        if x != a && x != b {
            sum += weight * f.eval(&[x]);
        }
    }
    sum * step * (b - a) / 2.0
}

/// A term with its point at the integer c, and whether it has a pole there.
fn term_across(kind: u8, k: i32, c: i32) -> (String, bool) {
    let u = format!("(t - ({c}))");
    let text = match kind {
        0 => format!("{k}*abs{u}"),
        1 => format!("{k}*floor{u}*t"),
        2 => format!("{k}*sign{u}*t^2"),
        3 => format!("{k}/sqrt(abs{u})"),
        4 => format!("{k}*ln(abs{u})"),
        5 => format!("{k}/(2 + cos(t + {c}))"),
        6 => format!("{k}*abs(t^2 - ({})) + floor(t)", c * c),
        7 => format!("{k}/{u}^2"),
        _ => format!("{k}/{u}"),
    };
    (text, kind >= 7)
}

proptest_divided! { 16;
    #[test]
    fn a_split_integral_is_the_sum_of_its_pieces(
        first in (0u8..9, 1i32..=3, -2i32..=2),
        second in (0u8..7, 1i32..=3, -2i32..=2),
        a in -3i32..=3, b in -3i32..=3,
    ) {
        prop_assume!(a != b);
        let (one, pole) = term_across(first.0, first.1, first.2);
        let (two, _) = term_across(second.0, second.1, second.2);
        let f = parse(&format!("{one} + {two}")).unwrap();
        let diverges = pole && (a.min(b)..=a.max(b)).contains(&first.2);
        match mathcore::definite(&f, "t", &Expr::int(i64::from(a)), &Expr::int(i64::from(b))) {
            mathcore::Verdict::Found(found) => {
                prop_assert!(!diverges, "∫ {} from {} to {} = {}", f, a, b, found.value);
                let value = compile(&found.value, &[]).unwrap().eval(&[]);
                let compiled = compile(&f, &["t"]).unwrap();
                let step = if a < b { 1 } else { -1 };
                let numeric: f64 = (0..(b - a).abs())
                    .map(|i| tanh_sinh(&compiled, f64::from(a + step * i), f64::from(a + step * (i + 1))))
                    .sum();
                prop_assert!((value - numeric).abs() <= 1e-6 * (1.0 + numeric.abs()), "∫ {} from {} to {}: {} = {} vs {}", f, a, b, found.value, value, numeric);
            }
            mathcore::Verdict::None(proof) => prop_assert!(diverges, "∫ {} from {} to {}: {}", f, a, b, proof),
            mathcore::Verdict::CantTell(_) => {}
        }
    }
}

// Definite integrals to inf (cas/integrate/ends/infinity.rs): an exact answer agrees with a
// quadrature of the range mapped onto a finite one, and "diverges" is said exactly of the
// sums with a term that has no integral there (every term's sign is positive).

/// ∫ f from a to ∞: t = a + w/(1 − w), by the tanh-sinh rule in w.
fn to_infinity(f: &mathcore::Compiled, a: f64) -> f64 {
    let step = 1.0 / 64.0;
    let mut sum = 0.0;
    for k in -320..=320 {
        let s = f64::from(k) * step;
        let v = std::f64::consts::FRAC_PI_2 * s.sinh();
        let weight = std::f64::consts::FRAC_PI_2 * s.cosh() / v.cosh().powi(2);
        let short = 1.0 / (1.0 + (2.0 * v.abs()).exp());
        let (w, left) = if v < 0.0 { (short, 1.0 - short) } else { (1.0 - short, short) };
        let term = weight * 0.5 / (left * left) * f.eval(&[a + w / left]);
        if term.is_finite() {
            sum += term;
        }
    }
    sum * step
}

/// A term, and whether it has no integral out to ∞ (from 0 or past it).
fn term_to_infinity(kind: u8, k: i32, c: i32) -> (String, bool) {
    let text = match kind {
        0 => format!("{k}*t^{c}*e^(-t)"),
        1 => format!("{k}/(t + {c})^2"),
        2 => format!("{k}*e^(-{c}*t)*sin(t)^2"),
        3 => format!("{k}/(t^2 + {c})"),
        4 => format!("{k}/((t + {c})*(t + {c} + 1))"),
        5 => format!("{k}*e^(-abs(t - {c}))"),
        6 => format!("{k}*e^(-(t - {c})^2)"),
        7 => format!("{k}/(t + {c})"),
        _ => format!("{k}*t^{c}"),
    };
    (text, kind >= 7)
}

proptest_divided! { 16;
    #[test]
    fn an_integral_to_infinity_is_right_or_undecided(
        first in (0u8..9, 1i32..=3, 1i32..=3),
        second in (0u8..9, 1i32..=3, 1i32..=3),
        a in 0i32..=3,
    ) {
        let (one, bad_one) = term_to_infinity(first.0, first.1, first.2);
        let (two, bad_two) = term_to_infinity(second.0, second.1, second.2);
        let f = parse(&format!("{one} + {two}")).unwrap();
        let diverges = bad_one || bad_two;
        let inf = Expr::Const(Constant::Inf);
        match mathcore::definite(&f, "t", &Expr::int(i64::from(a)), &inf) {
            mathcore::Verdict::Found(found) => {
                prop_assert!(!diverges, "∫ {} from {} = {}", f, a, found.value);
                let value = compile(&found.value, &[]).unwrap().eval(&[]);
                // split at the kinks of e^(−|t − c|)
                let compiled = compile(&f, &["t"]).unwrap();
                let mut ends: Vec<i32> = [first, second].iter().filter(|term| term.0 == 5 && term.2 > a).map(|term| term.2).collect();
                ends.insert(0, a);
                ends.sort_unstable();
                let near: f64 = ends.windows(2).map(|w| tanh_sinh(&compiled, f64::from(w[0]), f64::from(w[1]))).sum();
                let numeric = near + to_infinity(&compiled, f64::from(ends[ends.len() - 1]));
                prop_assert!((value - numeric).abs() <= 1e-6 * (1.0 + numeric.abs()), "∫ {} from {}: {} = {} vs {}", f, a, found.value, value, numeric);
            }
            mathcore::Verdict::None(proof) => prop_assert!(diverges, "∫ {} from {}: {}", f, a, proof),
            mathcore::Verdict::CantTell(_) => {}
        }
    }
}

proptest! {
    /// u^(1/2) and sqrt(u) are one form, and so are u^(-1/2) and 1/sqrt(u). Exact u only: an
    /// approximate number's power is worked out, where its `sqrt` stays written.
    #[test]
    fn half_powers_are_square_roots(u in algebraic_expr(false)) {
        let root = Expr::call(Func::Sqrt, u.clone());
        let half = |sign| Expr::bin(BinOp::Pow, u.clone(), Expr::Num(Number::Exact(Rational::new(sign, 2).unwrap())));
        prop_assert_eq!(canonical(&half(1)), canonical(&root), "{}", u);
        let over = Expr::bin(BinOp::Div, Expr::int(1), root);
        prop_assert_eq!(canonical(&half(-1)), canonical(&over), "{}", u);
    }

    /// A trig function at a multiple of π/6 or π/4 is worked out to the value f64 gives.
    #[test]
    fn textbook_angles_have_their_values(k in -100i64..100, quarter in any::<bool>(), f in 0usize..6) {
        let of = [Func::Sin, Func::Cos, Func::Tan, Func::Sec, Func::Csc, Func::Cot][f];
        let angle = format!("{k}*pi/{}", if quarter { 4 } else { 6 });
        let call = Expr::call(of, parse(&angle).unwrap());
        let value = canonical(&call).and_then(|c| c.to_expr()).unwrap();
        let at = |e: &Expr| compile(e, &[]).unwrap().eval(&[]);
        let (written, worked_out) = (at(&call), at(&value));
        if written.abs() < 1e10 {
            prop_assert!(!matches!(value, Expr::Call(g, _) if g == of), "{} stayed", call);
            prop_assert!((written - worked_out).abs() <= 1e-9 * (1.0 + written.abs()), "{}: {} vs {}", call, written, value);
        } else {
            prop_assert!(matches!(value, Expr::Call(g, _) if g == of), "{} has no value, not {}", call, value);
        }
    }
}

// Round 33's antiderivatives: b^x times powers of sines, and a polynomial times a power of
// an inverse function, each differentiated back.

/// F′ against f at a few points where both are numbers of an ordinary size.
fn differentiates_back(text: &str, points: [f64; 3]) -> Result<(), TestCaseError> {
    let f = parse(text).unwrap();
    let found = mathcore::antiderivative(&f, "x");
    prop_assert!(found.is_ok(), "∫ {}: not found", text);
    let back = diff(&found.unwrap().result, "x").unwrap();
    let (expected, got) = (compile(&f, &["x"]).unwrap(), compile(&back, &["x"]).unwrap());
    for x in points {
        let (want, have) = (expected.eval(&[x]), got.eval(&[x]));
        if want.is_finite() && want.abs() < 1e6 {
            let noise = 1e-13 * magnitude(&back, x, 0.0);
            prop_assert!(
                (have - want).abs() <= 1e-7 * (1.0 + want.abs()) + noise,
                "∫ {}: {} vs {}",
                text,
                have,
                want
            );
        }
    }
    Ok(())
}

proptest_divided! { 16;
    #[test]
    fn exponentials_times_powers_of_sines_are_found(
        base in prop::sample::select(vec!["e", "2", "(1/3)", "pi"]),
        (m, n) in (0u32..4, 0u32..4),
        (a, b, c) in (1i32..4, -3i32..4, 0u32..3),
    ) {
        prop_assume!(m + n >= 1 && b != 0);
        let text = format!("x^{c}*{base}^({b}*x)*sin({a}*x)^{m}*cos({a}*x)^{n}");
        differentiates_back(&text, [-0.7, 0.4, 1.3])?;
    }

    #[test]
    fn polynomials_times_inverse_powers_are_found(
        f in prop::sample::select(vec!["asin", "acos", "asinh", "acosh"]),
        (k, n) in (2u32..6, 0u32..5),
        (a, b) in (1i32..4, -2i32..3),
        c in -3i32..4,
    ) {
        let text = format!("(x^{n} + {c})*{f}({a}*x + {b})^{k}");
        // where w = a·x + b is inside f's domain
        let range = if f == "acosh" { [1.2, 1.9, 3.0] } else { [-0.8, 0.1, 0.7] };
        differentiates_back(&text, range.map(|w| (w - f64::from(b)) / f64::from(a)))?;
    }
}

// ---- solve: curved families in a range, powers that are complex numbers, edges ----

/// `solve(f = 0, x, lo, hi)`'s verdict.
fn solve_between(f: &str, lo: i64, hi: i64) -> mathcore::Verdict<mathcore::Solved> {
    mathcore::solve_with(&format!("solve({f} = 0, x, {lo}, {hi})"), &Definitions::default()).unwrap()
}

/// Every sign change of `f` on [lo, hi] that is a root (not a pole or a jump) is one of
/// `roots`, and each of `roots` is a root inside.
fn roots_match_a_scan(f: &str, lo: i64, hi: i64, roots: &[f64]) -> Result<(), TestCaseError> {
    let compiled = compile(&parse(f).unwrap(), &["x"]).unwrap();
    let at = |x: f64| compiled.eval(&[x]);
    let (lo, hi) = (lo as f64, hi as f64);
    for &root in roots {
        prop_assert!(at(root).abs() <= 1e-6 * root.abs().max(1.0), "{}: {} gives {}", f, root, at(root));
        prop_assert!(root >= lo - 1e-9 && root <= hi + 1e-9, "{}: {} is outside", f, root);
    }
    let mut last: Option<(f64, f64)> = None;
    for i in 0..=4000 {
        let x = lo + (hi - lo) * f64::from(i) / 4000.0;
        let value = at(x);
        if let Some((before, was)) = last
            && value.is_finite()
            && was * value < 0.0
        {
            let (mut a, mut b, mut at_a) = (before, x, was);
            for _ in 0..80 {
                let middle = 0.5 * (a + b);
                let v = at(middle);
                if at_a * v <= 0.0 {
                    b = middle;
                } else {
                    (a, at_a) = (middle, v);
                }
            }
            if at(a).abs() < 1e-6 {
                let listed = roots.iter().any(|r| (r - a).abs() <= 1e-6 * a.abs().max(1.0));
                prop_assert!(listed, "{}: the root at {} isn't listed in {:?}", f, a, roots);
            }
        }
        last = value.is_finite().then_some((x, value));
    }
    Ok(())
}

proptest_divided! { 16;
    /// A family that isn't linear in n, listed in a range, is what a scan finds there.
    #[test]
    fn a_curved_family_in_a_range_lists_what_a_scan_finds(
        wave in prop::sample::select(vec!["sin", "cos", "tan"]),
        value in prop::sample::select(vec!["0", "1/2", "-1/2", "1", "1/3"]),
        inner in prop::sample::select(vec![
            "x^2", "x^3", "sqrt(x)", "cbrt(x)", "ln(x)", "e^x", "2^x", "1/x", "(x - 1)^2",
            "x^2 + 1", "sqrt(2*x + 3)", "1/(x^2 + 1)", "ln(1 - x)", "e^(-x)", "3 - x^2",
        ]),
        lo in -5i64..5,
        width in 1i64..6,
    ) {
        let f = format!("{wave}({inner}) - ({value})");
        let hi = lo + width;
        let answer = solve_between(&f, lo, hi);
        match &answer {
            mathcore::Verdict::Found(found) => {
                let mathcore::Solved::Equation(s) = &found.value else { return Ok(()) };
                if !s.families.is_empty() {
                    return Ok(());
                }
                let number = |e: &Expr| compile(e, &[]).unwrap().eval(&[]);
                let roots: Vec<f64> = s.roots.iter().map(number).collect();
                for pair in roots.windows(2) {
                    prop_assert!(pair[0] < pair[1], "{}: {}", f, answer);
                }
                roots_match_a_scan(&f, lo, hi, &roots)?;
            }
            mathcore::Verdict::None(_) => roots_match_a_scan(&f, lo, hi, &[])?,
            mathcore::Verdict::CantTell(_) => {}
        }
    }

    /// x^k = a + bi with b ≠ 0 has k roots, none twice, each putting back.
    #[test]
    fn the_roots_of_a_complex_number_put_back(
        k in 3usize..9,
        a in -9i64..10,
        b in prop_oneof![-9i64..0, 1i64..10],
        shift in -2i64..3,
    ) {
        let text = format!("solve((x - ({shift}))^{k} = {a} + ({b})*i, x)");
        let answer = mathcore::solve_with(&text, &Definitions::default()).unwrap();
        let mathcore::Verdict::Found(found) = &answer else { panic!("{text}: {answer}") };
        let mathcore::Solved::Equation(s) = &found.value else { panic!("{text}: {answer}") };
        prop_assert_eq!(s.non_real.len(), k, "{}: {}", text, answer);
        let values: Vec<_> = s
            .non_real
            .iter()
            .map(|root| mathcore::compile_complex(root, &[]).unwrap().eval(&[]))
            .collect();
        for (i, z) in values.iter().enumerate() {
            let (re, im) = (z.re - shift as f64, z.im);
            let (mut u, mut v) = (1.0f64, 0.0f64);
            for _ in 0..k {
                (u, v) = (u * re - v * im, u * im + v * re);
            }
            prop_assert!((u - a as f64).hypot(v - b as f64) < 1e-8, "{}: {}", text, s.non_real[i]);
            for other in &values[..i] {
                prop_assert!((z.re - other.re).hypot(z.im - other.im) > 1e-3, "{}: {}", text, answer);
            }
        }
    }

    /// Where a domain's edge or a limit at 0 is in the range, "all the roots" misses none.
    #[test]
    fn all_the_roots_beside_an_edge_are_all_of_them(
        left in prop::sample::select(vec![
            "sqrt(x)", "x*ln(x)", "x^2*ln(x)", "sqrt(x)*ln(x)", "x*ln(x)^2", "asin(x)", "acos(x)",
            "sqrt(4 - x^2)", "sqrt(x - 1)", "sqrt(1 - x)", "sqrt(x) - x", "x*ln(x) + x",
        ]),
        times in prop::sample::select(vec!["x", "(x - 1)", "(x - 2)", "1", "x^2", "cos(x)", "e^x"]),
        by in -6i64..7,
        over in 1i64..9,
    ) {
        let f = format!("{left} - ({by}/{over})*{times}");
        let answer = solve_between(&f, -5, 5);
        if let mathcore::Verdict::Found(found) = &answer
            && let mathcore::Solved::Numeric(n) = &found.value
            && n.all
        {
            roots_match_a_scan(&f, -5, 5, &n.roots)?;
        }
        if let mathcore::Verdict::None(_) = &answer {
            roots_match_a_scan(&f, -5, 5, &[])?;
        }
    }
}

proptest! {
    /// A root, or any power that isn't whole, of a power of a number known positive comes down
    /// onto that number (round 34): the value is the same, nothing is asked of it, and no
    /// root of a power is left to take.
    #[test]
    fn roots_of_positive_powers_come_down(
        base in prop::sample::select(vec!["e", "pi", "2", "3", "(sqrt(2) - 1)"]),
        k in prop::sample::select(vec![-3i64, -2, 2, 3, 4, 6]),
        root in prop::sample::select(vec!["sqrt(B)", "cbrt(B)", "(B)^(1/4)", "(B)^(2/3)", "(B)^x", "(B)^(x - 1/2)"]),
        x in -2.0f64..2.0,
    ) {
        let text = root.replace('B', &format!("{base}^({k})"));
        let written = parse(&text).unwrap();
        let simplified = simplify(&written);
        prop_assert!(simplified.guards.is_empty(), "{text} asks for {simplified}");
        let at = |e: &Expr| compile(e, &["x"]).unwrap().eval(&[x]);
        let (before, after) = (at(&written), at(&simplified.expr));
        prop_assert!((before - after).abs() <= 1e-9 * before.abs(), "{text} → {simplified}: {before} vs {after}");
        prop_assert_eq!(&simplify(&simplified.expr).expr, &simplified.expr, "{}", text);
        // the power isn't under the root any more (a number to a whole power folds as read)
        if base == "e" || base == "pi" {
            let printed = simplified.to_string();
            prop_assert!(!printed.contains(&format!("{base}^{k})")), "{text} → {printed}");
        }
    }

    /// asin, acos and atan give back the textbook angle of each textbook value, and only the
    /// angle in their range (round 34).
    #[test]
    fn inverse_trig_undoes_the_textbook_angles(twelfths in -12i64..13, pick in 0usize..3) {
        let (f, inverse, lo, hi) = [("sin", "asin", -6, 6), ("cos", "acos", 0, 12), ("tan", "atan", -5, 5)][pick];
        let angle = parse(&format!("{twelfths}*pi/12")).unwrap();
        let value = simplify(&parse(&format!("{f}({twelfths}*pi/12)")).unwrap());
        // π/12 and finer aren't in the table, and tan(π/2) has no value
        if (twelfths % 2 != 0 && twelfths % 3 != 0) || !(lo..=hi).contains(&twelfths) {
            return Ok(());
        }
        let back = simplify(&parse(&format!("{inverse}({})", value.expr)).unwrap());
        prop_assert_eq!(&back.expr, &simplify(&angle).expr, "{}({})", inverse, value);
        prop_assert!(back.guards.is_empty(), "{}", back);
    }
}

// Round 34's textbook values to inf (cas/integrate/classics.rs), each against a quadrature.

/// Simpson's rule over [from, to] in `n` (even) steps.
fn simpson_of(f: impl Fn(f64) -> f64, from: f64, to: f64, n: u32) -> f64 {
    let h = (to - from) / f64::from(n);
    let inner: f64 = (1..n).map(|k| if k % 2 == 1 { 4.0 } else { 2.0 } * f(from + f64::from(k) * h)).sum();
    (f(from) + inner + f(to)) * h / 3.0
}

/// `integrate(f, t, lo, inf)`'s value, `lo` 0 or −inf; `None` where it stays the integral.
fn exact_to_inf(f: &str, whole: bool) -> Option<f64> {
    let inf = Expr::Const(mathcore::Constant::Inf);
    let lo = if whole { Expr::negate(inf.clone()) } else { Expr::int(0) };
    let value = mathcore::definite(&parse(f).unwrap(), "t", &lo, &inf).into_found()?;
    Some(compile(&value, &[]).unwrap().eval(&[]))
}

proptest! {
    /// The values with a waving integrand: a quadrature to X and the tail by parts.
    #[test]
    fn waving_integrals_to_infinity_match_a_quadrature(
        a in prop::sample::select(vec![-3i32, -2, -1, 1, 2, 3]),
        b in 1i32..4,
        half in any::<bool>(),
    ) {
        let (a, b) = (f64::from(a) / if half { 2.0 } else { 1.0 }, f64::from(b));
        let x = 200.0_f64;
        let near = |f: &dyn Fn(f64) -> f64| simpson_of(f, 1e-9, x, 40_000);
        let (s, c) = (a * x).sin_cos();
        let g = 1.0 / (x * x + b * b);
        let cases = [
            (format!("sin({a}*t)/t"),
             near(&|t| (a * t).sin() / t) + c / (a * x) + s / (a * a * x * x) - 2.0 * c / (a * a * a * x * x * x)),
            (format!("sin({a}*t)^2/t^2"),
             near(&|t| ((a * t).sin() / t).powi(2)) + 0.5 / x + (2.0 * a * x).sin() / (4.0 * a * x * x)
                 - (2.0 * a * x).cos() / (4.0 * a * a * x * x * x)),
            (format!("cos({a}*t)/(t^2 + {b}^2)"),
             near(&|t| (a * t).cos() / (t * t + b * b)) - s * g / a + c * 2.0 * x * g * g / (a * a)),
            (format!("t*sin({a}*t)/(t^2 + {b}^2)"),
             near(&|t| t * (a * t).sin() / (t * t + b * b)) + c * x * g / a
                 - s * (b * b - x * x) * g * g / (a * a)),
        ];
        for (f, numeric) in cases {
            let exact = exact_to_inf(&f, false);
            prop_assert!(exact.is_some_and(|v| (v - numeric).abs() < 1e-4), "{}: {:?} against {}", f, exact, numeric);
        }
    }

    /// The Gaussian with a cosine and Euler's integral (u⁶ = t takes the root at 0 away).
    #[test]
    fn decaying_integrals_to_infinity_match_a_quadrature(
        p in 1i32..9,
        b in -6i32..7,
        sixths in 1i32..13,
    ) {
        let (p, b) = (f64::from(p) / 4.0, f64::from(b) / 2.0);
        let gauss = format!("e^(-{p}*t^2)*cos({b}*t)");
        let numeric = simpson_of(|t| (-p * t * t).exp() * (b * t).cos(), 0.0, 20.0, 4_000);
        let exact = exact_to_inf(&gauss, false);
        prop_assert!(exact.is_some_and(|v| (v - numeric).abs() < 1e-7), "{}: {:?} against {}", gauss, exact, numeric);

        let euler = format!("t^({sixths}/6 - 1)*e^(-{p}*t)");
        let numeric =
            simpson_of(|u| 6.0 * u.powi(sixths - 1) * (-p * u.powi(6)).exp(), 0.0, 3.0, 6_000);
        let exact = exact_to_inf(&euler, false);
        prop_assert!(exact.is_some_and(|v| (v - numeric).abs() < 1e-7 * numeric.max(1.0)), "{}: {:?} against {}", euler, exact, numeric);
    }

    /// Fresnel with a linear term, over the line: about the stationary point, and both tails.
    #[test]
    fn fresnel_over_the_line_matches_a_quadrature(
        a in prop::sample::select(vec![-3i32, -2, -1, 1, 2, 3]),
        b in -3i32..4,
        c in -3i32..4,
    ) {
        let (a, b, c) = (f64::from(a), f64::from(b), f64::from(c));
        let (centre, x) = (-b / (2.0 * a), 30.0_f64);
        let d = c - b * b / (4.0 * a);
        // ∫ from X on of e^(iaτ²) is e^(iaX²)·(i/(2aX) + 1/(4a²X³))
        let (s, co) = (a * x * x + d).sin_cos();
        let (real, imaginary) = (1.0 / (4.0 * a * a * x * x * x), 1.0 / (2.0 * a * x));
        for (name, tail) in [("cos", co * real - s * imaginary), ("sin", s * real + co * imaginary)] {
            let f = format!("{name}({a}*t^2 + {b}*t + {c})");
            let wave = |t: f64| {
                let u = a * t * t + b * t + c;
                if name == "cos" { u.cos() } else { u.sin() }
            };
            let numeric = simpson_of(wave, centre - x, centre + x, 200_000) + 2.0 * tail;
            let exact = exact_to_inf(&f, true);
            prop_assert!(exact.is_some_and(|v| (v - numeric).abs() < 1e-4), "{}: {:?} against {}", f, exact, numeric);
        }
    }
}

proptest_divided! { 8;
    /// A corner inside the range (∛u, |u|) is proven through only where the function goes
    /// one way: "all the roots" misses none.
    #[test]
    fn all_the_roots_through_a_corner_are_all_of_them(
        left in prop::sample::select(vec![
            "x*ln(x)", "x", "x^3 - x", "sin(x)", "e^x - 3", "sqrt(x + 2)", "asin(x/4)", "atan(x)",
        ]),
        corner in prop::sample::select(vec![
            "cbrt(2*x - 2)", "cbrt(x)", "abs(x - 1)", "abs(x^2 - 1)", "cbrt(x^2 - 1)",
            "x*abs(x)", "cbrt(x - 1)*abs(x + 1)", "cbrt((x - 1)^2)",
        ]),
        by in prop::sample::select(vec![-3i64, -2, -1, 1, 2, 3]),
        shift in -3i64..4,
    ) {
        let f = format!("{left} - ({by})*{corner} - ({shift})/2");
        let answer = solve_between(&f, -4, 4);
        if let mathcore::Verdict::Found(found) = &answer
            && let mathcore::Solved::Numeric(n) = &found.value
            && n.all
        {
            roots_match_a_scan(&f, -4, 4, &n.roots)?;
        }
        if let mathcore::Verdict::None(_) = &answer {
            roots_match_a_scan(&f, -4, 4, &[])?;
        }
    }

    /// (−c)^(x + s) = ±c^k: x = k − s where k has the sign's parity, else no real x.
    #[test]
    fn a_negative_base_has_its_whole_power_or_none(
        base in prop::sample::select(vec![(2i64, 1i64), (3, 1), (5, 1), (1, 2), (3, 2)]),
        k in -6i64..7,
        s in -3i64..4,
        negative in any::<bool>(),
    ) {
        let (p, q) = base;
        let (top, bottom) = if k >= 0 { (p, q) } else { (q, p) };
        let n = k.unsigned_abs() as u32;
        let sign = if negative { "-" } else { "" };
        let value = format!("{sign}{}/{}", top.pow(n), bottom.pow(n));
        let text = format!("solve((-{p}/{q})^(x + ({s})) = {value}, x)");
        let expected = if (k % 2 != 0) == negative {
            format!("x = {}", k - s)
        } else {
            "no real solutions".to_string()
        };
        prop_assert_eq!(solve_text(&text), expected, "{}", text);
    }

    /// A parameter times a function with no root: none only where it isn't 0.
    #[test]
    fn a_parameter_times_a_function_without_roots_keeps_its_zero_case(
        f in prop::sample::select(vec!["2^x", "e^x", "(2^x + 1)", "(cos(x) - 2)", "(abs(x) + 1)"]),
        shift in -3i64..4,
    ) {
        let text = format!("solve((a - ({shift}))*{f} = 0, x)");
        let answer = solve_text(&text);
        prop_assert!(answer.contains("every x"), "{}: {}", text, answer);
    }
}

// ---- trig of inverse trig (round 35, C1) ----

proptest! {
    /// sin, cos, tan of asin, acos, atan written out keep the value wherever the input has
    /// one, say where it hasn't, and stay as they are when simplified again.
    #[test]
    fn trig_of_inverse_trig_keeps_the_value(
        outer in prop::sample::select(vec!["sin", "cos", "tan"]),
        inner in prop::sample::select(vec!["asin", "acos", "atan"]),
        u in prop::sample::select(vec![
            "x", "-x", "x/2", "2*x", "x^2", "x + 1", "sqrt(x)", "1/x", "ln(x)", "x^2 - 1",
            "sin(x)", "sin(atan(x))", "cos(asin(x))", "1/3", "-3/7", "2", "e^x", "x*(x - 1)",
        ]),
        at in -3.0f64..3.0,
    ) {
        let e = parse(&format!("{outer}({inner}({u}))")).unwrap();
        let once = simplify(&e);
        prop_assert_eq!(simplify(&once.to_expr()), once.clone(), "{}", e);
        let value = |e: &Expr| compile(e, &["x"]).unwrap().eval(&[at]);
        let (before, after) = (value(&e), value(&once.to_expr()));
        // at a domain's very edge the two round to different sides
        let edge = [-1.0f64, 0.0, 1.0].iter().any(|p| (at - p).abs() < 1e-6);
        if !edge && before.is_finite() {
            prop_assert!((before - after).abs() <= 1e-6 * (1.0 + before.abs()), "{}: {} {} {}", e, at, before, after);
        }
        if !edge && before.is_nan() {
            prop_assert!(after.is_nan(), "{} = {} at {}: {}", e, once, at, after);
        }
    }
}

// ---- angles at pi/12 (round 35, C2) ----

proptest! {
    /// Every trig function at k·π/12 keeps its value, reads back as itself, and its
    /// inverse gives an angle with that value.
    #[test]
    fn trig_at_twelfths_keeps_the_value(
        f in prop::sample::select(vec!["sin", "cos", "tan", "cot", "sec", "csc"]),
        k in -40i64..41,
    ) {
        let e = parse(&format!("{f}({k}*pi/12)")).unwrap();
        let once = simplify(&e);
        prop_assert_eq!(simplify(&once.to_expr()), once.clone(), "{}", e);
        prop_assert_eq!(&parse(&once.to_string()).map(|p| simplify(&p)), &Ok(once.clone()));
        let value = |e: &Expr| compile(e, &[]).unwrap().eval(&[]);
        let before = value(&e);
        if before.abs() < 1e9 {
            prop_assert!((before - value(&once.to_expr())).abs() < 1e-9 * (1.0 + before.abs()), "{}: {}", e, once);
            if matches!(f, "sin" | "cos" | "tan") {
                let angle = simplify(&Expr::call(
                    match f { "sin" => Func::Asin, "cos" => Func::Acos, _ => Func::Atan },
                    once.to_expr(),
                ));
                let back = simplify(&Expr::call(
                    match f { "sin" => Func::Sin, "cos" => Func::Cos, _ => Func::Tan },
                    angle.to_expr(),
                ));
                prop_assert_eq!(back.expr, once.expr, "{}: {}", e, angle);
                prop_assert!(!angle.to_string().contains('a'), "{}: {}", e, angle);
            }
        }
    }
}

// ---- one root per index (round 35, C3) ----

proptest! {
    /// A product of numeric roots is one form however it's grouped and ordered, with the
    /// value it had.
    #[test]
    fn numeric_roots_are_one_form_however_grouped(
        factors in prop::collection::vec(
            (prop::sample::select(vec![2i64, 3, 4, 5, 6, 8, 10, 12, 18, 45, 72, 1001, 99991, 1_000_003]),
             -5i64..6, prop::sample::select(vec![2i64, 3, 4, 6])),
            1..5,
        ),
        split in 0usize..5,
    ) {
        let texts: Vec<String> = factors.iter().map(|(b, a, d)| format!("{b}^({a}/{d})")).collect();
        let split = split.min(texts.len() - 1);
        let forward = texts.join("*");
        let backward = texts.iter().rev().cloned().collect::<Vec<_>>().join("*");
        let (left, right) = texts.split_at(split);
        let grouped = if left.is_empty() {
            forward.clone()
        } else {
            format!("({})*({})", left.join("*"), right.join("*"))
        };
        let once = simplify(&parse(&forward).unwrap());
        for other in [backward, grouped] {
            prop_assert_eq!(&simplify(&parse(&other).unwrap()), &once, "{} against {}", other, forward);
        }
        prop_assert_eq!(&simplify(&once.to_expr()), &once, "{}", forward);
        let value = |e: &Expr| compile(e, &[]).unwrap().eval(&[]);
        let before = value(&parse(&forward).unwrap());
        prop_assert!((before - value(&once.to_expr())).abs() <= 1e-9 * before.abs(), "{}: {}", forward, once);
    }
}

// ---- quotients of a pair (round 35, C4) ----

proptest! {
    /// A quotient cancelled as a whole keeps the value, has none where the input had none,
    /// and reads back as itself.
    #[test]
    fn a_cancelled_quotient_of_a_pair_keeps_the_value(
        pair in prop::sample::select(vec![
            ("cos", "sin"), ("sin", "cos"), ("tan", "sec"), ("sec", "tan"),
            ("cot", "csc"), ("csc", "cot"), ("sinh", "cosh"), ("cosh", "sinh"),
        ]),
        power in prop::sample::select(vec![2u32, 4]),
        a in -2i64..3,
        b in prop::sample::select(vec![-2i64, -1, 1, 2]),
        over in any::<bool>(),
        at in -3.0f64..3.0,
    ) {
        let (top, below) = pair;
        let square = format!("{top}(x)^{power}");
        let line = format!("{a} + ({b})*{below}(x)");
        let text = if over { format!("({line})/{square}") } else { format!("{square}/({line})") };
        let e = parse(&text).unwrap();
        let once = simplify(&e);
        prop_assert_eq!(&simplify(&once.to_expr()).expr, &once.expr, "{}", text);
        let value = |e: &Expr| compile(e, &["x"]).unwrap().eval(&[at]);
        let (before, after) = (value(&e), value(&once.to_expr()));
        // at a hole or a pole the two round to different sides
        if before.is_finite() && before.abs() < 1e6 {
            prop_assert!((before - after).abs() <= 1e-6 * (1.0 + before.abs()), "{}: {} {} {}", once, at, before, after);
        }
    }
}

// ---- P(k)·r^k and telescoping sums (round 35, C5) ----

/// The closed form of `text` against its terms added, at n = 0 to 8.
fn a_closed_form_counts(text: &str) -> Result<(), TestCaseError> {
    let e = parse(text).unwrap();
    let closed = simplify(&e).to_expr();
    prop_assert!(!closed.to_string().starts_with("sum("), "{}: {}", text, closed);
    let value = |e: &Expr, n: f64| compile(e, &["n"]).unwrap().eval(&[n]);
    for n in [0.0, 1.0, 2.0, 2.5, 5.0, 8.0] {
        let (counted, found) = (value(&e, n), value(&closed, n));
        prop_assert!(
            (counted - found).abs() <= 1e-7 * (1.0 + counted.abs()),
            "{}: {} at {}: {} {}",
            text,
            closed,
            n,
            counted,
            found
        );
    }
    Ok(())
}

proptest! {
    #[test]
    fn a_polynomial_times_a_power_is_summed(
        c in prop::collection::vec(-3i64..4, 1..5),
        r in prop::sample::select(vec!["2", "3", "-2", "1/2", "-1/3", "1", "-1"]),
        lo in 0i64..4,
    ) {
        let p = c.iter().enumerate().map(|(j, c)| format!("({c})*k^{j}")).collect::<Vec<_>>().join(" + ");
        a_closed_form_counts(&format!("sum(({p})*({r})^k, k, {lo}, n)"))?;
    }

    #[test]
    fn a_telescoping_rational_sum_is_summed(
        a in 0i64..4,
        d in 1i64..5,
        s in prop::sample::select(vec![1i64, 2, 3]),
        lo in 1i64..4,
    ) {
        a_closed_form_counts(&format!("sum(1/(({s}*k + {a})*({s}*k + {a} + {s}*{d})), k, {lo}, n)"))?;
    }
}

// Known signs clip: a surface h(u) + k(v), u and v each a variable shifted or mirrored, has
// its domain where u and v are positive and exactly one critical point there.

/// h(u) with h' = 0 only at u = (n/2)^2, and h's text.
fn one_turn(shape: usize, u: &str, n: i32) -> String {
    let p = format!("({n}/2)^2");
    match shape {
        0 => format!("(ln({u}) - ({u})/{p})"),
        1 => format!("(ln({u}) - ({u})^2/(2*{p}^2))"),
        2 => format!("(({u}) - {p}*ln({u}))"),
        3 => format!("(sqrt({u}) - ({u})/(2*({n}/2)))"),
        4 => format!("(({u})^(3/2) - (3/2)*({n}/2)*({u}))"),
        _ => format!("(({u})*ln({u}) - ({u})*(ln({p}) + 1))"),
    }
}

proptest_divided! { 16;
    #[test]
    fn the_one_critical_point_in_a_domain_is_proven(
        shapes in (0usize..6, 0usize..6),
        roots in (1i32..5, 1i32..5),
        edges in (-3i32..4, -3i32..4),
        mirrored in (any::<bool>(), any::<bool>()),
    ) {
        let side = |name: &str, edge: i32, mirrored: bool| {
            if mirrored { format!("{edge} - {name}") } else { format!("{name} - {edge}") }
        };
        let (u, v) = (side("x", edges.0, mirrored.0), side("y", edges.1, mirrored.1));
        let surface = format!("{} + {}", one_turn(shapes.0, &u, roots.0), one_turn(shapes.1, &v, roots.1));
        let at = |edge: i32, mirrored: bool, n: i32| {
            let p = f64::from(n * n) / 4.0;
            f64::from(edge) + if mirrored { -p } else { p }
        };
        let point = [at(edges.0, mirrored.0, roots.0), at(edges.1, mirrored.1, roots.1)];
        let f = parse(&surface).unwrap();
        let (fx, fy) = (diff(&f, "x").unwrap(), diff(&f, "y").unwrap());
        let range = [-10, 10].map(|_| {
            Interval::new(Rational::integer(-10), Rational::integer(10)).unwrap()
        });
        let boxes = zeros_in([&fx, &fy], ["x", "y"], Some(&f), &range, &range, &[]);
        let boxes = boxes.map_err(|why| TestCaseError::fail(format!("{surface}: {why}")))?;
        prop_assert_eq!(boxes.len(), 1, "{}: {:?}", surface, boxes);
        let holds = (0..2)
            .all(|i| boxes[0][i].lo().to_f64() - 1e-9 <= point[i] && point[i] <= boxes[0][i].hi().to_f64() + 1e-9);
        prop_assert!(holds, "{}: {:?} isn't in {:?}", surface, point, boxes);
    }
}

// Intervals beside roots (c4-solving.md, "Round 35's solve"): sums of absolute values of
// lines, alone or times a line, against a dense scan of the equation.

/// slope·x + constant/2 + Σ c·|x − r/2|, times x − s/2 when there is s: every bend and root
/// of the factor is a half, so each lies on the scan's grid.
#[derive(Debug, Clone)]
struct Bent {
    bends: Vec<(i64, i64)>,
    slope: i64,
    constant: i64,
    factor: Option<i64>,
}

fn bent() -> impl Strategy<Value = Bent> {
    let bend = (prop::sample::select(vec![-2i64, -1, 1, 2]), -6i64..7);
    (prop::collection::vec(bend, 1..4), -4i64..5, -8i64..9, prop::option::of(-6i64..7))
        .prop_map(|(bends, slope, constant, factor)| Bent { bends, slope, constant, factor })
}

impl Bent {
    fn text(&self) -> String {
        let mut sum = format!("{}*x + ({})/2", self.slope, self.constant);
        for (c, r) in &self.bends {
            sum = format!("{sum} + ({c})*abs(x - ({r})/2)");
        }
        match self.factor {
            Some(s) => format!("({sum})*(x - ({s})/2)"),
            None => sum,
        }
    }

    fn at(&self, x: f64) -> f64 {
        let linear = self.slope as f64 * x + self.constant as f64 / 2.0;
        let sum: f64 = self.bends.iter().map(|&(c, r)| c as f64 * (x - r as f64 / 2.0).abs()).sum();
        (linear + sum) * self.factor.map_or(1.0, |s| x - s as f64 / 2.0)
    }

    /// `found` says each solution in lo ≤ x ≤ hi once, and nothing else there.
    fn check(&self, found: &mathcore::Solutions, lo: f64, hi: f64) -> Result<(), TestCaseError> {
        let text = self.text();
        let zero = |x: f64| self.at(x).abs() < 1e-9 && lo - 1e-9 <= x && x <= hi + 1e-9;
        let number = |e: &Expr| compile(e, &[]).unwrap().eval(&[]);
        let roots: Vec<f64> = found.roots.iter().map(number).collect();
        let spans = common::span_values(found);
        // how many times the answer says x
        let said = |x: f64| {
            if found.everything.is_some() {
                return usize::from(lo - 1e-9 <= x && x <= hi + 1e-9);
            }
            let in_span = found.intervals.iter().zip(&spans).filter(|(span, (lo, hi))| {
                let at = |end: &Option<mathcore::End>, v: f64| {
                    (x - v).abs() < 1e-9 && end.as_ref().is_some_and(|e| e.included)
                };
                (lo + 1e-9 < x && x < hi - 1e-9) || at(&span.lo, *lo) || at(&span.hi, *hi)
            });
            in_span.count() + roots.iter().filter(|r| (**r - x).abs() < 1e-9).count()
        };
        // sixtieths hold every end, and many roots between
        let points = (-1200..=1200).map(|k| f64::from(k) / 60.0).chain(roots.iter().copied());
        for x in points {
            prop_assert_eq!(said(x), usize::from(zero(x)), "{}: {} at {}", text, found, x);
        }
        // a root off the grid shows as a change of sign
        for k in -1200..1200 {
            let (a, b) = (f64::from(k) / 60.0, f64::from(k + 1) / 60.0);
            if lo <= a && b <= hi && self.at(a) * self.at(b) < 0.0 && !zero(a) && !zero(b) {
                prop_assert!(
                    roots.iter().any(|r| a < *r && *r < b),
                    "{}: {} misses one by {}",
                    text,
                    found,
                    a
                );
            }
        }
        // left to right, none touching another or holding a root
        for pair in spans.windows(2) {
            prop_assert!(pair[0].1 <= pair[1].0, "{}: {}", text, found);
        }
        Ok(())
    }
}

proptest! {
    #[test]
    fn absolute_values_list_every_solution_once(equation in bent()) {
        let text = equation.text();
        let answer = solve_equation(&parse(&text).unwrap(), &Expr::int(0), "x");
        prop_assert!(!matches!(answer, Ok(mathcore::Verdict::CantTell(_))), "{}: {:?}", text, answer);
        equation.check(&common::solutions(answer, "x"), f64::NEG_INFINITY, f64::INFINITY)?;
    }

    #[test]
    fn a_range_cuts_spans_and_roots(equation in bent(), lo in -12i64..12, long in 1i64..12) {
        let text = format!("solve({} = 0, x, ({lo})/2, ({})/2)", equation.text(), lo + long);
        let answer = mathcore::solve_with(&text, &Definitions::default());
        let found = common::equation_of(&answer, "x");
        prop_assert!(found.is_some(), "{}: {:?}", text, answer);
        equation.check(&found.unwrap(), lo as f64 / 2.0, (lo + long) as f64 / 2.0)?;
    }

    /// (−1)^(p·x + s) = ±1 is every x where p·x + s is a whole number of that parity.
    #[test]
    fn minus_one_to_a_line_has_every_other_whole_number(
        p in prop::sample::select(vec![-3i64, -2, -1, 1, 2, 3]),
        s in -5i64..6,
        odd in any::<bool>(),
    ) {
        let t = if odd { -1 } else { 1 };
        let text = format!("solve((-1)^(({p})*x + ({s})) = {t}, x, -6, 6)");
        let answer = mathcore::solve_with(&text, &Definitions::default());
        let found = common::equation_of(&answer, "x").expect("an exact answer");
        let values: Vec<f64> = found.roots.iter().map(|r| compile(r, &[]).unwrap().eval(&[])).collect();
        // x = (k − s)/p for each k of the parity
        let mut expected: Vec<f64> = (-30i64..=30)
            .filter(|k| (k % 2 != 0) == odd)
            .map(|k| (k - s) as f64 / p as f64)
            .filter(|x| x.abs() <= 6.0)
            .collect();
        expected.sort_by(f64::total_cmp);
        prop_assert_eq!(values.len(), expected.len(), "{}: {}", text, found);
        for (got, want) in values.iter().zip(&expected) {
            prop_assert!((got - want).abs() < 1e-9, "{}: {}", text, found);
        }
    }
}

// M2 (round 35): an eigenvector's entry may be written with the double angle.

proptest_divided! { 4;
    /// Every eigenvector `eigen` lists for a 3×3 matrix of small whole numbers, the cubic
    /// formula's included, is one: A·v = λv as numbers.
    #[test]
    fn eigenvectors_of_three_by_three_matrices_satisfy_av_equals_lambda_v(
        a in prop::collection::vec(prop::collection::vec(-3i32..=3, 3), 3),
    ) {
        let rows: Vec<String> = a.iter().map(|r| format!("[{}, {}, {}]", r[0], r[1], r[2])).collect();
        let text = format!("eigen([{}])", rows.join(", "));
        let found = mathcore::eigen_call(&text, &mathcore::Definitions::default());
        let Ok(Some(verdict)) = found else { panic!("{text}: {found:?}") };
        let Some(eigen) = verdict.into_found() else { return Ok(()) };
        for line in eigen.lines().expect("numbers") {
            for v in &line.directions {
                prop_assert!(v.iter().any(|x| x.abs() > 1e-9), "{}: a zero vector", text);
                for (row, x) in a.iter().zip(v) {
                    let av: f64 = row.iter().zip(v).map(|(&m, y)| f64::from(m) * y).sum();
                    let size = 1.0 + v.iter().fold(0.0f64, |s, y| s.max(y.abs()));
                    prop_assert!((av - line.value * x).abs() < 1e-7 * size, "{}: {:?}", text, v);
                }
            }
        }
    }
}

// --- integrals by cases (round 35, I1) ---------------------------------------------------

/// An integrand with |u|, sign, min, max or cases, and every point where it may change:
/// polynomials with whole roots.
fn by_cases_integrand() -> impl Strategy<Value = (String, Vec<f64>)> {
    let root = -4i64..5;
    (0..7usize, root.clone(), root.clone(), root, -3i64..4).prop_map(|(shape, a, b, c, k)| {
        let (text, points) = match shape {
            0 => (format!("abs(x - ({a}))*(x + ({k}))"), vec![a]),
            1 => (format!("sign((x - ({a}))*(x - ({b})))*x + abs(x - ({c}))"), vec![a, b, c]),
            2 => (format!("min(x, {a}) + max(x^2, ({b})*x)"), vec![a, b, 0]),
            3 => (format!("{{x < {a}: {k}*x, x < {b}: x^2, x - 1}}"), vec![a, b]),
            4 => (format!("{{x > {a}: x, x <= {b}: {k}}}"), vec![a, b]),
            5 => (format!("abs(abs(x - ({a})) - 2)"), vec![a, a - 2, a + 2]),
            _ => (format!("{{x^2 < {}: abs(x), {k}}}", a * a), vec![-a, a, 0]),
        };
        (text, points.into_iter().map(|p| p as f64).collect())
    })
}

proptest! {
    /// F is continuous at every breakpoint, and its derivative is the integrand elsewhere.
    #[test]
    fn an_antiderivative_by_cases_is_continuous_and_right(
        (text, points) in by_cases_integrand(),
        at in prop::collection::vec(-6.0f64..6.0, 8),
    ) {
        let f = common::p(&text);
        let found = mathcore::antiderivative(&f, "x");
        prop_assert!(found.is_ok(), "{}: {:?}", text, found);
        let big_f = compile(&found.unwrap().result, &["x"]).unwrap();
        let f = compile(&f, &["x"]).unwrap();
        for &b in &points {
            let (left, right) = (big_f.eval(&[b - 1e-7]), big_f.eval(&[b + 1e-7]));
            if left.is_finite() && right.is_finite() && f.eval(&[b - 1e-7]).is_finite() && f.eval(&[b + 1e-7]).is_finite() {
                prop_assert!((left - right).abs() < 1e-4, "{} jumps at {}: {} {}", text, b, left, right);
            }
        }
        for &x in &at {
            let expected = f.eval(&[x]);
            if !expected.is_finite() || points.iter().any(|b| (x - b).abs() < 1e-2) {
                continue;
            }
            let slope = (big_f.eval(&[x + 1e-5]) - big_f.eval(&[x - 1e-5])) / 2e-5;
            prop_assert!(
                (slope - expected).abs() < 1e-4 * (1.0 + expected.abs()),
                "{} at {}: F' = {}, f = {}", text, x, slope, expected
            );
        }
    }
}
