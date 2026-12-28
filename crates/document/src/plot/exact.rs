//! The exact answer of a plot that searches (critical points, extrema, equilibria), kept
//! with the plot. It depends on what is searched and on nothing else: not the view, the
//! color, or the other lines. So `Document` works it out once when a line is read, takes it
//! from the document before where the search is the same, and the row and every mesh of it (the
//! dots, eigenvector lines, separatrices, over each window a 2D view moves to) read it here.
//! It is a kept result, not a state: a plot without one works the same answer out.

use mathcore::{Cause, CriticalSurface, ExactConstrained, ExactCritical, ExactEquilibria, Result, Verdict};

use super::{Plot, PlotKind, Source};

/// An exact search's answer; can't tell when no exact method answers, and the numeric search
/// is what's drawn.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ExactAnswer {
    Critical(Verdict<ExactCritical>),
    Extrema(Verdict<ExactConstrained>),
    Equilibria(Verdict<ExactEquilibria>),
}

/// An error is can't tell here: the plot falls back to the numeric search either way.
pub(crate) fn told<T>(answer: Result<Verdict<T>>) -> Verdict<T> {
    answer.unwrap_or_else(|e| Verdict::CantTell(Cause::Error(Box::new(e)).into()))
}

impl Plot {
    /// The exact answer worked out; `None` for a plot that searches for nothing exactly
    /// (in space the 3D box is searched when it changes, not as the view moves).
    fn worked_out(&self) -> Option<ExactAnswer> {
        match (&self.source, self.kind) {
            (Source::Equation(surface), PlotKind::Critical) => {
                Some(ExactAnswer::Critical(told(CriticalSurface::new(surface).and_then(|s| s.exact()))))
            }
            (Source::Extrema(search), _) => Some(ExactAnswer::Extrema(told(search.exact()))),
            (Source::Equilibria(system), _) => Some(ExactAnswer::Equilibria(told(system.exact()))),
            (
                Source::Equation(_)
                | Source::Parametric(_)
                | Source::ParametricSurface(_)
                | Source::Tangent(_)
                | Source::Hessdet(_)
                | Source::Solution(_)
                | Source::Orbit(_)
                | Source::Coloring(_)
                | Source::Field(_)
                | Source::Particles(_)
                | Source::Vector(_)
                | Source::Shaped(_)
                | Source::Matrix(_)
                | Source::Space(_)
                | Source::Roots(_),
                _,
            ) => None,
        }
    }

    /// Whether this plot has an exact answer to work out and doesn't hold it yet.
    pub(crate) fn wants_answer(&self) -> bool {
        self.exact.is_none()
            && match self.source {
                Source::Equation(_) => self.kind == PlotKind::Critical,
                Source::Extrema(_) | Source::Equilibria(_) => true,
                Source::Parametric(_)
                | Source::ParametricSurface(_)
                | Source::Tangent(_)
                | Source::Hessdet(_)
                | Source::Solution(_)
                | Source::Orbit(_)
                | Source::Coloring(_)
                | Source::Field(_)
                | Source::Particles(_)
                | Source::Vector(_)
                | Source::Shaped(_)
                | Source::Matrix(_)
                | Source::Space(_)
                | Source::Roots(_) => false,
            }
    }

    /// This plot holding its exact answer: `known`'s, a plot already answered that searches
    /// the same, or worked out.
    pub(crate) fn answered<'a>(self, mut known: impl Iterator<Item = &'a Plot>) -> Plot {
        if !self.wants_answer() {
            return self;
        }
        let same = |other: &&Plot| other.exact.is_some() && other.source == self.source;
        let exact =
            known.find(same).map_or_else(|| self.worked_out().map(Box::new), |other| other.exact.clone());
        Plot { exact, ..self }
    }

    fn answer(&self) -> Option<ExactAnswer> {
        self.exact.as_deref().cloned().or_else(|| self.worked_out())
    }

    /// Every critical point exactly, for `PlotKind::Critical`; can't tell when the numeric
    /// search has to look.
    #[must_use]
    pub fn exact_critical(&self) -> Option<Verdict<ExactCritical>> {
        match self.answer()? {
            ExactAnswer::Critical(answer) => Some(answer),
            ExactAnswer::Extrema(_) | ExactAnswer::Equilibria(_) => None,
        }
    }

    /// Every extremum on the constraint exactly, for `PlotKind::Extrema`.
    #[must_use]
    pub fn exact_extrema(&self) -> Option<Verdict<ExactConstrained>> {
        match self.answer()? {
            ExactAnswer::Extrema(answer) => Some(answer),
            ExactAnswer::Critical(_) | ExactAnswer::Equilibria(_) => None,
        }
    }

    /// Every equilibrium exactly, for `PlotKind::Equilibria` and the lines under it.
    #[must_use]
    pub fn exact_equilibria(&self) -> Option<Verdict<ExactEquilibria>> {
        match self.answer()? {
            ExactAnswer::Equilibria(answer) => Some(answer),
            ExactAnswer::Critical(_) | ExactAnswer::Extrema(_) => None,
        }
    }
}
