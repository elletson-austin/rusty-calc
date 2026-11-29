//! Magnitudes of big integers (docs/design/cas/i3-risch.md, I3a): natural numbers as
//! little-endian `u64` limbs, the lowest first, with no zero limbs at the top (so 0 is the
//! empty list, and each number has one representation).
//!
//! The schoolbook algorithms (Knuth, *The Art of Computer Programming* vol. 2, §4.3.1): the
//! numbers here are at most `MAX_BITS` (a few hundred limbs), where they are as fast as
//! anything cleverer. Nothing here is bounded by size: `Integer` checks the size of what it
//! keeps. Every loop runs over the limbs, so each function ends.

use std::cmp::Ordering;

/// Removes zero limbs from the top.
fn trim(mut limbs: Vec<u64>) -> Vec<u64> {
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
    limbs
}

pub(super) fn from_u128(n: u128) -> Vec<u64> {
    trim(vec![n as u64, (n >> 64) as u64])
}

/// The value, when it is below 2^128.
pub(super) fn to_u128(a: &[u64]) -> Option<u128> {
    match a {
        [] => Some(0),
        [low] => Some(u128::from(*low)),
        [low, high] => Some(u128::from(*low) | (u128::from(*high) << 64)),
        _ => None,
    }
}

/// How many bits the number takes: 0 for 0, 1 for 1, 3 for 5.
pub(super) fn bits(a: &[u64]) -> u64 {
    a.last().map_or(0, |top| 64 * (a.len() as u64 - 1) + u64::from(64 - top.leading_zeros()))
}

pub(super) fn cmp(a: &[u64], b: &[u64]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

pub(super) fn add(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut sum = Vec::with_capacity(long.len() + 1);
    let mut carry = false;
    for (i, &x) in long.iter().enumerate() {
        let (s, c1) = x.overflowing_add(short.get(i).copied().unwrap_or(0));
        let (s, c2) = s.overflowing_add(u64::from(carry));
        sum.push(s);
        carry = c1 || c2;
    }
    if carry {
        sum.push(1);
    }
    sum
}

/// a − b, for a ≥ b.
pub(super) fn sub(a: &[u64], b: &[u64]) -> Vec<u64> {
    assert!(cmp(a, b) != Ordering::Less, "sub needs a ≥ b");
    let mut difference = Vec::with_capacity(a.len());
    let mut borrow = false;
    for (i, &x) in a.iter().enumerate() {
        let (d, b1) = x.overflowing_sub(b.get(i).copied().unwrap_or(0));
        let (d, b2) = d.overflowing_sub(u64::from(borrow));
        difference.push(d);
        borrow = b1 || b2;
    }
    trim(difference)
}

pub(super) fn mul(a: &[u64], b: &[u64]) -> Vec<u64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut product = vec![0u64; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        let mut carry = 0u128;
        for (j, &y) in b.iter().enumerate() {
            // at most (2^64 − 1)² + 2(2^64 − 1) = 2^128 − 1: fits
            let t = u128::from(x) * u128::from(y) + u128::from(product[i + j]) + carry;
            product[i + j] = t as u64;
            carry = t >> 64;
        }
        product[i + b.len()] = carry as u64;
    }
    trim(product)
}

/// a·m + k for one-limb m and k (reading digits).
pub(super) fn mul_add_small(a: &[u64], m: u64, k: u64) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len() + 1);
    let mut carry = u128::from(k);
    for &x in a {
        let t = u128::from(x) * u128::from(m) + carry;
        out.push(t as u64);
        carry = t >> 64;
    }
    out.push(carry as u64);
    trim(out)
}

/// The quotient and remainder by a nonzero one-limb divisor.
pub(super) fn div_rem_small(a: &[u64], d: u64) -> (Vec<u64>, u64) {
    assert!(d != 0, "div_rem_small needs a nonzero divisor");
    let mut quotient = vec![0u64; a.len()];
    let mut rem = 0u128;
    for i in (0..a.len()).rev() {
        let current = (rem << 64) | u128::from(a[i]);
        quotient[i] = (current / u128::from(d)) as u64;
        rem = current % u128::from(d);
    }
    (trim(quotient), rem as u64)
}

/// The remainder by a nonzero one-limb divisor, without building the quotient. A divisor
/// below 2^32 (trial division, residues modulo primes) goes half a limb at a time, so each
/// step is one hardware u64 division rather than a u128 one (several times faster).
pub(super) fn rem_small(a: &[u64], d: u64) -> u64 {
    assert!(d != 0, "rem_small needs a nonzero divisor");
    if d < 1 << 32 {
        // rem < d < 2^32, so (rem << 32) | half fits a u64
        return a.iter().rev().fold(0u64, |rem, &x| {
            let rem = ((rem << 32) | (x >> 32)) % d;
            ((rem << 32) | (x & 0xffff_ffff)) % d
        });
    }
    a.iter().rev().fold(0u128, |rem, &x| ((rem << 64) | u128::from(x)) % u128::from(d)) as u64
}

/// a·2^s for s < 64, with one more limb on top (zero or not, untrimmed).
fn shl(a: &[u64], s: u32) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len() + 1);
    let mut carry = 0u64;
    for &x in a {
        out.push((x << s) | carry);
        carry = if s == 0 { 0 } else { x >> (64 - s) };
    }
    out.push(carry);
    out
}

/// ⌊a/2^s⌋ for s < 64.
fn shr(a: &[u64], s: u32) -> Vec<u64> {
    if s == 0 {
        return trim(a.to_vec());
    }
    let shifted =
        (0..a.len()).map(|i| (a[i] >> s) | a.get(i + 1).map_or(0, |&next| next << (64 - s))).collect();
    trim(shifted)
}

/// The quotient and remainder of a by a nonzero b: Knuth's Algorithm D (§4.3.1), the
/// divisor shifted so its top bit is set, which keeps each guessed quotient digit at most
/// 2 too large.
pub(super) fn div_rem(a: &[u64], b: &[u64]) -> (Vec<u64>, Vec<u64>) {
    assert!(!b.is_empty(), "div_rem needs a nonzero divisor");
    if cmp(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    if let [d] = b {
        let (q, r) = div_rem_small(a, *d);
        return (q, trim(vec![r]));
    }
    let s = b[b.len() - 1].leading_zeros();
    let n = b.len();
    let v = &shl(b, s)[..n]; // the top limb shifted out is zero
    let mut u = shl(a, s); // a.len() + 1 limbs
    let m = u.len() - n - 1;
    let base = 1u128 << 64;
    let (v_top, v_next) = (u128::from(v[n - 1]), u128::from(v[n - 2]));
    let mut quotient = vec![0u64; m + 1];
    for j in (0..=m).rev() {
        // guess the digit from the top two limbs, then correct it with the third
        let top = (u128::from(u[j + n]) << 64) | u128::from(u[j + n - 1]);
        let (mut q_hat, mut r_hat) = (top / v_top, top % v_top);
        while q_hat >= base || q_hat * v_next > ((r_hat << 64) | u128::from(u[j + n - 2])) {
            q_hat -= 1;
            r_hat += v_top;
            if r_hat >= base {
                break;
            }
        }
        // u[j..=j+n] −= q_hat·v
        let (mut borrow, mut carry) = (0i128, 0u128);
        for i in 0..n {
            let p = q_hat * u128::from(v[i]) + carry;
            carry = p >> 64;
            let t = i128::from(u[i + j]) - i128::from(p as u64) + borrow;
            u[i + j] = t as u64;
            borrow = t >> 64;
        }
        let t = i128::from(u[j + n]) - carry as i128 + borrow;
        u[j + n] = t as u64;
        if t < 0 {
            // the guess was one too large (rare): add v back
            q_hat -= 1;
            let mut carry = 0u128;
            for i in 0..n {
                let sum = u128::from(u[i + j]) + u128::from(v[i]) + carry;
                u[i + j] = sum as u64;
                carry = sum >> 64;
            }
            u[j + n] = u[j + n].wrapping_add(carry as u64);
        }
        quotient[j] = q_hat as u64;
    }
    (trim(quotient), shr(&u[..n], s))
}

/// 10^19, the largest power of 10 in a limb: decimal digits go 19 at a time.
const CHUNK: u64 = 10_000_000_000_000_000_000;
const CHUNK_DIGITS: usize = 19;

/// The decimal digits, without leading zeros ("0" for 0).
pub(super) fn to_decimal(a: &[u64]) -> String {
    let mut chunks = Vec::new();
    let mut rest = a.to_vec();
    while !rest.is_empty() {
        let (q, r) = div_rem_small(&rest, CHUNK);
        chunks.push(r);
        rest = q;
    }
    let Some((top, lower)) = chunks.split_last() else { return "0".to_string() };
    let mut text = top.to_string();
    for chunk in lower.iter().rev() {
        text.push_str(&format!("{chunk:0CHUNK_DIGITS$}"));
    }
    text
}

/// The number a string of ASCII digits means; `None` for anything but digits, or none.
pub(super) fn from_decimal(digits: &str) -> Option<Vec<u64>> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // the first chunk takes the leftover digits, so the others are full
    let first = digits.len() % CHUNK_DIGITS;
    let mut value = Vec::new();
    let mut start = 0;
    while start < digits.len() {
        let end = if start == 0 && first > 0 { first } else { start + CHUNK_DIGITS };
        let piece = &digits[start..end];
        let chunk: u64 = piece.parse().expect("at most 19 ASCII digits fit a u64");
        value = mul_add_small(&value, 10u64.pow(piece.len() as u32), chunk);
        start = end;
    }
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// q·b + r = a with r < b: what every division must give.
    fn check(a: &[u64], b: &[u64]) {
        let (q, r) = div_rem(a, b);
        assert_eq!(cmp(&r, b), Ordering::Less, "{a:?} / {b:?}: remainder {r:?}");
        assert_eq!(add(&mul(&q, b), &r), a.to_vec(), "{a:?} / {b:?}");
    }

    /// The step of Algorithm D that adds the divisor back (its guessed digit one too
    /// large), which random numbers reach about once in 2^64 digits: Hacker's Delight's
    /// case for it (Warren, §9-2, divmnu's tests), in 64-bit limbs.
    #[test]
    fn division_adds_back_when_the_guess_is_one_too_large() {
        let top = 1u64 << 63;
        check(&[0, 0, top, top - 1], &[1, 0, top]);
        check(&[0, 0, top, top], &[1, 0, top]);
        check(&[3, 0, top - 1, top - 1], &[1, 0, top]);
    }

    #[test]
    fn division_edge_cases() {
        let max = u64::MAX;
        check(&[max, max, max, max], &[max, max]);
        check(&[0, 0, 0, 1], &[max, max]);
        check(&[0, 1], &[1, 1]);
        check(&[5], &[7]);
        check(&[0, 0, 1], &[0, 1]);
        check(&[max, max, max], &[1, 0, 1]);
        assert_eq!(div_rem(&[7], &[7]), (vec![1], vec![]));
    }

    #[test]
    fn remainders_by_small_numbers_agree() {
        let a = [u64::MAX, 12_345, 1 << 40, 99];
        for d in [1, 2, 3, 10, (1 << 32) - 1, 1 << 32, (1 << 32) + 1, u64::MAX] {
            assert_eq!(rem_small(&a, d), div_rem_small(&a, d).1, "{d}");
        }
    }
}
