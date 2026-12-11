//! The options of a `particles` line (Step 5e3), and the line's flow: split from plot.rs, which
//! may only shrink (O8b).

use mathcore::{MAX_PARTICLES, Method, ParticleFlow};

use crate::format::format_g;

/// The longest trail, in positions.
pub const MAX_TRAIL: u32 = 64;

/// The most trail positions a line keeps, particles × trail: 64 MB of GPU memory.
pub const MAX_TRAIL_POSITIONS: u64 = 4_000_000;

/// How a `particles` line's particles move and look (Step 5e3, decisions 7 and 8):
/// `particles [n] [speed] [trails [k]] [method m] [step h] [seed s] [phase]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleOptions {
    pub count: u32,
    /// Colored by speed.
    pub speed: bool,
    /// Positions in each trail; 0: no trails.
    pub trails: u32,
    pub method: Method,
    /// The time each frame moves (one step of this size).
    pub step: f64,
    pub seed: u64,
    /// In a second-order equation's phase plane.
    pub phase: bool,
}

impl Default for ParticleOptions {
    fn default() -> Self {
        ParticleOptions {
            count: 10_000,
            speed: false,
            trails: 0,
            method: Method::Rk4,
            step: 0.01,
            seed: 0,
            phase: false,
        }
    }
}

/// Every form of a `particles` line.
pub const PARTICLES_USAGE: &str =
    "Usage: particles [n] [speed] [trails [k]] [method euler|rk2|rk4] [step h] [seed s] [phase]";

/// The trail length `trails` alone means.
pub const DEFAULT_TRAIL: u32 = 16;

impl ParticleOptions {
    /// The words after `particles`, in any order and case, each once; `Err` says what's
    /// wrong (a usage line, or the bound a number broke).
    pub fn read(rest: &str) -> std::result::Result<ParticleOptions, String> {
        let usage = || PARTICLES_USAGE.to_string();
        let mut options = ParticleOptions::default();
        let mut seen: Vec<String> = Vec::new();
        let words: Vec<&str> = rest.split_whitespace().collect();
        let mut i = 0;
        let mut once = |name: &str| {
            if seen.iter().any(|s| s == name) {
                return Err(usage());
            }
            seen.push(name.to_string());
            Ok(())
        };
        let whole = |text: &str, max: f64, what: &str| -> std::result::Result<f64, String> {
            let whole = text.parse::<f64>().ok().filter(|v| v.fract() == 0.0 && (0.0..=max).contains(v));
            whole.ok_or_else(|| {
                format!("{what} is a whole number from 0 to {}, not {text}", format_g(max, 16))
            })
        };
        while i < words.len() {
            let word = words[i].to_lowercase();
            let next = words.get(i + 1).copied();
            match word.as_str() {
                "speed" => {
                    once("speed")?;
                    options.speed = true;
                }
                "phase" => {
                    once("phase")?;
                    options.phase = true;
                }
                "trails" => {
                    once("trails")?;
                    options.trails = DEFAULT_TRAIL;
                    if let Some(k) = next.filter(|k| k.parse::<f64>().is_ok()) {
                        let k = k.parse::<f64>().expect("checked above");
                        if k.fract() != 0.0 || !(2.0..=f64::from(MAX_TRAIL)).contains(&k) {
                            return Err(format!(
                                "a trail is 2 to {MAX_TRAIL} positions long, not {}",
                                format_g(k, 6)
                            ));
                        }
                        options.trails = k as u32;
                        i += 1;
                    }
                }
                "method" => {
                    once("method")?;
                    let name = next.ok_or_else(usage)?;
                    options.method = Method::from_name(name)
                        .ok_or_else(|| format!("'{name}' isn't a method: euler, rk2 or rk4"))?;
                    i += 1;
                }
                "step" => {
                    once("step")?;
                    let h = next.ok_or_else(usage)?;
                    let step = h.parse::<f64>().ok().filter(|h| h.is_finite() && *h != 0.0);
                    options.step = step.ok_or_else(|| format!("a step is a number other than 0, not {h}"))?;
                    i += 1;
                }
                "seed" => {
                    once("seed")?;
                    options.seed = whole(next.ok_or_else(usage)?, 2f64.powi(53), "a seed")? as u64;
                    i += 1;
                }
                number if number.parse::<f64>().is_ok() => {
                    once("count")?;
                    options.count = whole(number, MAX_PARTICLES as f64, "the number of particles")? as u32;
                }
                _unknown => return Err(usage()),
            }
            i += 1;
        }
        if u64::from(options.count) * u64::from(options.trails) > MAX_TRAIL_POSITIONS {
            return Err(format!(
                "{} particles with trails of {} is {} trail positions; the most is {MAX_TRAIL_POSITIONS}",
                options.count,
                options.trails,
                u64::from(options.count) * u64::from(options.trails)
            ));
        }
        Ok(options)
    }

    /// The line's words after `particles`, defaults left out, in a fixed order:
    /// ` 20000 speed trails 32 method euler step 0.02 seed 3 phase`.
    #[must_use]
    pub fn words(&self) -> String {
        let default = ParticleOptions::default();
        let mut text = String::new();
        if self.count != default.count {
            text.push_str(&format!(" {}", self.count));
        }
        if self.speed {
            text.push_str(" speed");
        }
        match self.trails {
            0 => {}
            DEFAULT_TRAIL => text.push_str(" trails"),
            k => text.push_str(&format!(" trails {k}")),
        }
        if self.method != default.method {
            text.push_str(&format!(" method {}", self.method.name()));
        }
        if self.step != default.step {
            text.push_str(&format!(" step {}", crate::format::shortest(self.step)));
        }
        if self.seed != default.seed {
            text.push_str(&format!(" seed {}", self.seed));
        }
        if self.phase {
            text.push_str(" phase");
        }
        text
    }
}

/// A `particles` line: the flow (mathcore's, with its WGSL) and its options.
#[derive(Debug, Clone, PartialEq)]
pub struct Particles {
    pub flow: ParticleFlow,
    pub options: ParticleOptions,
}
