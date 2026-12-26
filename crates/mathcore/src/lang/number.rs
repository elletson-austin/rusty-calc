//! The numbers in expressions: exact or approximate (docs/design/cas/c1-canon.md, C1b).
//!
//! An exact number is a fraction (`Rational`): typed decimals are exact (`0.1` is 1/10), and
//! so is arithmetic on exact numbers. An approximate number is an f64: what `approx(…)`
//! makes, a literal too large or small to be a fraction (`1e300`), and an exact result
//! that overflowed. Anything combined with an approximate number is approximate, as in
//! Mathematica, Maple, SymPy and Maxima. Plotting doesn't care: `compile` turns every
//! number into an f64 once.

use std::cmp::Ordering;
use std::fmt;

use crate::exact::{Integer, Rational};
use crate::lang::expr::{BinOp, format_number};

/// Equality and order are total, so canonical forms can use numbers in map keys: exact
/// numbers by value, then approximate ones by value (0 and -0 are equal). An exact 1/10 and
/// approx(0.1) are different numbers.
#[derive(Debug, Clone)]
pub enum Number {
    Exact(Rational),
    /// Always finite.
    Approx(f64),
}

impl Ord for Number {
    fn cmp(&self, other: &Number) -> Ordering {
        match (self, other) {
            (Number::Exact(p), Number::Exact(q)) => p.cmp(q),
            // adding 0.0 turns -0 into 0
            (Number::Approx(x), Number::Approx(y)) => (x + 0.0).total_cmp(&(y + 0.0)),
            (Number::Exact(_), Number::Approx(_)) => Ordering::Less,
            (Number::Approx(_), Number::Exact(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Number) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Number) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Number {}

impl Number {
    /// An exact whole number.
    #[must_use]
    pub fn int(n: i64) -> Number {
        Number::Exact(Rational::from(Integer::from(n)))
    }

    /// A number literal as the tokenizer reads it (`3`, `0.1`, `.5`, `3e2`): exact, digit
    /// for digit, unless it's too large or small to be a fraction (then approximate).
    /// `None` when even an f64 can't hold it (`1e400`).
    #[must_use]
    pub fn literal(text: &str) -> Option<Number> {
        if let Some(exact) = Rational::from_decimal(text) {
            return Some(Number::Exact(exact));
        }
        let value: f64 = text.parse().ok()?;
        value.is_finite().then_some(Number::Approx(value))
    }

    /// An f64 from outside the CAS (a slider's value, a point's coordinate): exact as the
    /// decimal it prints as, or approximate when that decimal doesn't fit (or it isn't
    /// finite, which callers check first).
    pub fn from_f64(x: f64) -> Number {
        Rational::from_f64(x).map_or(Number::Approx(x), Number::Exact)
    }

    /// The nearest f64: infinite for an exact number past f64's range (2^2000), which
    /// `approximate` and `fold` refuse.
    #[must_use]
    pub fn to_f64(&self) -> f64 {
        match self {
            Number::Exact(q) => q.to_f64(),
            Number::Approx(x) => *x,
        }
    }

    #[must_use]
    pub fn is_exact(&self) -> bool {
        matches!(self, Number::Exact(_))
    }

    /// The same value, marked approximate; `None` for an exact number past f64's range
    /// (an approximate number is always finite).
    #[must_use]
    pub fn approximate(&self) -> Option<Number> {
        let x = self.to_f64();
        x.is_finite().then_some(Number::Approx(x))
    }

    /// Exactly the whole number `n` (an approximate number never is).
    #[must_use]
    pub fn is_int(&self, n: i64) -> bool {
        matches!(self, Number::Exact(q) if q.is_integer() && *q.numer() == Integer::from(n))
    }

    /// The whole number this is, if it's exact and whole.
    #[must_use]
    pub fn exact_integer(&self) -> Option<Integer> {
        match self {
            Number::Exact(q) => q.to_integer(),
            Number::Approx(_) => None,
        }
    }

    #[must_use]
    pub fn is_negative(&self) -> bool {
        match self {
            Number::Exact(q) => q.signum() < 0,
            Number::Approx(x) => *x < 0.0,
        }
    }

    /// `a op b` worked out, or `None` when it stays written out: undefined (dividing by
    /// zero, 0 to a negative power, a negative number to a fractional power), an exact
    /// power that isn't a fraction (2^0.5) or is past the bound (2^100000, still exact as
    /// written). Other exact results past the bound turn approximate.
    pub fn fold(op: BinOp, a: &Number, b: &Number) -> Option<Number> {
        let (Number::Exact(p), Number::Exact(q)) = (a, b) else {
            return fold_f64(op, a.to_f64(), b.to_f64()).map(Number::Approx);
        };
        let exact = match op {
            BinOp::Add => p.checked_add(q),
            BinOp::Sub => p.checked_sub(q),
            BinOp::Mul => p.checked_mul(q),
            BinOp::Div if q.is_zero() => return None,
            BinOp::Div => p.checked_div(q),
            BinOp::Pow => {
                // a fractional power is exact when the base is a perfect power of the
                // denominator: 16^(1/4) = 2, (8/27)^(2/3) = 4/9; any other one stays written
                let Some(k) = q.to_integer() else { return exact_root_power(p, q).map(Number::Exact) };
                let power = match k.to_i64().and_then(|k| i32::try_from(k).ok()) {
                    Some(k) => p.pow(k),
                    None => unit_power(p, &k),
                };
                return power.map(Number::Exact);
            }
        };
        match exact {
            Some(r) => Some(Number::Exact(r)),
            None => fold_f64(op, p.to_f64(), q.to_f64()).map(Number::Approx),
        }
    }

    /// An exact number that isn't whole, written as its fraction (`3/2`, not `1.5`): how it
    /// prints where a decimal would read as a measurement, in an exponent or a logarithm.
    #[must_use]
    pub fn fraction_text(&self) -> Option<String> {
        match self {
            Number::Exact(q) if !q.is_integer() => Some(q.to_string()),
            Number::Exact(_) | Number::Approx(_) => None,
        }
    }

    /// Whether this prints with a `/` (`1/3`), so it needs parentheses where a division
    /// would.
    pub(crate) fn prints_as_fraction(&self) -> bool {
        matches!(self, Number::Exact(q) if !q.is_integer() && decimal(q).is_none())
    }
}

/// p^(a/b) for a non-negative p that is a perfect bth power: (p^(1/b))^a. `None` for a
/// negative p (its real root isn't what the evaluator gives), a root that isn't exact or a
/// denominator past `u32`.
fn exact_root_power(p: &Rational, q: &Rational) -> Option<Rational> {
    let root = p.root_exact(u32::try_from(q.denom().to_i64()?).ok()?)?;
    root.pow(i32::try_from(q.numer().to_i64()?).ok()?)
}

/// p^k for a power too big to work out in general, when the answer doesn't grow: 0, 1
/// and −1 to any power (1^8589934592 is 1, so it prints as 1 and reads back as itself).
fn unit_power(p: &Rational, k: &Integer) -> Option<Rational> {
    if *p == Rational::ONE {
        Some(Rational::ONE)
    } else if *p == -Rational::ONE {
        Some(if k.is_even() { Rational::ONE } else { -Rational::ONE })
    } else if *p == Rational::ZERO && k.signum() > 0 {
        Some(Rational::ZERO)
    } else {
        None
    }
}

/// f64 arithmetic, `None` where the result is undefined or not finite.
fn fold_f64(op: BinOp, a: f64, b: f64) -> Option<f64> {
    let value = match op {
        BinOp::Add => a + b,
        BinOp::Sub => a - b,
        BinOp::Mul => a * b,
        BinOp::Div if b == 0.0 => return None,
        BinOp::Div => a / b,
        BinOp::Pow if (a < 0.0 && b.fract() != 0.0) || (a == 0.0 && b < 0.0) => return None,
        BinOp::Pow => a.powf(b),
    };
    value.is_finite().then_some(value)
}

impl std::ops::Neg for Number {
    type Output = Number;

    fn neg(self) -> Number {
        match self {
            Number::Exact(q) => Number::Exact(-q),
            Number::Approx(x) => Number::Approx(-x),
        }
    }
}

impl fmt::Display for Number {
    /// Text `parse` reads back as the same number. Exact: a whole number in full unless it's
    /// round (`2432902008176640000`, `1e20`), a decimal when it is one (`0.5`, `1.5e-20`),
    /// otherwise a fraction (`1/3`). Approximate: `approx(0.1)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Number::Exact(q) => match decimal(q) {
                Some(text) => f.write_str(&text),
                None => write!(f, "{q}"),
            },
            Number::Approx(x) => write!(f, "approx({})", format_number(*x)),
        }
    }
}

/// A terminating decimal as written out (`-0.00000015`), in scientific notation when the
/// value is at least 10^16 or below 10^-5, like f64's own printing (`-1.5e-7`).
fn shortest_form(decimal: &str) -> String {
    let (sign, unsigned) = match decimal.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", decimal),
    };
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = format!("{whole}{fraction}");
    let Some(first) = digits.find(|c| c != '0') else { return decimal.to_string() };
    // the value is 0.d₁d₂… × 10^(whole.len()), so its first digit is at 10^exponent
    let exponent = whole.len() as i64 - first as i64 - 1;
    if (-5..16).contains(&exponent) {
        return decimal.to_string();
    }
    let significant = digits[first..].trim_end_matches('0');
    let mantissa = match significant.split_at(1) {
        (lead, "") => lead.to_string(),
        (lead, rest) => format!("{lead}.{rest}"),
    };
    format!("{sign}{mantissa}e{exponent}")
}

/// The decimal an exact number prints as, when it has one that reads back as exactly that
/// number: a terminating decimal with at most `DECIMAL_DIGITS` significant digits (1/2^40
/// is 9.094947017729282379150390625e-13, but 1/2^126's 89 digits print as a fraction). A
/// whole number with more, or one that isn't round (`is_round`), prints as all its digits
/// (2^1000, 20!), from `Rational`'s Display.
fn decimal(q: &Rational) -> Option<String> {
    // m·10^e with m below 10^38 has a numerator below 2^127 in lowest terms: a quick
    // refusal before writing out a long decimal
    if !q.is_integer() && q.numer().bits() > 127 {
        return None;
    }
    let written = q.to_decimal()?;
    let text = shortest_form(&written);
    if q.is_integer() && text.contains('e') && !is_round(&written) {
        return None;
    }
    let mantissa = text.split('e').next().expect("split gives at least one piece");
    let significant = mantissa.bytes().filter(u8::is_ascii_digit).skip_while(|&b| b == b'0').count();
    if significant > DECIMAL_DIGITS {
        return None;
    }
    let read = Rational::from_decimal(text.strip_prefix('-').unwrap_or(&text))?;
    let read = if text.starts_with('-') { -read } else { read };
    (read == *q).then_some(text)
}

/// Whether more than half of a whole number's digits are zeros at its end: 10^20 and
/// 6.02214076·10^23 are, 20! = 2432902008176640000 isn't. Only a round one is easier to read
/// in scientific notation (the user's call, 2026-12-25: whole numbers print in full).
fn is_round(whole: &str) -> bool {
    let digits = whole.trim_start_matches('-');
    let zeros = digits.len() - digits.trim_end_matches('0').len();
    2 * zeros > digits.len()
}

/// The most significant digits an exact number prints with as a decimal: what an i128
/// held before I3a, kept so printing didn't change with bigints.
const DECIMAL_DIGITS: usize = 38;
