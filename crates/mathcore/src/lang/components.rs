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
pub(crate) fn component_name(name: &str, index: usize) -> String {
    format!("{name}{}", SUFFIXES[index])
}

/// `name` as the user wrote it: a component's hidden name without its modifier letter.
#[must_use]
pub(crate) fn visible_name(name: &str) -> &str {
    name.strip_suffix(SUFFIXES).unwrap_or(name)
}

/// `text` with each `F(…).x`, `.y`, `.z` of a vector field `F` written as a call to its
/// component's hidden name. `vectors` holds each field's number of components. Text with no
/// `).x` in it comes back as it is, and so does any text when there are no vector fields.
pub(crate) fn rewrite_components<'a>(
    text: &'a str,
    vectors: &BTreeMap<String, usize>,
) -> Result<Cow<'a, str>> {
    if vectors.is_empty() {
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
