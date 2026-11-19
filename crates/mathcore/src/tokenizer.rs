//! Text → tokens.  `"2xsin(y)"` → `2 * x * sin ( y )`

use std::fmt;

use crate::error::{MathError, Result};
use crate::expr::{Func, Func2, format_number};

pub const CONSTANTS: [(&str, f64); 2] = [("pi", std::f64::consts::PI), ("e", std::f64::consts::E)];

/// Names that aren't in `Func` or `Func2` but are still written like functions.
const CALCULUS: [&str; 2] = ["diff", "integrate"];

/// Every name the tokenizer reads as a function. Every other letter is a variable.
pub fn function_names() -> impl Iterator<Item = &'static str> {
    Func::ALL.into_iter().map(Func::name).chain(Func2::ALL.into_iter().map(Func2::name)).chain(CALCULUS)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Number(f64),
    Variable(char),
    Function(&'static str),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Comma,
    Pipe,
    Eof,
}

impl fmt::Display for Tok {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Tok::Number(value) => f.write_str(&format_number(*value)),
            Tok::Variable(name) => write!(f, "{name}"),
            Tok::Function(name) => f.write_str(name),
            Tok::Plus => f.write_str("+"),
            Tok::Minus => f.write_str("-"),
            Tok::Star => f.write_str("*"),
            Tok::Slash => f.write_str("/"),
            Tok::Caret => f.write_str("^"),
            Tok::LParen => f.write_str("("),
            Tok::RParen => f.write_str(")"),
            Tok::Comma => f.write_str(","),
            Tok::Pipe => f.write_str("|"),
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
        _ => return None,
    })
}

pub fn tokenize(text: &str) -> Result<Vec<Token>> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || (ch == '.' && next.is_some_and(|c| c.is_ascii_digit())) {
            i = read_number(&chars, i, &mut tokens)?;
        } else if ch.is_alphabetic() {
            i = read_word(&chars, i, &mut tokens);
        } else if ch == '*' && next == Some('*') {
            tokens.push(Token { tok: Tok::Caret, pos: i });
            i += 2;
        } else if let Some(tok) = single_char(ch) {
            tokens.push(Token { tok, pos: i });
            i += 1;
        } else {
            return Err(MathError::at(format!("Unexpected character '{ch}'"), i));
        }
    }
    tokens.push(Token { tok: Tok::Eof, pos: chars.len() });
    Ok(insert_implicit_multiply(tokens))
}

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
    let value =
        text.parse::<f64>().map_err(|_| MathError::at(format!("Can't read the number '{text}'"), start))?;
    if value.is_infinite() {
        // 1e400 would become infinity, which prints as "inf" and reads back as i*n*f
        return Err(MathError::at(format!("The number '{text}' is too large"), start));
    }
    tokens.push(Token { tok: Tok::Number(value), pos: start });
    Ok(i)
}

/// A run of letters is split into known names and single-letter variables.
///
/// `"xsin"` → x, sin      `"pix"` → pi, x      `"xy"` → x, y
fn read_word(chars: &[char], start: usize, tokens: &mut Vec<Token>) -> usize {
    let mut end = start;
    while chars.get(end).is_some_and(|c| c.is_alphabetic()) {
        end += 1;
    }

    let mut i = start;
    while i < end {
        match longest_known_name(&chars[i..end]) {
            Some((name, tok)) => {
                tokens.push(Token { tok, pos: i });
                i += name.chars().count();
            }
            None => {
                tokens.push(Token { tok: Tok::Variable(chars[i]), pos: i });
                i += 1;
            }
        }
    }
    end
}

/// The longest function or constant name that `word` starts with, and its token.
/// Longest wins, so "asinh" beats "asin" and "exp" beats "e".
fn longest_known_name(word: &[char]) -> Option<(&'static str, Tok)> {
    let functions = function_names().map(|name| (name, Tok::Function(name)));
    let constants = CONSTANTS.into_iter().map(|(name, value)| (name, Tok::Number(value)));
    functions
        .chain(constants)
        .filter(|(name, _)| {
            let name: Vec<char> = name.chars().collect();
            word.starts_with(&name)
        })
        .max_by_key(|(name, _)| name.len())
}

/// Insert `*` wherever one expression ends and the next begins: `2x`, `x(…)`, `)(`, `|x||y|`.
///
/// Pipes are tracked by parity: an odd-numbered pipe opens `|…|`, an even one closes it.
fn insert_implicit_multiply(tokens: Vec<Token>) -> Vec<Token> {
    let can_end = |t: &Tok| matches!(t, Tok::Number(_) | Tok::Variable(_) | Tok::RParen);
    let can_begin = |t: &Tok| matches!(t, Tok::Number(_) | Tok::Variable(_) | Tok::Function(_) | Tok::LParen);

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
