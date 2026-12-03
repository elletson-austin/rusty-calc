//! A seeded generator (Step 5e1, docs/design/odes.md): the one home for random numbers.
//! The seed is passed in, so the same seed gives the same numbers on every run and machine
//! (the determinism rule: no clock, no OS randomness).
//!
//! SplitMix64 (Steele, Lea and Flood, 2014): a 64-bit counter scrambled by two multiplies.
//! Small, fast, and good enough to scatter particles; not for cryptography.

/// Random numbers from a seed. Each call moves it along.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Random {
    state: u64,
}

impl Random {
    #[must_use]
    pub fn new(seed: u64) -> Random {
        Random { state: seed }
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1): the top 53 bits, the precision of an f64.
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Normal, mean 0 and spread 1, by the Box–Muller transform (one of its pair).
    pub fn normal(&mut self) -> f64 {
        let u1 = 1.0 - self.uniform(); // in (0, 1], so its log is finite
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}
