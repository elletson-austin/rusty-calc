//! What the views show, for the numeric searches that follow them (the user, 2026-12-23): a
//! `solve(…)` row's numeric roots, the planar critical points, extrema and equilibria search
//! the range the camera shows; the ones in x, y and z the 3D box. The camera lives in the
//! app, which tells the document what it shows (`Session::see`); until then, and without a
//! window (tests, scripts), it's the view's own ranges.

use mathcore::{Axis, Proof, Solved, Verdict};

use crate::display::{Display, EquilibriaList, Worked};
use crate::view::ViewState;

/// The ranges the searches cover, in x, y, z order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Window {
    /// Each axis as the views show it: what searches in the plane cover.
    pub view: [(f64, f64); 3],
    /// The 3D box: what searches in space cover.
    pub bounds: [(f64, f64); 3],
}

impl Window {
    /// The window of `view`, with what the app last saw shown, if it has said.
    pub(crate) fn of(view: &ViewState, seen: Option<[(f64, f64); 3]>) -> Window {
        Window { view: seen.unwrap_or_else(|| Axis::ALL.map(|a| view.range_in(a))), bounds: view.bounds() }
    }
}

/// Whether a `solve` answer was searched for in a range (or might be with another one).
pub(crate) fn searched(answer: &Verdict<Solved>) -> bool {
    match answer {
        Verdict::Found(found) => matches!(found.value, Solved::Numeric(_)),
        Verdict::CantTell(_) => true,
        // a range proven empty is as much that range's answer as its roots would be
        Verdict::None(proof) => match proof {
            Proof::NoneInRange(_) => true,
            Proof::Risch | Proof::Contradiction | Proof::NotReal | Proof::Exhausted(_) | Proof::Diverges => {
                false
            }
        },
    }
}

/// Whether what a row shows may be another thing over other ranges: a search's answer.
pub(crate) fn follows_view(display: &Display) -> bool {
    let Display::Shown(shown) = display else { return false };
    match &shown.result {
        Some(Worked::Solved(answer)) => searched(answer),
        Some(Worked::Points(list)) => list.searched,
        Some(Worked::Equilibria(list)) => matches!(list, EquilibriaList::Found { .. }),
        Some(
            Worked::Formula(_)
            | Worked::Tuple(_)
            | Worked::Column(_)
            | Worked::Matrix(_)
            | Worked::Eigen(_)
            | Worked::Unanswered(_)
            | Worked::Approximate(_)
            | Worked::Rounded(_),
        )
        | None => false,
    }
}
