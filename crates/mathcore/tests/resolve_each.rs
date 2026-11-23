//! `Definitions::resolve_each` (the editor, E1): resolve every definition that works, and say
//! what's wrong with each one that doesn't, by its index. A bad definition never stops the
//! rest, which is what an editor full of lines needs (`Definitions::new` stops at the first).

use mathcore::{Definition, Definitions, MAX_DEFINITIONS, Number, Problem, parse_definition, parse_with};

fn list(texts: &[&str]) -> Vec<Definition> {
    texts.iter().map(|t| parse_definition(t).unwrap_or_else(|e| panic!("{t}: {e}"))).collect()
}

fn resolve(texts: &[&str]) -> (Definitions, Vec<Option<Problem>>) {
    Definitions::resolve_each(&list(texts))
}

#[test]
fn everything_good_resolves_like_new() {
    let texts = ["c = b + 1", "a = 2", "b = a*3", "f(x) = x + c"];
    let (defs, problems) = resolve(&texts);
    assert_eq!(problems, [None, None, None, None]);
    assert_eq!(defs, Definitions::new(&list(&texts)).unwrap());
}

#[test]
fn a_bad_body_is_reported_and_the_rest_resolve() {
    let (defs, problems) = resolve(&["a = 2", "b = 1/", "c = a + 1"]);
    assert!(matches!(&problems[1], Some(Problem::Invalid(_))), "{problems:?}");
    assert_eq!((&problems[0], &problems[2]), (&None, &None));
    assert_eq!((defs.value("a"), defs.value("c")), (Some(Number::int(2)), Some(Number::int(3))));
    assert_eq!(defs.value("b"), None);
}

#[test]
fn using_a_broken_definition_is_reported_down_the_chain() {
    let (defs, problems) = resolve(&["b = 1/", "c = b + 1", "d = c*2", "w = 5"]);
    assert_eq!(problems[1], Some(Problem::UsesBroken(vec![0])));
    assert_eq!(problems[2], Some(Problem::UsesBroken(vec![1])));
    assert_eq!(problems[3], None);
    assert_eq!(defs.value("w"), Some(Number::int(5)));
}

#[test]
fn a_duplicate_name_is_the_later_ones_problem() {
    let (defs, problems) = resolve(&["a = 1", "a = 2", "b = a"]);
    assert_eq!(problems, [None, Some(Problem::Duplicate { name: "a".into(), first: 0 }), None]);
    assert_eq!((defs.value("a"), defs.value("b")), (Some(Number::int(1)), Some(Number::int(1))));
}

#[test]
fn every_definition_in_a_cycle_is_reported_and_what_uses_them() {
    let (defs, problems) = resolve(&["a = b", "b = a", "c = 1", "d = a"]);
    for i in [0, 1] {
        let Some(Problem::Circular(path)) = &problems[i] else { panic!("{i}: {problems:?}") };
        assert!(path.first() == path.last() && path.len() == 3, "{path:?}");
    }
    assert_eq!(problems[2], None);
    assert_eq!(problems[3], Some(Problem::UsesBroken(vec![0])));
    assert_eq!(defs.value("c"), Some(Number::int(1)));
}

#[test]
fn a_definition_that_uses_itself_is_a_cycle() {
    let (_, problems) = resolve(&["a = a + 1"]);
    assert_eq!(problems, [Some(Problem::Circular(vec!["a".into(), "a".into()]))]);
}

#[test]
fn a_parameter_that_is_also_defined_is_reported() {
    let (defs, problems) = resolve(&["s = 2", "f(s) = s", "g(x) = x"]);
    assert_eq!(problems[1], Some(Problem::ParameterIsDefined("s".into())));
    assert_eq!((&problems[0], &problems[2]), (&None, &None));
    assert!(parse_with("g(1)", &defs).is_ok());
}

#[test]
fn past_the_limit_is_too_many() {
    let texts: Vec<String> = (0..=MAX_DEFINITIONS).map(|i| format!("{} = 1", letters(i))).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let (defs, problems) = resolve(&texts);
    assert!(problems[..MAX_DEFINITIONS].iter().all(Option::is_none));
    assert_eq!(problems[MAX_DEFINITIONS], Some(Problem::TooMany));
    assert_eq!(defs.value(&letters(0)), Some(Number::int(1)));
}

#[test]
fn a_broken_name_is_still_a_name_when_reading() {
    // `k` is broken: "2k" and "g(2)" say so, rather than "unknown variable k"
    let (defs, _) = resolve(&["k = 1/", "g(x) = )", "a = 3"]);
    let error = parse_with("2k", &defs).unwrap_err();
    assert_eq!(error.message, "uses k, which has an error");
    let error = parse_with("g(2)", &defs).unwrap_err();
    assert_eq!(error.message, "uses g, which has an error");
    assert!(parse_with("2a", &defs).is_ok());
    assert_eq!(defs.broken_names_in("k*x + g(x) + a"), ["g", "k"]);
    assert!(defs.broken_names_in("a*x").is_empty());
    assert_eq!(defs.broken_names_in("y = k*x"), ["k"], "an equation: each side is read");
}

#[test]
fn problems_read_as_messages() {
    let cases = [
        (Problem::Duplicate { name: "a".into(), first: 0 }, "a is already defined"),
        (Problem::ParameterIsDefined("s".into()), "s can't be both a definition and a parameter"),
        (Problem::Circular(vec!["a".into(), "b".into(), "a".into()]), "Circular definition: a → b → a"),
        (Problem::UsesBroken(vec![2]), "uses a definition that has an error"),
        (Problem::TooMany, &format!("At most {MAX_DEFINITIONS} definitions")),
    ];
    for (problem, message) in cases {
        assert_eq!(problem.to_string(), message);
    }
}

/// 0 → "qa", 1 → "qb", ...: distinct letters-only names.
fn letters(mut n: usize) -> String {
    let mut name = String::from("q");
    loop {
        name.push(char::from(b'a' + (n % 26) as u8));
        n /= 26;
        if n == 0 {
            return name;
        }
    }
}
