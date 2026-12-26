//! Presets and the view: mode and ranges.

use super::*;

// ---- presets (Step 5e5) -----------------------------------------------------------------

/// Write a preset's lines and settings (decision 9), in one undo step: for Lorenz, its
/// constants with sliders, its system and its particles, then the 3D view with the box fitted
/// to it; for the Mandelbrot set, its points, map and run, then the xy view around it.
/// Already there (its row): says so. Refused if one of its names is defined already.
#[must_use]
pub fn add_preset(doc: &Document, preset: Preset) -> Outcome {
    match preset {
        Preset::Lorenz => add_lorenz(doc, LorenzSettings::default()),
        Preset::Mandelbrot => write_preset(doc, preset, mandelbrot_lines(next_color(doc)), |view| {
            let [(x0, x1), (y0, y1)] = MANDELBROT_VIEW;
            view.with_mode(ViewMode::Plane(Plane::Xy))
                .with_range(Axis::X, x0, x1)
                .with_range(Axis::Y, y0, y1)
                .with_equal_scales(true)
        }),
    }
}

pub(super) fn add_lorenz(doc: &Document, settings: LorenzSettings) -> Outcome {
    write_preset(doc, Preset::Lorenz, settings.lines(next_color(doc)), |view| {
        let mut view = view.with_mode(ViewMode::ThreeD);
        for (axis, (lo, hi)) in Axis::ALL.into_iter().zip(settings.reach()) {
            view = view.with_range(axis, lo, hi);
        }
        view
    })
}

/// `lines` appended and the view `look` makes, unless `preset` is there or its names taken.
fn write_preset(
    doc: &Document,
    preset: Preset,
    lines: Vec<Line>,
    look: impl FnOnce(ViewState) -> ViewState,
) -> Outcome {
    let label = preset.label();
    if preset_row(doc, preset).is_some() {
        return note(doc, format!("The {label} is {}.", preset.there_already()));
    }
    let names = preset.names();
    let taken: Vec<String> = doc
        .definitions()
        .iter()
        .map(|entry| entry.definition.name().to_string())
        .filter(|name| names.contains(&name.as_str()))
        .collect();
    if !taken.is_empty() {
        return fail(
            doc,
            format!(
                "The {label} defines {}; {} already defined. Rename or remove {} first.",
                names.join(", "),
                // "defines c; it is already defined", not the one name twice
                if names.len() == 1 { "it is".to_string() } else { taken.join(" and ") },
                if taken.len() == 1 { "it" } else { "them" }
            ),
        );
    }
    let (with_lines, _) = doc.push_lines(lines);
    let view = look(with_lines.view().clone());
    done(with_lines.with_view(view), (), format!("Added the {label}."))
}

/// A preset's row, by its text.
pub(super) fn preset_row(doc: &Document, preset: Preset) -> Option<ObjectId> {
    doc.entries().iter().find(|e| e.line.indent == 0 && e.line.text.trim() == preset.row()).map(|e| e.id)
}

/// Remove a preset's lines: its row with the lines under it, and the constants it defines.
/// The view stays as it is.
#[must_use]
pub fn remove_preset(doc: &Document, preset: Preset) -> Outcome {
    let label = preset.label();
    let Some(row) = preset_row(doc, preset) else {
        return note(doc, format!("No {label} in the scene."));
    };
    let mut new_doc = doc.remove_line(row).expect("the row was just found");
    for entry in new_doc.definitions() {
        if preset.names().contains(&entry.definition.name()) {
            new_doc = new_doc.remove_line(entry.id).expect("a definition's line exists");
        }
    }
    done(new_doc, (), format!("Removed the {label}."))
}

// ---- view ---------------------------------------------------------------------------

#[must_use]
pub fn set_view(doc: &Document, mode: ViewMode) -> Outcome {
    if mode == doc.view().mode {
        return nothing(doc, ());
    }
    let message = match mode {
        ViewMode::ThreeD => "Switched to 3D view.".to_string(),
        ViewMode::Plane(plane) => format!("Switched to 2D view ({} plane).", plane.name().to_uppercase()),
    };
    done(doc.with_view(doc.view().with_mode(mode)), (), message)
}

/// Fix `axis`'s range in the current view: in 2D, what part of the plane shows; in 3D, the
/// box's walls along that axis. The two are kept apart (see `ViewState`).
#[must_use]
pub fn set_range(doc: &Document, axis: Axis, lo: f64, hi: f64) -> Outcome {
    if !(lo.is_finite() && hi.is_finite()) {
        return fail(doc, "Ranges must be finite numbers.");
    }
    if lo >= hi {
        return fail(doc, "The minimum must be less than the maximum.");
    }
    // (both ends within reach, so the width is finite too)
    if lo.abs().max(hi.abs()) > MAX_COORDINATE {
        return fail(
            doc,
            format!("That range is too wide: keep it within ±{}.", format_g(MAX_COORDINATE, 3)),
        );
    }
    // The GPU draws with 32-bit floats, about 7 significant digits: a narrower range than
    // this, this far from 0, would draw as a blur.
    let narrowest = 1e-6 * lo.abs().max(hi.abs()).max(1.0);
    if hi - lo < narrowest {
        return fail(
            doc,
            format!("That range is too narrow to draw: make it at least {} wide.", format_g(narrowest, 3)),
        );
    }
    let message = format!("Set {axis} range to [{}, {}].", format_g(lo, 6), format_g(hi, 6));
    done(doc.with_view(doc.view().with_range(axis, lo, hi)), (), message)
}

#[must_use]
pub fn auto_range(doc: &Document) -> Outcome {
    if !doc.view().has_ranges() {
        return nothing(doc, ());
    }
    done(doc.with_view(doc.view().without_ranges()), (), "Back to automatic ranges.")
}

/// `range equal` / `range stretch`: one unit the same length on both axes in 2D, or fixed
/// ranges stretched to fill the window.
#[must_use]
pub fn set_equal_scales(doc: &Document, equal: bool) -> Outcome {
    if doc.view().stretched() != equal {
        return nothing(doc, ());
    }
    let message = if equal {
        "2D views draw one unit the same length on both axes."
    } else {
        "2D views stretch fixed ranges to fit the window."
    };
    done(doc.with_view(doc.view().with_equal_scales(equal)), (), message)
}

/// `types on` / `types off` (R3h, decision 8): whether each typed row shows its type under
/// it, `f : ℝ² → ℝ`. Saved with the view.
#[must_use]
pub fn set_types(doc: &Document, shown: bool) -> Outcome {
    if doc.view().types_shown() == shown {
        return nothing(doc, ());
    }
    let message = if shown { "Each row shows its type." } else { "Types are hidden." };
    done(doc.with_view(doc.view().with_types_shown(shown)), (), message)
}

/// The View tab's row for one axis of the 3D box: its walls and its scale, as one change
/// (one undo step). What's unchanged isn't set again; nothing changes if either is refused.
#[must_use]
pub fn set_box_axis(doc: &Document, axis: Axis, (lo, hi): (f64, f64), scale: f64) -> Outcome {
    let view = doc.view();
    let mut messages = Vec::new();
    let mut current = doc.clone();
    if view.bounds()[axis.index()] != (lo, hi) {
        let out = set_range(&current.with_view(view.with_mode(ViewMode::ThreeD)), axis, lo, hi);
        if out.messages.iter().any(|m| m.level == Level::Error) {
            return Outcome { doc: doc.clone(), ..out };
        }
        current = out.doc.with_view(out.doc.view().with_mode(view.mode));
        messages.extend(out.messages);
    }
    if view.scales()[axis.index()] != scale {
        let out = set_scale(&current, axis, scale);
        if out.messages.iter().any(|m| m.level == Level::Error) {
            return Outcome { doc: doc.clone(), ..out };
        }
        current = out.doc;
        messages.extend(out.messages);
    }
    Outcome { doc: current, messages, value: () }
}

/// The scales a box axis may have: a box drawn more than a million times longer or shorter
/// along one axis than another would be a line or a sheet, and the GPU's 32-bit floats
/// blur it.
const SCALE_LIMITS: (f64, f64) = (1e-6, 1e6);

/// Draw the 3D box `range / scale` long along `axis` (drawing only: sampling and the walls
/// stay in world units). Scale 1 is the default and removes the setting.
#[must_use]
pub fn set_scale(doc: &Document, axis: Axis, scale: f64) -> Outcome {
    let (lo, hi) = SCALE_LIMITS;
    if !(lo..=hi).contains(&scale) {
        return fail(
            doc,
            format!("A scale is a positive number from {} to {}.", format_g(lo, 3), format_g(hi, 3)),
        );
    }
    if doc.view().scales()[axis.index()] == scale {
        return nothing(doc, ());
    }
    let message = format!("Drawing the 3D box's {axis} axis at scale {}.", format_g(scale, 6));
    done(doc.with_view(doc.view().with_scale(axis, scale)), (), message)
}
