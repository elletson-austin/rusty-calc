//! `F(1, 2, 3).x`: a vector field's components in text (Step 9a, docs/design/vectors.md).
//!
//! A component is a function under a hidden name, the field's name and a modifier letter
//! (`Fˣ`, `Fʸ`, `Fᶻ`): modifier letters are letters to the tokenizer, and no one types them,
//! so the reader and the working out need no change. `.x` isn't read by the parser; the
//! text is rewritten before it.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use super::error::{MathError, Result};

/// The modifier letter that ends the hidden name of the x, y and z components.
const SUFFIXES: [char; 3] = ['ˣ', 'ʸ', 'ᶻ'];

/// The hidden name of component `index` (0, 1, 2) of the vector field `name`.
#[must_use]
pub fn component_name(name: &str, index: usize) -> String {
    format!("{name}{}", SUFFIXES[index])
}

/// `name` as the user wrote it: a component's hidden name without its modifier letter (or an
/// operand's mark, `MARK`).
#[must_use]
pub(crate) fn visible_name(name: &str) -> &str {
    name.strip_suffix(SUFFIXES).or_else(|| name.strip_suffix(MARK)).unwrap_or(name)
}

/// The modifier letter after a function's or vector field's name where it's an operand of a
/// field operation (Step 9b): `div(F)` is read as `div(Fᵛ)`, and `Fᵛ` is a name, not a call,
/// so the reader accepts it and `work_out` knows it means the field (or function) itself.
pub const MARK: char = 'ᵛ';

/// The words that take fields: the built-in names of `field_ops.rs`, and `diff` (the open
/// item in derivatives.md: `diff(R, t)` for a function `R` giving a matrix, entrywise,
/// needs `R`'s bare name marked the same way `div(F)`'s is, so the reader accepts it rather
/// than expecting a call; `work_out/shape_out.rs`'s `WorkOut::matrix_diff_call` is the only
/// place that reads a marked name after `diff`, so an ordinary `diff(f(x), x)` (a call, not
/// a bare name) is unaffected).
const OPERATIONS: [&str; 8] = ["div", "curl", "grad", "norm", "dot", "cross", "jacobian", "diff"];

/// The name `operand` marks (`Fᵛ` is F), if it's a marked operand.
#[must_use]
pub(crate) fn marked_name(operand: &str) -> Option<&str> {
    operand.strip_suffix(MARK)
}

/// The operation a definition's whole body is, when it gives a vector field:
/// `G(x, y, z) = curl(F)` is `"curl"`, `g(x, y) = nabla f` is `"grad"`. `None` for any other
/// body (a tuple, a formula, `div(F)`).
#[must_use]
pub(crate) fn vector_operation(body: &str) -> Option<&'static str> {
    let body = body.trim();
    let word: String = body.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let rest = body[word.len()..].trim_start();
    if word == "nabla" && !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphabetic()) {
        return Some("grad");
    }
    match word.as_str() {
        "curl" | "grad" | "cross" | "nabla" => {
            let inner = rest.strip_prefix('(')?.strip_suffix(')')?;
            // the first parenthesis must close at the very end: `(a) + (b)` isn't one call
            let mut depth = 1usize;
            for c in inner.chars() {
                match c {
                    '(' => depth += 1,
                    ')' => depth = depth.checked_sub(1).filter(|d| *d > 0)?,
                    _other => {}
                }
            }
            Some(match word.as_str() {
                "curl" => "curl",
                "cross" => "cross",
                _grad_or_nabla => "grad",
            })
        }
        _another_word => None,
    }
}

/// The name a field operation is taken of, when `body` is one such operation on a name and
/// nothing else: `f` in `grad(f)`, `nabla f` and `dot(F, G)` (its first operand). A
/// definition with no parameters of this body takes that name's (values.md, decision 10:
/// `g = grad(f)`). Not `jacobian`, whose matrix keeps its inputs itself (R3a).
pub(crate) fn operation_operand(body: &str) -> Option<&str> {
    let body = body.trim();
    let word: String = body.chars().take_while(char::is_ascii_alphabetic).collect();
    let rest = body[word.len()..].trim_start();
    let is_name = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '\'');
    if word == "nabla" {
        return is_name(rest).then_some(rest);
    }
    // jacobian keeps its own inputs (R3a); diff always names its variable as a second
    // argument, never inherits one name's parameters as its own
    if !OPERATIONS.contains(&word.as_str()) || word == "jacobian" || word == "diff" {
        return None;
    }
    let inner = rest.strip_prefix('(')?.strip_suffix(')')?;
    // one call: no parenthesis inside (an operand that is a name has none)
    if inner.contains(['(', ')']) {
        return None;
    }
    let first = inner.split(',').next()?.trim();
    is_name(first).then_some(first)
}
/// `text` with the operands of field operations marked and the words that stand for one
/// operation written as it (Step 9b): `div(F)` → `div(Fᵛ)` for each name that is a defined
/// function (`functions`, vector fields among them), `nabla f` → `grad(fᵛ)`, and `|F|` with F
/// a vector field (`vectors`) → `norm(Fᵛ)`. Decided here, where the definitions are known: the
/// grammar can't tell a vector's `|F|` from an absolute value. Text with none of these comes
/// back as it is.
pub(crate) fn rewrite_operands<'a>(
    text: &'a str,
    vectors: &BTreeMap<String, usize>,
    functions: &BTreeSet<String>,
) -> Result<Cow<'a, str>> {
    let mentions = OPERATIONS.iter().any(|op| text.contains(op))
        || text.contains("nabla")
        || (!vectors.is_empty() && text.contains('|'));
    if !mentions {
        return Ok(Cow::Borrowed(text));
    }
    let chars: Vec<char> = text.chars().collect();
    let closes = closing_parentheses(&chars);
    // (start, end, replacement) in `chars`; an insertion has start == end
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let word_end = |from: usize| from + chars[from..].iter().take_while(|c| c.is_alphabetic()).count();
    let skip_spaces = |from: usize| from + chars[from..].iter().take_while(|c| c.is_whitespace()).count();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphabetic() {
            let end = word_end(i);
            let word: String = chars[i..end].iter().collect();
            let open = skip_spaces(end);
            if OPERATIONS.contains(&word.as_str()) && chars.get(open) == Some(&'(') {
                mark_arguments(&chars, open, closes[open], functions, &mut edits);
            } else if word == "nabla" {
                let start = skip_spaces(end);
                if chars.get(start) == Some(&'(') {
                    // `nabla (x*y)`: the same as `grad(x*y)`
                    edits.push((i, end, "grad".to_string()));
                    i = end;
                    continue;
                }
                let stop = word_end(start);
                let target: String = chars[start..stop].iter().collect();
                if !functions.contains(&target) {
                    return Err(MathError::at("nabla goes before a function's name: nabla f is grad(f)", i));
                }
                edits.push((i, stop, format!("grad({target}{MARK})")));
            }
            i = end;
        } else if chars[i] == '|' && !vectors.is_empty() {
            let start = skip_spaces(i + 1);
            let stop = word_end(start);
            let name: String = chars[start..stop].iter().collect();
            let close = skip_spaces(stop);
            if vectors.contains_key(&name) && chars.get(close) == Some(&'|') {
                edits.push((i, close + 1, format!("norm({name}{MARK})")));
                i = close + 1;
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    if edits.is_empty() {
        return Ok(Cow::Borrowed(text));
    }
    edits.sort_by_key(|(start, ..)| *start);
    let mut out = String::with_capacity(text.len() + 8 * edits.len());
    let mut at = 0;
    for (start, end, replacement) in edits {
        if start < at {
            continue; // overlapping edits can't be both made; the first wins
        }
        out.extend(&chars[at..start]);
        out.push_str(&replacement);
        at = end;
    }
    out.extend(&chars[at..]);
    Ok(Cow::Owned(out))
}

/// `text` with both rewrites: components (`F(1, 2, 3).x`) and operands of field operations
/// (`div(F)`, `nabla f`, `|F|`). `functions` are the defined functions' names.
pub fn rewrite_fields<'a>(
    text: &'a str,
    vectors: &BTreeMap<String, usize>,
    functions: &BTreeSet<String>,
) -> Result<Cow<'a, str>> {
    rewrite_values(text, vectors, &BTreeMap::new(), functions)
}

/// `rewrite_fields`, and a defined point's or vector's components too (Step 9c): `P.x` is
/// written as the hidden constant `Pˣ`. `points` holds each one's number of coordinates.
pub fn rewrite_values<'a>(
    text: &'a str,
    vectors: &BTreeMap<String, usize>,
    points: &BTreeMap<String, usize>,
    functions: &BTreeSet<String>,
) -> Result<Cow<'a, str>> {
    Ok(match rewrite_components(text, vectors, points)? {
        Cow::Borrowed(text) => rewrite_operands(text, vectors, functions)?,
        Cow::Owned(done) => Cow::Owned(rewrite_operands(&done, vectors, functions)?.into_owned()),
    })
}

/// Where each `(` in `chars` closes (`None` for other characters and unclosed ones).
fn closing_parentheses(chars: &[char]) -> Vec<Option<usize>> {
    let mut closes = vec![None; chars.len()];
    let mut opens = Vec::new();
    for (j, &c) in chars.iter().enumerate() {
        if c == '(' {
            opens.push(j);
        } else if c == ')'
            && let Some(open) = opens.pop()
        {
            closes[open] = Some(j);
        }
    }
    closes
}

/// Edits that mark each argument of the call opening at `open` that is a bare function name.
fn mark_arguments(
    chars: &[char],
    open: usize,
    close: Option<usize>,
    functions: &BTreeSet<String>,
    edits: &mut Vec<(usize, usize, String)>,
) {
    let end = close.unwrap_or(chars.len());
    let (mut depth, mut start) = (0usize, open + 1);
    for j in open + 1..=end {
        let c = chars.get(j).copied().unwrap_or(')');
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ',' | ')' if depth == 0 => {
                let argument: String = chars[start..j].iter().collect();
                let argument = argument.trim();
                if functions.contains(argument) {
                    // the end of the word, before the spaces after it
                    let at =
                        start + chars[start..j].iter().rposition(|c| !c.is_whitespace()).map_or(0, |p| p + 1);
                    edits.push((at, at, MARK.to_string()));
                }
                start = j + 1;
            }
            _other => {}
        }
    }
}

/// `text` with each `F(…).x`, `.y`, `.z` of a vector field `F` written as a call to its
/// component's hidden name. `vectors` holds each field's number of components. Text with no
/// `).x` in it comes back as it is, and so does any text when there are no vector fields.
pub(crate) fn rewrite_components<'a>(
    text: &'a str,
    vectors: &BTreeMap<String, usize>,
    points: &BTreeMap<String, usize>,
) -> Result<Cow<'a, str>> {
    if vectors.is_empty() && points.is_empty() {
        return Ok(Cow::Borrowed(text));
    }
    let chars: Vec<char> = text.chars().collect();
    let mut opens = Vec::new();
    let mut open_of: Vec<Option<usize>> = vec![None; chars.len()];
    for (j, &c) in chars.iter().enumerate() {
        if c == '(' {
            opens.push(j);
        } else if c == ')' {
            open_of[j] = opens.pop();
        }
    }
    let mut insert: BTreeMap<usize, char> = BTreeMap::new();
    let mut remove: BTreeSet<usize> = BTreeSet::new();
    for (j, &c) in chars.iter().enumerate() {
        if c == '.' && j > 0 && chars[j - 1].is_alphabetic() {
            // `P.x`: a defined point's or vector's coordinate (Step 9c)
            let Some(index) = chars.get(j + 1).and_then(|c| "xyz".find(*c)) else { continue };
            if chars.get(j + 2).is_some_and(|c| c.is_alphanumeric() || *c == '\'') {
                continue;
            }
            let start = chars[..j].iter().rposition(|c| !c.is_alphabetic()).map_or(0, |p| p + 1);
            let word: String = chars[start..j].iter().collect();
            let Some((name, &count)) = points
                .iter()
                .filter(|(name, _)| word.ends_with(name.as_str()))
                .max_by_key(|(name, _)| name.len())
            else {
                continue;
            };
            if index >= count {
                let (axes, which) = (&"xyz"[..count], "xyz".as_bytes()[index] as char);
                return Err(MathError::at(
                    format!("{name} has {count} coordinates ({axes}), so .{which} isn't one"),
                    j,
                ));
            }
            insert.insert(j, SUFFIXES[index]);
            remove.extend([j, j + 1]);
            continue;
        }
        if c != ')' || chars.get(j + 1) != Some(&'.') {
            continue;
        }
        let Some(index) = chars.get(j + 2).and_then(|c| "xyz".find(*c)) else { continue };
        if chars.get(j + 3).is_some_and(|c| c.is_alphanumeric() || *c == '\'') {
            continue;
        }
        let Some(open) = open_of[j] else { continue };
        let start = chars[..open].iter().rposition(|c| !c.is_alphabetic()).map_or(0, |p| p + 1);
        let word: String = chars[start..open].iter().collect();
        let Some((name, &count)) = vectors
            .iter()
            .filter(|(name, _)| word.ends_with(name.as_str()))
            .max_by_key(|(name, _)| name.len())
        else {
            return Err(MathError::at("only a vector field's value has components: F(1, 2, 3).x", j + 1));
        };
        if index >= count {
            let axes = &"xyz"[..count];
            let which = "xyz".as_bytes()[index] as char;
            return Err(MathError::at(
                format!("{name} has {count} components ({axes}), so .{which} isn't one"),
                j + 1,
            ));
        }
        insert.insert(open, SUFFIXES[index]);
        remove.extend([j + 1, j + 2]);
    }
    if insert.is_empty() {
        return Ok(Cow::Borrowed(text));
    }
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        if let Some(suffix) = insert.get(&i) {
            out.push(*suffix);
        }
        if !remove.contains(&i) {
            out.push(c);
        }
    }
    Ok(Cow::Owned(out))
}

/// `(a, b, c) rest` → (["a", "b", "c"], "rest"), splitting only at commas outside
/// any inner parentheses. `None` if `text` doesn't start with a closed `(`.
#[must_use]
pub fn split_tuple(text: &str) -> Option<(Vec<&str>, &str)> {
    let text = text.trim();
    if !text.starts_with('(') {
        return None;
    }
    // commas inside a piecewise's braces (7d) don't split
    let (mut depth, mut braces) = (0usize, 0usize);
    let mut parts = Vec::new();
    let mut start = 1;
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            '{' => braces += 1,
            '}' => braces = braces.saturating_sub(1),
            ',' if depth == 1 && braces == 0 => {
                parts.push(&text[start..i]);
                start = i + 1;
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    parts.push(&text[start..i]);
                    return Some((parts, text[i + 1..].trim()));
                }
            }
            _other => {}
        }
    }
    None // never closed
}
