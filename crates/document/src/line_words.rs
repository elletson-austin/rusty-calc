//! The option words of an indented drawing line (`arrows normed density 5`, `contour every 5`),
//! read apart from `reading.rs`, which holds what each line means.

/// The option words after `arrows` or `slopes` (`normed phase`), each one of `allowed` and
/// written at most once, in any order and case; `None` for anything else.
pub(crate) fn field_words(rest: &str, allowed: &[&'static str]) -> Option<Vec<&'static str>> {
    let mut words: Vec<&'static str> = Vec::new();
    for word in rest.split_whitespace() {
        let option = allowed.iter().find(|a| word.eq_ignore_ascii_case(a))?;
        if words.contains(option) {
            return None;
        }
        words.push(option);
    }
    Some(words)
}

/// The words after `arrows` (`normed phase density 5`): whether `normed` and `phase` are
/// there, and the density; each at most once, in any order and case. `None` for anything else.
pub(crate) fn arrow_words(rest: &str) -> Option<(bool, bool, Option<u32>)> {
    let words: Vec<&str> = rest.split_whitespace().collect();
    let (mut normed, mut phase, mut density) = (false, false, None);
    let mut i = 0;
    while i < words.len() {
        let seen = match words[i].to_lowercase().as_str() {
            "normed" => std::mem::replace(&mut normed, true),
            "phase" => std::mem::replace(&mut phase, true),
            "density" => {
                let before = density.is_some();
                i += 1;
                density = Some(words.get(i)?.parse::<u32>().ok()?);
                before
            }
            _unknown => return None,
        };
        if seen {
            return None;
        }
        i += 1;
    }
    Some((normed, phase, density))
}

/// `""`, `auto`, `5`, `every 5`, `every auto` → the interval (`None` = automatic); `None`
/// if `rest` is something else (a formula).
pub(crate) fn contour_interval(rest: &str) -> Option<Option<f64>> {
    let rest = rest.strip_prefix("every").map(str::trim).unwrap_or(rest);
    if rest.is_empty() || rest.eq_ignore_ascii_case("auto") {
        return Some(None);
    }
    rest.parse::<f64>().ok().map(Some)
}
