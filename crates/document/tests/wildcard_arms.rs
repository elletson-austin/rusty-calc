//! O8c: a count of `_ =>` arms per source file. A wildcard arm hides a variant added later
//! (CLAUDE.md: match exhaustively on our own enums); those that match egui events, tuples
//! and numbers are fine, but each new one should be a decision. A file's count may only
//! fall; a file not listed has none. Raising a number is the user's call. A count that fell
//! passes as it is (the user's call, 2026-12-03): lowering its number is welcome, not required.

mod ratchet_common;

use std::collections::BTreeMap;

/// Counts on 2026-12-03 (the text `_ =>`, wherever it is, 129 in all after O7f).
const COUNTS: [(&str, usize); 57] = [
    ("crates/app/src/editor.rs", 4),
    ("crates/app/src/editor_keys.rs", 2),
    ("crates/app/src/files.rs", 1),
    ("crates/app/src/interactive.rs", 1),
    ("crates/app/src/viewport/cache.rs", 1),
    ("crates/app/src/viewport/mod.rs", 1),
    ("crates/document/src/actions.rs", 9),
    ("crates/document/src/actions/math.rs", 1), // moved out of actions.rs: the same arm
    ("crates/document/src/commands.rs", 8),
    ("crates/document/src/document.rs", 7),
    ("crates/document/src/plot.rs", 7),
    ("crates/document/src/presets.rs", 1),
    ("crates/document/src/reading.rs", 4),
    ("crates/document/src/script.rs", 1),
    ("crates/document/src/session.rs", 2),
    ("crates/mathcore/src/cas/apart.rs", 1),
    ("crates/mathcore/src/cas/calculus.rs", 1),
    ("crates/mathcore/src/cas/canon.rs", 1),
    ("crates/mathcore/src/cas/canon/arith.rs", 3), // the rest moved out of canon.rs: the same arms
    ("crates/mathcore/src/cas/canon/guards.rs", 1),
    ("crates/mathcore/src/cas/canon/rules.rs", 2),
    ("crates/mathcore/src/cas/canon/order.rs", 1), // moved with `walk` out of canon.rs: the same arm
    ("crates/mathcore/src/cas/factor.rs", 2),
    ("crates/mathcore/src/cas/integrate.rs", 7),
    ("crates/mathcore/src/cas/mpoly.rs", 2),
    ("crates/mathcore/src/cas/poly.rs", 3),
    ("crates/mathcore/src/cas/risch/convert.rs", 2),
    ("crates/mathcore/src/cas/risch/log_part.rs", 1),
    ("crates/mathcore/src/cas/risch/rational.rs", 2),
    ("crates/mathcore/src/cas/solve.rs", 1),
    ("crates/mathcore/src/cas/trig_integrals.rs", 4),
    ("crates/mathcore/src/definitions.rs", 1),
    ("crates/mathcore/src/equation.rs", 1),
    ("crates/mathcore/src/linearization.rs", 2), // moved with `linearize` out of tangent.rs (O7b): the same arms
    ("crates/mathcore/src/exact/integer.rs", 3),
    ("crates/mathcore/src/exact/nat.rs", 1),
    ("crates/mathcore/src/lang/parser.rs", 4),
    ("crates/mathcore/src/lang/tokenizer.rs", 3),
    ("crates/mathcore/src/numeric/contours.rs", 1),
    ("crates/mathcore/src/numeric/dual.rs", 1),
    ("crates/mathcore/src/numeric/grid.rs", 1),
    ("crates/mathcore/src/numeric/special.rs", 1),
    ("crates/mathcore/src/ode.rs", 1),
    ("crates/mathcore/src/parametric.rs", 1),
    ("crates/mathcore/src/restrict.rs", 2),
    ("crates/mathcore/src/risch_checks.rs", 1),
    ("crates/mathcore/src/sampling.rs", 1),
    ("crates/mathcore/src/solve.rs", 2),
    ("crates/mathcore/src/tangent.rs", 1),
    ("crates/mathcore/src/work_out.rs", 6),
    ("crates/render/src/frame.rs", 1),
    ("crates/render/src/integral.rs", 3),
    ("crates/render/src/meshes/contours.rs", 2),
    ("crates/render/src/meshes/curves.rs", 1),
    ("crates/render/src/meshes/fields.rs", 2),
    ("crates/render/src/picking.rs", 1),
    ("crates/render/src/readout.rs", 1),
];

#[test]
fn wildcard_arms_only_fall() {
    let listed: BTreeMap<&str, usize> = COUNTS.into_iter().collect();
    let files = ratchet_common::source_files();
    for (path, text) in &files {
        let found = text.matches("_ =>").count();
        let allowed = listed.get(path.as_str()).copied().unwrap_or(0);
        assert!(
            found <= allowed,
            "{path} has {found} `_ =>` arms, over its {allowed}. Name the variants instead, so a \
             new one is a compile error; if the match is on an egui event, a tuple or a number, \
             the user decides whether the count may rise."
        );
    }
    for name in listed.keys() {
        assert!(
            files.iter().any(|(p, _)| p == name),
            "{name} is listed in tests/wildcard_arms.rs but is not a source file: remove the line"
        );
    }
}
