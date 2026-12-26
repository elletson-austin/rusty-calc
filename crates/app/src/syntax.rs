//! Syntax coloring, the pure half: a row's text → spans of a kind. The widget (`highlight`)
//! only paints them. Reading the words is mathcore's tokenizer's job (`tokenize_with`),
//! run on each run of letters; this module only walks past the characters that aren't
//! letters (digits, brackets) and knows the commands' words.

use std::collections::BTreeSet;
use std::ops::Range;

use document::actions::RESERVED_NAMES;
use document::reading::LINE_WORDS;
use mathcore::{Tok, tokenize_with};

/// Words that are keywords on top of the commands' `RESERVED_NAMES`: the vector-calculus
/// symbols of display.md.
const MORE_KEYWORDS: [&str; 5] = ["nabla", "vec", "ihat", "jhat", "khat"];

/// How many colors the brackets cycle through.
pub const BRACKET_LEVELS: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Operators, spaces, anything with no color of its own.
    Plain,
    Number,
    /// A built-in function (`sin`, `integrate`).
    Function,
    /// A name the user defined (a constant or a function).
    Name,
    /// A free variable (`x`, `t`): not defined by the user.
    Variable,
    /// A command's word: `plot`, `from`, `nabla`.
    Keyword,
    /// A `#` line.
    Comment,
    /// A bracket, by depth (0 up to `BRACKET_LEVELS - 1`).
    Bracket(u8),
}

/// A run of characters (counted in characters, not bytes) of one kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub kind: Kind,
    /// Under a parse error's position.
    pub underline: bool,
}

/// The names the user defined, for telling them from free variables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    pub variables: BTreeSet<String>,
    pub functions: BTreeSet<String>,
}

/// The text cut into spans that cover it end to end, in order. `error` is a character
/// position to underline: the word or character at it.
pub fn colorize(text: &str, names: &Names, indented: bool, error: Option<usize>) -> Vec<Span> {
    let chars: Vec<char> = text.chars().collect();
    let mut spans = if text.starts_with('#') {
        vec![Span { range: 0..chars.len(), kind: Kind::Comment, underline: false }]
    } else {
        scan(&chars, names, indented)
    };
    if let Some(at) = error {
        underline(&mut spans, at.min(chars.len().saturating_sub(1)));
    }
    spans
}

/// Mark the span holding character `at` (a word is one span; elsewhere split off the one
/// character so a run of plain text isn't all underlined).
fn underline(spans: &mut Vec<Span>, at: usize) {
    let Some(index) = spans.iter().position(|s| s.range.contains(&at)) else { return };
    let span = spans[index].clone();
    if span.kind == Kind::Plain && span.range.len() > 1 {
        let (before, after) = (span.range.start..at, at + 1..span.range.end);
        let mut pieces = Vec::new();
        if !before.is_empty() {
            pieces.push(Span { range: before, kind: Kind::Plain, underline: false });
        }
        pieces.push(Span { range: at..at + 1, kind: Kind::Plain, underline: true });
        if !after.is_empty() {
            pieces.push(Span { range: after, kind: Kind::Plain, underline: false });
        }
        let _ = spans.splice(index..=index, pieces);
    } else {
        spans[index].underline = true;
    }
}

fn scan(chars: &[char], names: &Names, indented: bool) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut open: Vec<char> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_alphabetic() {
            let end = run_end(chars, i, char::is_alphabetic);
            let called = chars[end..].iter().find(|c| !c.is_whitespace()) == Some(&'(');
            word(&chars[i..end], i, called, indented, names, &mut spans);
            i = end;
        } else if ch.is_ascii_digit() || (ch == '.' && chars.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let end = run_end(chars, i, |c| c.is_ascii_digit() || c == '.');
            push(&mut spans, i..end, Kind::Number);
            i = end;
        } else if matches!(ch, '(' | '[' | '{') {
            let depth = open.len() % usize::from(BRACKET_LEVELS);
            open.push(ch);
            push(&mut spans, i..i + 1, Kind::Bracket(u8::try_from(depth).unwrap_or(0)));
            i += 1;
        } else if matches!(ch, ')' | ']' | '}') {
            let _ = open.pop();
            let depth = open.len() % usize::from(BRACKET_LEVELS);
            push(&mut spans, i..i + 1, Kind::Bracket(u8::try_from(depth).unwrap_or(0)));
            i += 1;
        } else {
            push(&mut spans, i..i + 1, Kind::Plain);
            i += 1;
        }
    }
    spans
}

fn run_end(chars: &[char], from: usize, keep: impl Fn(char) -> bool) -> usize {
    chars[from..].iter().position(|&c| !keep(c)).map_or(chars.len(), |n| from + n)
}

/// Add a span, joining it to the one before when both are plain (or both numbers).
fn push(spans: &mut Vec<Span>, range: Range<usize>, kind: Kind) {
    if matches!(kind, Kind::Plain | Kind::Number)
        && let Some(last) = spans.last_mut()
        && last.kind == kind
        && last.range.end == range.start
    {
        last.range.end = range.end;
        return;
    }
    spans.push(Span { range, kind, underline: false });
}

/// A run of letters starting at `start`: a command's word whole, or split into names by
/// the tokenizer (`sinx` is `sin` and `x`).
/// `indented`: a drawing line, where `LINE_WORDS` are keywords too (`critical points`), unless
/// called (`dot(F, G)` is the function).
/// `called`: a `(` follows, so `gamma` is the function, not the letter (as the tokenizer reads
/// the whole line).
fn word(run: &[char], start: usize, called: bool, indented: bool, names: &Names, spans: &mut Vec<Span>) {
    let text: String = run.iter().collect();
    let line_word = indented && !called && LINE_WORDS.contains(&text.as_str());
    if line_word || RESERVED_NAMES.contains(&text.as_str()) || MORE_KEYWORDS.contains(&text.as_str()) {
        push(spans, start..start + run.len(), Kind::Keyword);
        return;
    }
    let read = if called { format!("{text}(") } else { text };
    let Ok(tokens) = tokenize_with(&read, &names.variables, &names.functions) else {
        push(spans, start..start + run.len(), Kind::Plain);
        return;
    };
    // a token reaches the next one's position; the tokenizer's implicit `*` shares the next
    // token's position, so it's dropped and the letters go to that token (`xy`'s `y`)
    let mut at = 0;
    let tokens: Vec<_> = tokens.iter().filter(|t| !matches!(t.tok, Tok::Eof) && t.pos < run.len()).collect();
    let tokens: Vec<_> = tokens
        .iter()
        .enumerate()
        .filter(|&(n, t)| tokens.get(n + 1).is_none_or(|next| next.pos != t.pos))
        .map(|(_, t)| *t)
        .collect();
    for (n, token) in tokens.iter().enumerate() {
        let from = token.pos.max(at);
        let to = tokens.iter().skip(n + 1).map(|t| t.pos).find(|&p| p > from).unwrap_or(run.len());
        if to > from {
            push(spans, start + from..start + to, kind_of(&token.tok, names));
            at = to;
        }
    }
    if at < run.len() {
        push(spans, start + at..start + run.len(), Kind::Plain);
    }
}

fn kind_of(tok: &Tok, names: &Names) -> Kind {
    match tok {
        Tok::Number(_) | Tok::Constant(_) => Kind::Number,
        Tok::Variable(name) if names.variables.contains(name) => Kind::Name,
        Tok::Variable(_) => Kind::Variable,
        Tok::Function(_) => Kind::Function,
        Tok::UserFunction(_) => Kind::Name,
        Tok::Defined | Tok::In | Tok::NotIn => Kind::Keyword,
        Tok::Plus
        | Tok::Minus
        | Tok::Star
        | Tok::Slash
        | Tok::Caret
        | Tok::LParen
        | Tok::RParen
        | Tok::Comma
        | Tok::Pipe
        | Tok::Bang
        | Tok::LBrace
        | Tok::RBrace
        | Tok::LBracket
        | Tok::RBracket
        | Tok::Semicolon
        | Tok::Colon
        | Tok::MapsTo
        | Tok::Rel(_)
        | Tok::NotEq
        | Tok::Eof => Kind::Plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str, names: &Names) -> Vec<(String, Kind)> {
        let chars: Vec<char> = text.chars().collect();
        colorize(text, names, false, None)
            .into_iter()
            .map(|s| (chars[s.range].iter().collect(), s.kind))
            .collect()
    }

    fn names(variables: &[&str], functions: &[&str]) -> Names {
        Names {
            variables: variables.iter().map(|s| (*s).to_string()).collect(),
            functions: functions.iter().map(|s| (*s).to_string()).collect(),
        }
    }

    #[test]
    fn spans_cover_the_text_end_to_end() {
        for text in ["", "plot y = sin(x) + 2.5*a", "f(x) = (x+1)^2 {x != 0}", "# a note", "αβ ≤ 3"] {
            let n = text.chars().count();
            let spans = colorize(text, &names(&["a"], &["f"]), false, Some(2));
            let mut at = 0;
            for span in &spans {
                assert_eq!(span.range.start, at, "{text:?}");
                at = span.range.end;
            }
            assert_eq!(at, n, "{text:?}");
        }
    }

    #[test]
    fn numbers_functions_names_and_keywords() {
        let spans = kinds("plot sin(2*a)", &names(&["a"], &[]));
        assert!(spans.contains(&("plot".into(), Kind::Keyword)));
        assert!(spans.contains(&("sin".into(), Kind::Function)));
        assert!(spans.contains(&("2".into(), Kind::Number)));
        assert!(spans.contains(&("a".into(), Kind::Name)));
    }

    #[test]
    fn free_variables_and_user_functions() {
        let spans = kinds("f(x)", &names(&[], &["f"]));
        assert_eq!(spans[0], ("f".into(), Kind::Name));
        assert!(spans.contains(&("x".into(), Kind::Variable)));
    }

    #[test]
    fn a_run_of_letters_is_split_into_its_names() {
        let spans = kinds("sinx", &Names::default());
        assert_eq!(spans, vec![("sin".into(), Kind::Function), ("x".into(), Kind::Variable)]);
    }

    /// A Greek name is one variable, colored as one: no `e` in `theta` colored as a number.
    #[test]
    fn a_greek_name_is_one_variable() {
        let spans = kinds("sin(theta)", &Names::default());
        assert!(spans.contains(&("theta".into(), Kind::Variable)), "{spans:?}");
        let spans = kinds("alpha + beta + gamma(2)", &Names::default());
        assert!(spans.contains(&("alpha".into(), Kind::Variable)), "{spans:?}");
        assert!(spans.contains(&("beta".into(), Kind::Variable)), "{spans:?}");
        assert!(spans.contains(&("gamma".into(), Kind::Function)), "{spans:?}");
        let spans = kinds("theta", &names(&["theta"], &[]));
        assert_eq!(spans, vec![("theta".into(), Kind::Name)]);
    }

    #[test]
    fn decimals_are_one_number() {
        assert_eq!(kinds("3.14", &Names::default()), vec![("3.14".into(), Kind::Number)]);
        assert_eq!(kinds(".5", &Names::default()), vec![(".5".into(), Kind::Number)]);
    }

    #[test]
    fn brackets_are_colored_by_depth() {
        let spans = kinds("((x))", &Names::default());
        let depths: Vec<_> = spans
            .iter()
            .filter_map(|(_, k)| if let Kind::Bracket(d) = k { Some(*d) } else { None })
            .collect();
        assert_eq!(depths, vec![0, 1, 1, 0]);
    }

    #[test]
    fn deep_brackets_cycle() {
        let text = "(".repeat(6);
        let depths: Vec<u8> = kinds(&text, &Names::default())
            .iter()
            .filter_map(|(_, k)| if let Kind::Bracket(d) = k { Some(*d) } else { None })
            .collect();
        assert_eq!(depths, vec![0, 1, 2, 3, 0, 1]);
    }

    #[test]
    fn a_hash_line_is_a_comment() {
        assert_eq!(kinds("# plot x", &Names::default()), vec![("# plot x".into(), Kind::Comment)]);
    }

    #[test]
    fn nabla_is_a_keyword() {
        assert_eq!(kinds("nabla", &Names::default()), vec![("nabla".into(), Kind::Keyword)]);
    }

    #[test]
    fn the_error_position_is_underlined() {
        let text = "2 + * 3";
        let spans = colorize(text, &Names::default(), false, Some(4));
        let marked: Vec<_> = spans.iter().filter(|s| s.underline).collect();
        assert_eq!(marked.len(), 1);
        assert_eq!(marked[0].range, 4..5);
    }

    #[test]
    fn an_error_in_a_word_underlines_the_word() {
        let spans = colorize("1 + sin", &Names::default(), false, Some(5));
        let marked: Vec<_> = spans.iter().filter(|s| s.underline).collect();
        assert_eq!(marked.len(), 1);
        assert_eq!(marked[0].range, 4..7);
    }

    #[test]
    fn an_error_past_the_end_underlines_the_last_character() {
        let spans = colorize("2 +", &Names::default(), false, Some(9));
        assert!(spans.last().is_some_and(|s| s.underline && s.range == (2..3)));
    }

    /// The words of a drawing line are keywords there (`points` was π·n·t·s), and only
    /// there, and not when called: `dot(F, G)` is a function.
    #[test]
    fn a_drawing_lines_words_are_keywords() {
        let indented = |text: &str| -> Vec<(String, Kind)> {
            let chars: Vec<char> = text.chars().collect();
            colorize(text, &Names::default(), true, None)
                .into_iter()
                .filter(|s| s.kind != Kind::Plain)
                .map(|s| (chars[s.range].iter().collect(), s.kind))
                .collect()
        };
        let keywords = |text: &str| indented(text).iter().all(|(_, k)| *k == Kind::Keyword);
        assert!(keywords("critical points"));
        assert!(keywords("extrema on"));
        assert!(keywords("particles speed trails method euler phase"));
        assert!(keywords("arrows normed density"));
        assert_eq!(indented("plot dot(x, y)")[1], ("dot".to_string(), Kind::Function));
        // on a row, `points` is still read as a formula
        assert!(!kinds("points", &Names::default()).iter().any(|(_, k)| *k == Kind::Keyword));
    }
}
