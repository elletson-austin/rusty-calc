//! A `solve(…)` row's answer as math (pure; docs/design/display.md, "solve rows"): the roots
//! as `x = …` joined by "or", a family's whole number after it (`n ∈ ℤ`), the words around
//! them upright. The values stay `Expr`s until here, so the fractions and roots are set as
//! math, not printed as text.
//!
//! ```text
//! solve(sin(x) = 1/2, x)       x = π/6 + 2πn  or  x = 5π/6 + 2πn,  n ∈ ℤ
//! solve(x + y = 3, x - y = 1, x, y)   x = 2,  y = 1
//! ```

use std::collections::BTreeSet;

use mathcore::{Condition, Expr, Solutions, Solved, SystemSolutions, Verdict};
use typeset::{AtomKind, Math, from_expr};

/// The answer, as one row of math: what was found, "none" in the proof's words, or why it
/// can't tell. Only a numeric search's "no roots found in …" reaches here as can't tell: the
/// exact methods' is an error before (mathcore's `solve_in`).
pub fn solved_math(answer: &Verdict<Solved>, vectors: &BTreeSet<String>) -> Math {
    match answer {
        Verdict::Found(found) => match &found.value {
            Solved::Equation(solutions) => equation(solutions, vectors),
            Solved::System(solutions) => system(solutions, vectors),
            // the numbers are approximate and few: the answer's own words, with the range it searched
            Solved::Numeric(roots) => words(&roots.to_string()),
        },
        Verdict::None(proof) => words(&proof.to_string()),
        Verdict::CantTell(why) => words(&why.detail),
    }
}

fn words(text: &str) -> Math {
    Math::atom(AtomKind::Upright, text)
}

fn comma() -> Math {
    Math::atom(AtomKind::Punct, ",")
}

/// `name = value`.
fn equals(name: &str, value: &Expr, vectors: &BTreeSet<String>) -> Math {
    Math::row(vec![
        from_expr(&Expr::var(name), vectors),
        Math::atom(AtomKind::Relation, "="),
        from_expr(value, vectors),
    ])
}

/// The `name = value` of each, with the word `or` between.
fn alternatives(name: &str, values: &[Expr], vectors: &BTreeSet<String>) -> Vec<Math> {
    let mut parts = Vec::new();
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            parts.extend([Math::Space, words("or"), Math::Space]);
        }
        parts.push(equals(name, value, vectors));
    }
    parts
}

/// `n ∈ ℤ`.
fn whole(n: &Expr, vectors: &BTreeSet<String>) -> Math {
    Math::row(vec![from_expr(n, vectors), Math::atom(AtomKind::Relation, "∈"), words("ℤ")])
}

fn equation_parts(solutions: &Solutions, vectors: &BTreeSet<String>) -> Vec<Math> {
    let x = &solutions.unknown;
    if let Some(conditions) = &solutions.everything {
        let all = Expr::guarded(Expr::var(x), conditions.clone());
        return vec![words("every "), from_expr(&all, vectors)];
    }
    // the real solutions: the roots, then the families, which share their whole number
    let mut real = alternatives(x, &solutions.roots, vectors);
    if let Some(Expr::Guarded(_, own)) = solutions.families.first()
        && let Some(Condition::Integer(n)) = own.last()
    {
        let without = |family: &Expr| match family {
            Expr::Guarded(value, own) => {
                let rest: Vec<Condition> =
                    own.iter().filter(|c| !matches!(c, Condition::Integer(m) if m == n)).cloned().collect();
                Expr::guarded((**value).clone(), rest)
            }
            other => other.clone(),
        };
        let families: Vec<Expr> = solutions.families.iter().map(without).collect();
        if !real.is_empty() {
            real.extend([Math::Space, words("or"), Math::Space]);
        }
        real.extend(alternatives(x, &families, vectors));
        real.extend([comma(), whole(n, vectors)]);
    } else {
        // a family always ends in its whole number; one that doesn't is set as it stands
        let others = alternatives(x, &solutions.families, vectors);
        if !real.is_empty() && !others.is_empty() {
            real.extend([Math::Space, words("or"), Math::Space]);
        }
        real.extend(others);
    }
    let mut parts: Vec<Math> = Vec::new();
    if !solutions.non_real.is_empty() {
        let non_real = alternatives(x, &solutions.non_real, vectors);
        let lead = match (real.is_empty(), solutions.unsolved.is_empty()) {
            (true, true) => "no real solutions; in ℂ: ",
            (true, false) => "in ℂ: ",
            (false, _) => "; in ℂ also: ",
        };
        parts.append(&mut real);
        parts.push(words(lead));
        parts.extend(non_real);
    } else if real.is_empty() && solutions.unsolved.is_empty() {
        parts.push(words(if solutions.not_real { "no real solutions" } else { "no solutions" }));
    } else {
        parts.append(&mut real);
    }
    if solutions.unlisted_non_real && !(solutions.roots.is_empty() && solutions.families.is_empty()) {
        parts.push(words(&format!("; {}", mathcore::UNLISTED_NON_REAL)));
    }
    if !solutions.unsolved.is_empty() {
        if !parts.is_empty() {
            parts.push(words("; "));
        }
        parts.push(words("not solved exactly: "));
        for (i, factor) in solutions.unsolved.iter().enumerate() {
            if i > 0 {
                parts.push(comma());
            }
            parts.extend([
                from_expr(factor, vectors),
                Math::atom(AtomKind::Relation, "="),
                Math::atom(AtomKind::Number, "0"),
            ]);
        }
        if solutions.unsolved.iter().any(|u| mathcore::free_vars(u).iter().any(|v| v != x)) {
            parts.push(words(" (numeric roots need values for the parameters)"));
        }
    }
    parts
}

/// The generic answer, then each special case of its parameters (C4i), `; for a = 0: …`.
fn equation(solutions: &Solutions, vectors: &BTreeSet<String>) -> Math {
    Math::row(with_cases(solutions, vectors)).capped()
}

/// An answer and its cases; a case with cases of its own is set in parentheses, as
/// `Case`'s `Display` prints it (C4j: `for a = 0: (no solutions; for b = 0: every x)`).
/// Bounded: mathcore nests cases at most `MAX_LEVELS` deep.
fn with_cases(solutions: &Solutions, vectors: &BTreeSet<String>) -> Vec<Math> {
    let mut parts = equation_parts(solutions, vectors);
    for case in &solutions.cases {
        parts.extend(case_lead(&case.parameter, &case.value, vectors));
        match &case.answer {
            Verdict::Found(found) if found.value.cases.is_empty() => {
                parts.extend(equation_parts(&found.value, vectors))
            }
            Verdict::Found(found) => {
                parts.push(words("("));
                parts.extend(with_cases(&found.value, vectors));
                parts.push(words(")"));
            }
            Verdict::None(proof) => parts.push(words(&proof.to_string())),
            Verdict::CantTell(why) => parts.push(words(&why.detail)),
        }
    }
    parts
}

fn system(solutions: &SystemSolutions, vectors: &BTreeSet<String>) -> Math {
    Math::row(system_with_cases(&Verdict::exact(solutions.clone()), vectors)).capped()
}

/// A system's answer and its cases; a case with cases of its own is set in parentheses, as
/// for one equation (`with_cases`; C4k). Bounded: mathcore nests cases at most
/// `MAX_LEVELS` deep.
fn system_with_cases(solutions: &Verdict<SystemSolutions>, vectors: &BTreeSet<String>) -> Vec<Math> {
    let mut parts = system_parts(solutions.main(), vectors);
    for case in solutions.cases() {
        parts.extend(case_lead(&case.parameter, &case.value, vectors));
        if case.answer.cases().is_empty() {
            parts.extend(system_parts(&case.answer, vectors));
        } else {
            parts.push(words("("));
            parts.extend(system_with_cases(&case.answer, vectors));
            parts.push(words(")"));
        }
    }
    parts
}

/// `; for a = 0: ` before a case's answer.
fn case_lead(parameter: &str, value: &Expr, vectors: &BTreeSet<String>) -> Vec<Math> {
    vec![words("; for "), equals(parameter, value, vectors), words(": ")]
}

fn system_parts(solutions: &Verdict<SystemSolutions>, vectors: &BTreeSet<String>) -> Vec<Math> {
    let found = match solutions {
        Verdict::Found(found) => &found.value,
        Verdict::None(proof) => return vec![words(&proof.to_string())],
        Verdict::CantTell(why) => return vec![words(&why.detail)],
    };
    let SystemSolutions::Solved { values, free, conditions } = found else {
        // a `Cases` is split by `system` into its main answer and its cases
        return Vec::new();
    };
    let mut parts: Vec<Math> = Vec::new();
    for (i, (name, value)) in values.iter().enumerate() {
        if i > 0 {
            parts.push(comma());
        }
        parts.push(equals(name, value, vectors));
    }
    if !free.is_empty() {
        if !parts.is_empty() {
            parts.push(words("; "));
        }
        parts.push(words(&format!("{} free", free.join(", "))));
    }
    if !conditions.is_empty() {
        let braces: String = conditions.iter().map(Condition::to_string).collect();
        parts.extend([Math::Space, words(&braces)]);
    }
    parts
}
