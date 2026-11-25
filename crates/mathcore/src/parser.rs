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

use crate::error::{MathError, Result};
use crate::expr::{BinOp, MAX_DEPTH};
use crate::syntax::{Syntax, SyntaxCondition};
use crate::tokenizer::{Tok, Token, tokenize_with};

pub(crate) const TOO_DEEP: &str = "Expression is nested too deeply";

const CONDITION_USAGE: &str =
    "a condition in braces compares with <, ≤, >, ≥ or ≠, or says defined: {x ≠ 0}, {0 < x ≤ 1}";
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
pub(crate) fn read(text: &str, variables: &BTreeSet<String>, functions: &BTreeSet<String>) -> Result<Syntax> {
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
        if self.current().tok != Tok::LBrace {
            return Ok(value);
        }
        self.with_conditions(value)
    }

    /// `value` and the `{…}` groups after it.
    #[inline(never)]
    fn with_conditions(&mut self, value: Syntax) -> Result<Syntax> {
        let mut conditions = Vec::new();
        while self.current().tok == Tok::LBrace {
            let brace = self.advance();
            if conditions.len() >= MAX_CONDITIONS {
                return Err(MathError::at(format!("at most {MAX_CONDITIONS} conditions"), brace.pos));
            }
            conditions.push(self.condition()?);
            self.eat(Tok::RBrace)?;
        }
        Ok(Syntax::Guarded(Box::new(value), conditions))
    }

    /// The inside of `{…}`: `a ≠ b`, `e defined`, or a chain like `-1 ≤ x < 1`.
    #[inline(never)]
    fn condition(&mut self) -> Result<SyntaxCondition> {
        let first = self.binary(0)?;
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

    /// `a, b, c)`: comma-separated arguments and the closing parenthesis.
    fn arguments(&mut self) -> Result<Vec<Syntax>> {
        let mut args = vec![self.expression()?];
        while self.current().tok == Tok::Comma {
            self.advance();
            args.push(self.expression()?);
        }
        self.eat(Tok::RParen)?;
        Ok(args)
    }

    fn binary(&mut self, min_prec: u8) -> Result<Syntax> {
        let mut left = self.unary()?;
        // Each operator in a chain like x+x+x adds a level to the tree, and whatever is
        // parsed next sits below all of them, so `depth` counts them too. (An error ends the
        // whole parse, so it doesn't matter that `depth` isn't restored then.)
        let mut chain = 0;
        while let Some(op) = binary_op(&self.current().tok)
            && op.precedence() >= min_prec
        {
            chain += 1;
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                // stop now: even building (and later freeing) a deeper tree recurses too deep
                return Err(too_deep(self.current().pos));
            }
            self.advance();
            let right = self.binary(op.precedence() + 1)?;
            left = Syntax::Bin(op, Box::new(left), Box::new(right));
        }
        self.depth -= chain;
        Ok(left)
    }

    fn unary(&mut self) -> Result<Syntax> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(too_deep(self.current().pos));
        }
        let result = match self.current().tok {
            Tok::Plus => {
                self.advance();
                self.unary()
            }
            Tok::Minus => {
                self.advance();
                self.unary().map(|operand| Syntax::Neg(Box::new(operand)))
            }
            _ => self.power(),
        };
        self.depth -= 1;
        result
    }

    fn power(&mut self) -> Result<Syntax> {
        let base = self.postfix()?;
        if self.current().tok == Tok::Caret {
            self.advance();
            let exponent = self.unary()?; // allows 2^-x, and makes 2^3^2 right-associative
            return Ok(Syntax::Bin(BinOp::Pow, Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    /// A primary with an optional `!` after it: `5!`, `(x + 1)!`. At most one: `x!!` is
    /// usually the double factorial, which this isn't, so it's refused.
    fn postfix(&mut self) -> Result<Syntax> {
        let operand = self.primary()?;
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

    fn primary(&mut self) -> Result<Syntax> {
        let token = self.advance();
        match token.tok {
            Tok::Number(value) => Ok(Syntax::Num(value)),
            Tok::Constant(c) => Ok(Syntax::Const(c)),
            Tok::Variable(name) => Ok(Syntax::Name { name, pos: token.pos }),
            Tok::Function(name) => {
                self.eat(Tok::LParen)?;
                let args = self.arguments()?;
                Ok(Syntax::Call { name: name.to_string(), args, pos: token.pos })
            }
            Tok::UserFunction(name) => {
                self.eat(Tok::LParen)?;
                let args = self.arguments()?;
                Ok(Syntax::UserCall { name, args, pos: token.pos })
            }
            Tok::LParen => {
                let inner = self.expression()?;
                self.eat(Tok::RParen)?;
                Ok(inner)
            }
            Tok::Pipe => {
                // |expr| is abs(expr)
                let inner = self.expression()?;
                self.eat(Tok::Pipe)?;
                Ok(Syntax::Abs(Box::new(inner)))
            }
            other => Err(MathError::at(format!("Unexpected {}", describe(&other)), token.pos)),
        }
    }
}

/// "nested too deeply", at `pos`. Out of line and cold: the recursive frames that check
/// the depth stay small without the formatting in them.
#[cold]
#[inline(never)]
pub(crate) fn too_deep(pos: usize) -> MathError {
    MathError::at(format!("{TOO_DEEP} (more than {MAX_DEPTH} levels)"), pos)
}
