//! `Expr` → `Math` (from_expr.rs): every kind of node, checked as a one-line outline.

use std::collections::BTreeSet;

use mathcore::{Definitions, Expr, Var};
use typeset::{AccentKind, Math, from_expr};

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
        Math::Cases(rows) => format!(
            "cases{{{}}}",
            rows.iter().map(|(v, c)| format!("{} if {}", flat(v), flat(c))).collect::<Vec<_>>().join("; ")
        ),
        Math::Matrix(rows) | Math::Grid(rows) => format!(
            "mat[{}]",
            rows.iter()
                .map(|r| r.iter().map(flat).collect::<Vec<_>>().join(","))
                .collect::<Vec<_>>()
                .join(";")
        ),
        Math::Accent(AccentKind::Arrow, b) => format!("vec<{}>", flat(b)),
        Math::Accent(AccentKind::Hat, b) => format!("hat<{}>", flat(b)),
        Math::Fenced(f, b) => {
            let (o, c) = f.chars();
            format!("{o}{}{c}", flat(b))
        }
        Math::TooBig => "TOOBIG".to_string(),
    }
}

fn shown(text: &str) -> String {
    let expr = mathcore::parse_with(text, &Definitions::default())
        .unwrap_or_else(|e| panic!("{text}: {}", e.message));
    flat(&from_expr(&expr, &BTreeSet::new()))
}

#[test]
fn exprs_show_every_node_kind() {
    assert_eq!(shown("pi"), "π");
    assert_eq!(shown("-x"), "−x");
    assert_eq!(shown("x - y"), "x−y");
    assert_eq!(shown("x*y"), "xy");
    assert_eq!(shown("sin(x)"), "sin x");
    assert_eq!(shown("min(a, b)"), "min(a,b)");
    assert_eq!(shown("diff(x^2, x)"), "{d}/{dx}x^{2}");
    assert_eq!(shown("product(n, n, 1, 4)"), "∏[n=1..4]n");
}

#[test]
fn exprs_show_piecewise_and_guards() {
    assert_eq!(shown("{x < 0: -x, x}"), "cases{−x if x<0; x if otherwise}");
    assert_eq!(shown("{x < 0: -x}"), "cases{−x if x<0}");
    assert_eq!(shown("x {x != 0}"), "x,x≠0");
    assert_eq!(shown("x {n in Z}"), "x,n∈ℤ");
    assert_eq!(shown("x {-1 <= x <= 1}"), "x,−1≤x≤1");
    assert_eq!(shown("tan(x) {tan(x) defined}"), "tan x,tan x defined");
}

#[test]
fn exprs_show_rootsum_integrals_and_vectors() {
    let none = BTreeSet::new();
    let name = |s: &str| Var::new(s).expect("a name");
    let poly = mathcore::parse_with("z^3 + z + 1", &Definitions::default()).expect("parses");
    let e = Expr::RootSum { poly: Box::new(poly), var: name("z"), body: Box::new(Expr::var("z")) };
    assert_eq!(flat(&from_expr(&e, &none)), "Σ[z^{3}+z+1(z)=0..]z");
    let v: BTreeSet<String> = ["v".to_string()].into();
    assert_eq!(flat(&from_expr(&Expr::var("v"), &v)), "vec<v>");
    let i = Expr::Integrate {
        f: Box::new(Expr::var("t")),
        var: name("t"),
        lo: Box::new(Expr::int(0)),
        hi: Box::new(Expr::int(1)),
    };
    let shown = flat(&from_expr(&i, &none));
    assert!(shown.contains('∫'), "{shown}");
}

#[test]
fn exprs_show_a_logs_exact_argument_as_a_fraction() {
    assert_eq!(shown("ln(1.5)"), "ln({3}/{2})");
    assert_eq!(shown("ln(x)"), "ln x");
}

/// An exact exponent is its fraction, as it prints as text: x^(1/4), not x^0.25.
#[test]
fn an_exponent_is_shown_as_its_fraction() {
    assert_eq!(shown("x^(1/4)"), "x^{{1}/{4}}");
    assert_eq!(shown("x^(-3/2)"), "x^{−{3}/{2}}");
    assert_eq!(shown("x^0.5"), "x^{{1}/{2}}");
    assert_eq!(shown("x^approx(0.5)"), "x^{0.5}");
}

/// inf, a bound of an integral, shows as its sign.
#[test]
fn an_infinite_bound_shows_as_the_sign() {
    let e = mathcore::parse("integrate(sin(t)/t, t, 1, inf)").unwrap();
    let drawn = flat(&from_expr(&e, &BTreeSet::new()));
    assert!(drawn.contains('∞') && !drawn.contains("inf"), "{drawn}");
}
