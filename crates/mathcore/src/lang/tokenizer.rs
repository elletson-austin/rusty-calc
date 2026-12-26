//! Text → tokens.  `"2xsin(y)"` → `2 * x * sin ( y )`

use std::collections::BTreeSet;
use std::fmt;

use crate::lang::error::{MathError, Result};
use crate::lang::expr::{Constant, Func, Func2, Rel, SumKind};
use crate::lang::greek::{GREEK_LETTERS, NOT_READ_UNLESS_DEFINED, greek_letter, greek_name};
use crate::lang::number::Number;

/// Names that aren't in `Func` or `Func2` but are still written like functions: the ones
/// worked out while parsing.
const CALCULUS: [&str; 27] = [
    "diff",
    "integrate",
    "tangent",
    "hessdet",
    "implicitdiff",
    "taylor",
    "approx",
    "expand",
    "factor",
    "apart",
    "rootsum",
    // field operations (Step 9b); `nabla f` is rewritten to `grad(f)` before reading
    "div",
    "curl",
    "grad",
    "norm",
    "dot",
    "cross",
    "nabla",
    // display only (docs/design/display.md, decision 6): `vec(p)` means p, drawn with an arrow
    "vec",
    // a vector as a value (Step 9c): `vector(2, 1)`, `vector(P)`
    "vector",
    // matrices as values (Step 9d)
    "det",
    "inverse",
    "transpose",
    "rref",
    "rank",
    // eigenvalues and eigenvectors (Step 9f): a call that gives a list, shown by `show` and the display column
    "eigen",
    // the matrix of partials (D2)
    "jacobian",
];

/// The unit vectors (1, 0, 0), (0, 1, 0), (0, 0, 1), shown î, ĵ, k̂ (display.md, decision 6):
/// names of their own, so `ihat` is not i·h·a·t. Plain `i` stays √−1.
pub const UNIT_VECTORS: [&str; 3] = ["ihat", "jhat", "khat"];

/// Every name the tokenizer reads as a function. Every other letter is a variable.
pub fn function_names() -> impl Iterator<Item = &'static str> {
    Func::ALL
        .into_iter()
        .map(Func::name)
        .chain(Func2::ALL.into_iter().map(Func2::name))
        .chain(SumKind::ALL.into_iter().map(SumKind::name))
        .chain(CALCULUS)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Number(Number),
    /// `pi`, `e` or `i`.
    Constant(Constant),
    /// A variable: one letter, or a defined name (a constant, or a function's parameter).
    Variable(String),
    /// A built-in function.
    Function(&'static str),
    /// A function the user defined.
    UserFunction(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Comma,
    Pipe,
    /// `!`, the factorial: `5!`
    Bang,
    /// `{` and `}`, around a condition: `x {x ≠ 0}` (C2c′).
    LBrace,
    RBrace,
    /// `[` and `]`: a matrix `[[1, 2], [3, 4]]`, and an entry `A[1, 2]` (Step 9d).
    LBracket,
    RBracket,
    /// `;`, between a matrix's rows: `[1, 2; 3, 4]`.
    Semicolon,
    /// `:`, between a piece's condition and its value: `{x < 0: -x, x}` (7d).
    Colon,
    /// `->`, between a map's variable and its rule: `x -> cos(x)` (maps.md).
    MapsTo,
    /// A comparison in a condition: `<`, `<=` or `≤`, `>`, `>=` or `≥`.
    Rel(Rel),
    /// `!=` or `≠`.
    NotEq,
    /// `not in` (or ∉), inside braces only: `{x not in Z}` (D3).
    NotIn,
    /// The word `defined`, in a condition: `{tan(x) defined}`.
    Defined,
    /// `∈`, or the word `in` alone inside braces: `{n in Z}` (C4c).
    In,
    Eof,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tok::Number(value) => write!(f, "{value}"),
            Tok::Constant(c) => f.write_str(c.name()),
            Tok::Variable(name) => write!(f, "{name}"),
            Tok::Function(name) => f.write_str(name),
            Tok::UserFunction(name) => f.write_str(name),
            Tok::Plus => f.write_str("+"),
            Tok::Minus => f.write_str("-"),
            Tok::Star => f.write_str("*"),
            Tok::Slash => f.write_str("/"),
            Tok::Caret => f.write_str("^"),
            Tok::LParen => f.write_str("("),
            Tok::RParen => f.write_str(")"),
            Tok::Comma => f.write_str(","),
            Tok::Pipe => f.write_str("|"),
            Tok::Bang => f.write_str("!"),
            Tok::LBrace => f.write_str("{"),
            Tok::RBrace => f.write_str("}"),
            Tok::LBracket => f.write_str("["),
            Tok::RBracket => f.write_str("]"),
            Tok::Semicolon => f.write_str(";"),
            Tok::Colon => f.write_str(":"),
            Tok::MapsTo => f.write_str("->"),
            Tok::Rel(rel) => f.write_str(rel.symbol()),
            Tok::NotEq => f.write_str("≠"),
            Tok::Defined => f.write_str("defined"),
            Tok::In => f.write_str("in"),
            Tok::NotIn => f.write_str("not in"),
            Tok::Eof => f.write_str("end of input"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub tok: Tok,
    /// Character position in the text (not byte position), for error messages.
    pub pos: usize,
}

fn single_char(ch: char) -> Option<Tok> {
    Some(match ch {
        '+' => Tok::Plus,
        '-' => Tok::Minus,
        '*' => Tok::Star,
        '/' => Tok::Slash,
        '^' => Tok::Caret,
        '(' => Tok::LParen,
        ')' => Tok::RParen,
        ',' => Tok::Comma,
        '|' => Tok::Pipe,
        '!' => Tok::Bang,
        '{' => Tok::LBrace,
        '}' => Tok::RBrace,
        '[' => Tok::LBracket,
        ']' => Tok::RBracket,
        ';' => Tok::Semicolon,
        ':' => Tok::Colon,
        '<' => Tok::Rel(Rel::Less),
        '>' => Tok::Rel(Rel::Greater),
        '≤' => Tok::Rel(Rel::LessEq),
        '≥' => Tok::Rel(Rel::GreaterEq),
        '≠' => Tok::NotEq,
        '∈' => Tok::In,
        '∉' => Tok::NotIn,
        _ => return None,
    })
}

/// The symbols written with two characters: `<=`, `>=`, `!=`, `->`.
fn two_chars(ch: char, next: Option<char>) -> Option<Tok> {
    Some(match (ch, next?) {
        ('<', '=') => Tok::Rel(Rel::LessEq),
        ('>', '=') => Tok::Rel(Rel::GreaterEq),
        ('!', '=') => Tok::NotEq,
        ('-', '>') => Tok::MapsTo,
        _ => return None,
    })
}

/// Tokens of `text`, with only the built-in names known.
pub fn tokenize(text: &str) -> Result<Vec<Token>> {
    tokenize_with(text, &BTreeSet::new(), &BTreeSet::new())
}

/// Tokens of `text`. A run of letters is split into names by longest match, built-in and
/// defined alike: with `rho` defined, `rho` is one name and `rhox` is `rho*x`.
///
/// `variables` are names read as variables (defined constants, a function's parameters);
/// `functions` are defined functions.
pub fn tokenize_with(
    text: &str,
    variables: &BTreeSet<String>,
    functions: &BTreeSet<String>,
) -> Result<Vec<Token>> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    // how many braces are open: `in` is a word only inside them (elsewhere, `in` is i·n)
    let mut braces = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || (ch == '.' && next.is_some_and(|c| c.is_ascii_digit())) {
            i = read_number(&chars, i, &mut tokens)?;
        } else if let Some(after) = (braces > 0).then(|| not_in_at(&chars, i)).flatten() {
            tokens.push(Token { tok: Tok::NotIn, pos: i });
            i = after;
        } else if braces > 0 && is_word_in(&chars, i) {
            tokens.push(Token { tok: Tok::In, pos: i });
            i += 2;
        } else if let Some(at) = (braces > 0).then(|| in_z_at_end(&chars, i)).flatten() {
            // `{ninZ}`: `{n in Z}` with the spaces taken out
            if at > i {
                read_word(&chars[..at], i, (variables, functions), &mut tokens);
            }
            tokens.push(Token { tok: Tok::In, pos: at });
            tokens.push(Token { tok: Tok::Variable(chars[at + 2].to_string()), pos: at + 2 });
            i = at + 3;
        } else if ch.is_alphabetic() {
            i = read_word(&chars, i, (variables, functions), &mut tokens);
        } else if ch == '*' && next == Some('*') {
            tokens.push(Token { tok: Tok::Caret, pos: i });
            i += 2;
        } else if let Some(tok) = two_chars(ch, next) {
            tokens.push(Token { tok, pos: i });
            i += 2;
        } else if let Some(tok) = single_char(ch) {
            match tok {
                Tok::LBrace => braces += 1,
                Tok::RBrace => braces = braces.saturating_sub(1),
                _ => {}
            }
            tokens.push(Token { tok, pos: i });
            i += 1;
        } else {
            return Err(MathError::at(format!("Unexpected character '{ch}'"), i));
        }
    }
    tokens.push(Token { tok: Tok::Eof, pos: chars.len() });
    Ok(insert_implicit_multiply(tokens))
}

/// Whether the word `in` stands alone at `i`: no letter, digit or prime right before or
/// after it (`{n in Z}`, but not `{sin(x) > 0}` or `{xin > 0}`).
/// Where `not in` ends when it starts at `i` (any spacing between the two words, and
/// `notin` with none): `{x not in Z}` read back, as `in` is (D3).
fn not_in_at(chars: &[char], i: usize) -> Option<usize> {
    let part_of_word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '\'');
    if part_of_word(i.checked_sub(1).and_then(|j| chars.get(j))) {
        return None;
    }
    let ['n', 'o', 't'] = chars.get(i..i + 3)? else { return None };
    let mut j = i + 3;
    while chars.get(j).is_some_and(|c| c.is_whitespace()) {
        j += 1;
    }
    is_word_in(chars, j).then_some(j + 2)
}

fn is_word_in(chars: &[char], i: usize) -> bool {
    let part_of_word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '\'');
    chars.get(i) == Some(&'i')
        && chars.get(i + 1) == Some(&'n')
        && !part_of_word(i.checked_sub(1).and_then(|j| chars.get(j)))
        && !part_of_word(chars.get(i + 2))
}

/// Where `in` starts when the run of letters at `i` ends with `inZ` or `inℤ` (`ninZ`,
/// `inZ`): `{n in Z}` written without spaces, so spacing never matters.
fn in_z_at_end(chars: &[char], i: usize) -> Option<usize> {
    let mut end = i;
    while chars.get(end).is_some_and(|c| c.is_alphabetic()) {
        end += 1;
    }
    let at = end.checked_sub(3).filter(|&at| at >= i)?;
    let ends = chars[at] == 'i' && chars[at + 1] == 'n' && matches!(chars[at + 2], 'Z' | 'ℤ');
    (ends && chars.get(end) != Some(&'\'')).then_some(at)
}

/// Defined variable names and defined function names.
type NameSets<'a> = (&'a BTreeSet<String>, &'a BTreeSet<String>);

/// Numbers: `3`, `3.14`, `.5`, `3e2`, `3.14e-2`. Returns the index after the number.
fn read_number(chars: &[char], start: usize, tokens: &mut Vec<Token>) -> Result<usize> {
    let digits_from = |mut i: usize| {
        while chars.get(i).is_some_and(char::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let mut i = digits_from(start);
    if chars.get(i) == Some(&'.') {
        i = digits_from(i + 1);
    }
    // scientific notation, only if digits follow: "3e2" yes, "3e" is 3*e
    if matches!(chars.get(i), Some('e' | 'E')) {
        let mut j = i + 1;
        if matches!(chars.get(j), Some('+' | '-')) {
            j += 1;
        }
        if chars.get(j).is_some_and(char::is_ascii_digit) {
            i = digits_from(j);
        }
    }
    let text: String = chars[start..i].iter().collect();
    let Some(value) = Number::literal(&text) else {
        // 1e400 would become infinity, which prints as "inf" and reads back as i*n*f
        let message = match text.parse::<f64>() {
            Ok(_) => format!("The number '{text}' is too large"),
            Err(_) => format!("Can't read the number '{text}'"),
        };
        return Err(MathError::at(message, start));
    };
    tokens.push(Token { tok: Tok::Number(value), pos: start });
    Ok(i)
}

/// A run of letters is split into known names and single-letter variables. A single-letter
/// variable at the end of the run takes the primes after it: `y'` and `y''` are variables
/// (an ODE's state, Step 5: docs/design/odes.md).
///
/// `"xsin"` → x, sin      `"pix"` → pi, x      `"xy"` → x, y      `"xy'"` → x, y'
fn read_word(chars: &[char], start: usize, names: NameSets, tokens: &mut Vec<Token>) -> usize {
    let mut end = start;
    while chars.get(end).is_some_and(|c| c.is_alphabetic()) {
        end += 1;
    }
    let mut primes = 0;
    while chars.get(end + primes) == Some(&'\'') {
        primes += 1;
    }

    // a function that is also a Greek letter (`gamma`, `beta`) is the letter when it ends the
    // word and no `(` follows: `alpha + beta` (lang/greek.rs)
    let called = chars[end..].iter().find(|c| !c.is_whitespace()) == Some(&'(');
    let mut i = start;
    while i < end {
        // a Greek letter typed as a character is its spelled name (`θ` is `theta`, `π` is `pi`)
        if let Some(spelled) = greek_name(chars[i]) {
            let at_end = i + 1 == end;
            let letters: Vec<char> = spelled.chars().collect();
            let tok = match longest_known_name(&letters, names) {
                Some((length, tok @ Tok::Function(_))) if length == letters.len() && at_end && called => tok,
                Some((_, Tok::Function(_))) => Tok::Variable(spelled.to_string()),
                Some((length, tok)) if length == letters.len() => tok,
                // `xi` alone would be x·i, but the letter ξ is one name
                Some(_) | None => Tok::Variable(spelled.to_string()),
            };
            let tok = match tok {
                Tok::Variable(name) if at_end && primes > 0 => {
                    Tok::Variable(format!("{name}{}", "'".repeat(primes)))
                }
                other => other,
            };
            tokens.push(Token { tok, pos: i });
            i += 1;
            if at_end {
                return end + primes;
            }
            continue;
        }
        match longest_known_name(&chars[i..end], names) {
            Some((length, Tok::Function(name)))
                if i + length == end && !called && greek_letter(name).is_some() =>
            {
                tokens.push(Token { tok: Tok::Variable(name.to_string()), pos: i });
                i += length;
            }
            Some((length, tok)) => {
                tokens.push(Token { tok, pos: i });
                i += length;
            }
            None if i + 1 == end && primes > 0 => {
                let name = format!("{}{}", chars[i], "'".repeat(primes));
                tokens.push(Token { tok: Tok::Variable(name), pos: i });
                return end + primes;
            }
            None => {
                tokens.push(Token { tok: Tok::Variable(chars[i].to_string()), pos: i });
                i += 1;
            }
        }
    }
    end
}

/// The longest known name that `word` starts with: its length in characters, and its
/// token. Longest wins, so "asinh" beats "asin" and "exp" beats "e".
fn longest_known_name(word: &[char], (variables, functions): NameSets) -> Option<(usize, Tok)> {
    let starts = |name: &str| {
        let name: Vec<char> = name.chars().collect();
        word.starts_with(&name).then_some(name.len())
    };
    let builtins = function_names().filter_map(|name| Some((starts(name)?, Tok::Function(name))));
    let builtin_constants =
        Constant::ALL.into_iter().filter_map(|c| Some((starts(c.name())?, Tok::Constant(c))));
    let defined = variables.iter().filter_map(|name| Some((starts(name)?, Tok::Variable(name.clone()))));
    let user_functions =
        functions.iter().filter_map(|name| Some((starts(name)?, Tok::UserFunction(name.clone()))));
    let unit_vectors =
        UNIT_VECTORS.into_iter().filter_map(|name| Some((starts(name)?, Tok::Variable(name.to_string()))));
    let keyword = starts("defined").map(|length| (length, Tok::Defined));
    // Greek letters spelled out are one name each (lang/greek.rs): `theta` is θ, not t·h·e·t·a
    let greek = GREEK_LETTERS
        .into_iter()
        .filter(|(name, _)| !NOT_READ_UNLESS_DEFINED.contains(name))
        .filter_map(|(name, _)| Some((starts(name)?, Tok::Variable(name.to_string()))));
    // Defined names never equal a built-in one, so the longest is unique, but for a Greek
    // name that is also a built-in (`pi`, `gamma`) or defined (`theta = 2`): `max_by_key`
    // keeps the last of equals, and the Greek ones come first, so the other wins.
    greek
        .chain(builtins)
        .chain(builtin_constants)
        .chain(defined)
        .chain(user_functions)
        .chain(keyword)
        .chain(unit_vectors)
        .max_by_key(|(length, _)| *length)
}

/// Insert `*` wherever one expression ends and the next begins: `2x`, `x(…)`, `)(`, `|x||y|`.
///
/// Pipes are tracked by parity: an odd-numbered pipe opens `|…|`, an even one closes it.
fn insert_implicit_multiply(tokens: Vec<Token>) -> Vec<Token> {
    let can_end = |t: &Tok| {
        matches!(
            t,
            Tok::Number(_) | Tok::Constant(_) | Tok::Variable(_) | Tok::RParen | Tok::RBracket | Tok::Bang
        )
    };
    let can_begin = |t: &Tok| {
        matches!(
            t,
            Tok::Number(_)
                | Tok::Constant(_)
                | Tok::Variable(_)
                | Tok::Function(_)
                | Tok::UserFunction(_)
                | Tok::LParen
        )
    };

    let mut result: Vec<Token> = Vec::with_capacity(tokens.len());
    let mut pipes_seen = 0;
    for token in tokens {
        let no_bars_open = pipes_seen % 2 == 0;
        let prev_ends =
            result.last().is_some_and(|prev| can_end(&prev.tok) || (prev.tok == Tok::Pipe && no_bars_open));
        let this_begins = can_begin(&token.tok) || (token.tok == Tok::Pipe && no_bars_open);
        if prev_ends && this_begins {
            result.push(Token { tok: Tok::Star, pos: token.pos });
        }
        if token.tok == Tok::Pipe {
            pipes_seen += 1;
        }
        result.push(token);
    }
    result
}
