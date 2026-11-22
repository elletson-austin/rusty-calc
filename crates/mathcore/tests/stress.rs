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
    MAX_DEPTH, MAX_LEVELS, compile, contour_levels, depth, diff, free_vars, parse, parse_equation, simplify,
    size, substitute,
};

/// Run `work` on a 1 MB stack; fail if it takes more than `seconds`.
fn on_small_stack<T: Send + 'static>(seconds: u64, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .stack_size(1 << 20)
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
    let _ = substitute(&e, "x", &mathcore::Expr::Num(2.0));
    let f = compile(&e, &names).map_err(|e| e.to_string())?;
    let _ = f.eval(&vec![0.7; names.len()]);
    let d = diff(&e, "x").map_err(|e| e.to_string())?;
    let _ = (d.to_string(), simplify(&d));
    compile(&d, &names).map_err(|e| e.to_string())?.eval(&vec![0.7; names.len()]);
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
    ]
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
            compile(&d, &["x", "y"]).map_err(|e| e.message)?.eval(&[0.7, 0.3]);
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
            let result = on_small_stack(30, move || parse(&text).map(|_| ()).map_err(|e| e.message));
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
        on_small_stack(30, move || {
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
        let result = on_small_stack(30, move || everything(&text));
        if let Err(message) = result {
            assert!(message.contains("too big") || message.contains("too deeply"), "{k} diffs: {message}");
        }
    }
}

#[test]
fn nested_integrals_have_a_cost_limit() {
    let nest = |levels: usize| {
        let mut text = "x".to_string();
        for v in ["a", "b", "c", "d", "f"].iter().take(levels) {
            text = format!("integrate({text} + {v}, {v}, 0, 1)");
        }
        text
    };
    // three deep: fine (262 144 evaluations per point)
    let value = on_small_stack(60, move || compile(&parse(&nest(3)).unwrap(), &["x"]).unwrap().eval(&[1.0]));
    assert!((value - 2.5).abs() < 1e-9, "{value}");
    // four and five deep: refused, quickly
    for levels in [4, 5] {
        let message =
            on_small_stack(10, move || compile(&parse(&nest(levels)).unwrap(), &["x"]).unwrap_err().message);
        assert!(message.contains("evaluations per point"), "{message}");
    }
}

#[test]
fn numbers_at_the_edges_of_f64() {
    assert!(parse("1e400").unwrap_err().message.contains("too large"));
    assert!(parse("x^1e309").unwrap_err().message.contains("too large"));
    assert_eq!(parse("1e-400").unwrap(), mathcore::Expr::Num(0.0));
    assert_eq!(parse("1.7e308").unwrap(), mathcore::Expr::Num(1.7e308));
    // values that overflow while evaluating are fine: they're ±inf, then not drawn
    let f = compile(&parse("1e300*x^2").unwrap(), &["x"]).unwrap();
    assert_eq!(f.eval(&[1e10]), f64::INFINITY);
}

#[test]
fn contour_levels_are_bounded_for_any_values_and_interval() {
    let spans = [(0.0, 1e300), (-1e308, 1e308), (1e18, 1e18 + 1e6), (0.0, 1e-300), (-1e-9, 1e-9), (0.0, 1.0)];
    let intervals = [None, Some(1e-300), Some(1e-6), Some(1.0), Some(1e300), Some(f64::MIN_POSITIVE)];
    for (lo, hi) in spans {
        for interval in intervals {
            let levels = on_small_stack(5, move || contour_levels(&[lo, hi], interval, MAX_LEVELS));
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
        on_small_stack(5, move || {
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
    let defs = on_small_stack(10, move || resolve(constants)).expect("a chain resolves");
    assert_eq!(defs.value(&name(count - 1)), Some(count as f64));
    // and the same chain as one cycle is refused, naming it
    let cycle: Vec<String> =
        (0..count).map(|i| format!("{} = {} + 1", name(i), name((i + 1) % count))).collect();
    let message = on_small_stack(10, move || resolve(cycle)).expect_err("a cycle");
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
    let problems = on_small_stack(10, move || mathcore::Definitions::resolve_each(&defs).1);
    assert!(problems.iter().all(Option::is_some));
    // one cycle through every definition: each is reported, with the whole cycle
    let cycle: Vec<String> =
        (0..count).map(|i| format!("{} = {} + 1", name(i), name((i + 1) % count))).collect();
    let defs = parse(cycle);
    let problems = on_small_stack(10, move || mathcore::Definitions::resolve_each(&defs).1);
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
    let message = on_small_stack(10, move || resolve(texts)).expect_err("too large");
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
    let result = on_small_stack(10, move || {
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
        let _ = on_small_stack(5, move || resolve(vec![text]));
    }
}
