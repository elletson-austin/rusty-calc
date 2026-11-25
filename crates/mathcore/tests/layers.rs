//! mathcore's concerns stay separate (docs/design/organization.md, O6): each folder of
//! `src/` uses only itself and the folders below it. One crate, so the compiler can't hold
//! this; this test does, by reading the `crate::…` paths in each file.
#![allow(clippy::disallowed_methods, reason = "a test that reads mathcore's own source files")]

use std::path::Path;

/// Each folder, and what it may use besides itself. The top (the files directly in `src/`)
/// may use everything.
const LAYERS: [(&str, &[&str]); 4] = [
    ("exact", &[]),
    ("lang", &["exact"]),
    // exact work: never numeric (O2), never the top
    ("cas", &["exact", "lang"]),
    ("numeric", &["exact", "lang", "cas"]),
];

/// The top-level modules (and folders) `path` reaches with `crate::name`.
fn uses(source: &str) -> Vec<String> {
    let mut found: Vec<String> = source
        .match_indices("crate::")
        .map(|(at, _)| {
            let rest = &source[at + "crate::".len()..];
            rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect()
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

#[test]
fn each_concern_uses_only_the_ones_below_it() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (folder, allowed) in LAYERS {
        let files = std::fs::read_dir(src.join(folder)).expect("the folder exists");
        let mut checked = 0;
        for file in files {
            let path = file.expect("a readable entry").path();
            let source = std::fs::read_to_string(&path).expect("a readable file");
            for used in uses(&source) {
                assert!(
                    used == folder || allowed.contains(&used.as_str()),
                    "{} uses crate::{used}, but {folder}/ may use only {allowed:?}",
                    path.display()
                );
            }
            checked += 1;
        }
        assert!(checked > 0, "{folder}/ has files");
    }
}

#[test]
fn the_check_sees_a_path_that_reaches_up() {
    // planted: what a CAS file evaluating numerically would contain
    assert_eq!(
        uses("use crate::numeric::compile::compile;\nuse crate::cas::canon::Canon;"),
        ["cas", "numeric"]
    );
}
