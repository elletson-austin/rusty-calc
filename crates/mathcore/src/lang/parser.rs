//! Tokens → what was written (`Syntax`), by precedence climbing. Reading only: names
//! are looked up and operations worked out afterwards, by `work_out` (O2a).
//!
//! Precedence, loosest to tightest:
//!
//! ```text
//! + -        left-associative
//! * /        left-associative (implicit multiplication too: 2x)
//! unary -    so -x^2 means -(x^2), like on paper
//! ^          right-associative: 2^3^2 = 2^(3^2)
//! ```

use std::collections::BTreeSet;

use crate::lang::analysis::MAX_PIECES;
use crate::lang::error::{MathError, Result};
use crate::lang::expr::{BinOp, MAX_DEPTH};
use crate::lang::syntax::{MAX_MATRIX, Syntax, SyntaxCondition};
use crate::lang::tokenizer::{Tok, Token, tokenize_with};

pub(crate) const TOO_DEEP: &str = "Expression is nested too deeply";

const CONDITION_USAGE: &str = "a condition in braces compares with <, ≤, >, ≥ or ≠, says defined, or names a set: {x ≠ 0}, {0 < x ≤ 1}, {n in Z}";
/// After `in` (C4c): the one set a condition names so far.
const SET_USAGE: &str = "the set after 'in' is Z (or ℤ), the whole numbers: {n in Z}";
/// A piece of a piecewise function with no colon, or braces with no piece (7d).
const PIECEWISE_USAGE: &str = "a piecewise function is written {x < 0: -x, x}: a condition, a colon and a value for each piece, and a last value for everywhere else";
/// A colon in braces after a value (conditions there, 7d).
const AFTER_A_VALUE: &str =
    "braces after a value are conditions; a piecewise function starts where a value starts: {x < 0: -x, x}";
/// The levels a piecewise function's braces count as, besides the operand level they sit at.
const PIECEWISE_LEVELS: usize = 2;
/// The most conditions one expression may have written after it.
const MAX_CONDITIONS: usize = 32;
/// The most comparisons in one chain (`a < b < c` is two).
const MAX_CHAIN: usize = 8;

/// The longest text `parse` reads. Far beyond anything typed, and it keeps a pasted
/// megabyte from freezing the app while it's tokenized.
pub const MAX_LENGTH: usize = 10_000;

/// Reads `text` into what was written. `variables` and `functions` are the defined names
/// (and parameters) the tokenizer reads as one word: `ab` is the name `ab` when it's
/// defined, and `a*b` when it isn't.
pub fn read(text: &str, variables: &BTreeSet<String>, functions: &BTreeSet<String>) -> Result<Syntax> {
    if text.trim().is_empty() {
        return Err(MathError::at("Empty expression", 0));
    }
    if text.len() > MAX_LENGTH && text.chars().count() > MAX_LENGTH {
        return Err(MathError::new(format!("Expression is too long (more than {MAX_LENGTH} characters)")));
    }
    let tokens = tokenize_with(text, variables, functions)?;
    let mut parser = Parser { tokens, pos: 0, depth: 0 };
    let syntax = parser.expression()?;
    let current = parser.current();
    if current.tok != Tok::Eof {
        return Err(MathError::at(format!("Unexpected '{}'", current.tok), current.pos));
    }
    Ok(syntax)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    depth: usize,
}

fn binary_op(tok: &Tok) -> Option<BinOp> {
    match tok {
        Tok::Plus => Some(BinOp::Add),
        Tok::Minus => Some(BinOp::Sub),
        Tok::Star => Some(BinOp::Mul),
        Tok::Slash => Some(BinOp::Div),
        _ => None,
    }
}

fn describe(tok: &Tok) -> String {
    match tok {
        Tok::Eof => "end of input".to_string(),
        other => format!("'{other}'"),
    }
}

impl Parser {
    fn current(&self) -> &Token {
        // the tokenizer always ends with Eof, and nothing advances past it
        &self.tokens[self.pos]
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if token.tok != Tok::Eof {
            self.pos += 1;
        }
        token
    }

    fn eat(&mut self, expected: Tok) -> Result<()> {
        let current = self.current();
        if current.tok != expected {
            return Err(MathError::at(
                format!("Expected '{expected}', found {}", describe(&current.tok)),
                current.pos,
            ));
        }
        self.advance();
        Ok(())
    }

    /// A whole expression: a sum, then any conditions in braces (`x {x ≠ 0}{y > 0}`).
    fn expression(&mut self) -> Result<Syntax> {
        // every level of nesting passes through here: the frame stays small, and the
        // conditions are read in their own (`with_conditions`)
        let value = self.binary(0)?;
        self.with_conditions(value)
    }

    /// `value` and the `{…}` groups after it, if there are any.
    #[inline(never)]
    fn with_conditions(&mut self, value: Syntax) -> Result<Syntax> {
        if self.current().tok != Tok::LBrace {
            return Ok(value);
        }
        let mut conditions = Vec::new();
        while self.current().tok == Tok::LBrace {
            let brace = self.advance();
            if conditions.len() >= MAX_CONDITIONS {
                return Err(MathError::at(format!("at most {MAX_CONDITIONS} conditions"), brace.pos));
            }
            conditions.push(self.condition()?);
            if self.current().tok == Tok::Colon {
                return Err(MathError::at(AFTER_A_VALUE, self.current().pos));
            }
            self.eat(Tok::RBrace)?;
        }
        Ok(Syntax::Guarded(Box::new(value), conditions))
    }

    /// A piecewise function, from its `{`: `{x < 0: -x, x}`, pieces of a condition, a colon
    /// and a value, and an optional last value with no condition (7d). Braces where a value
    /// starts are this; braces after a value are conditions (`with_conditions`). The frames
    /// on the recursion's path (this one, `piece`) hold little: the rest is in helpers.
    #[inline(never)]
    fn piecewise(&mut self) -> Result<Syntax> {
        let brace = self.open_brace()?;
        let mut pieces = Vec::new();
        let mut otherwise = None;
        loop {
            self.piece(&mut pieces, &mut otherwise, brace)?;
            if otherwise.is_some() || !self.comma() {
                break;
            }
        }
        self.finish_piecewise(pieces, otherwise, brace)
    }

    /// One item of a piecewise function, added to `pieces` (or made the `otherwise`): a
    /// condition, a colon and a value, or a last value.
    #[inline(never)]
    fn piece(
        &mut self,
        pieces: &mut Vec<(SyntaxCondition, Syntax)>,
        otherwise: &mut Option<Box<Syntax>>,
        brace: usize,
    ) -> Result<()> {
        let first = self.binary(0)?;
        if matches!(self.current().tok, Tok::Comma | Tok::RBrace | Tok::LBrace) {
            // a value with no condition is the last one: what holds when no condition does
            *otherwise = Some(Box::new(self.with_conditions(first)?));
            return Ok(());
        }
        self.check_piece_count(pieces.len(), brace)?;
        let condition = self.condition_and_colon(first)?;
        let value = self.expression()?;
        add_piece(pieces, condition, value);
        Ok(())
    }

    /// A piece's condition, after its first expression, and the `:` after it.
    #[inline(never)]
    fn condition_and_colon(&mut self, first: Syntax) -> Result<Box<SyntaxCondition>> {
        let condition = self.condition_after(first)?;
        if self.current().tok != Tok::Colon {
            return Err(MathError::at(PIECEWISE_USAGE, self.current().pos));
        }
        self.advance();
        Ok(Box::new(condition))
    }

    /// The `{` of a piecewise function, read: where it is. It counts as `PIECEWISE_LEVELS`
    /// more levels: its frames on the recursion's path are heavier than a parenthesis's
    /// (~5 KB a level in a debug build against ~3 KB), and the deepest parse must fit half
    /// the stack. `finish_piecewise` gives them back.
    #[inline(never)]
    fn open_brace(&mut self) -> Result<usize> {
        let brace = self.advance();
        self.depth += PIECEWISE_LEVELS;
        if self.depth > MAX_DEPTH {
            return Err(too_deep(brace.pos));
        }
        Ok(brace.pos)
    }

    /// A comma, read if it's next.
    #[inline(never)]
    fn comma(&mut self) -> bool {
        let comma = self.current().tok == Tok::Comma;
        if comma {
            self.advance();
        }
        comma
    }

    #[inline(never)]
    fn check_piece_count(&self, so_far: usize, brace: usize) -> Result<()> {
        if so_far >= MAX_PIECES {
            return Err(MathError::at(format!("at most {MAX_PIECES} pieces in braces"), brace));
        }
        Ok(())
    }

    /// The closing `}`, and the piecewise function itself.
    #[inline(never)]
    fn finish_piecewise(
        &mut self,
        pieces: Vec<(SyntaxCondition, Syntax)>,
        otherwise: Option<Box<Syntax>>,
        brace: usize,
    ) -> Result<Syntax> {
        self.eat(Tok::RBrace)?;
        self.depth -= PIECEWISE_LEVELS;
        if pieces.is_empty() {
            return Err(MathError::at(PIECEWISE_USAGE, brace));
        }
        Ok(Syntax::Piecewise { pieces, otherwise })
    }

    /// The inside of `{…}`: `a ≠ b`, `e defined`, or a chain like `-1 ≤ x < 1`.
    #[inline(never)]
    fn condition(&mut self) -> Result<SyntaxCondition> {
        let first = self.binary(0)?;
        self.condition_after(first)
    }

    /// The rest of a condition, after its first expression.
    #[inline(never)]
    fn condition_after(&mut self, first: Syntax) -> Result<SyntaxCondition> {
        let current = self.current().clone();
        match current.tok {
            Tok::NotEq => {
                self.advance();
                let other = self.binary(0)?;
                Ok(SyntaxCondition::NotEqual(first, other))
            }
            Tok::Defined => {
                self.advance();
                Ok(SyntaxCondition::Defined(first))
            }
            Tok::In | Tok::NotIn => {
                let negated = current.tok == Tok::NotIn;
                self.advance();
                let set = self.advance();
                match &set.tok {
                    Tok::Variable(name) if name == "Z" || name == "ℤ" => Ok(if negated {
                        SyntaxCondition::NotInteger(first)
                    } else {
                        SyntaxCondition::Integer(first)
                    }),
                    _ => Err(MathError::at(SET_USAGE, set.pos)),
                }
            }
            Tok::Rel(_) => {
                let (mut sides, mut ops) = (vec![first], Vec::new());
                while let Tok::Rel(rel) = self.current().tok {
                    let at = self.advance();
                    if ops.len() >= MAX_CHAIN {
                        return Err(MathError::at(
                            format!("at most {MAX_CHAIN} comparisons in a row"),
                            at.pos,
                        ));
                    }
                    ops.push(rel);
                    sides.push(self.binary(0)?);
                }
                Ok(SyntaxCondition::Compare { sides, ops })
            }
            _ => Err(MathError::at(CONDITION_USAGE, current.pos)),
        }
    }

    // The functions below are the path every level of nesting takes: `expression` →
    // `binary` → `operand` → `primary` → `expression`. In a debug build each frame holds
    // every local and temporary of its function, so they hold only what the recursion
    // needs: one call that recurses, then a tail call (`chain`, `after_primary`,
    // `with_conditions`) that runs after it returns. Other work is in out-of-line helpers
    // that return before it recurses. (O2: seven frames and 8.7 KB per level, which left
    // the deepest parse ~833 KB of the 1 MB stack, became four and ~3.2 KB: ~320 KB.
    // tests/stress.rs parses the deepest of each shape on half the stack.)

    fn binary(&mut self, min_prec: u8) -> Result<Syntax> {
        let left = self.operand()?;
        self.chain(left, min_prec)
    }

    /// `left` and the operators after it that bind at least as tightly as `min_prec`, each
    /// with its right side. Out of `binary`'s frame, which every level of nesting takes;
    /// this one only operator chains do.
    #[inline(never)]
    fn chain(&mut self, mut left: Syntax, min_prec: u8) -> Result<Syntax> {
        // Each operator in a chain like x+x+x adds a level to the tree, and whatever is
        // parsed next sits below all of them, so `depth` counts them too. (An error ends the
        // whole parse, so it doesn't matter that `depth` isn't restored then.)
        let mut chain = 0;
        while let Some(op) = self.operator(min_prec)? {
            chain += 1;
            let right = self.binary(op.precedence() + 1)?;
            left = Syntax::bin(op, left, right);
        }
        self.depth -= chain;
        Ok(left)
    }

    /// The binary operator next, if it binds at least as tightly as `min_prec`: read, and
    /// counted as a level.
    #[inline(never)]
    fn operator(&mut self, min_prec: u8) -> Result<Option<BinOp>> {
        let Some(op) = binary_op(&self.current().tok).filter(|op| op.precedence() >= min_prec) else {
            return Ok(None);
        };
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            // stop now: even building (and later freeing) a deeper tree recurses too deep
            return Err(too_deep(self.current().pos));
        }
        self.advance();
        Ok(Some(op))
    }

    /// Signs, a primary, an optional `!`, and an optional `^` with its exponent: unary minus
    /// is looser than `^` (-x^2 is -(x^2)) and `^` is right-associative (2^3^2 = 2^(3^2));
    /// the exponent is an operand, so 2^-x works.
    fn operand(&mut self) -> Result<Syntax> {
        let (levels, negations) = self.signs()?;
        let base = self.primary()?;
        self.after_primary(base, levels, negations)
    }

    /// The rest of an operand after its primary: `!`, `^` and its exponent, the signs.
    /// Out of `operand`'s frame, which every level of nesting takes; this one only
    /// exponents do.
    #[inline(never)]
    fn after_primary(&mut self, base: Syntax, levels: usize, negations: usize) -> Result<Syntax> {
        let base = self.entries(base)?;
        let base = self.factorial(base)?;
        let value = if self.current().tok == Tok::Caret { self.power(base)? } else { base };
        self.depth -= levels;
        Ok(negated(value, negations))
    }

    /// `base ^ exponent`, after the `^`.
    fn power(&mut self, base: Syntax) -> Result<Syntax> {
        self.advance();
        let exponent = self.operand()?;
        Ok(Syntax::Bin(BinOp::Pow, Box::new(base), Box::new(exponent)))
    }

    /// The `+` and `-` signs in front of an operand, read. Each is a level, and so is the
    /// operand: the levels counted, and how many signs are `-`.
    #[inline(never)]
    fn signs(&mut self) -> Result<(usize, usize)> {
        let (mut levels, mut negations) = (0, 0);
        loop {
            levels += 1;
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                return Err(too_deep(self.current().pos));
            }
            match self.current().tok {
                Tok::Plus => {}
                Tok::Minus => negations += 1,
                _ => return Ok((levels, negations)),
            }
            self.advance();
        }
    }

    /// A matrix from its `[`: `[[1, 2], [3, 4]]` (nested rows) or `[1, 2; 3, 4]` (rows ended
    /// by `;`). The entries are expressions of their own (Step 9d). Without inner brackets
    /// or a `;` it is a list, kept free for later (decision 2): an error saying how to write
    /// a row.
    #[inline(never)]
    fn matrix(&mut self) -> Result<Syntax> {
        let open = self.advance();
        let rows = if self.current().tok == Tok::LBracket {
            self.nested_rows()?
        } else {
            self.semicolon_rows(open.pos)?
        };
        let width = rows[0].len();
        if let Some(index) = rows.iter().position(|row| row.len() != width) {
            return Err(MathError::at(
                format!(
                    "the rows of a matrix are the same length: row 1 has {width} entries and row {} has {}",
                    index + 1,
                    rows[index].len()
                ),
                open.pos,
            ));
        }
        Ok(Syntax::Matrix(rows))
    }

    /// The rows of `[[1, 2], [3, 4]]`, after the outer `[` and through the closing `]`.
    #[inline(never)]
    fn nested_rows(&mut self) -> Result<Vec<Vec<Syntax>>> {
        let mut rows = Vec::new();
        loop {
            self.eat(Tok::LBracket)?;
            let mut row = Vec::new();
            loop {
                self.check_matrix_size(rows.len() + 1, row.len() + 1)?;
                row.push(self.expression()?);
                if self.current().tok != Tok::Comma {
                    break;
                }
                self.advance();
            }
            self.eat(Tok::RBracket)?;
            rows.push(row);
            if self.current().tok != Tok::Comma {
                break;
            }
            self.advance();
        }
        self.eat(Tok::RBracket)?;
        Ok(rows)
    }

    /// The rows of `[1, 2; 3, 4]`, through the closing `]`. A matrix has a `;` (`[1, 2, 3;]`
    /// is one row); without one the text is a list.
    #[inline(never)]
    fn semicolon_rows(&mut self, open: usize) -> Result<Vec<Vec<Syntax>>> {
        let mut rows = Vec::new();
        let mut row = Vec::new();
        let mut semicolons = false;
        loop {
            self.check_matrix_size(rows.len() + 1, row.len() + 1)?;
            row.push(self.expression()?);
            let next = self.current().tok.clone();
            match next {
                Tok::Comma => {
                    self.advance();
                }
                Tok::Semicolon => {
                    self.advance();
                    semicolons = true;
                    rows.push(std::mem::take(&mut row));
                    if self.current().tok == Tok::RBracket {
                        break;
                    }
                }
                Tok::RBracket => break,
                other => {
                    return Err(MathError::at(
                        format!("Expected ',', ';' or ']' in a matrix, found {}", describe(&other)),
                        self.current().pos,
                    ));
                }
            }
        }
        if !row.is_empty() {
            rows.push(row);
        }
        self.eat(Tok::RBracket)?;
        if !semicolons {
            return Err(MathError::at(
                "square brackets are for matrices: a row is written [[1, 2, 3]] or [1, 2, 3;], \
                 and a point (1, 2, 3) or vector vector(1, 2, 3) uses parentheses",
                open,
            ));
        }
        Ok(rows)
    }

    /// An error when a matrix would pass `MAX_MATRIX` rows or columns.
    fn check_matrix_size(&self, rows: usize, columns: usize) -> Result<()> {
        if rows > MAX_MATRIX || columns > MAX_MATRIX {
            return Err(MathError::at(
                format!("a matrix has at most {MAX_MATRIX} rows and {MAX_MATRIX} columns"),
                self.current().pos,
            ));
        }
        Ok(())
    }

    /// `base[row, column]`, an entry of a matrix, if `[` follows (counted from 1). One only.
    #[inline(never)]
    fn entries(&mut self, base: Syntax) -> Result<Syntax> {
        if self.current().tok != Tok::LBracket {
            return Ok(base);
        }
        let open = self.advance();
        let row = self.entry_index()?;
        self.eat(Tok::Comma)?;
        let column = self.entry_index()?;
        self.eat(Tok::RBracket)?;
        Ok(Syntax::Entry { matrix: Box::new(base), row, column, pos: open.pos })
    }

    /// A row or column number inside `A[…]`: a whole number from 1 to `MAX_MATRIX`.
    fn entry_index(&mut self) -> Result<usize> {
        let token = self.advance();
        if let Tok::Number(n) = &token.tok {
            let k = n.to_f64();
            if k.fract() == 0.0 && (1.0..=MAX_MATRIX as f64).contains(&k) {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a whole number from 1 to 8"
                )]
                return Ok(k as usize);
            }
            return Err(MathError::at(
                format!("an entry's row and column are whole numbers from 1 to {MAX_MATRIX}"),
                token.pos,
            ));
        }
        Err(MathError::at("an entry is written A[row, column], like A[1, 2]", token.pos))
    }

    /// `operand` with an optional `!` after it: `5!`, `(x + 1)!`. At most one: `x!!` is
    /// usually the double factorial, which this isn't, so it's refused.
    #[inline(never)]
    fn factorial(&mut self, operand: Syntax) -> Result<Syntax> {
        if self.current().tok != Tok::Bang {
            return Ok(operand);
        }
        let bang = self.advance();
        if self.current().tok == Tok::Bang {
            let message =
                "x!! (the double factorial) isn't supported; for a factorial of a factorial, write (x!)!";
            return Err(MathError::at(message, self.current().pos));
        }
        // the factorial is a level above its operand: counted like any other
        if self.depth + 1 > MAX_DEPTH {
            return Err(too_deep(bang.pos));
        }
        Ok(Syntax::Factorial(Box::new(operand)))
    }

    /// A number or a name, or something with expressions inside: a call's arguments,
    /// `(…)` or `|…|`.
    fn primary(&mut self) -> Result<Syntax> {
        if self.current().tok == Tok::LBrace {
            return self.piecewise();
        }
        if self.current().tok == Tok::LBracket {
            return self.matrix();
        }
        let opening = match self.opening()? {
            Opened::Leaf(leaf) => return Ok(leaf),
            Opened::Inside(opening) => opening,
        };
        let mut inside = vec![self.expression()?];
        while self.more_arguments(&opening) {
            inside.push(self.expression()?);
        }
        self.close(opening, inside)
    }

    /// The next token read as a leaf, or as the opening of something with expressions
    /// inside (a call's `(` is read too).
    #[inline(never)]
    fn opening(&mut self) -> Result<Opened> {
        let token = self.advance();
        let opening = match token.tok {
            Tok::Number(value) => return Ok(Opened::Leaf(Syntax::Num(value))),
            Tok::Constant(c) => return Ok(Opened::Leaf(Syntax::Const(c))),
            Tok::Variable(name) => return Ok(Opened::Leaf(Syntax::Name { name, pos: token.pos })),
            Tok::Function(name) => Opening::Call { name: name.to_string(), user: false, pos: token.pos },
            Tok::UserFunction(name) => Opening::Call { name, user: true, pos: token.pos },
            Tok::LParen => Opening::Parenthesis,
            Tok::Pipe => Opening::Abs,
            other => return Err(MathError::at(format!("Unexpected {}", describe(&other)), token.pos)),
        };
        if let Opening::Call { .. } = opening {
            self.eat(Tok::LParen)?;
        }
        Ok(Opened::Inside(opening))
    }

    /// Whether a comma comes next in a call's arguments (read if so).
    #[inline(never)]
    fn more_arguments(&mut self, opening: &Opening) -> bool {
        let more = matches!(opening, Opening::Call { .. } | Opening::Parenthesis)
            && self.current().tok == Tok::Comma;
        if more {
            self.advance();
        }
        more
    }

    /// The closing `)` or `|`, read, and what was inside put together.
    #[inline(never)]
    fn close(&mut self, opening: Opening, mut inside: Vec<Syntax>) -> Result<Syntax> {
        match opening {
            Opening::Call { name, user, pos } => {
                self.eat(Tok::RParen)?;
                Ok(if user {
                    Syntax::UserCall { name, args: inside, pos }
                } else {
                    Syntax::Call { name, args: inside, pos }
                })
            }
            Opening::Parenthesis => {
                self.eat(Tok::RParen)?;
                // `(a, b)` is a point (Step 9c); `(a)` is just `a`
                if inside.len() > 1 {
                    return Ok(Syntax::Tuple(inside));
                }
                Ok(inside.pop().expect("one expression inside parentheses"))
            }
            Opening::Abs => {
                // |expr| is abs(expr)
                self.eat(Tok::Pipe)?;
                Ok(Syntax::Abs(Box::new(inside.pop().expect("one expression inside |…|"))))
            }
        }
    }
}

/// `pieces` and one more. Out of line: the pair is ~200 bytes, and a frame on the
/// recursion's path pays for every copy of it in a debug build.
#[inline(never)]
#[allow(
    clippy::boxed_local,
    reason = "a box passes a pointer; the condition by value is a 128-byte copy in the caller's frame"
)]
fn add_piece(pieces: &mut Vec<(SyntaxCondition, Syntax)>, condition: Box<SyntaxCondition>, value: Syntax) {
    pieces.push((*condition, value));
}

/// What `opening` read: a whole leaf, or the start of something with expressions inside.
enum Opened {
    Leaf(Syntax),
    Inside(Opening),
}

/// Something with expressions inside, opened: a call (its `(` read), `(` or `|`.
enum Opening {
    Call { name: String, user: bool, pos: usize },
    Parenthesis,
    Abs,
}

/// `value` under `count` minus signs.
#[inline(never)]
fn negated(mut value: Syntax, count: usize) -> Syntax {
    for _ in 0..count {
        value = Syntax::Neg(Box::new(value));
    }
    value
}

/// "nested too deeply", at `pos`. Out of line and cold: the recursive frames that check
/// the depth stay small without the formatting in them.
#[cold]
#[inline(never)]
pub(crate) fn too_deep(pos: usize) -> MathError {
    MathError::at(format!("{TOO_DEEP} (more than {MAX_DEPTH} levels)"), pos)
}
