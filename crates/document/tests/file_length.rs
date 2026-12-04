//! O8b: a cap on the length of a source file. The files over it today are listed with their
//! size, and a listed size may only fall. Raising the cap or a number is the user's call.

mod ratchet_common;

use std::collections::BTreeMap;

const CAP: usize = 800;

/// Over the cap on 2026-12-03: (file, its lines then). Split the file to lower or remove
/// a line; never raise one.
const EXEMPT: [(&str, usize); 5] = [
    ("crates/document/src/actions.rs", 1280),
    ("crates/document/src/plot.rs", 873),
    ("crates/mathcore/src/cas/canon.rs", 1777),
    ("crates/mathcore/src/lang/expr.rs", 811),
    ("crates/render/src/meshes.rs", 1142),
];

#[test]
fn source_files_stay_under_the_cap() {
    let exempt: BTreeMap<&str, usize> = EXEMPT.into_iter().collect();
    let files = ratchet_common::source_files();
    for (path, text) in &files {
        let lines = text.lines().count();
        match exempt.get(path.as_str()) {
            None => assert!(
                lines <= CAP,
                "{path} is {lines} lines, over the cap of {CAP}. Split it into files with one \
                 concern each. Do not raise the cap or add an exemption (that is the user's call)."
            ),
            Some(&listed) => {
                assert!(
                    lines <= listed,
                    "{path} grew to {lines} lines, past its listed {listed} (the cap is {CAP}). \
                     Split it; do not raise the number (that is the user's call)."
                );
                assert!(
                    lines >= listed,
                    "{path} shrank to {lines} lines from the listed {listed}: lower its number in \
                     tests/file_length.rs to {lines}{}",
                    if lines <= CAP { " (it is under the cap: remove the line)" } else { "" }
                );
            }
        }
    }
    for name in exempt.keys() {
        assert!(
            files.iter().any(|(p, _)| p == name),
            "{name} is listed in tests/file_length.rs but is not a source file: remove the line"
        );
    }
}
