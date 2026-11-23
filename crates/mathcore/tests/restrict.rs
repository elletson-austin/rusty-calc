//! M6d-1: Desmos-style restrictions, `{0 <= x <= 1}{x^2 <= y <= x}`: each `{…}` a chain of
//! comparisons, several meaning "and". The region is m ≤ 0, m the largest of the
//! comparisons written as g ≤ 0.

use mathcore::{Definitions, parse_definition, parse_restrictions, split_restrictions};
use proptest::prelude::*;

fn defs(texts: &[&str]) -> Definitions {
    let list: Vec<_> = texts.iter().map(|t| parse_definition(t).unwrap()).collect();
    Definitions::new(&list).unwrap()
}

fn none() -> Definitions {
    Definitions::default()
}

/// m at `point`, for a restriction over `vars`.
fn m(text: &str, vars: &[&str], point: &[f64]) -> f64 {
    parse_restrictions(text, &none()).unwrap().compile(vars).unwrap().m(point)
}

#[test]
fn braces_are_split_off_the_end_of_a_line() {
    assert_eq!(split_restrictions("every 5 {y >= 0}"), ("every 5", Some("{y >= 0}")));
    assert_eq!(split_restrictions("z = x*y {0 <= x <= 1}{y > 0}"), ("z = x*y", Some("{0 <= x <= 1}{y > 0}")));
    assert_eq!(split_restrictions("{x > 0}"), ("", Some("{x > 0}")));
    assert_eq!(split_restrictions("z = x*y"), ("z = x*y", None));
}

#[test]
fn a_type_one_region() {
    let r = "{0 <= x <= 1}{x^2 <= y <= x}";
    let restriction = parse_restrictions(r, &none()).unwrap();
    assert_eq!(restriction.conditions().len(), 4, "two chains of two");
    assert!(m(r, &["x", "y"], &[0.5, 0.3]) <= 0.0, "x² = 0.25 ≤ 0.3 ≤ 0.5");
    assert!(m(r, &["x", "y"], &[0.5, 0.6]) > 0.0, "above y = x");
    assert!(m(r, &["x", "y"], &[1.5, 1.5]) > 0.0, "past x = 1");
    // m is the largest g: at (0.5, 0.3), the nearest wall is y = x² (0.05 away) or y = x (0.2)
    assert!((m(r, &["x", "y"], &[0.5, 0.3]) - (-0.05)).abs() < 1e-12);
}

#[test]
fn every_direction_and_strictness_reads_the_same_way() {
    for r in ["{x >= 1}", "{x > 1}", "{1 <= x}", "{1 < x}"] {
        assert!(m(r, &["x"], &[2.0]) < 0.0 && m(r, &["x"], &[0.0]) > 0.0, "{r}");
    }
    assert!(m("{x^2 + y^2 <= 1}", &["x", "y"], &[0.6, 0.6]) < 0.0);
    assert!(m("{x^2 + y^2 <= 1}", &["x", "y"], &[0.8, 0.8]) > 0.0);
}

#[test]
fn constants_and_the_output_can_be_used() {
    let d = defs(&["a = 2"]);
    let r = parse_restrictions("{x <= a}", &d).unwrap().compile(&["x"]).unwrap();
    assert!(r.m(&[1.0]) < 0.0 && r.m(&[3.0]) > 0.0);
    // {z >= 0} on z = f(x, y): compiled over the inputs and the output
    let r = parse_restrictions("{z >= 0}", &none()).unwrap().compile(&["x", "y", "z"]).unwrap();
    assert!(r.m(&[5.0, 5.0, 1.0]) < 0.0 && r.m(&[5.0, 5.0, -1.0]) > 0.0);
    assert_eq!(parse_restrictions("{z >= 0}", &none()).unwrap().uses(), ["z"]);
}

#[test]
fn bad_restrictions_say_how_to_write_one() {
    let err = |text: &str| parse_restrictions(text, &none()).unwrap_err().to_string();
    assert_eq!(err("{x = 1}"), "a restriction compares with <, <=, > or >=, like {0 <= x <= 1}");
    assert_eq!(err("{x}"), "a restriction compares with <, <=, > or >=, like {0 <= x <= 1}");
    assert_eq!(err("{}"), "a restriction compares with <, <=, > or >=, like {0 <= x <= 1}");
    assert_eq!(err("{x > 0"), "a restriction is written in braces: {x > 0}");
    assert_eq!(err("{x > 0} y {y > 0}"), "a restriction is written in braces: {x > 0}");
    assert!(parse_restrictions("{x > }", &none()).is_err(), "a bad side is the parser's error");
    let nine = "{x > 0}".repeat(9);
    assert_eq!(err(&nine), "at most 8 restrictions");
    // a variable that isn't one of the plot's
    let r = parse_restrictions("{q > 0}", &none()).unwrap();
    assert_eq!(
        r.compile(&["x", "y"]).unwrap_err().to_string(),
        "the restriction uses q, which this plot doesn't have"
    );
}

/// Linear functions a·x + b·y + c, written out.
fn linear() -> impl Strategy<Value = (i32, i32, i32)> {
    (-3i32..=3, -3i32..=3, -5i32..=5)
}

proptest! {
    /// A point is inside exactly when every comparison holds.
    #[test]
    fn inside_iff_every_comparison_holds(
        parts in prop::collection::vec((linear(), prop::bool::ANY), 1..5),
        x in -4.0f64..4.0,
        y in -4.0f64..4.0,
    ) {
        let text: String = parts
            .iter()
            .map(|((a, b, c), less)| format!("{{{a}*x + {b}*y + {c} {} 0}}", if *less { "<=" } else { ">=" }))
            .collect();
        let holds = parts.iter().all(|((a, b, c), less)| {
            let v = f64::from(*a) * x + f64::from(*b) * y + f64::from(*c);
            if *less { v <= 0.0 } else { v >= 0.0 }
        });
        let inside = m(&text, &["x", "y"], &[x, y]) <= 0.0;
        prop_assert_eq!(inside, holds, "{}", text);
    }
}

#[test]
fn a_chain_has_at_most_32_comparisons() {
    let long = format!("{{{}1}}", "x < ".repeat(33));
    assert_eq!(parse_restrictions(&long, &none()).unwrap_err().to_string(), "at most 32 comparisons");
    let ok = format!("{{{}1}}", "x < ".repeat(32));
    assert_eq!(parse_restrictions(&ok, &none()).unwrap().conditions().len(), 32);
}
