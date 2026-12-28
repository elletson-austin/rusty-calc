//! Hostile inputs: the math core must answer (a value or a `MathError`) quickly, and never
//! crash. Each case runs on a 1 MB stack, the size of the app's main thread on Windows
//! without the 8 MB the app's build script asks for, so recursion that's too deep fails here
//! even though the app has a margin. A timeout turns a hang into a failure.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "tests run cases on a small-stack thread with a timeout"
)]

use std::sync::mpsc;
use std::time::Duration;

use mathcore::{
    Canon, Integer, Interval, MAX_BITS, MAX_DEPTH, MAX_LEVELS, MAX_POLY_DEGREE, MAX_TRIG_POWER, ModP, Poly,
    Rational, compile, contour_levels, depth, diff, free_vars, parse, parse_equation, simplify, size,
    substitute, zeros_in,
};

/// Run `work` on a 1 MB stack; fail if it takes more than `seconds`.
fn on_small_stack<T: Send + 'static>(seconds: u64, work: impl FnOnce() -> T + Send + 'static) -> T {
    on_stack(1 << 20, seconds, work)
}

/// Run `work` on a stack of `bytes`; fail if it takes more than `seconds`.
fn on_stack<T: Send + 'static>(bytes: usize, seconds: u64, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .stack_size(bytes)
        .spawn(move || {
            let _ = tx.send(work());
        })
        .expect("spawn a test thread");
    rx.recv_timeout(Duration::from_secs(seconds)).expect("finished in time (no hang, no crash)")
}

/// Every operation the app runs on an expression, end to end. Returns an error message
/// if any step refused.
fn everything(text: &str) -> Result<(), String> {
    let e = parse(text).map_err(|e| e.to_string())?;
    let vars: Vec<String> = free_vars(&e).into_iter().collect();
    let names: Vec<&str> = vars.iter().map(String::as_str).collect();
    let _ = (e.to_string(), simplify(&e), depth(&e), size(&e));
    let _ = (mathcore::meaning(&format!("y = {text}")), mathcore::meaning(&format!("({text}, t)")));
    let _ = substitute(&e, "x", &mathcore::Expr::int(2));
    let _ = (mathcore::expand(&e), mathcore::factor(&e));
    let f = compile(&e, &names).map_err(|e| e.to_string())?;
    let _ = f.eval(&vec![0.7; names.len()]);
    // dual numbers (D1): the same evaluator with bigger numbers in every frame
    let _ = f.eval_jvp(&vec![0.7; names.len()], &vec![1.0; names.len()]);
    // antiderivatives (C3): bounded in depth and in work, found or not
    let _ = mathcore::antiderivative(&e, "x");
    let d = diff(&e, "x").map_err(|e| e.to_string())?;
    let _ = (d.to_string(), simplify(&d));
    // Only that it runs without panicking matters here, not the value.
    let _ = compile(&d, &names).map_err(|e| e.to_string())?.eval(&vec![0.7; names.len()]);
    Ok(())
}

/// The longest `n` for which `make(n)` still parses: the deepest expression of that shape.
fn deepest_accepted(make: impl Fn(usize) -> String) -> String {
    let n = (1..=4 * MAX_DEPTH).take_while(|n| parse(&make(*n)).is_ok()).last().expect("small ones parse");
    make(n)
}

/// A named way to build an expression of size n.
type Shape = (&'static str, fn(usize) -> String);

/// Expression shapes that nest: each gets as deep as the parser allows.
fn shapes() -> Vec<Shape> {
    vec![
        ("x+x+…", |n| vec!["x"; n].join("+")),
        ("x*x*…", |n| vec!["x"; n].join("*")),
        ("x-x-…", |n| vec!["x"; n].join("-")),
        ("x^x^…", |n| vec!["x"; n].join("^")),
        ("xxx… (implicit)", |n| "x".repeat(n)),
        ("sin(sin(…))", |n| format!("{}x{}", "sin(".repeat(n), ")".repeat(n))),
        ("((…))", |n| format!("{}x{}", "(".repeat(n), ")".repeat(n))),
        ("-(-(…))", |n| format!("{}x{}", "-(".repeat(n), ")".repeat(n))),
        ("|||x|||", |n| format!("{}x{}", "|".repeat(n), "|".repeat(n))),
        ("x+(x+(…))", |n| format!("{}x{}", "x+(".repeat(n), ")".repeat(n))),
        // chains inside parentheses inside chains: the parser has to count both
        ("chains of chains", |n| {
            let chain = vec!["x"; 20].join("+");
            format!("{}x{}", format!("{chain}+(").repeat(n), ")".repeat(n))
        }),
        // a denominator, and a piece that must be defined, at every level (C1d's guards)
        ("1/(1/(…))", |n| format!("{}x{}", "1/(".repeat(n), ")".repeat(n))),
        ("x/x/x/…", |n| vec!["x"; n].join("/")),
        ("ln(ln(…))", |n| format!("{}x{}", "ln(".repeat(n), ")".repeat(n))),
        // a sum inside a bound of a sum (7a): the cost adds up, where nested in the body it
        // multiplies (`deep_sums_in_the_body`)
        ("sum(1, n, 1, sum(…))", |n| format!("{}x{}", "sum(1, n, 1, ".repeat(n), ")".repeat(n))),
        // piecewise functions inside the otherwise, and inside a piece (7d)
        ("{x<0: 1, {x<0: 1, …}}", |n| format!("{}x{}", "{x<0: 1, ".repeat(n), "}".repeat(n))),
        ("{x<0: {x<0: …, 1}, 1}", |n| format!("{}x{}", "{x<0: ".repeat(n), ", 1}".repeat(n))),
    ]
}

#[test]
fn simplifying_the_deepest_expressions_keeps_guards() {
    for (name, make) in shapes() {
        let text = deepest_accepted(make);
        let shown = on_small_stack(60, move || {
            let e = parse(&text).unwrap();
            let s = simplify(&mathcore::Expr::bin(mathcore::BinOp::Sub, e.clone(), e));
            (s.to_string().len(), s.guards.len(), s.expr)
        });
        assert!(shown.0 > 0, "{name}");
        if name == "1/(1/(…))" || name == "ln(ln(…))" {
            assert_eq!(shown.2, mathcore::Expr::int(0), "{name}");
            assert!(shown.1 > 0, "{name}: what cancelled is kept as guards");
        }
    }
}

#[test]
fn parsing_the_deepest_expressions_fits_half_the_stack() {
    // the margin MAX_DEPTH promises (O2: the deepest sin(…) took ~833 KB of 1 MB before
    // the reader and work_out kept their recursive frames small, ~320 KB after)
    for (name, make) in shapes() {
        let text = deepest_accepted(make);
        let parsed = on_stack(1 << 19, 60, move || parse(&text).is_ok());
        assert!(parsed, "{name}");
    }
}

#[test]
fn the_hessian_determinant_of_the_deepest_expressions_fits_half_the_stack() {
    // the margin MAX_DEPTH promises for the tightest operation: three diffs deep. The
    // deepest sin(…) took ~897 KB of 1 MB until `derivative` and `expand_calculus` kept
    // their recursive frames small (derivatives.md), ~450 KB after.
    for (name, make) in shapes() {
        let n = (1..=4 * MAX_DEPTH).take_while(|n| parse(&make(*n).replace('x', "(x*y)")).is_ok()).last();
        let text = make(n.expect("small ones parse")).replace('x', "(x*y)");
        let finished = on_stack(1 << 19, 60, move || {
            let _ = mathcore::parse_hessdet_with(&format!("z = {text}"), &mathcore::Definitions::default());
            true
        });
        assert!(finished, "{name}");
    }
}

#[test]
fn the_deepest_accepted_expressions_work_everywhere() {
    for (name, make) in shapes() {
        let text = deepest_accepted(make);
        let result = on_small_stack(60, move || everything(&text));
        // refusing the derivative as too deep is fine; crashing or hanging isn't
        if let Err(message) = result {
            assert!(message.contains("too deeply") || message.contains("too big"), "{name}: {message}");
        }
    }
}

#[test]
fn the_hessian_determinant_of_the_deepest_expressions_is_bounded() {
    // each shape rewritten in x and y (x*y in place of x), as deep as it parses; then
    // hessdet of it, the function and the plot: three diffs deep, then D drawn
    for (name, make) in shapes() {
        let n = (1..=4 * MAX_DEPTH)
            .take_while(|n| parse(&make(*n).replace('x', "(x*y)")).is_ok())
            .last()
            .expect("small ones parse");
        let text = make(n).replace('x', "(x*y)");
        let call = format!("hessdet({text}, x, y)");
        let plot = format!("z = {text}");
        let result = on_small_stack(60, move || {
            let d = mathcore::hessian_det(&parse(&text).map_err(|e| e.message)?, "x", "y")
                .map_err(|e| e.message)?;
            // Only that it runs without panicking matters here, not the value.
            let _ = compile(&d, &["x", "y"]).map_err(|e| e.message)?.eval(&[0.7, 0.3]);
            let _ = parse(&call);
            let h = mathcore::parse_hessdet_with(&plot, &mathcore::Definitions::default())
                .map_err(|e| e.message)?;
            let _ = (h.d.eval(&[0.7, 0.3]), h.verdict(&[0.7, 0.3]));
            Ok::<(), String>(())
        });
        if let Err(message) = result {
            assert!(
                message.contains("too deeply") || message.contains("too big") || message.contains("too long"),
                "{name}: {message}"
            );
        }
    }
}

#[test]
fn far_too_deep_expressions_are_errors_not_crashes() {
    for (name, make) in shapes() {
        for n in [MAX_DEPTH + 1, 1_000, 100_000] {
            let text = make(n);
            let result = on_small_stack(60, move || parse(&text).map(|_| ()).map_err(|e| e.message));
            // usually "nested too deeply" (or "too long"); nested |bars| are ambiguous, so they fail earlier
            result.expect_err(name);
        }
    }
}

#[test]
fn a_million_characters_is_an_error_quickly() {
    assert!(parse(&"x".repeat(mathcore::MAX_LENGTH + 1)).unwrap_err().message.contains("too long"));
    for text in
        ["x+".repeat(500_000) + "x", "(".repeat(1_000_000), "1".repeat(1_000_000), "sin".repeat(300_000)]
    {
        on_small_stack(60, move || {
            let _ = parse(&text);
        });
    }
}

#[test]
fn repeated_derivatives_stop_before_they_explode() {
    // each diff of a product roughly doubles it: without a size limit, 10 never finish
    for k in [1, 4, 8, 12, 20] {
        let mut text = "x^x*sin(x)".to_string();
        for _ in 0..k {
            text = format!("diff({text}, x)");
        }
        let result = on_small_stack(60, move || everything(&text));
        if let Err(message) = result {
            assert!(message.contains("too big") || message.contains("too deeply"), "{k} diffs: {message}");
        }
    }
}

#[test]
fn nested_integrals_have_a_cost_limit() {
    // √√(v²): no antiderivative is found, so these stay numeric when read (C3; x + a, √v, whose
    // guard holds on [0, 1], and √|v|, split by sign, are exact)
    let nest = |levels: usize| {
        let mut text = "x".to_string();
        for v in ["a", "b", "c", "d", "f"].iter().take(levels) {
            text = format!("integrate({text} + sqrt(sqrt({v}^2)), {v}, 0, 1)");
        }
        text
    };
    // three deep: fine (262 144 evaluations per point); each ∫₀¹ √v dv adds 2/3
    let value = on_small_stack(60, move || compile(&parse(&nest(3)).unwrap(), &["x"]).unwrap().eval(&[1.0]));
    assert!((value - 3.0).abs() < 1e-5, "{value}");
    // four and five deep: refused, quickly
    for levels in [4, 5] {
        let message =
            on_small_stack(60, move || compile(&parse(&nest(levels)).unwrap(), &["x"]).unwrap_err().message);
        assert!(message.contains("evaluations per point"), "{message}");
    }
}

#[test]
fn numbers_at_the_edges_of_f64() {
    // exact up to MAX_BITS (I3a); past it, an f64, and past that too large
    assert!(matches!(parse("1e400"), Ok(mathcore::Expr::Num(mathcore::Number::Exact(_)))));
    assert!(parse("1e10000").unwrap_err().message.contains("too large"));
    assert!(parse("x^1e10000").unwrap_err().message.contains("too large"));
    // too small to be a fraction: approximate, and as an f64 it underflows to 0
    assert_eq!(parse("1e-10000").unwrap(), mathcore::Expr::Num(mathcore::Number::Approx(0.0)));
    assert_eq!(compile(&parse("1.7e308").unwrap(), &[]).unwrap().eval(&[]), 1.7e308);
    // values that overflow while evaluating are fine: they're ±inf, then not drawn
    let f = compile(&parse("1e300*x^2").unwrap(), &["x"]).unwrap();
    assert_eq!(f.eval(&[1e10]), f64::INFINITY);
}

#[test]
fn canonical_forms_of_the_deepest_expressions() {
    for (name, make) in shapes() {
        let text = deepest_accepted(make);
        let printed = on_small_stack(60, move || {
            let e = parse(&text).unwrap();
            // e − e compares the deepest atoms with each other, all the way down
            let zero = mathcore::Canon::of(&mathcore::Expr::bin(mathcore::BinOp::Sub, e.clone(), e.clone()));
            assert_eq!(zero.and_then(|c| c.to_expr()), Some(mathcore::Expr::int(0)), "{text}");
            let c = mathcore::Canon::of(&e)?;
            let e = c.to_expr()?;
            Some((e.to_string(), mathcore::Canon::of(&e) == Some(c)))
        });
        if let Some((text, same)) = printed {
            assert!(same, "{name}: {text} doesn't read back as itself");
        }
    }
}

#[test]
fn expanding_the_deepest_expressions() {
    for (name, make) in shapes() {
        let text = deepest_accepted(make);
        let wrapped = format!("({text} + 1)^2");
        on_small_stack(60, move || {
            for text in [text, wrapped] {
                let Ok(e) = parse(&text) else { continue }; // wrapped, it can be too deep
                if let Ok(x) = mathcore::expand(&e) {
                    assert_eq!(mathcore::expand(&x).as_ref(), Ok(&x), "{name}: expanding twice");
                }
            }
        });
    }
}

#[test]
fn expanding_is_bounded() {
    let expand = |text: &str| mathcore::expand(&parse(text).unwrap()).map_err(|e| e.message);
    on_small_stack(60, move || {
        // refused before multiplying: too many terms, or too much work to get there
        assert!(expand("(x + 1)^100000").unwrap_err().contains("more than 5000 terms"));
        assert!(expand("(x + 1)^100000000000000000000").unwrap_err().contains("more than 5000 terms"));
        assert!(expand("(x + 1)^1000").unwrap_err().contains("more than 20000 multiplications"));
        assert!(expand("(x + y + z)^100").is_err());
        // the work is counted across the whole expansion
        assert!(expand("(x + 1)^100 + (y + 1)^100 + (z + 1)^100").unwrap_err().contains("multiplications"));
        // each level squares the size
        assert!(expand("((((x + 1)^9 + y)^9 + z)^9 + 1)^9").is_err());
        // worked out, but more terms than a formula can be written with
        assert!(expand("(x + 1)^120").unwrap_err().contains("write out"));
        // the most that can be written: one factor at a time
        assert!(expand("(x + 1)^97").is_ok());
        // coefficients past i128 are exact (I3a); past MAX_BITS, or an approximate one past
        // f64, they can't be worked out
        assert_eq!(expand("(x + 10^30)^2").unwrap().to_string(), "x^2 + 2e30*x + 1e60");
        assert_eq!(expand("(x + 10^200)^2").unwrap().to_string(), "x^2 + 2e200*x + 1e400");
        assert!(expand("(x + 10^6000)^2").unwrap_err().contains("too big to work out"));
        assert!(expand("(x + approx(1e200))^2").unwrap_err().contains("too big to work out"));
        // many different groups multiplied together
        let product: Vec<String> = (1..=60).map(|k| format!("(x + {k})")).collect();
        assert!(expand(&product.join("*")).is_ok());
    });
}

/// a₁ + a₂ + … as a balanced tree, so thousands of terms are only a few levels deep.
fn balanced(op: mathcore::BinOp, mut parts: Vec<mathcore::Expr>) -> mathcore::Expr {
    while parts.len() > 1 {
        let mut pairs = Vec::new();
        let mut rest = parts.into_iter();
        while let Some(a) = rest.next() {
            pairs.push(match rest.next() {
                Some(b) => mathcore::Expr::bin(op, a, b),
                None => a,
            });
        }
        parts = pairs;
    }
    parts.pop().expect("at least one part")
}

#[test]
fn canonical_forms_of_wide_expressions_and_huge_numbers() {
    use mathcore::{BinOp, Canon, Expr};
    on_small_stack(60, || {
        // 5000 different terms: canonical, but too many to print as one chain
        let powers: Vec<Expr> =
            (0..5000).map(|k| Expr::bin(BinOp::Pow, Expr::var("x"), Expr::int(k))).collect();
        let sum = Canon::of(&balanced(BinOp::Add, powers.clone())).expect("a canonical form");
        assert_eq!(sum.to_expr(), None);
        // the same terms, cancelled in a different order, and multiplied together
        let negated: Vec<Expr> = powers.iter().rev().map(|p| Expr::negate(p.clone())).collect();
        let zero = Canon::of(&balanced(BinOp::Add, [powers.clone(), negated].concat())).unwrap();
        assert_eq!(zero.to_expr(), Some(Expr::int(0)));
        let product = Canon::of(&balanced(BinOp::Mul, powers)).unwrap();
        assert_eq!(product.to_expr().unwrap().to_string(), "x^12497500");
        // coefficients past i128 stay exact (I3a); powers past i64 can't be canonical
        let big = vec![parse("100000000000000000000000000000000000000*x").unwrap(); 64];
        let c = Canon::of(&balanced(BinOp::Add, big)).unwrap();
        assert_eq!(c.to_expr().unwrap().to_string(), "6.4e39*x");
        assert_eq!(Canon::of(&parse("(x^4611686018427387904)^4").unwrap()), None);
        assert!(Canon::of(&parse("x^100000000000000000000000000000").unwrap()).is_some());
        assert_eq!(Canon::of(&parse("approx(1e300)*x*approx(1e300)").unwrap()), None);
    });
}

#[test]
fn exact_fractions_answer_quickly_for_any_size() {
    use mathcore::Rational;
    on_small_stack(60, || {
        // a literal far too long to fit, and one whose zeros make it fit
        let digits = "9".repeat(100_000);
        assert_eq!(Rational::from_decimal(&digits), None);
        let tenth = format!("0.1{}", "0".repeat(100_000));
        assert_eq!(Rational::from_decimal(&tenth), Rational::new(1, 10));
        assert_eq!(Rational::from_decimal("1e9223372036854775807"), None);
        assert_eq!(Rational::from_decimal("1e-9223372036854775808"), None);
        // the slowest paths: the longest comparisons (neighbouring Fibonacci ratios, the
        // worst case for Euclid), long decimals, and huge powers
        let (mut a, mut b) = (1i128, 1i128);
        while let Some(c) = a.checked_add(b) {
            (a, b) = (b, c);
        }
        let (p, q) = (Rational::new(b, a).unwrap(), Rational::new(a, b - a).unwrap());
        let _ = (p.cmp(&q), p.to_f64(), q.to_f64(), p.to_decimal());
        let tiny = Rational::new(1, 1i128 << 126).unwrap();
        assert!(tiny.to_decimal().is_some_and(|text| text.len() == 128));
        assert_eq!(Rational::integer(3).pow(i32::MAX), None);
        assert_eq!(Rational::integer(1).pow(i32::MIN), Some(Rational::ONE));
    });
}

/// Numbers at `MAX_BITS` (I3a): the slowest arithmetic there is, each step under a second
/// or so in a debug build, and what would pass the bound refused before it's worked out.
#[test]
fn numbers_at_the_bound_answer_quickly() {
    on_small_stack(60, || {
        let two = Rational::integer(2);
        let top = two.pow(MAX_BITS as i32 - 1).unwrap(); // MAX_BITS bits
        let below = top.checked_sub(&Rational::ONE).unwrap();
        // the largest products and quotients
        assert_eq!(top.checked_mul(&top), None);
        let half = two.pow(MAX_BITS as i32 / 2 - 1).unwrap();
        assert!(half.checked_mul(&half.checked_add(&Rational::ONE).unwrap()).is_some());
        let q = below.checked_div(&half.checked_add(&Rational::ONE).unwrap()).unwrap();
        // comparing and printing fractions of MAX_BITS-bit parts
        let _ = (q.cmp(&top), q.to_f64(), q.to_string().len(), below.to_string().len());
        // the worst case for Euclid's gcd: neighbouring Fibonacci numbers near the bound
        let (mut a, mut b) = (Integer::ONE, Integer::ONE);
        while let Some(c) = a.checked_add(&b) {
            (a, b) = (b, c);
        }
        assert_eq!(a.gcd(&b), Integer::ONE);
        let _ = Rational::of(b.clone(), a.clone()).unwrap().cmp(&Rational::of(a.clone(), b.clone()).unwrap());
        // roots and square parts of the largest numbers
        let square = half.checked_mul(&half).unwrap();
        assert_eq!(square.sqrt_exact(), Some(half.clone()));
        assert!(b.square_part().is_some());
        // decimals: the longest that read, and fractions whose decimal would be huge
        let longest = "9".repeat(9_864);
        assert!(Rational::from_decimal(&longest).is_some());
        assert!(top.recip().unwrap().to_decimal().is_some());
        // powers refused before they're worked out, however big
        assert_eq!(Rational::integer(9).pow(i32::MAX), None);
        assert_eq!(Integer::from(3i64).checked_pow(u32::MAX), None);
    });
}

/// The same at the level of expressions: literals, powers and products near the bound,
/// read, worked out, printed and drawn.
#[test]
fn huge_exact_numbers_in_formulas() {
    for text in [
        "9^9^9",
        "2^32767*x",
        "2^32767 + 2^32767",
        "(2^20000)^2",
        "1/2^32767",
        "10^9000*10^9000",
        "2^1000*x + 1",
        "x^2 + 2^16000*x + 2^32000",
        "factor(x^2 + 2^16000*x + 2^32000)",
        "expand((x + 2^8000)^4)",
        "sqrt(2^30001)",
        // fractional powers of huge numbers: the exact root is tried, in time (Newton, and
        // refused at once when the denominator is past the number's bits)
        "(2^30000)^(1/3)",
        "(2^32000)^(1/2)",
        "(2^32000)^(1/7)",
        "(3^20000)^(1/100)",
        "(2^30000 + 1)^(1/3)",
        "2^(1/1000000000)",
        "(2^30000)^(1/1000000000000)",
        "(2^30000)^(3/7)",
        "(7^10000)^(-1/10000)",
    ] {
        on_small_stack(60, move || {
            let _ = everything(text);
            let _ = parse(text).map(|e| e.to_string());
        });
    }
    let digits = "7".repeat(9_000);
    on_small_stack(60, move || {
        let e = parse(&digits).unwrap();
        assert_eq!(parse(&e.to_string()), Ok(e.clone()), "a 9000-digit number reads back");
        let _ = everything(&format!("{digits}*x^2 + x"));
    });
}

#[test]
fn contour_levels_are_bounded_for_any_values_and_interval() {
    let spans = [(0.0, 1e300), (-1e308, 1e308), (1e18, 1e18 + 1e6), (0.0, 1e-300), (-1e-9, 1e-9), (0.0, 1.0)];
    let intervals = [None, Some(1e-300), Some(1e-6), Some(1.0), Some(1e300), Some(f64::MIN_POSITIVE)];
    for (lo, hi) in spans {
        for interval in intervals {
            let levels = on_small_stack(60, move || contour_levels(&[lo, hi], interval, MAX_LEVELS));
            assert!(levels.len() <= MAX_LEVELS + 1, "{lo}..{hi} every {interval:?}: {} levels", levels.len());
            assert!(
                levels.iter().all(|c| c.is_finite() && lo < *c && *c < hi),
                "{lo}..{hi} every {interval:?}"
            );
        }
    }
}

#[test]
fn equations_from_odd_text() {
    for text in
        ["", "=", "==", "y =", "= x", "y = x = z", "θ = x", "y = θ", "y = 😀", "Y = x", "y = x²", "\0", "\t"]
    {
        let text = text.to_string();
        on_small_stack(60, move || {
            let _ = parse_equation(&text);
        });
    }
}

// ---- definitions (Python roadmap Step 4) ----

fn resolve(texts: Vec<String>) -> Result<mathcore::Definitions, String> {
    let list: Vec<mathcore::Definition> = texts
        .iter()
        .map(|t| mathcore::parse_definition(t))
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    mathcore::Definitions::new(&list).map_err(|e| e.to_string())
}

/// 0 → "qa", 1 → "qb", ..., 26 → "qab": distinct letters-only names.
fn name(mut n: usize) -> String {
    let mut name = String::from("q");
    loop {
        name.push(char::from(b'a' + (n % 26) as u8));
        n /= 26;
        if n == 0 {
            return name;
        }
    }
}

#[test]
fn long_chains_of_definitions_resolve() {
    let count = mathcore::MAX_DEFINITIONS;
    // each constant uses the one before: the dependency walk goes `count` deep
    let constants: Vec<String> = (0..count)
        .map(|i| if i == 0 { "qa = 1".into() } else { format!("{} = {} + 1", name(i), name(i - 1)) })
        .collect();
    let defs = on_small_stack(60, move || resolve(constants)).expect("a chain resolves");
    assert_eq!(defs.value(&name(count - 1)), Some(mathcore::Number::int(count as i64)));
    // and the same chain as one cycle is refused, naming it
    let cycle: Vec<String> =
        (0..count).map(|i| format!("{} = {} + 1", name(i), name((i + 1) % count))).collect();
    let message = on_small_stack(60, move || resolve(cycle)).expect_err("a cycle");
    assert!(message.starts_with("Circular definition: qa → qb → "), "{message}");
}

#[test]
fn resolve_each_handles_the_longest_chains_and_cycles() {
    let count = mathcore::MAX_DEFINITIONS;
    let parse = |texts: Vec<String>| -> Vec<mathcore::Definition> {
        texts.iter().map(|t| mathcore::parse_definition(t).unwrap()).collect()
    };
    // a chain whose first link is broken: every other link uses a broken one
    let chain: Vec<String> = (0..count)
        .map(|i| if i == 0 { "qa = 1/".into() } else { format!("{} = {} + 1", name(i), name(i - 1)) })
        .collect();
    let defs = parse(chain);
    let problems = on_small_stack(60, move || mathcore::Definitions::resolve_each(&defs).1);
    assert!(problems.iter().all(Option::is_some));
    // one cycle through every definition: each is reported, with the whole cycle
    let cycle: Vec<String> =
        (0..count).map(|i| format!("{} = {} + 1", name(i), name((i + 1) % count))).collect();
    let defs = parse(cycle);
    let problems = on_small_stack(60, move || mathcore::Definitions::resolve_each(&defs).1);
    for problem in &problems {
        let Some(mathcore::Problem::Circular(path)) = problem else { panic!("{problem:?}") };
        assert_eq!(path.len(), count + 1);
    }
}

#[test]
fn functions_that_double_at_every_level_are_refused() {
    // f1(x) = f0(x) + f0(x), ...: written out, f30 would have 2^30 nodes
    let mut texts = vec!["qa(x) = x + x".to_string()];
    for i in 1..30 {
        texts.push(format!("{}(x) = {}(x) + {}(x)", name(i), name(i - 1), name(i - 1)));
    }
    let message = on_small_stack(60, move || resolve(texts)).expect_err("too large");
    assert!(message.contains("too large") || message.contains("add up"), "{message}");
}

#[test]
fn the_deepest_function_bodies_graph_and_evaluate() {
    // graph_of (Revision R1a) clones and compiles a body that's as deep as parsing allows
    let mut graphed = 0;
    let all = shapes().len();
    for (label, make) in shapes() {
        let body = deepest_accepted(make);
        let result = on_small_stack(60, move || {
            let defs = resolve(vec![format!("qa(x, y) = {body}")])?;
            let graph = mathcore::graph_of("qa", &defs).map_err(|e| e.to_string())?;
            let _ = graph.eval(&[0.7, 0.3]);
            Ok::<_, String>(graph.text)
        });
        // a body may be refused (too costly), but never crash or hang
        if let Ok(text) = result {
            assert_eq!(text, "z = qa(x, y)", "{label}");
            graphed += 1;
        }
    }
    assert!(graphed * 2 >= all, "only {graphed} of {all} deepest bodies graphed");
}

#[test]
fn nested_calls_too_deep_are_refused() {
    // f(x) = sin(x); 200 calls deep is more than MAX_DEPTH levels written out
    let calls = format!("{}x{}", "qa(".repeat(200), ")".repeat(200));
    let result = on_small_stack(60, move || {
        let defs = resolve(vec!["qa(x) = sin(x)".into()])?;
        mathcore::parse_with(&calls, &defs).map(|_| ()).map_err(|e| e.to_string())
    });
    assert!(result.is_err());
}

#[test]
fn hostile_definition_text_never_panics() {
    let texts = [
        "a = ",
        "= 2",
        "(((( = 1",
        "f(((x))) = x",
        "f(x,,y) = x",
        "f(x) = )",
        "a = |||",
        "f(x)(y) = 2",
        "a = 1e400",
        "a = integrate(t, t, 0, 1e300)",
        "f(x) = f",
        "a = a",
    ];
    for text in texts {
        let text = text.to_string();
        let _ = on_small_stack(60, move || resolve(vec![text]));
    }
}

#[test]
fn hostile_restrictions_are_errors_not_crashes() {
    let deepest = deepest_accepted(|n| format!("{}x{}", "sin(".repeat(n), ")".repeat(n)));
    let texts = vec![
        format!("{{{deepest} <= 1}}"), // the deepest side: one more level for a − b
        format!("{{0 <= {deepest} <= 1}}"),
        "{x > 0}".repeat(10_000),
        format!("{{{}}}", "x < ".repeat(10_000) + "1"), // a 10 000-long chain
        "{".repeat(100_000),
        "}".repeat(100_000),
        "{<<<<>>>>==}".to_string(),
        "{x <= 1}{".to_string(),
    ];
    for text in texts {
        let result = on_small_stack(60, move || {
            match mathcore::parse_restrictions(&text, &mathcore::Definitions::default()) {
                Ok(r) => r.compile(&["x"]).map(|c| c.m(&[0.5])).map(|_| ()).map_err(|e| e.message),
                Err(e) => Err(e.message),
            }
        });
        let _ = result; // refused or worked out: either is fine, crashing or hanging isn't
    }
}

/// Groups inside groups with approximate numbers, which can't be multiplied out: settling
/// them (canon.rs `settle`) recurses once per level. (Not in `shapes`: approximate
/// coefficients cancel to approx(0), not to an exact 0.)
#[test]
fn the_deepest_approximate_groups_simplify() {
    let text =
        deepest_accepted(|n| format!("{}x{}", "approx(0.5)*(x + approx(0.5)*(".repeat(n), "))".repeat(n)));
    let same = on_small_stack(60, move || {
        let e = parse(&text).unwrap();
        let once = simplify(&e);
        let twice = simplify(&once.expr);
        let _ = (everything(&text), simplify(&mathcore::Expr::bin(mathcore::BinOp::Sub, e.clone(), e)));
        once == twice
    });
    assert!(same, "simplifying again changes nothing");
}

// ---- polynomials (Track C, C2b) ----

fn whole(coeffs: impl IntoIterator<Item = i128>) -> Poly {
    Poly::new(coeffs.into_iter().map(Rational::integer).collect()).unwrap()
}

/// x^n + c.
fn power_plus(n: usize, c: i128) -> Poly {
    let mut coeffs = vec![0; n + 1];
    coeffs[0] = c;
    coeffs[n] = 1;
    whole(coeffs)
}

/// Polynomials at the degree limit: multiplying, dividing, gcds and square-free parts all
/// finish quickly, and are right.
#[test]
fn polynomials_of_the_highest_degree() {
    on_small_stack(60, || {
        let top = MAX_POLY_DEGREE;
        // the most work one multiplication or division can be: half the degree each
        let half: Poly = whole((0..=top as i128 / 2).map(|k| k % 5 + 1));
        let square = half.checked_mul(&half).expect("small coefficients fit");
        assert_eq!(square.degree(), Some(top));
        assert_eq!(square.div_rem(&half), Some((half.clone(), Poly::zero())));
        // dense all-ones: gcd(1 + x + ⋯ + x^1000, 1 + ⋯ + x^999) is 1
        let ones = |n: usize| whole(vec![1; n + 1]);
        assert_eq!(ones(top).gcd(&ones(top - 1)), Some(whole([1])));
        // x^1000 − 1 and x^999 − 1 share only x − 1
        assert_eq!(power_plus(top, -1).gcd(&power_plus(top - 1, -1)), Some(whole([-1, 1])));
        // x^1000: one root of multiplicity 1000, so a thousand rounds of Yun
        let sf = power_plus(top, 0).square_free().unwrap();
        assert_eq!(sf.parts.len(), top);
        assert_eq!(sf.parts[top - 1], whole([0, 1]));
        // the polynomial in x^1000 that reads out of text
        let c = Canon::of(&parse("x^1000 - 3*x^500 + 1").unwrap()).unwrap();
        let x = Canon::of(&parse("x").unwrap()).unwrap();
        assert_eq!(Poly::of(&c, &x).and_then(|p| p.degree()), Some(top));
        assert_eq!(Poly::of(&Canon::of(&parse("x^1001").unwrap()).unwrap(), &x), None);
    });
}

/// Fibonacci polynomials (F₍ₙ₊₁₎ = x·Fₙ + Fₙ₋₁), where Euclid's algorithm over the
/// fractions loses one degree per round while the coefficients grow; it overflowed before
/// O4b. Modulo a prime nothing grows, so every gcd answers, fast.
#[test]
fn growing_coefficients_end_in_overflow_not_a_wrong_answer() {
    on_small_stack(60, || {
        let x = whole([0, 1]);
        let (mut a, mut b) = (whole([1]), x.clone());
        let mut tried = 0;
        while let Some(next) = b.checked_mul(&x).and_then(|bx| bx.checked_add(&a)) {
            (a, b) = (b, next);
            // consecutive Fibonacci polynomials have no common factor
            assert_eq!(b.gcd(&a), Some(whole([1])), "gcd(F{}, F{})", tried + 2, tried + 1);
            tried += 1;
        }
        assert!(tried > 50, "the coefficients fit for a while ({tried})");
        // and with coefficients at i128's edge, every operation answers or says no
        let edge = whole([i128::MAX, i128::MAX - 1, 1]);
        let other = whole([i128::MAX - 2, 1]);
        let _ = (edge.gcd(&other), edge.square_free(), edge.div_rem(&other), edge.primitive());
        let _ = (edge.checked_mul(&edge), edge.derivative(), edge.eval(&Rational::integer(i128::MAX)));
    });
}

// ---- factoring (Track C, C2c) ----

/// Factoring at the limits: the highest degree, constant terms with thousands of divisors,
/// coefficients near i128's edge. Each answers quickly, and what it answers is right.
#[test]
fn factoring_is_bounded() {
    on_small_stack(60, || {
        let top = MAX_POLY_DEGREE;
        // x^1000 − 1: square-free, roots ±1, x² + 1 (Kronecker, C4: 4 divides 1000), the
        // rest (degree 996) stays
        let f = power_plus(top, -1).factor().unwrap();
        assert_eq!(f.factors.len(), 4);
        // x^1000: one root, a thousand times
        assert_eq!(power_plus(top, 0).factor().unwrap().factors, vec![(whole([0, 1]), top as u32)]);
        // 963761198400 has 6720 divisors: lead and constant both, no rational root, so the
        // candidates run out the work limit, never the clock
        let many = 963_761_198_400i128;
        let mut coeffs = vec![1; top + 1];
        (coeffs[0], coeffs[top]) = (many, many);
        let f = whole(coeffs.clone()).factor().unwrap();
        assert!(f.factors.iter().all(|(g, _)| g.degree().is_some()));
        coeffs.truncate(6);
        (coeffs[0], coeffs[5]) = (many, many);
        let _ = whole(coeffs).factor().unwrap();
        // constant terms past 10^12 and at i128's edge
        let _ = whole([i128::MAX, 0, 1]).factor().unwrap();
        let _ = whole([i128::MAX, i128::MAX - 1, 1]).factor();
        let _ = whole([-(10i128.pow(30)) * 7, 10i128.pow(30), -7, 1]).factor().unwrap();
        // through text: the highest degree, and expanding past the limit leaves it as written
        let factor = |text: &str| mathcore::factor(&parse(text).unwrap()).map(|e| e.to_string());
        // (x − 1)(x + 1) and a 500-term factor: too long to print, so refused
        assert!(factor("x^1000 - 1").unwrap_err().message.contains("write out"));
        // (x - 1)(x + 1)(x^2 + 1) and the rest (its larger cyclotomic factors need more
        // than rational roots and quadratics)
        assert_eq!(factor("x^100 - 1").unwrap().matches('(').count(), 4);
        assert_eq!(factor("(x + 1)^1000 - 1").unwrap(), "(x + 1)^1000 - 1");
        assert!(factor("(x + y)^60").is_ok());
        // a number past f64 is kept as written, no variable to factor in
        assert_eq!(factor("x^2 - approx(1e300)^2").unwrap(), "-approx(1e300)^2 + x^2");
        assert_eq!(factor("x^2 - 2^100000").unwrap(), "-2^100000 + x^2");
        // 2^1000 is a number now (I3a): x² minus its 302 digits, unfactored (its square
        // root's divisors are past the trial division's reach)
        assert!(factor("x^2 - 2^1000").unwrap().starts_with("x^2 - 10715086071862673"));
    });
}

/// Denominators inside denominators, as deep as the parser allows: factoring recurses
/// through them, on the small stack.
#[test]
fn factoring_the_deepest_fractions() {
    on_small_stack(60, || {
        let text = deepest_accepted(|n| format!("{}x{}", "1/(1 + ".repeat(n), ")".repeat(n)));
        let _ = mathcore::factor(&parse(&text).unwrap());
        let text = deepest_accepted(|n| format!("{}x{}", "(x^2 - 1)*(".repeat(n), ")".repeat(n)));
        let _ = mathcore::factor(&parse(&text).unwrap());
    });
}

// ---- cancelling common factors (Track C, C2d) ----

/// Cancelling at the degree limit, and where Euclid's coefficients pass i128: an answer
/// (cancelled or as it was), quickly, on the small stack.
#[test]
fn cancelling_is_bounded() {
    on_small_stack(60, || {
        let s = |text: &str| simplify(&parse(text).unwrap()).to_string();
        // x^100 − 1 over x^50 − 1: the gcd is x^50 − 1, the quotient x^50 + 1
        assert!(s("(x^100 - 1)/(x^50 - 1)").starts_with("x^50 + 1 {"));
        // at the degree limit it cancels too, but x^500 − 1's guard has a 250-term factor,
        // too long to print: then the input stays as it is, rather than lose its hole
        assert_eq!(s("(x^1000 - 1)/(x^500 - 1)"), "(x^1000 - 1)/(x^500 - 1)");
        // dense, with growing coefficients: whatever comes out, it comes out
        let dense = (0..=40).map(|k| format!("{}*x^{k}", k % 7 + 1)).collect::<Vec<_>>().join(" + ");
        let _ = s(&format!("({dense})/({dense} + 1)"));
        let _ = s(&format!("({dense})^2/(({dense})*(x + 1))"));
        // a hundred terms, each a fraction to cancel
        let many = (1..=100).map(|k| format!("(x^2 - {k}^2)/(x - {k})")).collect::<Vec<_>>().join(" + ");
        if let Ok(e) = parse(&many) {
            let _ = simplify(&e);
        }
    });
}

// ---- partial fractions and the linear solver (Track C, C2e) ----

/// `apart` at its degree limit and past it, and the solver at its size limit: an answer or
/// a `MathError`, quickly, on the small stack.
#[test]
fn partial_fractions_are_bounded() {
    on_small_stack(60, || {
        let apart = |text: &str| mathcore::apart(&parse(text).unwrap(), Some("x"));
        // 30 distinct linear factors: a 30 × 30 system (the result is too long to print)
        let roots: Vec<String> = (1..=30).map(|k| format!("(x - {k})")).collect();
        let _ = apart(&format!("1/({})", roots.join("*")));
        // 20 of them works (15 passed i128 in the elimination over fractions before O4c,
        // docs/design/numbers.md)
        let roots: Vec<String> = (1..=20).map(|k| format!("(x - {k})")).collect();
        assert!(apart(&format!("1/({})", roots.join("*"))).is_ok());
        // a repeated factor to the 30th power
        assert!(apart("1/(x + 1)^30").is_ok());
        // past the limit, refused
        assert!(apart("1/(x^31 + 1)").unwrap_err().message.contains("up to 30"));
        // coefficients at i128's edge: an answer or an error, never a crash
        let _ = apart("1/((x - 170141183460469231731687303715884105727)*(x + 1))");
        let _ = apart("(x^20 + 1)/((x - 1)^10*(x + 1)^10)");
        // the largest system: a dense 64 × 64 with small numbers
        let n = mathcore::MAX_UNKNOWNS;
        let int = |k: i128| Rational::integer(k);
        let rows: Vec<Vec<Rational>> = (0..n)
            .map(|i| {
                (0..n).map(|j| int(if i == j { 200 } else { ((i * 7 + j * 3) % 5) as i128 - 2 })).collect()
            })
            .collect();
        let _ = mathcore::solve_linear(&rows, &vec![int(1); n]);
    });
}

#[test]
fn integrating_what_has_no_antiderivative_stops_quickly() {
    // every method tried, every candidate u, nested u-substitutions and parts: the depth
    // limit and the work budget end it (C3)
    for text in [
        "e^(x^2)*sin(x)/x + x^x",
        "sin(sin(sin(x)))*cos(cos(x))^3*ln(x + sin(x))",
        "1/(x^7 + x^3 + 1) + atan(x)^5*e^(sin(x))",
    ] {
        let text = text.to_string();
        let message = on_small_stack(60, move || {
            mathcore::antiderivative(&parse(&text).unwrap(), "x").unwrap_err().message
        });
        assert!(message.contains("no antiderivative found"), "{message}");
    }
}

#[test]
fn log_parts_over_big_denominators_stop_quickly() {
    // O8g's cases (organization.md; cas/i3-risch.md, "slow proofs of none"): a ln level times a
    // polynomial in x over a denominator of degree 12 in eˣ, where the work limits nest (SIN's
    // search, then the Risch algorithm's residue criterion over a tower). 50 s and 104 s in
    // debug before its resultants were worked out at points first; now well under a second
    let tail = "e^x*(e^(11x) + 5)/(e^(12x) - 3*e^(7x) + 2)";
    let mut cases: Vec<String> = ["x", "ln(x)", "x*ln(x)", "x^2*ln(x)", "sin(x)*x"]
        .iter()
        .map(|head| format!("{head}*{tail}"))
        .collect();
    cases.push(
        "(12e^(12x) - 3*(ln(x) + 1 + 7x*ln(x))*e^(7x))/(e^(12x) - 3x*ln(x)*e^(7x) + 2) + x*ln(x)*e^x"
            .to_string(),
    );
    cases.push("(6e^(6x) + ln(x) + 1)/(1 + (e^(6x) + x*ln(x))^2) + x*ln(x)*e^x".to_string());
    for text in cases {
        let shown = text.clone();
        let message = on_small_stack(60, move || {
            mathcore::antiderivative(&parse(&text).unwrap(), "x").unwrap_err().message
        });
        let ended = ["no antiderivative found", "has no elementary antiderivative"];
        assert!(ended.iter().any(|m| message.contains(m)), "{shown}: {message}");
    }
}

#[test]
fn towers_at_their_limits_stop_quickly() {
    // I3d: when nothing finds an antiderivative, the integrand is read into a Risch tower to
    // say why it's undecided. Tall towers whose fractions share factors (gcds a level down
    // at every level), exps that are powers of each other (readings that start over), and
    // big powers: each ends, decided or past a bound. Nine nested ln(1/u + x²) or
    // atan(u² + 1/x) took SIN itself minutes before u-substitution had a size budget
    // (`MAX_SUBSTITUTION_WORK`); now seconds in debug
    let nest =
        |make: &dyn Fn(String) -> String, n: usize| (0..n).fold("x".to_string(), |inner, _| make(inner));
    let mut cases = vec![
        nest(&|u| format!("1/(e^(1/({u} + 1)) + x)"), 8),
        nest(&|u| format!("ln(1/({u}) + x^2)"), 9),
        nest(&|u| format!("atan(({u})^2 + 1/x)"), 9),
        nest(&|u| format!("(e^({u}) + ln({u}))/(x + 1)"), 4),
        (1..=9).map(|k| format!("e^(x/{k})")).collect::<Vec<_>>().join(" + "),
        "e^(x^2)*(e^(x^2/3) + e^(x^2/5) + e^(x^2/7))^20".to_string(),
        "ln(x^900 + 1)*e^(x^500)/(x^300 + 2)".to_string(),
        "tanh(x)^30*sinh(2*x)^10/cosh(3*x)^10".to_string(),
    ];
    cases.push(format!("sin(x)*{}", cases[0]));
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let message =
            on_small_stack(60, move || match mathcore::antiderivative(&parse(&text).unwrap(), "x") {
                Ok(_) => String::new(),
                Err(e) => e.message,
            });
        let ended = ["no antiderivative found", "has no elementary antiderivative"];
        assert!(message.is_empty() || ended.iter().any(|m| message.contains(m)), "{shown}: {message}");
    }
}

#[test]
fn solving_is_bounded() {
    // C4: the deepest expressions of each shape, a degree past what's worth factoring, a
    // discriminant with a huge prime in it, and a quartic Kronecker's search can't split
    let mut cases: Vec<String> =
        shapes().into_iter().map(|(_, make)| format!("solve({} = 1, x)", deepest_accepted(make))).collect();
    cases.push("solve(x^900 - 2x + 1 = 0, x)".to_string());
    cases.push("solve(x^2 - 2*170141183460469231731687303715884105727, x)".to_string());
    cases.push("solve(x^2 - 1000000007*x + 3, x)".to_string());
    cases.push("solve(x^4 + 997*x^3 + 991*x^2 + 983*x + 977, x)".to_string());
    cases.push("solve((x + 1)^60 - 3, x)".to_string());
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        // an answer or an error, never a crash or a hang
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn undoing_is_bounded() {
    // C4d: the deepest chains with x once, each step undone; cases that double at every
    // step (past MAX_CASES: an error); a target that grows at every step; families under
    // everything else
    let chains: [fn(usize) -> String; 7] = [
        |n| format!("{}x{}", "abs(".repeat(n), ") - 1".repeat(n)),
        |n| format!("{}x{}", "sqrt(".repeat(n), ")".repeat(n)),
        |n| format!("{}x{}", "e^(".repeat(n), ")".repeat(n)),
        |n| format!("{}x{}", "ln(".repeat(n), " + 3)".repeat(n)),
        |n| format!("{}x{}", "(".repeat(n), "^2 + 1)".repeat(n)),
        |n| format!("{}sin(x){}", "sqrt(".repeat(n), " + 2)".repeat(n)),
        |n| format!("{}x{}", "2^(".repeat(n), "/3 - 1)".repeat(n)),
    ];
    for make in chains {
        let text = format!("solve({} = 2, x)", deepest_accepted(make));
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        // an answer or an error, never a crash or a hang
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn systems_are_bounded() {
    // C4e: the deepest expressions as one equation of a system, and a product to multiply
    // out; the most unknowns, with Vandermonde matrices in big powers (one solution: past
    // MAX_SYSTEM_WORK, and under it), a Hilbert matrix (exact, ill-conditioned), and a
    // singular one, reduced
    use mathcore::{BinOp, Expr, MAX_SYSTEM, solve_system};
    fn int(k: usize) -> Expr {
        Expr::int(i64::try_from(k).expect("small"))
    }
    let mut texts: Vec<String> = shapes()
        .into_iter()
        .map(|(_, make)| format!("solve({} = 1, y = 2, x, y)", deepest_accepted(make)))
        .collect();
    texts.push(format!("solve({} = 1, x + y = 0, x, y)", "(x + y) * ".repeat(200) + "1"));
    for text in texts {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
    let n = MAX_SYSTEM;
    let unknowns: Vec<String> = (0..n).map(name).collect();
    let system = |entry: fn(usize, usize) -> Expr| -> Vec<(Expr, Expr)> {
        (0..n)
            .map(|i| {
                let terms = (0..n).map(|j| Expr::bin(BinOp::Mul, entry(i, j), Expr::var(&name(j))));
                (terms.reduce(|a, b| Expr::bin(BinOp::Add, a, b)).expect("n > 0"), Expr::int(1))
            })
            .collect()
    };
    // the first is refused by its work before any (it took half a minute to overflow);
    // the second solves, near the limit
    let cases: [fn(usize, usize) -> Expr; 4] = [
        |i, j| Expr::bin(BinOp::Pow, int(i + 2), int(j * 40 + 1)),
        |i, j| Expr::bin(BinOp::Pow, int(i + 2), int(j * 4 + 1)),
        |i, j| Expr::bin(BinOp::Div, Expr::int(1), int(i + j + 1)),
        |i, j| int((i % 3) * (j + 1)),
    ];
    for entry in cases {
        let equations = system(entry);
        let unknowns = unknowns.clone();
        let answer = on_small_stack(60, move || solve_system(&equations, &unknowns).map(|s| s.to_string()));
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()));
    }
}

#[test]
fn systems_with_parameters_are_bounded() {
    // C4g: the fraction-free elimination's entries are minors, with up to k! terms in the
    // parameters. Square systems of every size up to the cap, entries all different symbols
    // (the worst: past MPoly's term limit, an error), few symbols (the entries repeat:
    // answers), and numbers with one parameter; the deepest shapes as an entry; too big.
    use mathcore::{BinOp, Expr, solve_system};
    let unknowns = |n: usize| -> Vec<String> { (0..n).map(name).collect() };
    let system = |n: usize, entry: fn(usize, usize) -> Expr| -> Vec<(Expr, Expr)> {
        (0..n)
            .map(|i| {
                let terms = (0..n).map(|j| Expr::bin(BinOp::Mul, entry(i, j), Expr::var(&name(j))));
                (terms.reduce(|a, b| Expr::bin(BinOp::Add, a, b)).expect("n > 0"), Expr::var("rhs"))
            })
            .collect()
    };
    let cases: [fn(usize, usize) -> Expr; 4] = [
        |i, j| Expr::var(&name(256 + i * 16 + j)),
        |i, j| Expr::var(["a", "b", "c"][(i * 7 + j * 3) % 3]),
        |i, j| Expr::bin(BinOp::Add, Expr::var("a"), Expr::int(i64::try_from(i * j).expect("small"))),
        |i, j| if i == j { Expr::var("a") } else { Expr::int(1) },
    ];
    for n in [2, 4, 5, 8, 12, 13] {
        for entry in cases {
            let (equations, unknowns) = (system(n, entry), unknowns(n));
            let answer =
                on_small_stack(60, move || solve_system(&equations, &unknowns).map(|s| s.to_string()));
            assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "n = {n}");
        }
    }
    // the deepest shapes as one entry
    for (_, make) in shapes() {
        let text = format!("solve(({}) * x + y = 1, x - y = a, x, y)", deepest_accepted(make));
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()));
    }
    // a product of 60 sums as a coefficient: multiplied out past the limits, or not
    let text = format!("solve(({}1) * x + y = 1, x - y = a, x, y)", "(a + b) * ".repeat(60));
    let answer = on_small_stack(60, move || {
        mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
    });
    assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()));
}

#[test]
fn special_cases_are_bounded() {
    // C4i: each special value of a parameter is another solve. A guard with 30 roots, a
    // 12-by-12 system whose determinant has 12 factors, many parameters (guards in several:
    // left as guards), the deepest shapes as a leading coefficient: at most MAX_CASES = 8
    // cases, each one level, answered or an error, never a hang.
    let run = |text: String| {
        on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        })
    };
    let product = |n: i64, v: &str| (1..=n).map(|k| format!("({v} - {k})")).collect::<Vec<_>>().join("*");
    let answer = run(format!("solve({}*x = 1, x)", product(30, "a")));
    let text = answer.expect("the product of 30 factors in a is solved");
    assert!(text.matches("; for ").count() <= 8, "{text}");
    // a diagonal system: D = (a - 1)(a - 2)...(a - 12)
    let unknowns: Vec<String> = "xyztuvwpqrsm".chars().map(String::from).collect();
    let equations: Vec<String> = (0..12).map(|i| format!("(a - {})*{} = 1", i + 1, unknowns[i])).collect();
    let answer = run(format!("solve({}, {})", equations.join(", "), unknowns.join(", ")));
    let text = answer.expect("a diagonal system is solved");
    assert!(text.matches("; for ").count() <= 8, "{text}");
    // many parameters: a guard of several is only a guard
    let params = ["a", "b", "c", "d", "e2", "f", "g", "h"];
    let sum = params.join(" + ");
    let answer = run(format!("solve(({sum})*x + ({sum})*y = 1, (a*b*c)*x + (d*e2*f)*y = g, x, y)"));
    assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()));
    // the deepest shapes as a leading coefficient
    for (_, make) in shapes() {
        let answer = run(format!("solve(({}) * x = 1, x)", deepest_accepted(make)));
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()));
        let answer = run(format!("solve(({}) * x + y = 1, x - y = 2, x, y)", deepest_accepted(make)));
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()));
    }
    // C4j: cases inside cases, 8 in all, MAX_LEVELS deep: a polynomial whose every
    // coefficient is a parameter, and a product of factors with several parameters
    let text = run("solve(a*x^5 + b*x^4 + c*x^3 + d*x^2 + e2*x + f = 0, x)".to_string());
    let text = text.unwrap_or_else(|e| e.to_string());
    assert!(text.matches("; for ").count() <= 8, "{text}");
    let product = (0..12).map(|k| format!("(a{k} + b{k})")).collect::<Vec<_>>().join("*");
    let text = run(format!("solve({product}*x = c, x)")).unwrap_or_else(|e| e.to_string());
    assert!(text.matches("; for ").count() <= 8, "{text}");
}

#[test]
fn stepping_odes_is_bounded() {
    // Step 5a: the deepest right sides, the most steps, and a blow-up, on the small stack
    for (_, make) in shapes() {
        let rhs = deepest_accepted(make).replace('x', "y");
        let answer = on_small_stack(60, move || {
            let system = mathcore::parse_ode_with(&format!("y' = {rhs}"), &mathcore::Definitions::default())?;
            system.trajectory(mathcore::Method::Rk4, 0.0, &[0.5], 1.0, 1000).map(|p| p.len())
        });
        let _ = answer; // a curve or an error, never a crash or a hang
    }
    let points = on_small_stack(60, || {
        let system = mathcore::parse_ode_with("x' = y, y' = -x", &mathcore::Definitions::default()).unwrap();
        system.trajectory(mathcore::Method::Rk4, 0.0, &[1.0, 0.0], 1000.0, mathcore::MAX_STEPS).unwrap().len()
    });
    assert_eq!(points, mathcore::MAX_STEPS + 1);
    let ended = on_small_stack(60, || {
        let system = mathcore::parse_ode_with("y' = exp(y)", &mathcore::Definitions::default()).unwrap();
        system.trajectory(mathcore::Method::Euler, 0.0, &[0.0], 100.0, 10_000).unwrap().len()
    });
    assert!(ended < 10_001);
}

#[test]
fn writing_wgsl_is_bounded() {
    // Step 5e1: the deepest rates and the longest, written as WGSL on the small stack
    for (_, make) in shapes() {
        let rhs = deepest_accepted(make).replace('x', "y");
        let answer = on_small_stack(60, move || {
            let system = mathcore::parse_ode_with(&format!("y' = {rhs}"), &mathcore::Definitions::default())?;
            system.wgsl_rates().map(|text| text.len())
        });
        let _ = answer; // a text or an error, never a crash or a hang
    }
    let lets = on_small_stack(60, || {
        let defs = mathcore::Definitions::new(&[mathcore::parse_definition(
            "g(u) = sin(u) * cos(u) + tan(u) * exp(u)",
        )
        .unwrap()])
        .unwrap();
        let deep = (0..6).fold("y".to_string(), |inner, _| format!("g({inner})"));
        let system = mathcore::parse_ode_with(&format!("y' = {deep}"), &defs).unwrap();
        system.wgsl_rates().unwrap().matches("let v").count()
    });
    assert!(lets <= mathcore::MAX_WGSL_NODES);
    // the largest cloud
    let numbers = on_small_stack(60, || {
        let cloud = mathcore::Cloud::Normal { sigma: 8.0, within: vec![(-10.0, 10.0); 3] };
        mathcore::seed_points(0, mathcore::MAX_PARTICLES, &cloud).unwrap().len()
    });
    assert_eq!(numbers, 3 * mathcore::MAX_PARTICLES);
}

#[test]
fn trig_powers_at_the_bound() {
    // I2: the largest powers reduce quickly on a 1 MB stack; one past the bound is not found
    let top = MAX_TRIG_POWER;
    for text in [
        format!("integrate(sin(x)^{top}*cos(x)^{top}, x)"),
        format!("integrate(tan(x)^{top}*sec(x)^{top}, x)"),
        format!("integrate(cot(3x + 1)^{top}*csc(3x + 1)^{}, x)", top - 1),
        format!("integrate(sin(x)^{top}*cos(x)^{top}, x, 0, 1)"),
    ] {
        let found = on_small_stack(60, move || parse(&text).map(|e| size(&e)));
        assert!(found.is_ok(), "{found:?}");
    }
    let past = on_small_stack(60, move || parse(&format!("integrate(sin(x)^{}, x)", top + 1)).is_err());
    assert!(past, "past MAX_TRIG_POWER: not found");
}

/// Subresultants and Euclid (I3b) at the degree limit finish quickly: over ℚ their
/// coefficients grow every round, so past `MAX_SEQUENCE_WORK` they give up (`None`; with
/// no bound, degree 999 took 400 s to reach `MAX_BITS`); modulo a prime nothing grows,
/// and the whole sequence fits the bound.
#[test]
fn subresultants_of_the_highest_degree() {
    // dense pseudo-random coefficients in −6..=6, lead 1: no common factor to end early
    let scrambled = |n: usize, seed: u64| {
        let mut s = seed;
        let mut next = move || {
            s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            i128::from((s >> 33) % 13) - 6
        };
        whole((0..n).map(|_| next()).chain([1]))
    };
    on_small_stack(60, move || {
        let top = MAX_POLY_DEGREE;
        let (a, b) = (scrambled(top, 1), scrambled(top - 1, 2));
        let start = std::time::Instant::now();
        assert_eq!(a.subresultants(&b), None, "past the work bound");
        assert_eq!(a.monic_gcd(&b), None);
        // well inside it: degree 60
        assert!(scrambled(60, 1).subresultants(&scrambled(59, 2)).is_some());
        let modulo = |q: &Poly| {
            Poly::new(q.coeffs().iter().map(|c| ModP::of(c.numer(), 2_147_483_647)).collect()).unwrap()
        };
        let found = modulo(&a).subresultants(&modulo(&b)).expect("mod p fits the bound");
        assert!(found.sequence.len() > top / 2, "{}", found.sequence.len());
        assert!(modulo(&a).monic_gcd(&modulo(&b)).is_some());
        assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    });
}

/// The Risch algorithm's rational case (I3c) at its bounds, on a 1 MB stack: the largest
/// denominators Hermite reduction takes, the largest log part, and past them a quick
/// "not found" (each is worked out while a formula is read).
#[test]
fn rational_integrals_at_the_bounds() {
    on_small_stack(60, || {
        let start = std::time::Instant::now();
        for text in [
            "integrate(1/(x^2 + 1)^12, x)",                  // degree 24, all Hermite
            "integrate(1/((x^2 + x + 1)^6*(x^2 + 3)^6), x)", // degree 24, log part of degree 4
            // the whole log part at MAX_LOG_DEGREE, a resultant irreducible of degree 12: a
            // rootsum of degree 12 (I3c2)
            "integrate((x^11 + 5)/(x^12 - 3*x^7 + 2), x)",
        ] {
            let read = parse(text);
            assert!(read.is_ok(), "{text}: {read:?}");
            // and evaluated: the root sum's roots found, its derivative compiled
            let read = read.unwrap();
            assert!(
                compile(&read, &["x"]).is_ok() && compile(&diff(&read, "x").unwrap(), &["x"]).is_ok(),
                "{text}"
            );
        }
        // past the bounds: not found, quickly
        for text in
            ["integrate(1/(x^24 + x + 1), x)", "integrate(1/(x^25 + 1), x)", "integrate(1/(x^13 + x + 1), x)"]
        {
            assert!(parse(text).is_err(), "{text}: not found");
        }
        assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    });
}

/// Typed root sums at the root finder's limits (I3c2) compile quickly on a 1 MB stack, or
/// say why not: 64 roots, each with an ln of degree 64 in x.
#[test]
fn root_sums_at_the_limits() {
    on_small_stack(60, || {
        let start = std::time::Instant::now();
        let top = parse("rootsum(z^64 + z + 1, z, z*ln(x^64 - z))").unwrap();
        let f = compile(&top, &["x"]).expect("64 roots, each with an ln of degree 64");
        assert!(f.eval(&[0.5]).is_finite());
        assert!(compile(&parse("rootsum(z^65 + z + 1, z, z)").unwrap(), &["x"]).is_err());
        // x^65 has no z and is past the whole powers expanded: an atom now (I3i), so ln(w - z) in w
        assert!(compile(&parse("rootsum(z^2 + 1, z, ln(x^65 - z))").unwrap(), &["x"]).is_ok());
        assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    });
}

#[test]
fn taylor_of_the_deepest_expressions_is_bounded() {
    // 7b: the deepest f of each shape at the order cap: twenty `diff`s in a row, each
    // simplified, then the sum built. Refusing as too deep or too big is fine.
    for (name, make) in shapes() {
        let text = deepest_accepted(make);
        let call = format!("taylor({text}, x, 0, {})", mathcore::MAX_TAYLOR_ORDER);
        let result = on_small_stack(60, move || parse(&call).map(|_| ()).map_err(|e| e.message));
        if let Err(message) = result {
            assert!(
                message.contains("too deeply")
                    || message.contains("too big")
                    || message.contains("too long")
                    || message.contains("isn't defined")
                    || message.contains("no derivative"),
                "{name}: {message}"
            );
        }
    }
    // a heavy f that does parse, at the cap
    let result = on_small_stack(60, || {
        parse("taylor(sin(sin(sin(x))) * exp(x) / (1 + x^2), x, 0, 20)").map(|_| ()).map_err(|e| e.message)
    });
    if let Err(message) = result {
        assert!(message.contains("too big") || message.contains("too deeply"), "{message}");
    }
}

#[test]
fn numeric_roots_are_bounded() {
    // 7c: the exact methods give up and the search samples the deepest expressions of each
    // shape over a range (a fixed number of evaluations, however deep), and some that jump
    // or have many roots; huge and tiny ranges too
    let mut cases: Vec<String> = shapes()
        .into_iter()
        .map(|(_, make)| format!("solve(sin({}) = x/7, x, -10, 10)", deepest_accepted(make)))
        .collect();
    cases.push("solve(sin(1000*x) = x/7, x, -10, 10)".to_string());
    cases.push("solve(floor(x*100) = x, x, -1000, 1000)".to_string());
    cases.push("solve(tan(x) = x, x, -1000000, 1000000)".to_string());
    cases.push("solve(sin(x) = x/7, x, -1e300, 1e300)".to_string());
    cases.push("solve(sin(x) = x/7, x, 0, 1e-300)".to_string());
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(30, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        // an answer or an error, never a crash or a hang
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

/// Sums nested in each other's bodies (7a): the deepest parse, print, simplify and differentiate
/// on a 1 MB stack, and compiling them is refused for its cost (100 000 terms of 100 000
/// terms…), not crashed or hung.
#[test]
fn deep_sums_in_the_body() {
    on_small_stack(60, || {
        let make = |n: usize| format!("{}x{}", "sum(".repeat(n), ", n, 1, 2)".repeat(n));
        let text = deepest_accepted(make);
        let e = parse(&text).unwrap();
        assert_eq!(parse(&e.to_string()).unwrap(), e);
        let _ = simplify(&e);
        let _ = diff(&e, "x");
        let error = compile(&e, &["x"]).err();
        // two terms at each level: 3^n evaluations, far past the cost limit
        assert!(error.is_some_and(|e| e.message.contains("evaluations")), "refused for its cost");
    });
}

/// A sum with 100 000 terms (the cap) and one past it, with variable bounds, on a 1 MB stack.
#[test]
fn a_sum_at_the_term_cap() {
    on_small_stack(60, || {
        let f = compile(&parse("sum(1/n^2, n, 1, x)").unwrap(), &["x"]).unwrap();
        assert!(f.eval(&[100_000.0]).is_finite());
        assert!(f.eval(&[100_001.0]).is_nan());
        assert!(f.eval_jvp(&[100_000.0], &[1.0]).0.is_finite());
        let product = compile(&parse("product(1 + 1/n^2, n, 1, x)").unwrap(), &["x"]).unwrap();
        assert!(product.eval(&[100_000.0]).is_finite());
        // a sum in the bound of a sum, each past the cap: still undefined, not slow
        let nested = compile(&parse("sum(1, n, 1, sum(1, m, 1, x))").unwrap(), &["x"]).unwrap();
        assert!(nested.eval(&[100_001.0]).is_nan());
    });
}

/// Piecewise functions at the piece limit and past it.
#[test]
fn piecewise_functions_at_the_limits() {
    on_small_stack(60, || {
        let pieces = |n: usize| (0..n).map(|k| format!("x < {k}: {k}")).collect::<Vec<_>>().join(", ");
        let at_limit = parse(&format!("{{{}, 99}}", pieces(64))).unwrap();
        let f = compile(&at_limit, &["x"]).unwrap();
        assert_eq!(f.eval(&[-1.0]), 0.0);
        assert_eq!(f.eval(&[100.0]), 99.0);
        let d = diff(&at_limit, "x").unwrap();
        assert_eq!(compile(&d, &["x"]).unwrap().eval(&[3.5]), 0.0);
        assert!(parse(&format!("{{{}, 99}}", pieces(65))).is_err());
    });
}

#[test]
fn taylor_of_a_wide_fraction_is_bounded() {
    // 7b: the series path loops over the degrees of f's top and bottom (up to its cap, then
    // the derivative way), at the order cap, on a small stack. Refusing is fine.
    for degree in [30, 150, 250] {
        let bottom = (0..degree).map(|k| format!("{}*x^{k}", k % 7 + 1)).collect::<Vec<_>>().join(" + ");
        let call = format!("taylor((1 + x)/(1 + x^2 + {bottom}), x, 0, {})", mathcore::MAX_TAYLOR_ORDER);
        let result = on_small_stack(60, move || parse(&call).map(|_| ()).map_err(|e| e.message));
        if let Err(message) = result {
            assert!(
                message.contains("too big") || message.contains("too deeply") || message.contains("too long"),
                "{degree}: {message}"
            );
        }
    }
}

/// Step 9b: field operations on the deepest components, and curl of curl of curl. Each
/// either works or says it's too deep or too big, on a 1 MB stack.
#[test]
fn field_operations_on_the_deepest_fields_are_bounded() {
    for (name, make) in shapes() {
        let n = (1..=4 * MAX_DEPTH)
            .take_while(|n| parse(&make(*n).replace('x', "(x*y*z)")).is_ok())
            .last()
            .expect("small ones parse");
        let text = make(n).replace('x', "(x*y*z)");
        let result = on_small_stack(120, move || {
            let texts = [
                format!("F(x, y, z) = ({text}, y*z, {text})"),
                "G(x, y, z) = curl(F)".to_string(),
                "H(x, y, z) = curl(G)".to_string(),
                "K(x, y, z) = curl(H)".to_string(),
                "d(x, y, z) = div(K) + |G| + dot(H, F)".to_string(),
                "g(x, y, z) = grad(d)".to_string(),
                "w(x, y, z) = div(curl(curl(F)))".to_string(),
            ];
            let list: Vec<_> = texts.iter().map(|t| mathcore::parse_definition(t).unwrap()).collect();
            let (defs, problems) = mathcore::Definitions::resolve_each(&list);
            for problem in problems.into_iter().flatten() {
                let message = problem.to_string();
                let allowed = ["too deeply", "too big", "too long", "Too much", "too large", "has an error"];
                if !allowed.iter().any(|a| message.contains(a)) {
                    return Err(message);
                }
            }
            let _ = mathcore::parse_with("curl(curl(curl(F)))", &defs);
            let _ = mathcore::parse_with("div(curl(F)) + norm(grad(div(F)))", &defs);
            Ok::<(), String>(())
        });
        assert!(result.is_ok(), "{name}: {result:?}");
    }
}

/// Constrained extrema of hostile surfaces and constraints: the search comes back in time
/// with a bounded answer or an error, and never panics, on a 1 MB stack.
#[test]
fn constrained_extrema_of_hostile_surfaces_and_constraints() {
    on_small_stack(120, || {
        let surfaces =
            ["z = x + y", "z = 1e300*x^2 + y", "z = sqrt(x) + ln(y)", "z = sin(1e6*x)*y", "z = x^200 + y"];
        let constraints = [
            "x^2 + y^2 = 1",
            "x^2/0 = y",
            "1e300*x = y",
            "sin(1e6*x) = y",
            "x*y = 0",
            "x^200 + y^200 = 1",
            "abs(x) + abs(y) = 1",
            "ln(x) = ln(y)",
            "gamma(x) = y",
            "x = x",
            "0 = 0",
        ];
        let defs = mathcore::Definitions::default();
        for text in surfaces {
            let Ok(surface) = mathcore::parse_equation(text) else { continue };
            for constraint in constraints {
                let Ok(search) = mathcore::ConstrainedSurface::new(&surface, constraint, &defs) else {
                    continue;
                };
                for range in [(-10.0, 10.0), (-1e300, 1e300), (1e-300, 2e-300), (-1e15, 1e15)] {
                    if let Ok(found) = search.find(range, range) {
                        assert!(
                            found.points.len() <= mathcore::MAX_CONSTRAINED_POINTS,
                            "{text} on {constraint}"
                        );
                        assert!(
                            found.singular.len() <= mathcore::MAX_CONSTRAINED_POINTS,
                            "{text} on {constraint}"
                        );
                    }
                }
                let _ = search.curve((-10.0, 10.0), (-10.0, 10.0));
            }
        }
    });
}

/// Critical points of hostile surfaces (huge, NaN-heavy, wild, nested): the search comes
/// back in time with a bounded answer or an error, and never panics, on a 1 MB stack.
#[test]
fn critical_points_of_hostile_surfaces() {
    on_small_stack(120, || {
        let surfaces = [
            "z = 1e300*x^2 + 1e300*y^2",
            "z = x^2/0 + y",
            "z = sqrt(x) + sqrt(y)",
            "z = ln(x) + ln(y) - x*y",
            "z = tan(x*100)*tan(y*100)",
            "z = sin(1e6*x)*sin(1e6*y)",
            "z = x^2 + y^2 + floor(x)*floor(y)",
            "z = abs(x) + abs(y)",
            "z = 1/(x^2 + y^2)",
            "z = exp(exp(x)) + exp(exp(y))",
            "z = gamma(x)*gamma(y)",
            "z = sin(x*y)*cos(x + y)",
            "z = x^200 + y^200",
        ];
        for text in surfaces {
            let Ok(surface) = mathcore::parse_equation(text) else { continue };
            let Ok(search) = mathcore::CriticalSurface::new(&surface) else { continue };
            for range in [(-10.0, 10.0), (-1e300, 1e300), (1e-300, 2e-300), (-1e15, 1e15)] {
                if let Ok(found) = search.find(range, range) {
                    assert!(found.points.len() <= mathcore::MAX_CRITICAL_POINTS, "{text}");
                }
            }
        }
        // a deep nest: the partials are built by diff, which refuses or copes
        let mut deep = "x*y".to_string();
        for _ in 0..30 {
            deep = format!("sin({deep} + x)");
        }
        if let Ok(surface) = mathcore::parse_equation(&format!("z = {deep}"))
            && let Ok(search) = mathcore::CriticalSurface::new(&surface)
        {
            let _ = search.find((-10.0, 10.0), (-10.0, 10.0));
        }
    });
}

#[test]
fn symbolic_coefficients_are_bounded() {
    // C4f: coefficients that are huge in the parameters (multiplied out, then squared in the
    // discriminant), the deepest expressions beside a quadratic, and a degree past the
    // formulas: an answer or an error, never a crash or a hang
    let wide = |power: usize| format!("(a + b + c + d + e + f + g + h)^{power}");
    let product = (0..26).map(|i| format!("({} + 1)", char::from(b'a' + i))).collect::<Vec<_>>().join(" * ");
    let mut texts = vec![
        format!("solve({} * x^2 + {} * x + c = 0, x)", wide(12), wide(12)),
        format!("solve({} * x + {} * x = 1, x)", wide(30), wide(30)),
        format!("solve({product} * x^2 + x = 1, x)"),
        format!("solve({}1 * x^2 + b*x = 3, x)", "(a + b + c)^5 * ".repeat(40)),
        "solve(a*x^9 + b*x^2 + c = 0, x)".to_string(),
        "solve(a*x^1000000 + b*x + c = 0, x)".to_string(),
    ];
    for (_, make) in shapes() {
        texts.push(format!("solve({} + a*x^2 + b*x = c, x)", deepest_accepted(make)));
    }
    for text in texts {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn solving_with_parameters_of_high_degree_is_bounded() {
    // C4h: degrees at and past the one read, many parameters (more monomials than looked at),
    // a content that isn't there, big numbers in the coefficients
    let many = (0..40).map(|i| format!("p{i}*q{i}*x^3")).collect::<Vec<_>>().join(" + ");
    let wide = (0..30).map(|i| format!("p{i}*x^{}", i % 15 + 2)).collect::<Vec<_>>().join(" + ");
    let cases = [
        format!("solve({many} + x = 0, x)"),
        format!("solve({wide} + 1 = 0, x)"),
        "solve(a*x^16 + b*x^15 + c*x^3 + 1 = 0, x)".to_string(),
        "solve(a*x^17 + b*x^3 + 1 = 0, x)".to_string(),
        "solve(a*x^900 + b = 0, x)".to_string(),
        "solve(a*(x^3 - 170141183460469231731687303715884105727*x) = 0, x)".to_string(),
        "solve((a + b + c + d + e)^8*(x^5 - x) = 0, x)".to_string(),
        "solve((x^3 - 2)*(x^4 + a*x^2 + b) = 0, x)".to_string(),
    ];
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn points_and_vectors_of_the_deepest_and_widest_expressions_fit_half_the_stack() {
    // Step 9c: shaped arithmetic recurses through `WorkOut::value`, a heavier path than a formula's
    let nested = |n: usize| format!("{}ihat{}", "(ihat + ".repeat(n), ")".repeat(n));
    let tuples = |n: usize| format!("{}1, 2{}", "(".repeat(n), ")".repeat(n));
    let scaled = |n: usize| format!("{}jhat{}", "2*(".repeat(n), ")".repeat(n));
    let wide = (0..3000).map(|_| "ihat").collect::<Vec<_>>().join(" + ");
    let big_entry = format!("({}1, 2)", "x*".repeat(500));
    let mut texts = vec![wide, big_entry, format!("{} + (1, 2)", vec!["vector(1, 2)"; 400].join(" + "))];
    for make in [&nested as &dyn Fn(usize) -> String, &tuples, &scaled] {
        let defs = mathcore::Definitions::default();
        let deepest = (1..=MAX_DEPTH * 4).rev().find(|n| mathcore::parse_shaped(&make(*n), &defs).is_ok());
        texts.push(make(deepest.expect("small ones work out")));
        texts.push(make(MAX_DEPTH * 4));
    }
    for text in texts {
        // an answer or a MathError, in time, on half the stack
        let _ = on_stack(1 << 19, 60, move || {
            let defs = mathcore::Definitions::default();
            (mathcore::parse_shaped(&text, &defs).is_ok(), mathcore::parse_with(&text, &defs).is_ok())
        });
    }
}

#[test]
fn matrices_of_the_largest_and_deepest_shapes_answer_or_refuse_on_half_the_stack() {
    // Step 9d: 8 x 8 matrices of symbols (elimination over expressions, work-bounded), products
    // of big ones, deeply nested entries and products
    let grid = |entry: &dyn Fn(usize, usize) -> String| {
        let rows: Vec<String> = (0..8)
            .map(|r| format!("[{}]", (0..8).map(|c| entry(r, c)).collect::<Vec<_>>().join(", ")))
            .collect();
        format!("[{}]", rows.join(", "))
    };
    let symbols = grid(&|r, c| format!("x{r}{c}"));
    let numbers = grid(&|r, c| format!("{}", (r * 8 + c) % 7 + 1));
    let heavy = grid(&|r, c| format!("sin({}*x + y^{})", r + 1, c + 1));
    let mut texts = Vec::new();
    for m in [&symbols, &numbers, &heavy] {
        for word in ["det", "inverse", "rref", "rank", "transpose"] {
            texts.push(format!("{word}({m})"));
        }
        texts.push(format!("{m}*{m}*{m}*{m}"));
        texts.push(format!("{m}*{m} + {m}"));
    }
    let nested = |n: usize| format!("{}[[1, 2], [3, 4]]{}", "det(".repeat(n), ")".repeat(n));
    let entries = |n: usize| format!("[[{}1{}, 2], [3, 4]]", "(".repeat(n), ")".repeat(n));
    let chain = |n: usize| vec!["[[1, 2], [3, 4]]"; n].join("*");
    let defs = mathcore::Definitions::default();
    for make in [&nested as &dyn Fn(usize) -> String, &entries, &chain] {
        let deepest = (1..=MAX_DEPTH * 4).rev().find(|n| mathcore::parse_matrix(&make(*n), &defs).is_ok());
        if let Some(n) = deepest {
            texts.push(make(n));
        }
        texts.push(make(MAX_DEPTH * 4));
    }
    for text in texts {
        // an answer or a MathError, in time, on half the stack
        let _ = on_stack(1 << 19, 120, move || {
            let defs = mathcore::Definitions::default();
            (mathcore::parse_matrix(&text, &defs).is_ok(), mathcore::parse_with(&text, &defs).is_ok())
        });
    }
}

/// `A^n` (Step 9d): the largest exponents, entries that outgrow the exact numbers, symbols
/// multiplied out and an 8×8 matrix are each an answer or a MathError, in time, on half the
/// stack.
#[test]
fn matrix_powers_are_bounded() {
    let eight = format!(
        "[{}]",
        (0..8)
            .map(|i| format!(
                "[{}]",
                (0..8).map(|j| ((i * 3 + j * 5) % 7 - 3).to_string()).collect::<Vec<_>>().join(", ")
            ))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let texts = [
        "[[1, 1], [1, 0]]^1024".to_string(),
        "[[1, 1], [1, 0]]^-1024".to_string(),
        "[[10^300, 1], [1, 1]]^1024".to_string(),
        "[[a, b], [c, d]]^1024".to_string(),
        "[[a, b], [c, d]]^12".to_string(),
        "[[a, b], [c, d]]^-12".to_string(),
        "[[9, 9], [9, 9]]^1024".to_string(),
        format!("{eight}^1024"),
        format!("{eight}^-5"),
        "[[1, 2], [3, 4]]^9223372036854775807".to_string(),
        "[[1, 2], [3, 4]]^-9223372036854775808".to_string(),
        "[[1, 2], [3, 4]]^99999999999999999999999".to_string(),
    ];
    for text in texts {
        let outcome = on_stack(1 << 19, 120, move || {
            mathcore::parse_matrix(&text, &mathcore::Definitions::default()).map(|m| m.is_some())
        });
        let _ = outcome;
    }
}

/// Step 9f: `eigen` of 8×8 matrices (symbols, numbers, a Hilbert matrix, entries that are
/// functions, one with no real eigenvalue) and of nested calls: an answer or a `MathError`,
/// in time, on half the stack. The symbolic ones are refused up front (letters are for 2×2
/// and 3×3).
#[test]
fn eigen_of_big_matrices_is_refused_or_bounded() {
    let grid = |entry: &dyn Fn(usize, usize) -> String| {
        let rows: Vec<String> = (0..8)
            .map(|r| format!("[{}]", (0..8).map(|c| entry(r, c)).collect::<Vec<_>>().join(", ")))
            .collect();
        format!("[{}]", rows.join(", "))
    };
    let symbols = grid(&|r, c| format!("x{r}{c}"));
    let numbers = grid(&|r, c| format!("{}", (r * 8 + c) % 7 + 1));
    let hilbert = grid(&|r, c| format!("1/{}", r + c + 1));
    let heavy = grid(&|r, c| format!("sin({}*x + y^{})", r + 1, c + 1));
    let rotation = grid(&|r, c| format!("{}", i32::from(c == (r + 1) % 8)));
    let identity = grid(&|r, c| format!("{}", i32::from(r == c)));
    let mut texts: Vec<String> = [symbols, numbers, hilbert, heavy, rotation, identity]
        .iter()
        .map(|m| format!("eigen({m})"))
        .collect();
    texts.push(format!("eigen({})", "[[".repeat(200)));
    texts.push(format!("{}eigen([[1, 2], [3, 4]]){}", "eigen(".repeat(50), ")".repeat(50)));
    for text in texts {
        let found = on_stack(1 << 19, 120, move || {
            let defs = mathcore::Definitions::default();
            mathcore::eigen_call(&text, &defs).map(|found| found.map(|e| e.to_string()))
        });
        let _ = found;
    }
    // the symbolic one is refused with a message that says why
    let symbolic = format!("eigen({})", grid(&|r, c| format!("x{r}{c}")));
    let refused = mathcore::eigen_call(&symbolic, &mathcore::Definitions::default());
    let why = match refused {
        Ok(Some(mathcore::Verdict::CantTell(why))) => why.to_string(),
        other => panic!("{other:?}"),
    };
    assert!(why.contains("2×2 and 3×3"), "{why}");
}

#[test]
fn the_jacobian_path_of_the_hessian_determinant_fits_half_the_stack() {
    // D2: J of ∇f (the Jacobian path of hessdet) is three diffs deep too; on the deepest
    // accepted input it needs the same margin as the direct path, or says it is too big
    for (name, make) in shapes() {
        let n = (1..=4 * MAX_DEPTH).take_while(|n| parse(&make(*n).replace('x', "(x*y)")).is_ok()).last();
        let text = make(n.expect("small ones parse")).replace('x', "(x*y)");
        let finished = on_stack(1 << 19, 60, move || {
            if let Ok(f) = parse(&text) {
                let _ = mathcore::hessian_det_formula(&f, "x", "y", mathcore::Path::Jacobian);
                let vars = ["x".to_string(), "y".to_string()];
                let _ = mathcore::hessian_formula(&f, &vars, mathcore::Path::Jacobian);
                let _ = mathcore::jacobian_partials(&[f], &vars);
            }
            true
        });
        assert!(finished, "{name}");
    }
}

#[test]
fn exact_critical_points_of_hostile_surfaces_answer_or_refuse_on_half_the_stack() {
    // high degrees (over the resultant's cap), many factors, deep nesting, many points, a family
    let high = (0..=9).map(|k| format!("x^{k}*y^{}", 9 - k)).collect::<Vec<_>>().join(" + ");
    let factors = (1..=12).map(|k| format!("(x + {k}*y)")).collect::<Vec<_>>().join("*");
    let deep = format!("{}x*y{}", "sin(".repeat(60), ")".repeat(60));
    let many_points = "(x^2 - 1)*(x^2 - 4)*(x^2 - 9)*(y^2 - 1)*(y^2 - 4)*(y^2 - 9)".to_string();
    let cases = vec![
        high,
        factors,
        deep,
        many_points,
        "sin(x)*sin(y) + cos(x*y)".to_string(),
        "x^7*y + y^7*x + x^3 + y^3".to_string(),
    ];
    for text in cases {
        on_stack(1 << 19, 20, move || {
            if let Ok(e) = parse_equation(&format!("z = {text}"))
                && let Ok(search) = mathcore::CriticalSurface::new(&e)
            {
                let _ = search.exact();
            }
        });
    }
}

#[test]
fn exact_constrained_extrema_of_hostile_surfaces_answer_or_refuse_on_half_the_stack() {
    // high degrees (over the resultant's cap), many factors, deep nesting, many points, a family
    let high = (0..=9).map(|k| format!("x^{k}*y^{}", 9 - k)).collect::<Vec<_>>().join(" + ");
    let factors = (1..=12).map(|k| format!("(x + {k}*y)")).collect::<Vec<_>>().join("*");
    let deep = format!("{}x*y{}", "sin(".repeat(60), ")".repeat(60));
    let many_points = "(x^2 - 1)*(x^2 - 4)*(x^2 - 9)*(y^2 - 1)*(y^2 - 4)*(y^2 - 9)".to_string();
    let surfaces = [high.clone(), factors, deep, many_points, "sin(x)*sin(y) + cos(x*y)".to_string()];
    let constraints = [
        "x^2 + y^2 = 1".to_string(),
        "x^7*y + y^7*x + x^3 + y^3 = 1".to_string(),
        format!("{high} = 1"),
        "sin(x) + y = 0".to_string(),
        "x*y = 0".to_string(),
        "x^200 + y^200 = 1".to_string(),
    ];
    for text in &surfaces {
        for constraint in &constraints {
            let (text, constraint) = (text.clone(), constraint.clone());
            on_stack(1 << 19, 20, move || {
                if let Ok(e) = parse_equation(&format!("z = {text}"))
                    && let Ok(search) =
                        mathcore::ConstrainedSurface::new(&e, &constraint, &mathcore::Definitions::default())
                    && let Some(found) = search.exact().ok().and_then(mathcore::Verdict::into_found)
                {
                    assert!(found.points.len() <= mathcore::MAX_STATIONARY_POINTS);
                    let _ = search.exact_in_window(&found, (-10.0, 10.0), (-10.0, 10.0));
                }
            });
        }
    }
}

#[test]
fn root_sums_over_a_tower_are_bounded() {
    // I3i: an ln of z and three functions at once: the monomials are counted and capped, the
    // branch is shown continuous or refused, never a hang
    on_small_stack(60, || {
        let start = std::time::Instant::now();
        for text in [
            "rootsum(z^3 - z - 1, z, z*ln((x + z)^4*(ln(x) + z)^4*(atan(x) + z)^4))",
            "rootsum(z^3 - z - 1, z, z*ln((x + z)^2*(ln(x) + z)^2*(atan(x) + z)^2*(e^x + z)^2))",
            "rootsum(z^3 - z - 1, z, z*ln(ln(x)*x*z + atan(x)*z^2 + e^x))",
        ] {
            let _ = compile(&parse(text).unwrap(), &["x"]).map(|f| f.eval(&[0.5]));
        }
        assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    });
}

#[test]
fn shaped_calls_of_hostile_arguments_answer_or_refuse_on_half_the_stack() {
    // R3g: a function of a matrix at the largest matrix of formulas, a function giving a
    // matrix at a deep argument, a named surface at one, and calls inside calls
    let big: Vec<String> = (0..8)
        .map(|r| {
            format!(
                "[{}]",
                (0..8).map(|c| format!("x^{} + {}", (r + c) % 5, r * c)).collect::<Vec<_>>().join(", ")
            )
        })
        .collect();
    let big = format!("[{}]", big.join(", "));
    let deep = format!("{}x{}", "sin(".repeat(60), ")".repeat(60));
    let calls = [
        format!("f({big})"),
        format!("g({big}, {deep})"),
        format!("det(R({deep}))"),
        format!("f(R({deep}))"),
        format!("S({deep}, {deep}).z"),
        format!("f(R(f(R({deep}))))"),
    ];
    for call in calls {
        on_stack(1 << 19, 20, move || {
            let lines = [
                "f(A) = det(A) + A[1, 1]",
                "g(A, s) = s*det(A)",
                "R(theta) = [[cos(theta), -sin(theta)], [sin(theta), cos(theta)]]",
                "S(u, v) = (u*v, sin(u), cos(v))",
            ];
            let parsed: Vec<_> = lines.iter().map(|l| mathcore::parse_definition(l).unwrap()).collect();
            let defs = mathcore::Definitions::new(&parsed).unwrap();
            if let Ok(e) = mathcore::parse_with(&call, &defs) {
                assert!(depth(&e) <= MAX_DEPTH);
            }
        });
    }
}

#[test]
fn interval_guards_have_a_cost_limit() {
    // the guards of constants are decided by intervals (cas/enclose.rs), whose series cost
    // more than the exact signs: the deepest nests of sin, exp, ln and atan, and a long sum
    // of them, on a 1 MB stack, quickly (an expression with too many series is "can't tell")
    let shapes: [fn(usize) -> String; 5] = [
        |n| format!("{}1{}", "sin(".repeat(n), ")".repeat(n)),
        |n| format!("{}1{}", "ln(1 + ".repeat(n), ")".repeat(n)),
        |n| format!("{}1{}", "atan(".repeat(n), ")".repeat(n)),
        |n| format!("{}1{}", "exp(1/".repeat(n), ")".repeat(n)),
        |n| (1..=n).map(|k| format!("sin({k})")).collect::<Vec<_>>().join(" + "),
    ];
    for make in shapes {
        let guarded = deepest_accepted(|n| {
            let text = make(n);
            format!("x*(({text}) - 7)/(x*(({text}) - 7))")
        });
        let integrated = deepest_accepted(|n| {
            let text = make(n);
            format!("integrate(1/(t + 1) + ({text}) - ({text}), t, 1, 2)")
        });
        let shown = guarded.chars().take(40).collect::<String>();
        let simplified =
            on_small_stack(60, move || mathcore::simplify(&parse(&guarded).unwrap()).to_string());
        assert!(!simplified.is_empty(), "{shown}");
        let integral = on_small_stack(60, move || parse(&integrated).map(|e| e.to_string()));
        assert!(integral.is_ok(), "{shown}");
    }
}

#[test]
fn exact_definite_integrals_of_hostile_denominators_are_bounded() {
    // where the intervals can't tell, Sturm's theorem is asked (cas/real_roots.rs), whose
    // chain grows with the degree and the coefficients: bounded, and the line stays numeric
    for f in [
        "1/(x^64 - x + 1)",
        "1/(x^65 - x + 1)",
        "1/(x^1000 - x + 1)",
        "1/(x^24 - 123456789123456789*x + 987654321987654321)",
        "1/((x^2 - x + 1)^12*(x^2 + x + 1)^12)",
        "1/(x^2 - 10^300*x + 10^600)",
    ] {
        let line = format!("integrate({f}, x, -1, 1)");
        let answered = on_small_stack(60, move || parse(&line).map(|e| e.to_string()));
        assert!(answered.is_ok(), "{f}");
    }
}

#[test]
fn unwound_logs_of_hostile_arguments_answer_or_refuse() {
    // I3i: the argument of each ln is followed when compiling, under one work limit: high
    // degree, many terms, many logs, atoms that overflow or turn fast
    on_small_stack(120, || {
        let start = std::time::Instant::now();
        let many: Vec<String> = (1..40).map(|k| format!("z*ln(ln(x) + z*(x - {k}) + z^2*atan(x))")).collect();
        for text in [
            "rootsum(z^64 + z + 1, z, z*ln(ln(x) - z*(x + atan(x))))".to_owned(),
            "rootsum(z^3 - z - 1, z, z*ln((ln(x) + z*x + atan(x))^12))".to_owned(),
            "rootsum(z^3 - z - 1, z, z*ln(e^(e^(e^x)) - z*(x + atan(x))))".to_owned(),
            "rootsum(z^3 - z - 1, z, z*ln((x - 1)^40 - z*ln(x)^40))".to_owned(),
            format!("rootsum(z^12 + z + 1, z, {})", many.join(" + ")),
        ] {
            if let Ok(f) = compile(&parse(&text).unwrap(), &["x"]) {
                let _ = f.eval(&[0.5]);
            }
        }
        assert!(start.elapsed().as_secs() < 90, "{:?}", start.elapsed());
    });
}

#[test]
fn equilibria_of_hostile_systems_answer_or_refuse_on_half_the_stack() {
    // the exact solve over its caps, deep nesting, many points, a family; the search, the
    // directions and the separatrices of each, all bounded (equilibria.md)
    let high = (0..=9).map(|k| format!("x^{k}*y^{}", 9 - k)).collect::<Vec<_>>().join(" + ");
    let factors = (1..=12).map(|k| format!("(x + {k}*y)")).collect::<Vec<_>>().join("*");
    let deep = format!("{}x*y{}", "sin(".repeat(60), ")".repeat(60));
    let many = "(x^2 - 1)*(x^2 - 4)*(x^2 - 9)".to_string();
    let systems = vec![
        format!("x' = {high}, y' = x - y"),
        format!("x' = {factors}, y' = x^2 - 1"),
        format!("x' = {deep}, y' = y - x"),
        format!("x' = {many}, y' = (y^2 - 1)*(y^2 - 4)*(y^2 - 9)"),
        "x' = sin(x)*sin(y), y' = cos(x*y)".to_string(),
        "x' = y, y' = -sin(x) - y/10".to_string(),
        "x' = 1e300*x, y' = -1e300*y".to_string(),
    ];
    for text in systems {
        on_stack(1 << 19, 30, move || {
            let Ok(system) = mathcore::parse_ode_with(&text, &mathcore::Definitions::default()) else {
                return;
            };
            let Ok(equilibria) = mathcore::Equilibria::new(&system) else { return };
            let ranges = vec![(-10.0, 10.0); equilibria.dimension()];
            if let Some(exact) = equilibria.exact().ok().and_then(mathcore::Verdict::into_found) {
                let _ = equilibria.exact_in_window(&exact, &ranges);
            }
            if let Ok(found) = equilibria.find(&ranges) {
                let at: Vec<Vec<f64>> = found.points.iter().map(|p| p.at.clone()).collect();
                for p in at.iter().take(mathcore::MAX_SEPARATRIX_SADDLES) {
                    let _ = equilibria.directions(p);
                    for branch in equilibria.separatrices(p, &at, &ranges) {
                        assert!(branch.points.len() <= mathcore::MAX_SEPARATRIX_STEPS + 2);
                    }
                }
            }
        });
    }
}

#[test]
fn field_values_at_hostile_points_answer_or_refuse_on_half_the_stack() {
    // a field's value at a point is a vector: at deep arguments, inside vector arithmetic,
    // and at a point that is itself a field's value
    let deep = format!("{}x{}", "sin(".repeat(60), ")".repeat(60));
    let calls = [
        format!("F({deep}, {deep})"),
        format!("F({deep}, 1) + F(1, {deep})"),
        format!("F(F(1, {deep}).x, F({deep}, 2).y)"),
        format!("G({deep}, {deep}, {deep})"),
    ];
    for call in calls {
        on_stack(1 << 19, 20, move || {
            let lines = ["F(x, y) = (x*y, sin(x) + y^3)", "G(x, y, z) = (y*z, -x, z^2)"];
            let parsed: Vec<_> = lines.iter().map(|l| mathcore::parse_definition(l).unwrap()).collect();
            let defs = mathcore::Definitions::new(&parsed).unwrap();
            if let Ok(Some(value)) = mathcore::parse_shaped(&call, &defs) {
                assert!(value.parts().iter().all(|p| depth(p) <= MAX_DEPTH));
            }
        });
    }
}

#[test]
fn matrix_valued_calls_of_hostile_matrices_answer_or_refuse_on_half_the_stack() {
    // a function of a matrix giving a matrix: at the largest matrix of formulas, at deep
    // entries, and called on its own value
    let big: Vec<String> = (0..8)
        .map(|r| {
            format!(
                "[{}]",
                (0..8).map(|c| format!("x^{} + {}", (r + c) % 5, r * c)).collect::<Vec<_>>().join(", ")
            )
        })
        .collect();
    let big = format!("[{}]", big.join(", "));
    let deep = format!("{}x{}", "sin(".repeat(60), ")".repeat(60));
    let calls = [
        format!("g({big})"),
        format!("g([[{deep}, 1], [0, {deep}]])"),
        format!("g(g(g([[{deep}, 1], [2, x]])))"),
        format!("det(g({big}))"),
    ];
    for call in calls {
        on_stack(1 << 19, 20, move || {
            let parsed = [mathcore::parse_definition("g(A) = transpose(A)*A").unwrap()];
            let defs = mathcore::Definitions::new(&parsed).unwrap();
            if let Ok(Some(matrix)) = mathcore::parse_matrix(&call, &defs) {
                assert!(matrix.rows().iter().flatten().all(|e| depth(e) <= MAX_DEPTH));
            }
            if let Ok(e) = mathcore::parse_with(&call, &defs) {
                assert!(depth(&e) <= MAX_DEPTH);
            }
        });
    }
}

#[test]
fn trig_sums_and_sec_csc_at_the_bounds() {
    // I2 beyond §7.2 on a 1 MB stack: the largest sums of waves (and their derivatives),
    // and what's past a bound is not found, quickly
    let top = MAX_TRIG_POWER;
    let many: Vec<String> = (1..40).map(|k| format!("sin({k}x)")).collect();
    for text in [
        format!("x*sin(x)^{top}*cos(x)^{top}"),
        format!("sin(x)^{top}*cos(2x)^{top}"),
        "x^12*sin(x)^7".to_owned(),
        "x^12*sin(x + 1)^3*cos(x/7)".to_owned(),
        "(x + 1)^12*cos(x)^6".to_owned(),
        format!("csc(x)^{top}*sec(x)^{top}"),
        format!("csc(3x + 1)^{top}*sec(3x + 1)"),
        "x^12*sin(10^300*x)^2".to_owned(),
        "x^3*sin(x/10^300)^4*cos(10^300*x)^4".to_owned(),
    ] {
        let line = format!("integrate({text}, x)");
        let answered = on_small_stack(60, move || {
            let found = parse(&line).ok()?;
            diff(&found, "x").ok().map(|d| size(&d))
        });
        assert!(answered.is_some(), "{text}");
    }
    for text in [
        format!("x*sin(x)^{}", top + 1),
        format!("csc(x)^{}*sec(x)", top + 1),
        format!("sin(x)^{top}*cos(x*7)^{top}*cos(x*101)^{top}"),
        "x^13*sin(x)^2".to_owned(),
        "(x + 1)^12*cos(x)^8".to_owned(), // 5 waves × 13 is past the 64
        "x^100000*sin(x)^2".to_owned(),
        "(x + 1)^1000000*sin(x)^2".to_owned(),
        "((x^2 + 1)^900 + 1)^900*sin(x)^2".to_owned(),
        format!("x*{}", many.join("*")),
    ] {
        let line = format!("integrate({text}, x)");
        let refused = on_small_stack(60, move || parse(&line).is_err());
        assert!(refused, "{text}");
    }
}

#[test]
fn trig_identities_are_bounded() {
    // C5: many arguments, high powers, many sites, deep nesting: an answer (reduced or as
    // written) quickly, on a small stack
    on_small_stack(120, || {
        let squares: Vec<String> = (1..60).map(|k| format!("sin({k}*x)^2 + cos({k}*x)^2")).collect();
        let sites: Vec<String> = (1..100).map(|k| format!("sqrt(1 - sin(x + {k})^2)")).collect();
        let deep = deepest_accepted(|n| format!("{}x{}", "sin(1 - ".repeat(n), ")^2".repeat(n)));
        for text in [
            "cos(x)^100000 - sin(x)^100000".to_owned(),
            "cos(x)^32*cos(y)^32*cos(z)^32 + sin(x)^2".to_owned(),
            "(sin(x) + cos(x) + sin(y) + cos(y))^12".to_owned(),
            format!("({})/({})", squares.join(" + "), squares.join(" + ")),
            sites.join(" + "),
            deep,
        ] {
            if let Ok(e) = parse(&text) {
                let _ = mathcore::simplify(&e);
            }
        }
    });
}

#[test]
fn combining_logs_is_bounded() {
    // many logs, coprime denominators, huge arguments and coefficients: combined or left
    // apart, quickly
    on_small_stack(60, || {
        let many: Vec<String> = (2..99).map(|k| format!("ln({k})/{k}")).collect();
        for text in [
            many.join(" + "),
            // the same with other factors: one set for all, and one each
            (2..99).map(|k| format!("x*y*ln({k})/{k}")).collect::<Vec<_>>().join(" + "),
            (2..99).map(|k| format!("x^{k}*ln({k})*ln(1/{k})")).collect::<Vec<_>>().join(" + "),
            (2..99).map(|k| format!("x^{}*ln(1/{k})", k % 9)).collect::<Vec<_>>().join(" + "),
            "ln(10^300 + 1)*64 + ln(3)".to_owned(),
            "ln(2)/(10^300 + 1) + ln(3)".to_owned(),
            "10^300*ln(2) - 10^300*ln(3)".to_owned(),
        ] {
            if let Ok(e) = parse(&text) {
                let _ = mathcore::simplify(&e);
            }
        }
    });
}

#[test]
fn ordinary_functions_at_hostile_matrices_answer_or_refuse_on_half_the_stack() {
    // the shape from the call site: an ordinary function's body worked out again for each
    // matrix argument, at the largest matrix, at deep entries, and called on its own value
    let big: Vec<String> = (0..8)
        .map(|r| {
            format!(
                "[{}]",
                (0..8).map(|c| format!("x^{} + {}", (r + c) % 5, r * c)).collect::<Vec<_>>().join(", ")
            )
        })
        .collect();
    let big = format!("[{}]", big.join(", "));
    let deep = format!("{}x{}", "sin(".repeat(60), ")".repeat(60));
    let calls = [
        format!("g({big})"),
        format!("g(g(g([[{deep}, 1], [2, x]])))"),
        format!("det(g({big})) + g(2)"),
        format!("h([[{deep}]])"),
    ];
    for call in calls {
        on_stack(1 << 19, 20, move || {
            let lines = ["g(A) = A*A + A", "h(A) = sin(A)"];
            let parsed: Vec<_> = lines.iter().map(|l| mathcore::parse_definition(l).unwrap()).collect();
            let defs = mathcore::Definitions::new(&parsed).unwrap();
            if let Ok(Some(matrix)) = mathcore::parse_matrix(&call, &defs) {
                assert!(matrix.rows().iter().flatten().all(|e| depth(e) <= MAX_DEPTH));
            }
            if let Ok(e) = mathcore::parse_with(&call, &defs) {
                assert!(depth(&e) <= MAX_DEPTH);
            }
        });
    }
}

#[test]
fn equilibria_of_hostile_systems_in_space_answer_or_refuse_on_half_the_stack() {
    // as in the plane: deep rates, many points, a line of equilibria, entries at the ends of
    // the floats; the search, the directions and the separatrices, all bounded
    let deep = format!("{}x*y*z{}", "sin(".repeat(60), ")".repeat(60));
    let systems = vec![
        format!("x' = {deep}, y' = y - x, z' = z - y"),
        "x' = sin(x), y' = sin(y), z' = sin(z)".to_string(),
        "x' = x - y, y' = y - x, z' = z".to_string(),
        "x' = 1e300*x, y' = -1e300*y, z' = 1e-300*z".to_string(),
        "x' = 0, y' = 0, z' = 0".to_string(),
        "x' = x^2000 - 1, y' = y/0, z' = z".to_string(),
    ];
    for text in systems {
        on_stack(1 << 19, 60, move || {
            let Ok(system) = mathcore::parse_ode_with(&text, &mathcore::Definitions::default()) else {
                return;
            };
            let Ok(equilibria) = mathcore::Equilibria::new(&system) else { return };
            let ranges = [(-10.0, 10.0); 3];
            let _ = equilibria.exact();
            let Ok(found) = equilibria.find(&ranges) else { return };
            let at: Vec<Vec<f64>> = found.points.iter().map(|p| p.at.clone()).collect();
            for p in at.iter().take(mathcore::MAX_SEPARATRIX_SADDLES) {
                let _ = equilibria.directions(p);
                for branch in equilibria.separatrices(p, &at, &ranges) {
                    assert!(branch.points.len() <= mathcore::MAX_SEPARATRIX_STEPS + 2);
                }
            }
        });
    }
}

#[test]
fn exact_solutions_in_three_unknowns_answer_or_refuse_on_half_the_stack() {
    // high degrees, many factors in every equation (many cases), deep nesting, a family; with
    // three equations and with four
    let high = (0..=9).map(|k| format!("x^{k}*y^{}*z", 9 - k)).collect::<Vec<_>>().join(" + ");
    let factors = (1..=8).map(|k| format!("(x + {k}*y + z)")).collect::<Vec<_>>().join("*");
    let deep = format!("{}x*y*z{}", "sin(".repeat(60), ")".repeat(60));
    let equations = [
        high.clone(),
        factors.clone(),
        deep,
        "(x^2 - 1)*(y^2 - 4)*(z^2 - 9)".to_string(),
        "sin(x)*cos(y) - z".to_string(),
        "x^2 + y^2 + z^2 - 1".to_string(),
        "x*y - z^200".to_string(),
    ];
    // each with itself and with the next, not every pair: a run takes seconds in a debug build
    for (i, a) in equations.iter().enumerate() {
        for b in [a, &equations[(i + 1) % equations.len()]] {
            for count in [3, 4] {
                let (a, b) = (a.clone(), b.clone());
                on_stack(1 << 19, 60, move || {
                    let read: Vec<mathcore::Expr> = [a.as_str(), b.as_str(), "x + y - z", "x - y"][..count]
                        .iter()
                        .filter_map(|t| parse(t).ok())
                        .collect();
                    if let Ok(found) = mathcore::solve_stationary3(&read, ["x", "y", "z"]) {
                        assert!(found.points.len() <= mathcore::MAX_STATIONARY_POINTS);
                    }
                });
            }
        }
    }
}

#[test]
fn critical_points_of_hostile_functions_of_three_variables_are_bounded() {
    let many = format!("{}0", "sin(x*y*z) + ".repeat(200));
    let deep = format!("{}x*y*z{}", "sin(".repeat(60), ")".repeat(60));
    let factors = (1..=8).map(|k| format!("(x + {k}*y + z)")).collect::<Vec<_>>().join("*");
    for text in [many, deep, factors, "x^200*y^200*z^200".to_string(), "sin(x)*sin(y)*sin(z)".to_string()] {
        on_stack(1 << 19, 60, move || {
            if let Ok(e) = parse(&text)
                && let Ok(search) = mathcore::CriticalVolume::new(&e, ["x", "y", "z"])
            {
                let _ = search.exact();
                // the document refuses a search past its cost limit
                if search.cost() < 1e8 {
                    let _ = search.find([(-10.0, 10.0); 3]);
                }
            }
        });
    }
}

#[test]
fn constrained_extrema_of_hostile_functions_of_three_variables_are_bounded() {
    let deep = format!("{}x*y*z{}", "sin(".repeat(60), ")".repeat(60));
    let factors = (1..=8).map(|k| format!("(x + {k}*y + z)")).collect::<Vec<_>>().join("*");
    let surfaces = [deep, factors, "x^200*y^200*z^200".to_string(), "x*y*z".to_string()];
    let constraints = [
        "x^2 + y^2 + z^2 = 1".to_string(),
        "x*y*z = 0".to_string(),
        "x^7*y + y^7*z + z^7*x = 1".to_string(),
        "sin(x) + y + z = 0".to_string(),
    ];
    for f in &surfaces {
        for g in &constraints {
            let (f, g) = (f.clone(), g.clone());
            on_stack(1 << 19, 60, move || {
                let defs = mathcore::Definitions::default();
                if let Ok(Some(search)) = mathcore::ConstrainedVolume::read(&f, &g, &defs) {
                    let _ = search.exact();
                    if search.cost() < 1e8 {
                        let _ = search.find([(-10.0, 10.0); 3]);
                    }
                }
            });
        }
    }
}

// ---- sums of rational terms (cas/rational.rs) ----

/// Terms over denominators past what's put together, and near it: an answer, quickly, on
/// the small stack.
#[test]
fn rational_sums_are_bounded() {
    on_small_stack(60, || {
        // too deep to read is an error, not this test's business
        let s = |text: &str| parse(text).map(|e| simplify(&e).to_string()).unwrap_or_default();
        let sum = |term: &dyn Fn(u32) -> String, n: u32| (1..=n).map(term).collect::<Vec<_>>().join(" + ");
        // more terms, and more factors, than are combined
        assert!(!s(&sum(&|k| format!("x/(x - {k})"), 90)).is_empty());
        assert!(!s(&sum(&|k| format!("{k}/(x - 1)^{k}"), 30)).is_empty());
        // at the limit, with big numerators
        assert!(!s(&sum(&|k| format!("(x + y + z + {k})^8/(x - {k})"), 12)).is_empty());
        // a high power below, dividing many times
        assert!(!s("(x - 1)^12/(x - 1)^12 + 1/(x - 1)^12 - 1/(x - 1)^12").is_empty());
        // a big denominator in many symbols, cancelling
        let d = sum(&|k| format!("a{}*b{}", "'".repeat(k as usize), "'".repeat(k as usize)), 12);
        assert!(s(&format!("a'*b'/({d}) + ({d} - a'*b')/({d})")).starts_with('1'));
    });
}

#[test]
fn pythagorean_pairs_and_roots_are_bounded() {
    // many pairs and sites, high powers under roots, deep nests of both: an answer quickly,
    // on a small stack
    on_small_stack(120, || {
        let pairs: Vec<String> =
            (1..40).map(|k| format!("sec({k}*x)^2 - tan({k}*x)^2 + cosh({k}*x)^2")).collect();
        let roots: Vec<String> = (1..100).map(|k| format!("sqrt((x + {k})^3) + cbrt(x^{k})")).collect();
        let deep = deepest_accepted(|n| format!("{}x{}", "sqrt(".repeat(n), "^3)".repeat(n)));
        let cubes = deepest_accepted(|n| format!("{}x{}", "cbrt(".repeat(n), ")^3".repeat(n)));
        let secants = deepest_accepted(|n| format!("{}x{}", "sec(".repeat(n), ")^2".repeat(n)));
        for text in [
            "sec(x)^100000 - tan(x)^100000".to_owned(),
            "cosh(x)^32*sec(y)^32*csc(z)^32 + tan(x)^2".to_owned(),
            "sqrt(x^999999999999) + cbrt(x)^999999999999".to_owned(),
            pairs.join(" + "),
            roots.join(" + "),
            deep,
            cubes,
            secants,
        ] {
            if let Ok(e) = parse(&text) {
                let _ = mathcore::simplify(&e);
            }
        }
    });
}

// ---- common factors in several variables, and nested fractions (cas/rational.rs) ----

/// Big gcds and deep nests of fractions: an answer, quickly, on the small stack.
#[test]
fn multivariable_cancelling_and_nested_fractions_are_bounded() {
    on_small_stack(60, || {
        let s = |text: &str| parse(text).map(|e| simplify(&e).to_string()).unwrap_or_default();
        // past the terms and the degrees a gcd is tried at
        assert!(!s("(x^40 - y^40)/(x - y)").is_empty());
        assert!(!s("(a + b + c + d + f + g)^8/(a + b + c)").is_empty());
        assert!(!s("(x + y)^30*(x - y)^30/((x + y)^29*(x^2 - y^2))").is_empty());
        // many factors on both sides
        let product = |sign: &str| (1..40).map(|k| format!("(x {sign} {k}*y)")).collect::<Vec<_>>().join("*");
        assert!(!s(&format!("{}/({})", product("+"), product("-"))).is_empty());
        // fractions inside fractions, as deep as they parse, and wide
        let mut nest = "x".to_owned();
        while parse(&format!("1/(1 + 1/({nest}))")).is_ok() && nest.len() < 2_000 {
            nest = format!("1/(1 + 1/({nest}))");
        }
        assert!(!s(&nest).is_empty());
        let wide = (1..80).map(|k| format!("1/(x + {k})")).collect::<Vec<_>>().join(" + ");
        assert!(!s(&format!("1/({wide})")).is_empty());
        let powers = (1..20).map(|k| format!("1/x^{k}")).collect::<Vec<_>>().join(" + ");
        assert!(!s(&format!("1/({powers})^50")).is_empty());
    });
}

// ---- powers of sinh and cosh (cas/trig_integrals.rs) ----

#[test]
fn sinh_cosh_powers_at_the_bounds() {
    // the longest polynomials and reductions on a 1 MB stack; past the bound, an answer or
    // none, quickly
    let top = MAX_TRIG_POWER;
    for text in [
        format!("sinh(x)^{top}*cosh(x)^{top}"),
        format!("sinh(x)^{}*cosh(x)^{top}", top - 1),
        format!("sinh(3x + 1)^{top}*cosh(3x + 1)^{}", top - 1),
        format!("cosh(x)^{}", top + 1),
        "sinh(x)^100000*cosh(x)".to_owned(),
    ] {
        let line = format!("integrate({text}, x)");
        let answered = on_small_stack(60, move || {
            let found = parse(&line).ok()?;
            diff(&found, "x").ok().map(|d| size(&d))
        });
        let _ = answered;
    }
}

// ---- polynomials times roots of a linear argument (cas/integrate/one_base.rs) ----

#[test]
fn polynomials_times_roots_are_bounded() {
    on_small_stack(60, || {
        for text in [
            "x^24*sqrt(2x + 1)",
            "x^25*sqrt(2x + 1)",
            "(x + 1)^24*sqrt(10^300*x + 7)",
            "(x^2 + 1)^100000*sqrt(x)",
            "x*sqrt((2x + 1)^999999999999)",
            "sqrt(x + 1)^999999999999",
            "x^24*(x/10^300 + 1)^(1/1000000007)",
        ] {
            if let Ok(e) = parse(&format!("integrate({text}, x)")) {
                let _ = diff(&e, "x").map(|d| size(&d));
            }
        }
    });
}

// ---- a root sum whose polynomial moves, at and past the resultant's degree limit (D6, derivatives.md) ----

#[test]
fn a_moving_root_sums_repeated_root_check_is_bounded() {
    // degree 6 in z: deg(p) + deg(p_z) = 11, just under MAX_SYLVESTER (12) — the worst
    // resultant `diff_moving_root_sum` will still compute, with several parameters and large
    // coefficients so the elimination has real work to do (one more parameter here hits
    // `fraction_free`'s own entry-size limit instead, a different, earlier bound)
    let at_the_edge = "rootsum(z^6 + a*z^5 + b*z^4 + c*z^3 + x*999999999999999*z \
                        + 123456789012345, z, z)";
    on_small_stack(60, move || {
        let d = diff(&parse(at_the_edge).unwrap(), "x");
        assert!(d.is_ok(), "{at_the_edge}: {d:?}");
    });
    // degree 7: deg(p) + deg(p_z) = 13, over MAX_SYLVESTER — refused quickly by the degree
    // check itself, never attempting the elimination past the limit
    let past_the_edge = "rootsum(z^7 + a*z^6 + b*z^5 + c*z^4 + x*999999999999999*z \
                          + 123456789012345, z, z)";
    on_small_stack(60, move || {
        let e = diff(&parse(past_the_edge).unwrap(), "x").unwrap_err();
        assert!(e.to_string().contains("couldn't be checked"), "{e}");
    });
}

/// Curves and surfaces of critical points in three variables (round 27, front S): huge,
/// tiny and wild ranges, and a function whose Hessian is 0 everywhere (every seed looks
/// degenerate), come back in time with a bounded answer, never a crash or a hang.
#[test]
fn curves_of_critical_points_in_space_are_bounded() {
    let surfaces = [
        "x^2 + y^2",                       // a curve (the z-axis)
        "(x - y)^2",                       // a surface (the plane x = y)
        "(x - y)^2 + (y - z)^2",           // a curve (the line x = y = z)
        "1e200*(x - y)^2",                 // the same surface, huge curvature
        "1e-200*(x^2 + y^2)",              // the same curve, tiny curvature
        "0*x*y*z",                         // f constant everywhere: a region, not a curve
        "sin(x*1e6)^2 + cos(y*1e6)^2 - 1", // wild, often near-flat, never provably a curve
        "x^4 + y^4 + z^4",                 // isolated and degenerate, not a curve
    ];
    for text in surfaces {
        let Ok(e) = parse(text) else { continue };
        let Ok(search) = mathcore::CriticalVolume::new(&e, ["x", "y", "z"]) else { continue };
        for range in [(-10.0, 10.0), (-1e300, 1e300), (1e-300, 2e-300), (-1e15, 1e15)] {
            let search = search.clone();
            on_small_stack(60, move || {
                if let Ok(found) = search.find([range; 3]) {
                    assert!(found.points.len() <= mathcore::MAX_CRITICAL_POINTS, "{text} on {range:?}");
                    let _ = found.shapes.reason("f", found.points.is_empty()); // never panics
                }
            });
        }
    }
}

#[test]
fn roots_that_depend_on_parameters_are_bounded() {
    // C4l: Kronecker's search over the parameters is bounded in variables, degree, divisors
    // and work; each of these is an answer or a MathError, on half the stack, in time
    let product = |n: usize| (0..n).map(|i| format!("(x - p{i})")).collect::<Vec<_>>().join("*");
    let spread = (0..40).map(|i| format!("p{i}*x^{}", i % 14 + 3)).collect::<Vec<_>>().join(" + ");
    let cases = [
        // one parameter per factor, up to past MAX_VARS
        format!("solve({} = 0, x)", product(4)),
        format!("solve({} = 0, x)", product(7)),
        format!("solve({} = 0, x)", product(12)),
        // each factor has several parameters and a big integer content
        "solve((720720*a*x - 5040*b)*(x^2 + 360360*c)*(x - 1441440*d) = 0, x)".to_string(),
        "solve(((a+b+c+d)*x - (a-b)*(c-d))*(x^2 - (a*b+c*d))*(x^3 - a*b*c*d) = 0, x)".to_string(),
        // a value with very many divisors, a degree-16 polynomial with parameters everywhere
        "solve((a*b*c*d*e*f)^6*(x^3 + a*x + 1)*(x^2 - 1) = 0, x)".to_string(),
        format!("solve({spread} = 0, x)"),
        "solve(a*x^16 + b*x^8 + c*x^4 + d*x^2 + e*x + f = 0, x)".to_string(),
        "solve((x^2 - a^64)*(x^2 - b^64)*(x - c^30) = 0, x)".to_string(),
    ];
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn factors_of_degree_three_and_up_with_parameters_are_bounded() {
    // C4l's degree 3 and up (`mfactor::monic_factors_of_degree`, `subset_products`): a
    // product of many cubics in one parameter, which only distinct- and equal-degree
    // factorization mod a prime can split apart (brute force would be the prime cubed and
    // up); a degree-16 factor in x on top of that; and a cofactor with no low-degree factor
    // at all, which must stay unsolved rather than spend the whole budget looking.
    let cubics = (0..10).map(|i| format!("(x - (a^3 + {i}))")).collect::<Vec<_>>().join("*");
    let cases = [
        format!("solve({cubics} = 0, x)"),
        format!("solve({cubics}*(x^16 - b) = 0, x)"),
        format!("solve({cubics}*(x^5 + x + a) = 0, x)"),
        // many parameters, each its own cubic, past MAX_VARS once expanded
        "solve((x - (a^3 + 1))*(x - (b^3 + 2))*(x - (c^3 + 3))*(x - (d^3 + 4)) = 0, x)".to_string(),
    ];
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn nested_series_guards_stay_fast_up_to_max_series() {
    // Todos.md, round 27: the interval enclosures' MAX_SERIES (cas/enclose.rs) is a node-count
    // admission cutoff, not a precision knob, so a guard's cost doesn't grow with how deep it
    // nests until the nesting itself is the costly part (each level of ln(1 + …) needs the one
    // inside it to finer precision, compounding). ln(1 + ln(1 + … 1)) is the costliest shape
    // measured; this checks it (and the other call shapes) all answer well inside budget right
    // up to the cutoff, and are refused (cheaply) just past it.
    let shapes: [fn(usize) -> String; 4] = [
        |n| format!("{}1{}", "sin(".repeat(n), ")".repeat(n)),
        |n| format!("{}1{}", "ln(1 + ".repeat(n), ")".repeat(n)),
        |n| format!("{}1{}", "atan(".repeat(n), ")".repeat(n)),
        |n| format!("{}1{}", "exp(1/".repeat(n), ")".repeat(n)),
    ];
    for make in shapes {
        for n in [16, 17, 30] {
            let text = make(n);
            let guarded = format!("x*(({text}) - 7)/(x*(({text}) - 7))");
            let shown = guarded.chars().take(50).collect::<String>();
            let simplified =
                on_small_stack(30, move || mathcore::simplify(&parse(&guarded).unwrap()).to_string());
            assert!(!simplified.is_empty(), "{shown}");
        }
    }
}

#[test]
fn a_sum_past_max_terms_or_max_power_refuses_quickly() {
    // cas/sums.rs: MAX_TERMS bounds the additive terms a closed form is searched for, and
    // MAX_POWER bounds the power of the index Faulhaber's formula is built for; a sum with a
    // symbolic bound, past either, must refuse (leave the sum as it is) quickly, not hang or
    // build an enormous Bernoulli-number formula.
    let many_terms = vec!["k"; 40].join(" + "); // over MAX_TERMS (32), under the parser's own MAX_DEPTH
    let high_power = "k^500".to_string();
    for body in [many_terms, high_power] {
        let text = format!("sum({body}, k, 1, n) + sum({body}, k, 1, n)");
        let shown = text.chars().take(50).collect::<String>();
        let simplified = on_small_stack(10, move || mathcore::simplify(&parse(&text).unwrap()).to_string());
        assert!(simplified.contains("sum("), "{shown}: expected no closed form, got {simplified}");
    }
}

#[test]
fn closed_forms_of_nested_sums_are_bounded() {
    // a closed form writes its bounds several times (cas/sums.rs), so sums nested in each
    // other's bounds, or in a geometric base, would multiply at every level
    let nested = |n: usize, open: &str, close: &str| format!("{}x{}", open.repeat(n), close.repeat(n));
    let long = vec!["k^10"; 32].join(" + ");
    let deep = |open: &'static str, close: &'static str| deepest_accepted(|n| nested(n, open, close));
    for text in [
        deep("sum(3, k, 1, ", ")"),
        deep("sum(k^2, k, 1, ", ")"),
        deep("sum(k^10, k, ", ", 5)"),
        deep("sum((", ")^k, k, 0, x)"),
        format!("sum({long}, k, x, x^2 + 1)"),
    ] {
        let shown = text.chars().take(40).collect::<String>();
        let simplified = on_small_stack(60, move || simplify(&parse(&text).unwrap()).to_string());
        assert!(!simplified.is_empty(), "{shown}");
    }
}

#[test]
fn trig_substitution_at_the_bounds() {
    // the longest answers on a 1 MB stack (and their derivatives), with a letter too; past
    // the degree it's not found, quickly
    for text in [
        "x^24/sqrt(1 - x^2)",
        "x^22*sqrt(x^2 - 1)",
        "1/sqrt(x^2 + 1)^23",
        "1/sqrt(x^2 - 1)^23",
        "1/(x^24*sqrt(x^2 + 1))",
        "1/((x - 3)^12*(x + 5)^12*sqrt(x^2 + x + 1))",
        "x^20*sqrt(a^2 + x^2)",
        "1/(x^20*sqrt(x^2 - a^2))",
        "x^12*sqrt(1 - 10^300*x^2)",
    ] {
        let line = format!("integrate({text}, x)");
        let answered = on_small_stack(60, move || {
            let found = parse(&line).ok()?;
            diff(&found, "x").ok().map(|d| size(&d))
        });
        assert!(answered.is_some(), "{text}");
    }
    for text in [
        "x^25/sqrt(1 - x^2)",
        "sqrt(1 - x^2)^25",
        "1/(x^25*sqrt(x^2 + 1))",
        "x^1000000*sqrt(1 - x^2)",
        "sqrt(1 - x^2)^1000001",
        "(x + 1)^1000000/sqrt(x^2 + 1)",
        "((x^2 + 1)^900 + 1)^900*sqrt(x^2 + 3)",
    ] {
        let line = format!("integrate({text}, x)");
        let refused = on_small_stack(60, move || parse(&line).is_err());
        assert!(refused, "{text}");
    }
    // big numbers: found or not, but stopping
    for text in ["1/((x - 10^10)^8*sqrt(x^2 - 10^20 - 1))", "1/((x - 10^100)^8*sqrt(x^2 - 10^200 - 1))"] {
        let line = format!("integrate({text}, x)");
        let _ = on_small_stack(60, move || parse(&line).is_ok());
    }
}

// ---- V1: proving the roots in a range (cas/certify.rs) ----

#[test]
fn proving_roots_is_bounded_on_the_deepest_shapes() {
    // one stack and one budget each: parse, the exact methods, the scan and the proof
    let texts: Vec<String> = shapes()
        .into_iter()
        .map(|(_, make)| format!("solve({} = cos(x), x, -10, 10)", deepest_accepted(make)))
        .collect();
    for text in texts {
        let shown = text.chars().take(50).collect::<String>();
        on_small_stack(60, move || {
            let _ = mathcore::solve_with(&text, &mathcore::Definitions::default());
            shown.len()
        });
    }
}

#[test]
fn the_cubic_formula_is_bounded() {
    // C4m: huge coefficients, roots 10^30 apart, three nearly equal, many cubics at once
    let big = "170141183460469231731687303715884105727";
    let cases = [
        format!("solve(x^3 + {big}*x + 1, x)"),
        format!("solve(x^3 - {big}*x^2 + x + 1, x)"),
        format!("solve({big}*x^3 - 3*x + 1, x)"),
        "solve(x^3 - 3*x^2 + 3*x - 1000000000000000000000000000001/1000000000000000000000000000000, x)"
            .to_string(),
        "solve((x^3 - 3*x + 1)*(x^3 + x + 1)*(x^3 - 7*x + 7)*(x^3 - x - 1) / (x^3 - 2*x - 2), x)".to_string(),
    ];
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn an_equation_in_one_function_is_bounded() {
    // C4n: huge degrees in t, a deep w and argument, many roots each undone
    let many: Vec<String> = (1..30).map(|k| format!("(e^x - {k})")).collect();
    let cases = [
        "solve(e^(100000*x) - e^x - 1 = 0, x)".to_string(),
        "solve(e^(999*x) - e^x - 1 = 0, x)".to_string(),
        "solve(sin(x)^64 + cos(x)^64 = 1, x)".to_string(),
        "solve(cos(x)^60 + sin(x) = 0, x)".to_string(),
        "solve(sqrt(x + 1) + x^32 = 0, x)".to_string(),
        "solve(sqrt(x + 1)^63 + x = 0, x)".to_string(),
        format!("solve({} = 0, x)", many.join("*")),
        format!(
            "solve(sin({}x{})^2 - sin({}x{}) = 0, x)",
            "sqrt(".repeat(40),
            ")".repeat(40),
            "sqrt(".repeat(40),
            ")".repeat(40)
        ),
    ];
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn proving_roots_gives_up_on_hostile_ranges() {
    let cases = [
        // a root on the first cut, a double one, two 2^-80 apart
        "solve(sin(x - 63) = x/1000 - 63/1000, x, 0, 128)".to_string(),
        "solve((e^x - x - 1)*(e^x - x - 1) = 0, x, -5, 5)".to_string(),
        "solve((cos(x) - x)*(cos(x) - x - 1/2^80) = 0, x, -5, 5)".to_string(),
        // nothing but overestimation, and nothing but roots
        "solve(sin(x)^2 + cos(x)^2 = 1 + 0*x, x, -100, 100)".to_string(),
        format!("solve({} = cos(x), x, -10, 10)", vec!["x"; 40].join(" - ")),
        // past every precision, and past every argument
        "solve(exp(exp(exp(x))) = sin(x) + 10^100, x, -10, 10)".to_string(),
        "solve(cos(x) = x, x, -10^300, 10^300)".to_string(),
        "solve((e^x - x - 1)*(cos(x) - 1)*ln(x^2) = 0, x, -5, 5)".to_string(),
        "solve(x^64 - 3*x^33 + x - 1/7 = 0, x, -10^300, 10^300)".to_string(),
    ];
    for text in cases {
        let shown = text.chars().take(50).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|a| a.to_string())
        });
        assert!(answer.is_ok_and(|a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn proving_roots_over_many_domain_edges_is_bounded() {
    // each as big as the proof takes (16 series, 400 nodes, 100 levels), so it is tried
    let logs: Vec<String> = (1..=15).map(|k| format!("ln(x - {k}/7)")).collect();
    let roots: Vec<String> = (1..=40).map(|k| format!("sqrt({k}/7 - x)")).collect();
    let nested = (0..90).fold("x".to_string(), |u, _| format!("sqrt({u} - 1/90)"));
    // a power whose base is the variable reads its exponent twice over a box round 0
    let tower = (0..15).fold("x".to_string(), |u, _| format!("x^({u})"));
    let others = (0..15).fold("x".to_string(), |u, _| format!("(x - 1)^({u})"));
    let deep = (0..90).fold("sqrt(x)".to_string(), |u, _| format!("({u} - 1/90)"));
    for f in [logs.join(" + "), roots.join(" + "), nested, tower, others, deep] {
        let text = format!("solve({f} = cos(x), x, -10, 10)");
        let shown = text.chars().take(50).collect::<String>();
        on_small_stack(60, move || {
            let _ = mathcore::solve_with(&text, &mathcore::Definitions::default());
            shown.len()
        });
    }
}

#[test]
fn a_familys_members_in_a_huge_box_are_bounded_on_half_the_stack() {
    // one index for each of three coordinates, one shared by two, boxes past what floating
    // point tells apart
    let cases = ["sin(x)*sin(y)", "sin(x + y)", "sin(x/1000000)*cos(1000000*y)"];
    for text in cases {
        on_stack(1 << 19, 30, move || {
            let surface = parse_equation(&format!("z = {text}")).unwrap();
            let search = mathcore::CriticalSurface::new(&surface).unwrap();
            let Some(found) = search.exact().ok().and_then(mathcore::Verdict::into_found) else { return };
            for far in [1e3, 1e12, 1e300] {
                for range in [(far, far + 10.0), (-far, far)] {
                    if let Ok((drawn, _)) = search.exact_in_window(&found, range, range) {
                        assert!(drawn.len() <= mathcore::MAX_WINDOW_POINTS);
                    }
                }
            }
        });
    }
}

/// `eigen` of the block diagonal matrix of `blocks`, made dense by a change of basis (row i
/// plus row j, column j less column i), which keeps the eigenvalues.
fn eigen_of_blocks(blocks: &[Vec<Vec<i128>>]) -> String {
    let n: usize = blocks.iter().map(Vec::len).sum();
    let mut m = vec![vec![0i128; n]; n];
    let mut at = 0;
    for block in blocks {
        for (i, row) in block.iter().enumerate() {
            m[at + i][at..at + row.len()].copy_from_slice(row);
        }
        at += block.len();
    }
    for step in 1..2 * n {
        let (i, j) = (step % n, (step * 3 + 1) % n);
        if i == j {
            continue;
        }
        let from = m[j].clone();
        for (entry, add) in m[i].iter_mut().zip(from) {
            *entry += add;
        }
        for row in &mut m {
            row[j] -= row[i];
        }
    }
    let rows: Vec<String> = m.iter().map(|row| format!("{row:?}")).collect();
    format!("eigen([{}])", rows.join(", "))
}

#[test]
fn eigen_of_the_biggest_matrices_is_bounded() {
    // MAX_MATRIX, large entries: repeated cubic and quadratic factors (long eigenspaces,
    // long roots), an irreducible octic, and a factor elimination has to split
    let big = 1_000_000_000_000i128;
    let cubic = vec![vec![big + 1, 1, 0], vec![1, 3 * big + 7, 1], vec![0, 1, 7 * big + 3]];
    let quadratic = vec![vec![big + 9, 5], vec![3, -big]];
    let companion = |c: i128| vec![vec![0, 0, c], vec![1, 0, 0], vec![0, 1, 0]];
    let cases = [
        eigen_of_blocks(&[cubic.clone(), cubic.clone(), quadratic.clone()]),
        eigen_of_blocks(&[quadratic.clone(), quadratic.clone(), quadratic.clone(), quadratic.clone()]),
        eigen_of_blocks(&[
            cubic.clone(),
            quadratic.clone(),
            vec![vec![big, 1, 4], vec![2, -big, 1], vec![1, 1, 5]],
        ]),
        eigen_of_blocks(&[companion(big), companion(-big), vec![vec![big, 0], vec![0, big]]]),
    ];
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(120, move || {
            mathcore::eigen_call(&text, &mathcore::Definitions::default())
                .map(|v| v.expect("an eigen call").to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

// ---- rational functions of sin and cos (cas/integrate/trig_rational.rs) ----

#[test]
fn rational_trig_integrals_at_the_bounds() {
    // the longest answers on a 1 MB stack (and their derivatives)
    for text in [
        "1/(2 + cos(x))^12",
        "1/(1 + sin(x) + cos(x))^12",
        "sin(x)^11/(2 + cos(x))",
        "1/(tan(x)^12 + 3)^1",
        "1/(cos(x)^4 + sin(x)^4)^2",
    ] {
        let line = format!("integrate({text}, x)");
        let _ = on_small_stack(60, move || {
            let found = parse(&line).ok()?;
            diff(&found, "x").ok().map(|d| size(&d))
        });
    }
    // past the degree, and with coefficients that make the rational case's work large:
    // found or not, but stopping
    for text in [
        "1/(2 + cos(x))^13",
        "1/(2 + cos(x))^1000000",
        "1/(sin(x)^12 + cos(x)^11 + 3)",
        "1/(123456789012345678*sin(x) + 98765432109*cos(x) + 77)^12",
        "(sin(x) + 2*cos(x) + 3)^12/(5*sin(x) + cos(x) + 7)^12",
    ] {
        let line = format!("integrate({text}, x)");
        let _ = on_small_stack(60, move || parse(&line).is_ok());
    }
    // the deepest nest of quotients, and a long sum of them
    let nest = deepest_accepted(|n| {
        let mut text = "cos(x)".to_string();
        for _ in 0..n {
            text = format!("1/(2 + {text})");
        }
        text
    });
    let sum = deepest_accepted(|n| vec!["1/(2 + cos(x))"; n].join(" + "));
    for text in [nest, sum] {
        let line = format!("integrate({text}, x)");
        let _ = on_small_stack(60, move || parse(&line).is_ok());
    }
}

// ---- closed forms (cas/integrate/closed_forms.rs) ----

#[test]
fn closed_forms_at_the_bounds() {
    for text in [
        "x^12*e^x*sin(x)",
        "x^12*e^(10^100*x)*cos(10^200*x)",
        "x^12*e^(a*x)*sin(b*x)",
        "asin(x)^12",
        "acosh(3x + 1)^12",
        "x^1000000*sin(ln(x))",
    ] {
        let line = format!("integrate({text}, x)");
        let _ = on_small_stack(60, move || {
            let found = parse(&line).ok()?;
            diff(&found, "x").ok().map(|d| size(&d))
        });
    }
    for text in ["x^13*e^x*sin(x)", "x^1000000*e^x*sin(x)", "asin(x)^13", "asin(x)^1000000"] {
        let line = format!("integrate({text}, x)");
        let refused = on_small_stack(60, move || parse(&line).is_err());
        assert!(refused, "{text}");
    }
    // the deepest argument
    for f in ["e^x*sin(", "sin(ln("] {
        let deep = deepest_accepted(|n| {
            let inner = vec!["x"; n].join("*");
            format!("{f}{inner}{}", ")".repeat(f.matches('(').count()))
        });
        let line = format!("integrate({deep}, x)");
        let _ = on_small_stack(60, move || parse(&line).is_ok());
    }
}

// ---- roots made rational (cas/integrate/radicals.rs) ----

#[test]
fn rationalized_roots_at_the_bounds() {
    // found or not, on a 1 MB stack: large indices, powers and coefficients
    for text in [
        "1/(x^(1/3) + x^(1/4))",
        "1/(x^(1/12) + 1)",
        "x^24/(1 + sqrt(x))",
        "1/(1 + sqrt((10^100*x + 1)/(x - 10^200)))",
        "1/((x^2 + 1)^12*sqrt(x^2 + 4))",
        "x^22/sqrt(x^2 + 4)^23",
        "sqrt(1 + e^(24x))/(e^x + 1)",
    ] {
        let line = format!("integrate({text}, x)");
        let _ = on_small_stack(60, move || {
            let found = parse(&line).ok()?;
            diff(&found, "x").ok().map(|d| size(&d))
        });
    }
    for text in [
        "1/(x^(1/13) + 1)",
        "1/(x^(1/5) + x^(1/7))",
        "(1 + sqrt(x))^1000000",
        "1/(x^1000000 + sqrt(x))",
        "1/((x^2 + 1)^1000000*sqrt(x^2 + 4))",
    ] {
        let line = format!("integrate({text}, x)");
        let refused = on_small_stack(60, move || parse(&line).is_err());
        assert!(refused, "{text}");
    }
    // the deepest nest of roots, and a long sum of them
    let nest = deepest_accepted(|n| {
        let mut text = "x".to_string();
        for _ in 0..n {
            text = format!("sqrt(1 + {text})");
        }
        text
    });
    let sum = deepest_accepted(|n| format!("1/({})", vec!["sqrt(x)"; n].join(" + 1/")));
    for text in [nest, sum] {
        let line = format!("integrate({text}, x)");
        let _ = on_small_stack(60, move || parse(&line).is_ok());
    }
}

#[test]
fn what_c4n_left_is_bounded() {
    // multiples of an angle, powers and products past what's read, and at the limits
    let many: Vec<String> = (1..40).map(|k| format!("(ln(x) - {k})")).collect();
    let waves: Vec<String> = (1..13).map(|k| format!("sin({k}*x)")).collect();
    let cases = [
        "solve(sin(12*x)^5 + cos(x) = 0, x)".to_string(),
        "solve(sin(12*x) = sin(x), x)".to_string(),
        "solve(sin(1000000*x) = sin(x), x)".to_string(),
        "solve(sin(x)^100000 = sin(2*x), x)".to_string(),
        "solve(4^(1000*x) - 2^x - 1 = 0, x)".to_string(),
        "solve((2^200)^x - 2^x - 1 = 0, x)".to_string(),
        "solve((2^300)^x + 2^x = 1, x)".to_string(),
        "solve(ln(x)^100000 = ln(x), x)".to_string(),
        "solve(tan(x)^999 = tan(x) + 1, x)".to_string(),
        "solve(x^1000 - 3x^500 + 1 = 0, x)".to_string(),
        "solve(x^999 - 3x^666 + x^333 + 1 = 0, x)".to_string(),
        format!("solve({} = 0, x)", many.join("*")),
        format!("solve({} = 0, x)", waves.join("*")),
        format!("solve({} = 0, x)", waves.join(" + ")),
        format!("solve(x*sin({}x{})*ln(x) = 0, x)", "sqrt(".repeat(40), ")".repeat(40)),
    ];
    for text in cases {
        let shown = text.chars().take(60).collect::<String>();
        let answer = on_small_stack(60, move || {
            mathcore::solve_with(&text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{shown}");
    }
}

#[test]
fn the_deepest_map_is_written_as_wgsl_on_a_small_stack() {
    // the complex writer (maps.md) recurses as the real one does, its own frames
    for open in ["sin(", "1/(z+", "z^(", "min(z,"] {
        let answer = on_small_stack(60, move || {
            let make = |n: usize| format!("{}z{}", open.repeat(n), ")".repeat(n));
            let n = (1..=4 * MAX_DEPTH).take_while(|n| parse(&make(*n)).is_ok()).last().expect("small ones");
            mathcore::wgsl_map(&parse(&make(n)).unwrap(), &[], "z", "c", &[]).map(|t| t.len())
        });
        assert!(answer.is_ok_and(|len| len > 0), "{open}");
    }
}

#[test]
fn the_deepest_expressions_over_the_complex_numbers_fit_the_stack() {
    for (name, make) in shapes() {
        let text = deepest_accepted(make);
        let finished = on_small_stack(60, move || {
            // with x = i·x, over ℂ
            if let Ok(e) = parse(&text.replace('x', "(x*i)"))
                && let Ok(f) = mathcore::compile_complex(&e, &["x"])
            {
                let _ = f.eval(&[mathcore::Complex { re: 0.7, im: 0.2 }]);
            }
            // the real compiler's two ways with i: refused, or worked out under |…|
            let _ = parse(&text.replace('x', "(x*i)")).map(|e| compile(&e, &["x"]));
            let _ = parse(&format!("abs({})", text.replace('x', "i"))).map(|e| compile(&e, &[]));
            true
        });
        assert!(finished, "{name}");
    }
}

#[test]
fn a_long_chain_of_complex_constants_is_bounded() {
    // each constant squares the one before: the exact numbers double in size at every step
    for first in ["-0.8 + 0.156i", "1 + i", "1/3 + 2i/7"] {
        let lines: Vec<String> = std::iter::once(format!("c = {first}"))
            .chain((1..60).map(|k| {
                let name = |k: usize| {
                    format!("k{}{}", char::from(b'a' + (k / 26) as u8), char::from(b'a' + (k % 26) as u8))
                };
                let before = if k == 1 { "c".to_string() } else { name(k - 1) };
                format!("{} = {before}^2 + c", name(k))
            }))
            .collect();
        let finished = on_small_stack(120, move || {
            let parsed: Vec<_> = lines.iter().map(|l| mathcore::parse_definition(l).unwrap()).collect();
            let _ = mathcore::Definitions::resolve_each(&parsed);
            true
        });
        assert!(finished, "{first}");
    }
}

/// The proof of a plane's zeros (V2): many of them, curves of them, and the deepest
/// expressions, each bounded and on half the stack.
#[test]
fn proving_the_zeros_of_a_plane_is_bounded_and_fits_half_the_stack() {
    let square = |n: i128| Interval::new(Rational::integer(-n), Rational::integer(n)).unwrap();
    let prove = move |f: mathcore::Expr, g: mathcore::Expr, n: i128| {
        zeros_in([&f, &g], ["x", "y"], None, &[square(n), square(n)], &[square(n), square(n)], &[])
            .map(|boxes| boxes.len())
    };
    // 17 × 17 zeros with no point to start from, more than the cap allows or all of them;
    // thousands; a curve; a degenerate point; every value
    for (f, g, n) in [
        ("sin(x)", "sin(y)", 27),
        ("sin(20*x)", "sin(20*y)", 10),
        ("sin(x*y)", "cos(x*y)*x", 100),
        ("(x - y)^2", "(x - y)^3", 10),
        ("x^4", "y^4", 10),
        ("0*x", "0*y", 10),
        ("e^(e^(e^x)) - y", "ln(x)/sqrt(y)", 1000),
    ] {
        let (f, g) = (parse(f).unwrap(), parse(g).unwrap());
        let found = on_stack(1 << 19, 120, move || prove(f, g, n));
        if let Ok(count) = found {
            assert!(count <= 17 * 17, "{count}");
        }
    }
    for (name, make) in shapes() {
        let text = deepest_accepted(make);
        on_stack(1 << 19, 120, move || {
            let f = parse(&text).unwrap();
            let g = mathcore::Expr::var("y");
            let _ = prove(f, g, 10);
            assert!(!name.is_empty());
        });
    }
}

// ---- integrals improper at an end (cas/integrate/ends.rs) ----

#[test]
fn improper_integrals_of_hostile_shapes_are_bounded() {
    // what is read at an end is bounded: the conditions followed to it, the size of F, the
    // derivatives and the halvings (ends.rs)
    let nest = |name: &str, n: usize| format!("{}t{}", format!("{name}(").repeat(n), ")".repeat(n));
    let sum = |n: usize, each: &dyn Fn(usize) -> String| (1..=n).map(each).collect::<Vec<_>>().join(" + ");
    let shapes = [
        nest("ln", 30),
        format!("1/{}", nest("sqrt", 40)),
        sum(12, &|k| format!("1/sqrt(sin({k}*t))")),
        sum(12, &|k| format!("ln(sin(t/{k}))*cos(t/{k})/{k}")),
        sum(40, &|k| format!("ln(t)^{k}")),
        format!("ln(t)*({})", sum(60, &|k| format!("t^{k}"))),
        "1/sqrt(t^40 - t^41)".to_string(),
        "cos(t)*ln(1 - cos(t))".to_string(),
        "1/(t*ln(t)*ln(abs(ln(t)))*ln(abs(ln(abs(ln(t))))))".to_string(),
    ];
    for f in shapes {
        let line = format!("integrate({f}, t, 0, 1)");
        let shown = line.clone();
        let answered = on_small_stack(120, move || match parse(&line) {
            Ok(e) => e.to_string(),
            Err(e) => e.to_string(),
        });
        assert!(!answered.is_empty(), "{shown}");
    }
}

#[test]
fn a_long_polynomial_in_one_function_fits_half_the_stack() {
    // hundreds of terms in sin(x) once: each a level of a chain, which overflowed 1 MB
    for text in [
        "solve(sin(12*x)^5 + cos(x) = 0, x)",
        "solve(sin(x)^63 + cos(x)^64 = 0, x)",
        "solve(sin(12*x)^5 + a*cos(x) = b, x)",
        "solve((e^x + e^(2x) + 1)^50 = 2, x)",
        "solve((sqrt(x + 1) + x)^30 = 2, x)",
    ] {
        let answer = on_stack(1 << 19, 60, move || {
            mathcore::solve_with(text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{text}");
    }
}

#[test]
fn solves_newer_ways_are_bounded() {
    // logs to gather, absolute values to split, a monotone sum to try numbers in, a long
    // family in a range, and complex numbers of great size
    let cases = [
        "solve(2^(1000000*x) + x = 2, x)",
        "solve(x^999999999 + 2^x = 7, x)",
        "solve(16*ln(x^100000 + 1) + 16*ln(x + 1) = 100000, x)",
        "solve(16*ln(x) - 15*ln(x + 1) + 13*ln(x + 2) - 11*ln(x + 3) = 7, x)",
        "solve(abs(x^9999 - 1) + abs(x^9998) + abs(x) = 7, x)",
        "solve(sin(x) = 0, x, 0, 10^100)",
        "solve(sin(10^100*x) = 0, x, 0, 1)",
        "solve(x^2 + (1 + i)^1000*x = i, x)",
    ];
    for text in cases {
        let answer = on_stack(1 << 19, 60, move || {
            mathcore::solve_with(text, &mathcore::Definitions::default()).map(|s| s.to_string())
        });
        assert!(answer.as_ref().map_or_else(|e| !e.to_string().is_empty(), |a| !a.is_empty()), "{text}");
    }
}

// ---- definite integrals split at interior points (cas/integrate/pieces.rs) ----

#[test]
fn integrals_split_at_many_points_are_bounded() {
    // the points, the pieces and the integrand's size are all capped
    let sum = |n: usize, each: &dyn Fn(usize) -> String| (1..=n).map(each).collect::<Vec<_>>().join(" + ");
    let nest = |name: &str, n: usize| format!("{}t - 1{}", format!("{name}(").repeat(n), ")".repeat(n));
    let shapes = [
        "floor(1000000t)".to_string(),
        "floor(31t)*abs(sin(31t))".to_string(),
        "floor(e^(40t))".to_string(),
        "1/sin(100t)".to_string(),
        "1/cos(30t) + 1/sin(30t)".to_string(),
        nest("abs", 90),
        nest("floor", 90),
        nest("sign", 90),
        sum(30, &|k| format!("abs(t - {k}/31)")),
        sum(30, &|k| format!("1/(t - {k}/31)")),
        sum(12, &|k| format!("floor({k}t)")),
        sum(8, &|k| format!("1/(2 + cos({k}t))")),
        format!("floor(t)*({})", sum(40, &|k| format!("t^{k}"))),
        "floor(t^30 - t)".to_string(),
    ];
    for f in shapes {
        let line = format!("integrate({f}, t, 0, 7)");
        let shown = line.clone();
        let answered = on_small_stack(120, move || match parse(&line) {
            Ok(e) => e.to_string(),
            Err(e) => e.to_string(),
        });
        assert!(!answered.is_empty(), "{shown}");
    }
}

#[test]
fn integrals_to_infinity_of_hostile_shapes_are_bounded() {
    let sum = |n: usize, each: &dyn Fn(usize) -> String| (1..=n).map(each).collect::<Vec<_>>().join(" + ");
    let nest = |name: &str, n: usize| format!("{}t{}", format!("{name}(").repeat(n), ")".repeat(n));
    let shapes = [
        nest("ln", 40),
        nest("exp", 40),
        nest("sqrt", 40),
        nest("atan", 40),
        nest("abs", 40),
        "e^(-t^1000)".to_string(),
        "e^(-(t + 1)^16)".to_string(),
        "t^1000*e^(-t)".to_string(),
        "1/(t^60 + 1)".to_string(),
        "1/sin(t)".to_string(),
        sum(40, &|k| format!("e^(-{k}t)")),
        sum(30, &|k| format!("1/(t + {k})")),
        sum(20, &|k| format!("ln(t + {k})/(t^2 + {k})")),
        sum(12, &|k| format!("abs(t - {k})*e^(-t)")),
        sum(8, &|k| format!("1/(t^2 + {k}t + 1)")),
    ];
    for f in shapes {
        for bounds in ["1, inf", "-inf, inf"] {
            let line = format!("integrate({f}, t, {bounds})");
            let shown = line.clone();
            let answered = on_small_stack(120, move || match parse(&line) {
                Ok(e) => e.to_string(),
                Err(e) => e.to_string(),
            });
            assert!(!answered.is_empty(), "{shown}");
        }
    }
}

/// The answer of a numeric integral's estimate, or why it has none.
fn estimated(text: &str) -> String {
    let e = match parse(text) {
        Ok(e) => e,
        Err(e) => return e.to_string(),
    };
    match mathcore::estimate(&e, mathcore::mentions(&e, mathcore::Constant::I)) {
        Ok(Some(mathcore::Verdict::Found(found))) => format!("{}", found.value.value.re),
        Ok(Some(mathcore::Verdict::CantTell(why))) => why.cause.to_string(),
        Ok(Some(mathcore::Verdict::None(proof))) => proof.to_string(),
        Ok(None) => panic!("{text} never reaches the rule: {e}"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn a_numeric_integral_with_its_error_stops_at_its_limits() {
    for text in [
        "integrate(1/sqrt(t^2 + t - t), t, -1, 1)",
        "integrate(sin(1000000000*sqrt(t^2)), t, 0, 1)",
        "integrate(floor(1000000*sqrt(t^2)), t, 0, 1)",
        "sum(integrate(sqrt(t^2)^n, t, 0, 1), n, 1, 100000)",
        "integrate(integrate(integrate(e^(-s*t*u)*sqrt((s - t - u)^2), s, 0, 1), t, 0, 1), u, 0, 1)",
        "integrate(integrate(integrate(1/sqrt((s + t + u)^2 + t - t), s, -1, 1), t, -1, 1), u, -1, 1)",
        "integrate(sum(sin(n*t)/n, n, 1, 100000), t, 0, 1)",
        "integrate(besselJ(1000, 999*t)*polygamma(50, -t), t, -1000, 1000)",
    ] {
        let said = on_small_stack(120, move || estimated(text));
        assert!(!said.is_empty(), "{text}");
    }
}

#[test]
fn deep_expressions_estimate_their_error_on_a_small_stack() {
    // integrals in bounds, one inside the next: they add to the cost, so only depth stops them
    let bounds = deepest_accepted(|n| {
        let mut text = "1".to_string();
        for _ in 0..n {
            text = format!("integrate(sqrt(t^2) + 1, t, 0, {text}/2)");
        }
        text
    });
    // a deep integrand, under three integrals, over ℝ and over ℂ
    let deep = |inside: &'static str| {
        deepest_accepted(move |n| {
            let mut f = inside.to_string();
            for _ in 0..n {
                f = format!("sqrt({f} + 1)");
            }
            format!("integrate(integrate(integrate({f}, s, 0, 1), t, 0, 1), u, 0, 1)")
        })
    };
    for text in [bounds, deep("sqrt((s*t*u)^2)"), deep("sqrt((s*t*u)^2)*i")] {
        let said = on_small_stack(300, move || estimated(&text));
        assert!(!said.is_empty());
    }
}

/// A constant defined by an integral is worked out as a line is typed: at its limits too it
/// is a number or a reason.
#[test]
fn a_constant_defined_by_an_integral_stops_at_its_limits() {
    for body in [
        "integrate(1/sqrt(t^2 + t - t), t, -1, 1)",
        "integrate(sin(1000000000*sqrt(t^2)), t, 0, 1)",
        "sum(integrate(sqrt(t^2)^n, t, 0, 1), n, 1, 100000)",
        "integrate(integrate(integrate(1/sqrt((s + t + u)^2 + t - t), s, -1, 1), t, -1, 1), u, -1, 1)",
        "integrate(sum(sin(n*t)/n, n, 1, 100000), t, 0, 1) + i",
    ] {
        on_small_stack(120, move || {
            assert!(!estimated(body).is_empty(), "{body}");
            let definition = mathcore::parse_definition(&format!("a = {body}")).unwrap();
            let (defs, problems) = mathcore::Definitions::resolve_each(&[definition]);
            assert!(
                problems[0].is_some() || defs.constant("a").is_some() || defs.complex_value("a").is_some()
            );
        });
    }
}

#[test]
fn a_nest_the_split_cannot_answer_is_left_before_any_search() {
    // |s·t·u| deep under roots, inside three integrals: each search for F is seconds, and no
    // piece of it could be proven
    let core = format!("{}abs(s*t*u){}", "sqrt(".repeat(21), " + 1)".repeat(21));
    let line = format!("integrate(integrate(integrate({core}, s, 0, 1), t, 0, 1), u, 0, 1)");
    let found = on_small_stack(5, move || matches!(parse(&line), Ok(mathcore::Expr::Integrate { .. })));
    assert!(found);
}

#[test]
fn a_diagram_of_the_deepest_rule_runs_together() {
    // the deepest rule is written out as operations (numeric/lanes.rs) and walked over a grid
    let make = |n: usize| format!("{}x{}*r", "sin(".repeat(n), ")".repeat(n));
    let deepest = deepest_accepted(make);
    on_small_stack(60, move || {
        let grid = mathcore::parse_definition("r = grid(1, 2, 40)").unwrap();
        let defs = mathcore::Definitions::new(&[grid]).unwrap();
        let map = mathcore::parse_map_with(&format!("x -> {deepest}"), &defs).unwrap();
        let run = mathcore::parse_run_with(&map, "1 steps 50", &defs).unwrap();
        let mut dots = 0;
        let early = run.diagram().unwrap().walk(|_, _| dots += 1);
        assert_eq!((dots, early), (40 * 51, 0));
    });
}

#[test]
fn slow_tails_stop_at_their_limits() {
    for f in [
        "sin(t)/(1 + t)^0.001",
        "sin(1000000*t)/(1 + t)",
        "sin(t^3)/(1 + t)^0.1",
        "sin(1/(1 + t))*sin(t)",
        "sin(e^t)/(1 + t)",
        "floor(sin(t))/(1 + t)",
        "besselJ(1000, t)/(1 + t)^0.1",
        "integrate(sin(s)/(1 + s + t), s, 0, inf)",
        "sum(sin(n*t)/n, n, 1, 100000)/(1 + t)",
    ] {
        for bounds in ["0, inf", "-inf, inf"] {
            let text = format!("integrate({f}, t, {bounds})");
            let shown = text.clone();
            let said = on_small_stack(120, move || estimated(&text));
            assert!(!said.is_empty(), "{shown}");
        }
    }
}

#[test]
fn many_definitions_from_an_uncertain_constant_stay_bounded() {
    let mut lines = vec![
        "az = integrate(1/sqrt(sqrt((t - 0.3)^2)), t, 0, 1)".to_string(),
        "Pz = (az, integrate(sqrt(t^2), t, -1, 2))".to_string(),
        "Az = [[az, 1], [0, az]]".to_string(),
    ];
    let letter = |i: usize| char::from(b'a' + u8::try_from(i).expect("under 26"));
    for i in 0..25 {
        let (c, before) = (letter(i), if i == 0 { "0".to_string() } else { letter(i - 1).to_string() });
        let constant = if i == 0 { "az".to_string() } else { format!("k{before}") };
        lines.push(format!("k{c} = {constant}*1.01 + 1"));
        lines.push(format!("f{c}(x) = x*k{c} + Az[1, 1]"));
        let point = if i == 0 { "Pz".to_string() } else { format!("Q{before}") };
        lines.push(format!("Q{c} = {point} + (k{c}, 1)"));
    }
    // a matrix squared over and over: its entries are written out, until that is too large
    let mut before = "Az".to_string();
    for i in 0..20 {
        lines.push(format!("B{} = {before}*{before}", letter(i)));
        before = format!("B{}", letter(i));
    }
    let problems = on_small_stack(120, move || {
        let defs: Vec<_> =
            lines.iter().map(|l| mathcore::parse_definition(l).expect("a definition")).collect();
        let (defs, problems) = mathcore::Definitions::resolve_each(&defs);
        assert!(defs.holding().is_some());
        problems.iter().take(3 + 75).filter(|p| p.is_some()).count()
    });
    assert_eq!(problems, 0);
}

/// Half powers become square roots as they're read, and a positive base's roots are merged
/// with its other powers: the deepest nests of both fit the stack.
#[test]
fn nests_of_half_powers_and_their_bases_are_bounded() {
    for (open, close) in [
        ("(", ")^(1/2)"),
        ("(pi*", ")^(-1/2)"),
        ("1/sqrt(pi*", ")"),
        ("1/sqrt(pi*", ")^3"),
        ("(pi^(1/3) + ", ")^0.5"),
        ("sin(pi/4 + ", ")"),
    ] {
        let text = deepest_accepted(move |n| format!("{}pi{}", open.repeat(n), close.repeat(n)));
        on_small_stack(120, move || {
            let simplified = mathcore::simplify(&parse(&text).unwrap());
            assert!(!simplified.to_string().is_empty());
        });
    }
}

/// The largest of round 33's new integrals, and what its new rules are given that they
/// must leave: on a small stack, and in time.
#[test]
fn integrals_of_round_33_stay_bounded() {
    let product = format!("{}*sin(t)/t", "(1 + t^2)".repeat(30).replace(")(", ")*("));
    let cases = [
        "integrate(x^12*asin(x)^12, x)".to_string(),
        "integrate((2x + 1)^12*acosh(3x - 5)^12, x)".to_string(),
        "integrate(x^12*e^x*sin(x)^12*cos(x)^12, x)".to_string(),
        "integrate(x^13*asin(x)^2, x)".to_string(),
        "integrate(2^x*sin(x)^13, x)".to_string(),
        format!("integrate({product}, t, 0, inf)"),
        "integrate(1/(cos(3t)*floor(t)), t, -1000000, 1000000)".to_string(),
        "integrate(1/cos(t), t, 1, inf)".to_string(),
        "integrate(tan(sqrt(2t))/(t + 1), t, -inf, inf)".to_string(),
    ];
    for text in cases {
        on_small_stack(120, move || {
            let _ = parse(&text);
        });
    }
}

/// A range on a curved family, the roots of a high power of a long complex number, and many
/// edges at once: all bounded.
#[test]
fn solve_stops_at_curved_families_complex_powers_and_edges() {
    let edges = (0..40).map(|k| format!("sqrt(x - {k})")).collect::<Vec<_>>().join(" + ");
    let logs = (1..30).map(|k| format!("x^{k}*ln(x)^{k}")).collect::<Vec<_>>().join(" + ");
    let deep = format!("{}x{}", "sqrt(1 + ".repeat(30), ")".repeat(30));
    let big = "123456789012345678901234567890";
    for text in [
        "sin(x^2) = 0, x, -1000000, 1000000".to_string(),
        "sin(1/x) = 0, x, -1, 1".to_string(),
        "sin(e^(e^x)) = 0, x, 0, 100".to_string(),
        "sin(ln(ln(ln(x)))) = 0, x, 1, 1000000".to_string(),
        "sin(x^64) = 0, x, 0, 100".to_string(),
        format!("sin({deep}) = 0, x, 0, 100"),
        format!("x^8 = {big} + {big}*i, x"),
        "x^7 = pi^100 + e^100*i, x".to_string(),
        "((((x^3)^3)^3)^3)^3 = i, x".to_string(),
        format!("{edges} = 1, x, -100, 100"),
        format!("{logs} = 1/2, x, -5, 5"),
        format!("sqrt({deep} - 1) = x, x, -5, 5"),
        "x*ln(x)^4 = -1/1000000, x, -5, 5".to_string(),
    ] {
        on_small_stack(60, move || {
            let answer = mathcore::solve_with(&format!("solve({text})"), &mathcore::Definitions::default());
            assert!(answer.map_or(true, |v| !v.to_string().is_empty()));
        });
    }
}

/// A search whose every candidate costs a full integral to look at again, and a formula
/// over more constants than are moved one by one: both end.
#[test]
fn searches_on_values_with_errors_end() {
    on_small_stack(120, || {
        let text = "solve(integrate(sin(t^2), t, 0, x) = 1/2, x, -1000, 1000)";
        let answer = mathcore::solve_with(text, &mathcore::Definitions::default());
        assert!(answer.map_or(true, |v| !v.to_string().is_empty()));
    });
    on_small_stack(120, || {
        let names = ["a", "b", "c", "d", "f", "g", "h", "j", "k", "l"];
        let defined: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(k, n)| {
                let text = format!("{n} = integrate(e^(-t^2), t, 0, {})", k + 1);
                mathcore::parse_definition(&text).unwrap()
            })
            .collect();
        let defs = mathcore::Definitions::new(&defined).unwrap();
        let held = defs.holding().unwrap();
        let formula = names.iter().map(|n| format!("{n}*x^{n}")).collect::<Vec<_>>().join(" + ");
        let expr = mathcore::parse_with(&formula, held).unwrap();
        assert!(defs.rounded_formula(&expr, false, 10).unwrap().is_some());
    });
}

/// Roots of positive powers and inverse trig at textbook values (round 34): nests of each,
/// and numbers that are high powers, too long to look at or just short enough.
#[test]
fn roots_of_positive_powers_and_textbook_inverses_are_bounded() {
    let nest = |open: &str, inside: &str, close: &str, n: usize| {
        format!("{}{inside}{}", open.repeat(n), close.repeat(n))
    };
    let cases = [
        nest("sqrt(e^", "x", ")", 40),
        nest("sqrt(", "e^2", ")", 90),
        nest("(", "e^x", ")^x", 45),
        nest("(", "pi^2", ")^(1/3)", 45),
        nest("cbrt(pi^2*", "e", ")", 30),
        nest("asin(sin(pi/6)*", "1", ")", 25),
        nest("atan(sqrt(3)*", "1", ")", 25),
        format!("{}^(1/6)", "1024*1024*1024*1024*1024*1024*1024*1024*1024*1024*1024*1024"),
        "(2^127)^(1/254)".to_string(),
        format!("(3^{})^(x + 1/3)", 80),
        "(2^100000)^(1/3)".to_string(),
        // a number too big to work out, beside a letter in a perfect power's exponent
        "9^((sqrt(x) - 3)/((1/4)^9)^4)".to_string(),
        "4^(x + 2^100)*4^(1/3 - 2^100)".to_string(),
    ];
    for text in cases {
        on_small_stack(20, move || {
            let e = parse(&text).unwrap_or_else(|err| panic!("{text}: {err}"));
            let s = simplify(&e);
            let _ = simplify(&s.to_expr());
        });
    }
}

/// What round 34's rules are given at their largest: constant parts read for a value,
/// the textbook values to inf, two swings far out and periodic families in a split.
#[test]
fn integrals_of_round_34_stay_bounded() {
    let deep = format!("{}2{}", "ln(1 + ".repeat(16), ")".repeat(16));
    let constants = (2..60).map(|k| format!("ln(sin({k}))^2")).collect::<Vec<_>>().join(" + ");
    let waves = (1..9).map(|k| format!("sin({k}t)^2/t^2")).collect::<Vec<_>>().join(" + ");
    let swings = (1..30).map(|k| format!("t^{k}*sin(t)")).collect::<Vec<_>>().join(" + ");
    let atans = (1..12).map(|k| format!("abs(cos(atan(t - {k})))")).collect::<Vec<_>>().join(" + ");
    let cases = [
        format!("integrate(t + {deep}, t, 1, 3)"),
        format!("integrate(t + {constants}, t)"),
        format!("integrate({waves}, t, -inf, inf)"),
        format!("integrate(e^t*({swings}), t, 0, inf)"),
        format!("integrate({atans}, t, -inf, inf)"),
        "integrate(t^1000000*e^(-t), t, 0, inf)".to_string(),
        "integrate(t^(1/1000000)*e^(-t), t, 0, inf)".to_string(),
        "integrate(cos(10^400*t)/(t^2 + 10^400), t, 0, inf)".to_string(),
        "integrate(sin(10^400*t^2 + t), t, -inf, inf)".to_string(),
        "integrate(abs(x - (tan(atan(5)) - 5))^(1/2)*ln(x^3 - (tan(atan(7)) - 7)), x, -1, 1)".to_string(),
    ];
    for text in cases {
        on_small_stack(120, move || {
            let _ = parse(&text);
        });
    }
}

/// Corners everywhere, edges no halving ends at, and negative bases under deep or huge
/// steps: all bounded.
#[test]
fn solve_stops_at_corners_and_edges_decided_early() {
    let corners = (0..30).map(|k| format!("cbrt(x - {k}/7)")).collect::<Vec<_>>().join(" + ");
    let absolute = (0..30).map(|k| format!("abs((x - {k}/7)^60)")).collect::<Vec<_>>().join(" + ");
    let edges = (0..8).map(|k| format!("(x - {k})^(3/2)")).collect::<Vec<_>>().join(" + ");
    let huge = "1".to_string() + &"0".repeat(200);
    for text in [
        format!("{corners} = x^2, x, -5, 5"),
        format!("{absolute} = 1, x, -5, 5"),
        "x*ln(x) = cbrt((x - 1)^60), x, -5, 5".to_string(),
        "abs(abs(abs(abs(x) - 1) - 1) - 1) = x/3, x, -5, 5".to_string(),
        format!("{edges} = x*sin(x), x, -10, 10"),
        format!("(-2)^x = {huge}, x"),
        "(-1)^x = 1, x".to_string(),
        "(-2)^((-2)^((-2)^((-2)^x))) = 4, x".to_string(),
    ] {
        on_small_stack(60, move || {
            let answer = mathcore::solve_with(&format!("solve({text})"), &mathcore::Definitions::default());
            assert!(answer.map_or(true, |v| !v.to_string().is_empty()));
        });
    }
}

/// sin(atan(…)) writes its argument twice: only up to 40 nodes, so a nest doesn't double at
/// every level (round 35, C1). The answer reads back as itself; its conditions are checked
/// to as well at 8 deep (in the deepest nests `simplify` reduces a condition's roots further
/// each time it's read: c1-canon.md, "Trig of inverse trig").
#[test]
fn trig_of_inverse_trig_nests_are_bounded() {
    for (outer, inner) in
        [("sin", "atan"), ("cos", "atan"), ("tan", "asin"), ("tan", "acos"), ("sin", "acos")]
    {
        for deep in [8, 40] {
            let text = (0..deep).fold("x".to_string(), |u, _| format!("{outer}({inner}({u}))"));
            on_small_stack(60, move || {
                if let Ok(e) = parse(&text) {
                    let once = simplify(&e);
                    assert!(size(&once.expr) < 1_000, "{}", size(&once.expr));
                    let twice = simplify(&once.to_expr());
                    assert_eq!(twice.expr, once.expr);
                    assert!(deep > 8 || twice == once, "{once} / {twice}");
                }
            });
        }
    }
}

/// One root per index factors every base of a product (round 35, C3): large bases, many
/// roots, and powers of a sum of them multiplied out.
#[test]
fn grouping_numeric_roots_is_bounded() {
    let primes = ["1000000000039", "1000000000061", "1000000000063", "1000000000091"];
    let big = "1".to_string() + &"0".repeat(60) + "7";
    for text in [
        (2..60).map(|k| format!("{k}^(1/{})", 2 + k % 5)).collect::<Vec<_>>().join("*"),
        primes.map(|p| format!("sqrt({p})")).join("*"),
        format!("{big}^(1/3)*{big}^(1/4)*sqrt({big})"),
        "expand((2^(1/3) + 3^(1/4) + sqrt(5))^12)".to_string(),
        format!("expand((sqrt({}) + sqrt({}))^10)", primes[0], primes[1]),
    ] {
        on_small_stack(60, move || {
            if let Ok(e) = parse(&text) {
                let once = simplify(&e);
                assert_eq!(simplify(&once.to_expr()), once, "{text}");
            }
        });
    }
}

/// The closed forms of round 35 (C5): high degrees, many parameters, denominators of the
/// highest degree and roots far apart.
#[test]
fn closed_forms_of_weighted_and_rational_sums_are_bounded() {
    let chain = (0..30).map(|j| format!("(k + {j})")).collect::<Vec<_>>().join("*");
    let apart =
        (0..15).map(|j| format!("1/((k + {j}/17)*(k + {j}/17 + 32))")).collect::<Vec<_>>().join(" + ");
    for text in [
        format!("sum(1/({chain}), k, 1, n)"),
        format!("sum({apart}, k, 1, n)"),
        "sum(k^10*2^k, k, 1, n)".to_string(),
        "sum((a*k + b)^10*r^k, k, 1, n)".to_string(),
        "sum((k + a + b + c + d + f)^10*r^k, k, 1, n)".to_string(),
        "sum(((k + 1)^10)^10*2^k, k, 1, n)".to_string(),
        "sum(k*2^(10^30*k), k, 1, n)".to_string(),
        "sum(1/(k*(k + 1)), k, 10^400, n)".to_string(),
        "sum(1/(k + 1)^1000, k, 1, n)".to_string(),
    ] {
        on_small_stack(60, move || {
            if let Ok(e) = parse(&text) {
                let _ = simplify(&e);
            }
        });
    }
}

/// Known signs clip: a domain with many conditions, and one with many operations to cut,
/// stay within the proof's caps.
#[test]
fn proving_the_zeros_of_a_plane_with_many_known_signs_is_bounded() {
    let many = (0..60).map(|k| format!("ln(x + {k}/61)")).collect::<Vec<_>>().join(" + ");
    let roots = (0..40).map(|k| format!("sqrt(x*y - {k})")).collect::<Vec<_>>().join(" + ");
    let nested = (0..12).fold("x".to_string(), |u, _| format!("sqrt({u} + y)"));
    for text in [many, roots, nested] {
        let z = parse(&format!("{text} - x + y^2")).unwrap();
        let (fx, fy) = (mathcore::diff(&z, "x"), mathcore::diff(&z, "y"));
        let (Ok(fx), Ok(fy)) = (fx, fy) else { continue };
        let side = Interval::new(Rational::integer(-10), Rational::integer(10)).unwrap();
        let range = [side.clone(), side];
        on_stack(1 << 19, 120, move || {
            zeros_in([&fx, &fy], ["x", "y"], Some(&z), &range, &range, &[]).is_ok()
        });
    }
}

/// Spans beside many roots and huge ends, and base -1 under deep steps: all bounded.
#[test]
fn solve_stops_at_spans_beside_many_roots_and_base_minus_one() {
    let span = "(abs(x) + abs(x - 1) - 1)";
    let roots = (2..16).map(|k| format!("(x - {k})")).collect::<Vec<_>>().join("*");
    let surds = (2..15).map(|k| format!("(x^2 - {k})")).collect::<Vec<_>>().join("*");
    let huge = "1".to_string() + &"0".repeat(200);
    let deep = |n: usize| format!("{}x{}", "(-1)^(".repeat(n), ")".repeat(n));
    for text in [
        format!("{span}*{roots} = 0, x"),
        format!("{span}*{surds} = 0, x"),
        format!("{span}*{roots} = 0, x, -{huge}, {huge}"),
        format!("abs(x - {huge}) + abs(x + {huge}) = 2*{huge}, x"),
        "abs(100000*x) + abs(100000*x - 1) + abs(100000*x - 2) = x^1000, x".to_string(),
        format!("{} = 1, x", deep(30)),
        format!("(-1)^(x^60000) = 1, x, -{huge}, {huge}"),
        format!("(-1)^x = 1, x, -{huge}, {huge}"),
    ] {
        on_small_stack(60, move || {
            let answer = mathcore::solve_with(&format!("solve({text})"), &mathcore::Definitions::default());
            assert!(answer.map_or(true, |v| !v.to_string().is_empty()));
        });
    }
}

// M1 (round 35): matrices of exact fractions eliminate over the fractions, and `inverse`
// takes 7×7 and 8×8 ones.

/// 8×8, every entry a fraction of numbers of about `digits` digits, no two denominators alike.
fn big_fractions(digits: u32) -> String {
    let row = |i: u32| {
        let entry =
            |j: u32| format!("(10^{digits} + {})/(10^{digits} + {})", i * 8 + j * j, 3 + i * 97 + j * 13);
        format!("[{}]", (0..8).map(entry).collect::<Vec<_>>().join(", "))
    };
    format!("[{}]", (0..8).map(row).collect::<Vec<_>>().join(", "))
}

#[test]
fn eight_by_eight_matrices_of_big_fractions() {
    // past `MAX_BITS` (the last) the answer is an error, never a hang
    for digits in [30, 300, 3000] {
        for word in ["inverse", "det", "rank", "rref"] {
            let text = format!("{word}({})", big_fractions(digits));
            on_small_stack(60, move || {
                let defs = mathcore::Definitions::default();
                if word == "det" || word == "rank" {
                    let _ = mathcore::parse_with(&text, &defs);
                } else {
                    let _ = mathcore::parse_matrix(&text, &defs);
                }
            });
        }
    }
}

#[test]
fn the_proof_of_a_slow_tail_stops_at_its_limits() {
    // long sums of waves, deep factors and quotients, and two tails to prove at once
    let terms: Vec<String> = (1..=40).map(|k| format!("sin({k}*t)/(t + {k})")).collect();
    let waves = "sin(t)*".repeat(60);
    let factors = "(t + 1)/(t + 2)*".repeat(12);
    let roots = format!("{}t{}", "sqrt(1 + ".repeat(30), ")".repeat(30));
    for f in [
        terms[..30].join(" + "),
        terms.join(" + "),
        format!("{waves}1/t"),
        format!("{factors}sin(t)/t"),
        format!("sin(t)/({roots})"),
        format!("sin({roots})/(t + 1)"),
        "sin(e^(e^t))/(t + 1)".to_string(),
        "sin(t)*erf(erf(erf(erf(t))))/(t + 1)^(1/1000000)".to_string(),
    ] {
        for bounds in ["1, inf", "-inf, inf"] {
            let text = format!("integrate({f}, t, {bounds})");
            let shown = text.clone();
            let said = on_small_stack(120, move || estimated(&text));
            assert!(!said.is_empty(), "{shown}");
        }
    }
}

/// Round 35, I1: integrals by cases stop at their limits, nested, many and unanswerable.
#[test]
fn integrals_by_cases_stop_at_their_limits() {
    let nested = |f: &dyn Fn(String) -> String, levels: usize| (0..levels).fold("x".to_string(), |u, _| f(u));
    let texts = [
        nested(&|u| format!("abs({u} - 1)"), 90),
        nested(&|u| format!("max({u}, -x)"), 60),
        nested(&|u| format!("{{x < 1: {u}, x}}"), 40),
        (0..30).map(|k| format!("abs(x - {k})")).collect::<Vec<_>>().join(" + "),
        (0..7).map(|k| format!("abs(x^2 - {k})")).collect::<Vec<_>>().join("*"),
        "abs(sin(x))*sign(tan(x))*min(x, cos(x))".to_string(),
        "abs(x - 1)*sin(sin(sin(sin(x))))".to_string(),
        "abs(x^31 - x - 1) + abs(e^x - 2) + abs(ln(x))".to_string(),
    ];
    for text in texts {
        for bounds in ["x", "x, -5, 5", "x, 0, a"] {
            let line = format!("integrate({text}, {bounds})");
            // an answer or a reason, in time
            on_small_stack(60, move || drop(parse(&line)));
        }
    }
}
