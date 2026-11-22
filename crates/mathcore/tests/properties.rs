//! Property tests: random inputs, checking rules that must hold for every input.

mod common;

use mathcore::{
    BinOp, Definition, Definitions, Expr, Func, Func2, Problem, compile, diff, free_vars, graph_of, parse,
    parse_definition, parse_with, simplify,
};
use proptest::prelude::*;

/// Single-letter variable names (not `e`, which reads as Euler's number).
fn var_name() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["a", "b", "s", "t", "x", "y", "z"]).prop_map(String::from)
}

fn number() -> impl Strategy<Value = f64> {
    prop_oneof![
        (-20i32..20).prop_map(f64::from),
        (-1e6f64..1e6),
        prop::sample::select(vec![0.5, 0.1, 1e-20, 1e20, 123456.789]),
    ]
}

/// Random expression trees: every kind of node, nested a few levels deep.
fn expr() -> impl Strategy<Value = Expr> {
    let leaf = prop_oneof![number().prop_map(Expr::Num), var_name().prop_map(Expr::Var)];
    leaf.prop_recursive(5, 48, 4, |inner| {
        prop_oneof![
            // "-3" reads back as the number -3, never as Neg(3), so never build that
            inner.clone().prop_filter("Neg(Num)", |e| !matches!(e, Expr::Num(_))).prop_map(Expr::negate),
            (
                prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div, BinOp::Pow]),
                inner.clone(),
                inner.clone()
            )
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
        (-5i32..5).prop_map(|n| Expr::Num(n.into())),
        prop::sample::select(vec!["x", "y"]).prop_map(Expr::var),
    ];
    leaf.prop_recursive(4, 24, 2, |inner| {
        prop_oneof![
            inner.clone().prop_map(Expr::negate),
            (prop::sample::select(vec![BinOp::Add, BinOp::Sub, BinOp::Mul]), inner.clone(), inner.clone())
                .prop_map(|(op, a, b)| Expr::bin(op, a, b)),
            (inner.clone(), 0u8..4).prop_map(|(a, n)| Expr::bin(BinOp::Pow, a, Expr::Num(n.into()))),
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

    /// simplify never changes an expression's value (at a point where it's defined).
    #[test]
    fn simplify_keeps_the_value(e in smooth_expr(), x in -2.0f64..2.0, y in -2.0f64..2.0) {
        let before = compile(&e, &["x", "y"]).unwrap().eval(&[x, y]);
        let after = compile(&simplify(&e), &["x", "y"]).unwrap().eval(&[x, y]);
        prop_assume!(before.is_finite() && before.abs() < 1e6);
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
