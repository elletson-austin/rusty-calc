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

/// What's wrong with a contour's word, and the word as it should be written (`bold 0`).
pub(crate) type BadWord = (String, &'static str);

/// A contour's trailing words, `every n` and `bold c`, in either order, each at most once
/// (R3d, decision 5): what's before them, the interval (`None`: automatic) and the bold
/// level. `Err`: what's wrong, and the word as it should be written (`every 5`, `bold 0`).
pub(crate) fn level_words(text: &str) -> Result<(String, Option<f64>, Option<f64>), BadWord> {
    let mut rest = format!(" {}", text.trim());
    let (mut interval, mut bold): (Option<Option<f64>>, Option<f64>) = (None, None);
    // two words at most: the loop is bounded
    for _ in 0..2 {
        let found = match (rest.rfind(" every "), rest.rfind(" bold ")) {
            (Some(e), Some(b)) => Some(if b > e { (b, true) } else { (e, false) }),
            (Some(e), None) => Some((e, false)),
            (None, Some(b)) => Some((b, true)),
            (None, None) => None,
        };
        let Some((at, is_bold)) = found else { break };
        let word = if is_bold { " bold " } else { " every " };
        let value = rest[at + word.len()..].trim().to_string();
        rest.truncate(at);
        if is_bold {
            let level = value.parse::<f64>().map_err(|_| (format!("'{value}' isn't a number"), "bold 0"))?;
            if bold.replace(level).is_some() {
                return Err(("bold is written once".to_string(), "bold 0"));
            }
        } else {
            let every = if value.eq_ignore_ascii_case("auto") {
                None
            } else {
                Some(value.parse::<f64>().map_err(|_| (format!("'{value}' isn't a number"), "every 5"))?)
            };
            if interval.replace(every).is_some() {
                return Err(("every is written once".to_string(), "every 5"));
            }
        }
    }
    Ok((rest.trim().to_string(), interval.flatten(), bold))
}

/// The words after an indented `contour` or `hessdet`: `every 5`, `5`, `bold 0`, `every 2
/// bold 0`, nothing → (interval, bold); `None` if they're something else (a formula of
/// the line's own).
pub(crate) fn contour_levels(rest: &str) -> Option<(Option<f64>, Option<f64>)> {
    let (before, every, bold) = level_words(rest).ok()?;
    match (contour_interval(&before)?, every) {
        (Some(_), Some(_)) => None,
        (bare, every) => Some((every.or(bare), bold)),
    }
}

/// ` every 5 bold 0`: the words `level_words` reads, as a line or command writes them.
pub(crate) fn written_levels(interval: Option<f64>, bold: Option<f64>) -> String {
    let every = interval.map(|i| format!(" every {}", crate::format::shortest(i))).unwrap_or_default();
    let bold = bold.map(|b| format!(" bold {}", crate::format::shortest(b))).unwrap_or_default();
    format!("{every}{bold}")
}
