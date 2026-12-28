//! How a line draws its formula: the part of a drawing line that isn't the formula, and
//! the words it is written back as.

use crate::line_words::written_levels;
use crate::particle_options::ParticleOptions;

/// How a line draws a formula: the part of a plot line that isn't the formula.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Style {
    /// Its graph; a surface coloured by height when `colormap`.
    Plot {
        colormap: bool,
    },
    Contour {
        interval: Option<f64>,
        /// The level drawn bold (`contour bold 0`, R3d).
        bold: Option<f64>,
    },
    /// The point, as typed after `at`: `(1, 2)` or `1`.
    Tangent {
        at: String,
    },
    Gradient {
        normed: bool,
    },
    /// The Hessian determinant's level curves.
    Hessdet {
        interval: Option<f64>,
        /// The level drawn bold: the "+" menu writes `hessdet bold 0` (R3d, decision 5).
        bold: Option<f64>,
    },
    /// Dots at the surface's critical points, each labelled max, min or saddle.
    Critical,
    /// The constraint curve and dots at the surface's extrema on it: the equation after `on`.
    Extrema {
        on: String,
    },
    /// An ODE's solution: the `from` line's text after `from` (`(1, 0) for t from 0 to 5`).
    Solution {
        from: String,
    },
    /// An ODE's field as arrows (Step 5c).
    Arrows {
        normed: bool,
        /// In the phase plane (5d).
        phase: bool,
        /// Arrows along each side of a vector field's grid (Step 9a): `density 5`.
        density: Option<u32>,
    },
    /// An ODE's field as slopes (Step 5c).
    Slopes {
        phase: bool,
    },
    /// An ODE's particles, moving (Step 5e3).
    Particles(ParticleOptions),
    /// A point or vector as a labelled dot (Step 9c); a named point's is draggable (R2).
    Dot,
    /// A point or vector as an arrow, from the origin or from `from`'s point (Step 9c).
    Arrow {
        from: Option<String>,
    },
    /// A matrix's grid at (1 − t)I + tA, `t` the name of a constant (Step 9e).
    Morph {
        t: String,
    },
    /// A matrix's real eigenvector lines (Step 9f).
    Eigen,
    /// A system's equilibria: dots, each labelled by its type (docs/design/equilibria.md).
    Equilibria,
    /// Under an `equilibria` line, indented once more: each saddle's and node's eigenvector
    /// lines, unstable solid and stable dashed (docs/design/equilibria.md).
    Eigenvectors,
    /// Under an `equilibria` line, indented once more: each saddle's separatrices, traced
    /// from it, the unstable ones solid and the stable ones dashed.
    Separatrices,
    /// A dot at each root of the solve row above.
    Dots,
}

impl Style {
    /// The line's first word: `contour`, `arrow`, `morph`.
    pub(crate) fn short_form_word(&self) -> String {
        self.short_form().split_whitespace().next().unwrap_or_default().to_string()
    }

    /// The indented line that draws a row's formula this way: `contour every 5`.
    pub(crate) fn short_form(&self) -> String {
        match self {
            Style::Plot { colormap: false } => "plot".to_string(),
            Style::Plot { colormap: true } => "plot colormap".to_string(),
            Style::Contour { interval, bold } => format!("contour{}", written_levels(*interval, *bold)),
            Style::Tangent { at } => format!("tangent at {at}"),
            Style::Gradient { normed: false } => "gradient".to_string(),
            Style::Gradient { normed: true } => "gradient normed".to_string(),
            Style::Hessdet { interval, bold } => format!("hessdet{}", written_levels(*interval, *bold)),
            Style::Critical => "critical points".to_string(),
            Style::Extrema { on } => format!("extrema on {on}"),
            Style::Solution { from } => format!("from {from}"),
            Style::Arrows { normed, phase, density } => {
                format!(
                    "arrows{}{}{}",
                    if *normed { " normed" } else { "" },
                    density.map_or(String::new(), |n| format!(" density {n}")),
                    if *phase { " phase" } else { "" }
                )
            }
            Style::Slopes { phase } => format!("slopes{}", if *phase { " phase" } else { "" }),
            Style::Particles(options) => format!("particles{}", options.words()),
            Style::Dot => "dot".to_string(),
            Style::Arrow { from: None } => "arrow".to_string(),
            Style::Arrow { from: Some(from) } => format!("arrow from {from}"),
            Style::Morph { t } => format!("morph {t}"),
            Style::Eigen => "eigen".to_string(),
            Style::Equilibria => "equilibria".to_string(),
            Style::Eigenvectors => "eigenvectors".to_string(),
            Style::Separatrices => "separatrices".to_string(),
            Style::Dots => "dots".to_string(),
        }
    }
}
