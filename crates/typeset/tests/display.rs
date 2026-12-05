//! Syntax and Expr → Math: what is shown for what was written, checked as a one-line
//! outline of the tree (`flat`): fractions as `{a}/{b}`, scripts `^`/`_`, and so on.

use std::collections::BTreeSet;

use mathcore::{Definitions, read_syntax};
use typeset::{AccentKind, Fence, Math, from_expr, from_syntax};

fn flat(m: &Math) -> String {
    match m {
        Math::Row(parts) => parts.iter().map(flat).collect(),
        Math::Atom(a) => a.text.clone(),
        Math::Space => " ".to_string(),
        Math::Frac(a, b) => format!("{{{}}}/{{{}}}", flat(a), flat(b)),
        Math::Script { base, sup, sub } => {
            let mut s = flat(base);
            if let Some(sub) = sub {
                s += &format!("_{{{}}}", flat(sub));
            }
            if let Some(sup) = sup {
                s += &format!("^{{{}}}", flat(sup));
            }
            s
        }
        Math::Root { index, radicand } => match index {
            Some(i) => format!("root[{}]({})", flat(i), flat(radicand)),
            None => format!("sqrt({})", flat(radicand)),
        },
        Math::BigOp { kind, lower, upper } => format!("{}[{}..{}]", kind.symbol(), flat(lower), flat(upper)),
        Math::Cases(rows) => {
            format!(
                "cases{{{}}}",
                rows.iter()
                    .map(|(v, c)| format!("{} if {}", flat(v), flat(c)))
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        }
        Math::Matrix(rows) | Math::Grid(rows) => {
            format!(
                "mat[{}]",
                rows.iter()
                    .map(|r| r.iter().map(flat).collect::<Vec<_>>().join(","))
                    .collect::<Vec<_>>()
                    .join(";")
            )
        }
        Math::Accent(AccentKind::Arrow, b) => format!("vec<{}>", flat(b)),
        Math::Accent(AccentKind::Hat, b) => format!("hat<{}>", flat(b)),
        Math::Fenced(f, b) => {
            let (o, c) = f.chars();
            format!("{o}{}{c}", flat(b))
        }
        Math::TooBig => "TOOBIG".to_string(),
    }
}

fn written_with(text: &str, vectors: &[&str]) -> String {
    let vectors: BTreeSet<String> = vectors.iter().map(|s| s.to_string()).collect();
    let none = BTreeSet::new();
    let syntax = read_syntax(text, &none, &none).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    flat(&from_syntax(&syntax, &vectors))
}

fn written(text: &str) -> String {
    let names: BTreeSet<String> = ["theta"].iter().map(|s| s.to_string()).collect();
    let syntax =
        read_syntax(text, &names, &BTreeSet::new()).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    flat(&from_syntax(&syntax, &BTreeSet::new()))
}

#[test]
fn fractions_stack_and_powers_rise() {
    assert_eq!(written("a/b"), "{a}/{b}");
    assert_eq!(written("x^2"), "x^{2}");
    assert_eq!(written("(a+b)^2"), "(a+b)^{2}");
    assert_eq!(written("1/(1+x^2)"), "{1}/{1+x^{2}}");
}

#[test]
fn sums_with_limits_and_roots() {
    assert_eq!(written("sum(1/n^2, n, 1, x)"), "Σ[n=1..x]{1}/{n^{2}}");
    assert_eq!(written("product(n, n, 1, 5)"), "∏[n=1..5]n");
    assert_eq!(written("sqrt(x)"), "sqrt(x)");
    assert_eq!(written("cbrt(x)"), "root[3](x)");
    assert_eq!(written("integrate(x^2, x, 0, 1)"), "∫[0..1]x^{2} dx");
    assert_eq!(written("exp(x)"), "e^{x}");
}

#[test]
fn greek_names_and_functions() {
    assert_eq!(written("theta"), "θ");
    assert_eq!(written("sin(theta)"), "sin θ");
    assert_eq!(written("sin(x)"), "sin x");
    assert_eq!(written("sin(x+1)"), "sin(x+1)");
    assert_eq!(written("asin(x)"), "arcsin x");
    assert_eq!(written("pi"), "π");
    assert_eq!(written("2*pi"), "2π");
    assert_eq!(written("2x"), "2x");
}

#[test]
fn a_function_without_parentheses_never_runs_into_what_follows() {
    // `sin(t)*t` was shown `sin tt`, which reads as sin(t·t)
    assert_eq!(written("sin(t)*t"), "sin(t) t");
    assert_eq!(written("sin(x)*cos(x)"), "sin(x) cos x");
    assert_eq!(written("2*sin(x)*x"), "2 sin(x) x");
    assert_eq!(written("sin(x)^2"), "sin(x)^{2}");
    assert_eq!(written("-sin(x)*x"), "−sin(x) x");
    assert_eq!(written("diff(sin(t)*t, t)"), "{d}/{dt}sin(t) t");
    // last, or alone, it keeps the textbook form
    assert_eq!(written("t*sin(t)"), "t sin t");
    assert_eq!(written("x + sin(x)"), "x+sin x");
    assert_eq!(written("sin(x)/x"), "{sin x}/{x}");
    // the worked-out side too
    let e = mathcore::parse("sin(t)*t + cos(t)*t").expect("parses");
    assert_eq!(flat(&from_expr(&e, &BTreeSet::new())), "sin(t) t+cos(t) t");
}

#[test]
fn field_operations_show_their_notation() {
    assert_eq!(written("div(F)"), "∇·vec<F>");
    assert_eq!(written("curl(F)"), "∇×vec<F>");
    assert_eq!(written("grad(f)"), "∇f");
    assert_eq!(written("dot(F, G)"), "vec<F>·vec<G>");
    assert_eq!(written("cross(F, G)"), "vec<F>×vec<G>");
    assert_eq!(written("norm(F)"), "‖vec<F>‖");
    assert_eq!(written("taylor(e^x, x, 0, 3)"), "T_{3}[e^{x}](0)");
}

#[test]
fn vector_names_get_arrows_from_the_argument() {
    assert_eq!(written_with("F + G", &["F"]), "vec<F>+G");
    let (names, funcs): (BTreeSet<String>, BTreeSet<String>) = (BTreeSet::new(), ["f".to_string()].into());
    let syntax = read_syntax("f(x)", &names, &funcs).expect("reads");
    assert_eq!(flat(&from_syntax(&syntax, &BTreeSet::new())), "f(x)");
    let vectors: BTreeSet<String> = ["f".to_string()].into();
    assert_eq!(flat(&from_syntax(&syntax, &vectors)), "vec<f>(x)");
    assert_eq!(written_with("a + b", &["b"]), "a+vec<b>");
}

#[test]
fn the_marks_nobody_has_to_type_for() {
    assert_eq!(written("vec(p)"), "vec<p>");
    assert_eq!(written("ihat"), "hat<i>");
    assert_eq!(written("2 khat + jhat"), "2hat<k>+hat<j>");
    assert_eq!(written("i"), "i"); // plain i is still the square root of minus one
}

#[test]
fn piecewise_and_conditions() {
    assert_eq!(written("{x < 0: -x, x}"), "cases{−x if x<0; x if otherwise}");
    assert_eq!(written("1/x {x ≠ 0}"), "{1}/{x},x≠0");
    assert_eq!(written("x^n {n in Z}"), "x^{n},n∈ℤ");
}

#[test]
fn signs_and_numbers() {
    assert_eq!(written("a - b"), "a−b");
    assert_eq!(written("a - (b + c)"), "a−(b+c)");
    assert_eq!(written("-x^2"), "−x^{2}");
    assert_eq!(written("1e20"), "1×10^{20}");
    assert_eq!(written("0.5"), "0.5");
    assert_eq!(written("x!"), "x!");
    assert_eq!(written("|x|"), "|x|");
}

#[test]
fn vectors_as_columns_and_points_as_tuples() {
    let three =
        || vec![Math::atom(typeset::AtomKind::Number, "1"), Math::atom(typeset::AtomKind::Number, "2")];
    assert_eq!(flat(&Math::column(three())), "mat[1;2]");
    assert_eq!(flat(&Math::tuple(three())), "(1,2)");
    assert!(matches!(Math::tuple(three()), Math::Fenced(Fence::Paren, _)));
}

#[test]
fn results_from_exprs() {
    let defs = Definitions::default();
    let expr = mathcore::parse_with("1/3 + x^2/2", &defs).expect("parses");
    let shown = flat(&from_expr(&expr, &BTreeSet::new()));
    assert!(shown.contains("{1}/{3}") && shown.contains("^{2}"), "{shown}");
    let expr = mathcore::parse_with("sum(1/n^2, n, 1, 10)", &defs).expect("parses");
    assert!(flat(&from_expr(&expr, &BTreeSet::new())).starts_with("Σ[n=1..10]"));
}

/// An undefined Greek name is its letter alone, not a product of its letters (lang/greek.rs).
#[test]
fn undefined_greek_names_are_their_letter() {
    assert_eq!(written_with("theta", &[]), "θ");
    assert_eq!(written_with("sin(theta)", &[]), "sin θ");
    assert_eq!(written_with("r*cos(phi)", &[]), "r cos φ");
    assert_eq!(written_with("alpha + beta", &[]), "α+β");
    assert_eq!(written_with("Omega", &[]), "Ω");
    assert_eq!(written_with("gamma(5)", &[]), "Γ 5");
}
