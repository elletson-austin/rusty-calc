//! Presets (Step 5e5, docs/design/odes.md, decision 9): a few ordinary lines and settings
//! written at once, not a kind of line of their own. There is the Mandelbrot set
//! (docs/design/maps.md), and Lorenz:
//!
//! ```text
//! sigma = 10                                             sliders: the demo's controls
//! rho = 28
//! b = 2.667                                              (8/3; b: `beta` is a function)
//! x' = sigma*(y - x), y' = x*(rho - z) - y, z' = x*y - b*z
//!     particles 100000 step 0.005
//! then: view 3d, and the 3D box fitted to the attractor (±30, ±30, 0..60 at ρ = 28)
//! ```
//!
//! Once written, the lines are the user's like any others: nothing remembers they came from
//! a preset. `remove lorenz` and `remove mandelbrot` find them by the row's text.
//!
//! ```text
//! c = grid(-2-1.5i, 1+1.5i, 600)
//! z -> z^2 + c {|z| <= 2}
//!     from 0 steps 200 colormap
//! then: view 2d xy, with the whole rectangle in it, one unit as long on both axes
//! ```

use crate::document::{Slider, SliderRange};
use crate::reading::Line;

/// The presets there are, as commands name them (`lorenz`, `preset lorenz`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Lorenz,
    Mandelbrot,
}

impl Preset {
    pub const ALL: [Preset; 2] = [Preset::Lorenz, Preset::Mandelbrot];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Preset::Lorenz => "lorenz",
            Preset::Mandelbrot => "mandelbrot",
        }
    }

    /// How messages name it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Preset::Lorenz => "Lorenz attractor",
            Preset::Mandelbrot => "Mandelbrot set",
        }
    }

    /// What adding it says when it's there already.
    #[must_use]
    pub fn there_already(self) -> &'static str {
        match self {
            Preset::Lorenz => "already running",
            Preset::Mandelbrot => "already in the scene",
        }
    }

    /// The constants it defines.
    #[must_use]
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Preset::Lorenz => &LORENZ_NAMES,
            Preset::Mandelbrot => &MANDELBROT_NAMES,
        }
    }

    /// The row its picture hangs on, by which it is found again.
    #[must_use]
    pub fn row(self) -> &'static str {
        match self {
            Preset::Lorenz => LORENZ_SYSTEM,
            Preset::Mandelbrot => MANDELBROT_MAP,
        }
    }

    #[must_use]
    pub fn from_name(name: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(name))
    }
}

/// The Lorenz system as the preset writes it: its row's text.
pub const LORENZ_SYSTEM: &str = "x' = sigma*(y - x), y' = x*(rho - z) - y, z' = x*y - b*z";

/// The Mandelbrot preset's map row, by its text.
pub const MANDELBROT_MAP: &str = "z -> z^2 + c {|z| <= 2}";

/// The points it defines.
pub const MANDELBROT_NAMES: [&str; 1] = ["c"];

/// What the view shows of it: the whole rectangle of its points, with a small margin.
pub const MANDELBROT_VIEW: [(f64, f64); 2] = [(-2.2, 1.2), (-1.7, 1.7)];

/// The Mandelbrot preset's lines, in `color`: the points, the map, and its run.
#[must_use]
pub fn mandelbrot_lines(color: crate::plot::Color) -> Vec<Line> {
    vec![
        // written close, so that it fits the editor's column
        Line::new(0, "c = grid(-2-1.5i, 1+1.5i, 600)", color),
        Line::new(0, MANDELBROT_MAP, color),
        Line::new(1, "from 0 steps 200 colormap", color),
    ]
}

/// The constants the Lorenz preset defines.
pub const LORENZ_NAMES: [&str; 3] = ["sigma", "rho", "b"];

/// The numbers the Lorenz preset starts from: Python's, and the old `lorenz` line's
/// (`lorenz rho 20 …`, which files from before 5e5 have).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LorenzSettings {
    pub sigma: f64,
    pub rho: f64,
    pub beta: f64,
    /// The time each frame moves (the old line's dt × steps).
    pub step: f64,
    pub count: u32,
    pub seed: u64,
}

impl Default for LorenzSettings {
    fn default() -> Self {
        // β = 8/3 written as a decimal: only a constant set to a plain number has a slider
        LorenzSettings { sigma: 10.0, rho: 28.0, beta: 2.667, step: 0.005, count: 100_000, seed: 0 }
    }
}

impl LorenzSettings {
    /// An old `lorenz` line's settings (`lorenz rho 20 sigma 10 dt 0.001 steps 5 num_points
    /// 2000 seed 3`, the words in pairs, any order and case); `None` if it isn't one. A
    /// setting that doesn't read (or would break a bound) keeps the preset's default.
    #[must_use]
    pub fn from_old_line(text: &str) -> Option<LorenzSettings> {
        let mut words = text.split_whitespace();
        if !words.next()?.eq_ignore_ascii_case("lorenz") {
            return None;
        }
        let words: Vec<&str> = words.collect();
        let mut settings = LorenzSettings::default();
        let (mut dt, mut steps) = (0.001, 5.0);
        for pair in words.chunks(2) {
            let (Some(name), Some(value)) = (pair.first(), pair.get(1).and_then(|v| v.parse::<f64>().ok()))
            else {
                continue;
            };
            if !value.is_finite() {
                continue;
            }
            match name.to_lowercase().as_str() {
                "sigma" => settings.sigma = value,
                "rho" => settings.rho = value,
                "beta" => settings.beta = value,
                "dt" => dt = value,
                "steps" => steps = value,
                "num_points"
                    if value.fract() == 0.0 && (0.0..=mathcore::MAX_PARTICLES as f64).contains(&value) =>
                {
                    settings.count = value as u32;
                }
                "seed" if value.fract() == 0.0 && (0.0..=2f64.powi(53)).contains(&value) => {
                    settings.seed = value as u64;
                }
                _ => {}
            }
        }
        let step = dt * steps;
        if step.is_finite() && step != 0.0 {
            settings.step = step;
        }
        Some(settings)
    }

    /// About where the attractor reaches: x and y within ±w, z from 0 to h, rounded up to
    /// tens (w = |ρ| + 2, h = 2|ρ| + 4: ±30 and 0..60 at ρ = 28). The box the preset sets.
    /// Checked against solutions in render's tests/flow.rs.
    #[must_use]
    pub fn reach(&self) -> [(f64, f64); 3] {
        let tens = |x: f64| (x / 10.0).ceil() * 10.0;
        let (w, h) = (tens(self.rho.abs() + 2.0), tens(2.0 * self.rho.abs() + 4.0));
        [(-w, w), (-w, w), (0.0, h)]
    }

    /// The preset's lines, in `color`: the three constants with their sliders, the system,
    /// and its particles.
    #[must_use]
    pub fn lines(&self, color: crate::plot::Color) -> Vec<Line> {
        let constant = |name: &str, value: String, (lo, hi): (f64, f64), current: f64| {
            let slider =
                Slider::new(lo.min(current), hi.max(current), None).expect("a range around its value");
            Line {
                slider: Some(SliderRange::Real(slider)),
                ..Line::new(0, format!("{name} = {value}"), color)
            }
        };
        // the step is always written: it isn't a `particles` line's default (0.01)
        // plain decimals (`step 0.005`, not `5e-3`): lines a person reads
        let mut particles = format!("particles {} step {}", self.count, self.step);
        if self.seed != 0 {
            particles.push_str(&format!(" seed {}", self.seed));
        }
        vec![
            constant("sigma", self.sigma.to_string(), (0.0, 30.0), self.sigma),
            constant("rho", self.rho.to_string(), (0.0, 100.0), self.rho),
            constant("b", self.beta.to_string(), (0.0, 10.0), self.beta),
            Line::new(0, LORENZ_SYSTEM, color),
            Line::new(1, particles, color),
        ]
    }
}
