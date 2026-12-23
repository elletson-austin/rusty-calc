//! Syntax → Math (from_syntax.rs, calls.rs): the forms the display test leaves out.
use std::collections::BTreeSet;

use mathcore::read_syntax;
use typeset::{AccentKind, Math, from_syntax};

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
    let none = BTreeSet::new();
    let syntax = read_syntax(text, &none, &none).unwrap_or_else(|e| panic!("{text}: {}", e.message));
    flat(&from_syntax(&syntax, &none))
}

fn check(cases: &[(&str, &str)]) {
    for (text, want) in cases {
        assert_eq!(shown(text), *want, "{text}");
    }
}

#[test]
fn roots_powers_and_bars() {
    check(&[
        ("sqrt(x)", "sqrt(x)"),
        ("cbrt(x)", "root[3](x)"),
        ("abs(x)", "|x|"),
        ("|x|", "|x|"),
        ("exp(x)", "e^{x}"),
        ("n!", "n!"),
        ("a + -b", "a−b"),
    ]);
}

#[test]
fn vector_calculus_words() {
    check(&[
        ("vec(v)", "vec<v>"),
        ("vector(2, 1)", "mat[2;1]"),
        ("vector(1,2,3)", "mat[1;2;3]"),
        ("div(F)", "∇·vec<F>"),
        ("curl(F)", "∇×vec<F>"),
        ("grad(f)", "∇f"),
        ("norm(v)", "‖vec<v>‖"),
        ("dot(a, b)", "vec<a>·vec<b>"),
        ("cross(a, b)", "vec<a>×vec<b>"),
    ]);
}

#[test]
fn calculus_and_series_words() {
    check(&[
        ("taylor(sin(x), x, 0, 3)", "T_{3}[sin x](0)"),
        ("diff(f)", "f′"),
        ("diff(f, x)", "{d}/{dx}f"),
        ("integrate(f, x)", "∫[..]f dx"),
        ("integrate(f, x, 0, 1)", "∫[0..1]f dx"),
        ("sum(n, n, 1, 4)", "Σ[n=1..4]n"),
        ("product(n, n, 1, 4)", "∏[n=1..4]n"),
        ("rootsum(z^3 + z + 1, z, z)", "Σ[z^{3}+z+1(z)=0..]z"),
        ("besselJ(1, x)", "J_{1}(x)"),
        ("polygamma(1, x)", "ψ^{(1)}(x)"),
        ("foo(x, y)", "foo(x,y)"),
        ("min(a, b)", "min(a,b)"),
    ]);
}

#[test]
fn tuples_matrices_entries_guards_and_pieces() {
    check(&[
        ("(2, 1)", "(2,1)"),
        ("[[1, 2], [3, 4]]", "mat[1,2;3,4]"),
        ("A[1, 2]", "A_{1,2}"),
        ("x {x != 0}", "x,x≠0"),
        ("x {y != x}", "x,y≠x"),
        ("x {n in Z}", "x,n∈ℤ"),
        ("x {-1 <= x <= 1}", "x,−1≤x≤1"),
        ("x {x defined}", "x,x defined"),
        ("{x < 0: -x, x}", "cases{−x if x<0; x if otherwise}"),
    ]);
}

/// A negated factor after a sign takes parentheses: never two signs in a row.
#[test]
fn a_sign_before_a_negated_factor_takes_parentheses() {
    check(&[
        ("-x*y", "−xy"),
        ("1 - (-x)*y", "1−(−x)y"),
        ("1 + (-x)*y", "1+(−x)y"),
        ("1 - (-x)*y*z", "1−(−x)yz"),
        ("1 - ((-x)*y + z)", "1−(−xy+z)"),
        ("z + ((-x)*y + 1)", "z+(−x)y+1"),
        ("-((-x)*y)", "−(−x)y"),
        ("-(-x)", "−(−x)"),
        ("1 - (-x)", "1−(−x)"),
        ("1 - (-x)*sin(t)*z", "1−(−x) sin(t) z"),
    ]);
}
