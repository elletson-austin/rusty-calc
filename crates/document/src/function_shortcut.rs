//! `plot f` and `contour f` for a defined function `f` (docs/design/editor.md, "Later,
//! optional: `plot f` / `contour f`", decided 2026-12-03): the same as typing its row,
//! `z = f(x, y)`. Pure: text in, the equation text to plot out.

use mathcore::{free_vars, graph_of};

use crate::document::Document;

/// What `plot`/`contour` should be given for `text`: the row `z = f(x, y)` when `text` is
/// the name of a defined function, `text` itself when it isn't a function name (the usual
/// reading takes over), and an error when the shortcut would plot something other than
/// the function: its parameters must be axes (`graph_of`'s message), at most two, and
/// each one used (typed back, `z = f(x, y)` with `f(x, y) = x` is the curve z = x, not the
/// surface `graph_of` draws, so the row would change when read again).
pub(crate) fn function_row(doc: &Document, text: &str) -> Result<String, String> {
    let name = text.trim();
    let defs = doc.resolved();
    // a field, a point or a matrix is drawn by its name, in its type's default (R3c)
    let drawn_by_name =
        defs.vectors().contains_key(name) || defs.shaped(name).is_some() || defs.matrix(name).is_some();
    if !defs.order().iter().any(|defined| defined == name) || defs.constant(name).is_some() || drawn_by_name {
        return Ok(text.to_string());
    }
    let graph = graph_of(name, defs).map_err(|e| e.to_string())?;
    let used = free_vars(&graph.expr);
    let ignored: Vec<&str> =
        graph.inputs.iter().map(|axis| axis.name()).filter(|a| !used.contains(*a)).collect();
    if let Some(first) = ignored.first() {
        return Err(format!(
            "Can't plot {name} by its name: it ignores {first}, so the row {} would read as a \
             different plot. Type the row yourself if that's the plot you want",
            graph.text
        ));
    }
    Ok(graph.text)
}
