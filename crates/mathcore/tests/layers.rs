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
        // the folder's files, and those of its subfolders (cas/risch/ is cas's)
        let mut files = Vec::new();
        let mut folders = vec![src.join(folder)];
        while let Some(dir) = folders.pop() {
            for entry in std::fs::read_dir(&dir).expect("the folder exists") {
                let path = entry.expect("a readable entry").path();
                if path.is_dir() { folders.push(path) } else { files.push(path) }
            }
        }
        let mut checked = 0;
        for path in files {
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

// O8d: ranks inside a layer. The folders above are checked by `LAYERS`; this checks the
// files within the top, and within `numeric/`, where the folder rule can't see a cycle.
// A file may import (`crate::…`) only files of lower rank. Ranks come from the imports
// as they are; the exemption lists (edges that go up or sideways) are empty since O7b,
// and stay so: an edge that goes up is moved down, never listed. A list may only shrink.

/// The files directly in `src/`. `lib.rs` re-exports everything and is the top.
const TOP_RANKS: [(&str, u32); 35] = [
    ("types", 0),
    ("settled", 0),
    ("jacobian", 0),
    ("derivative_paths", 1),
    ("field_ops", 2),
    ("taylor", 0),
    ("axis", 0),
    ("shaped", 1),
    ("matrix", 1),
    ("defined", 2),
    ("eigen", 4),
    ("matrix_numbers", 2),
    ("linearization", 0),
    ("work_out", 3),
    ("definitions", 4),
    ("equation", 5),
    ("vector", 6),
    ("parametric", 6),
    ("sampling", 7),
    ("tangent", 8),
    ("restrict", 8),
    ("hessdet", 8),
    ("critical_exact", 9),
    ("exact_points", 8),
    ("constrained_exact", 9),
    ("critical", 10),
    ("equilibria", 10),
    ("constrained", 10),
    ("meaning", 8),
    ("solve", 8),
    ("ode", 8),
    ("risch_checks", 8),
    ("typing", 9),
    ("rules", 1),
    ("lib", 11),
];

/// (from, to): `from` imports `to`, which is not of lower rank. Remove a line when the
/// import goes; never add one (give the file a better rank, or move the code).
const TOP_EXEMPT: [(&str, &str); 0] = [];

const NUMERIC_RANKS: [(&str, u32); 17] = [
    ("grid", 1),
    ("ticks", 1),
    ("random", 1),
    ("special", 1),
    ("quadrature", 1),
    ("contours", 2),
    ("scalar", 2),
    ("complex", 3),
    ("roots", 4),
    ("root_sum", 5),
    ("compile", 6),
    ("dual", 7),
    ("find_constrained", 8),
    ("find_critical", 7),
    ("find_roots", 7),
    ("wgsl", 7),
    ("ode", 7),
];

const NUMERIC_EXEMPT: [(&str, &str); 0] = [];

/// The names `source` reaches with `prefix` + name (`crate::` or `crate::numeric::`).
fn names_after(source: &str, prefix: &str) -> Vec<String> {
    let mut found: Vec<String> = source
        .match_indices(prefix)
        .map(|(at, _)| {
            let rest = &source[at + prefix.len()..];
            rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect()
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

/// Every edge (from, to) between files of `dir` (`.rs` files directly in it, `mod.rs`
/// left out), and the ranks check: panics on a file without a rank, an unreadable import.
fn file_edges(dir: &Path, prefix: &str, ranks: &[(&str, u32)], folders: &[&str]) -> Vec<(String, String)> {
    let mut edges = Vec::new();
    for entry in std::fs::read_dir(dir).expect("the folder exists") {
        let path = entry.expect("a readable entry").path();
        let stem = path.file_stem().and_then(|s| s.to_str()).expect("a file name").to_owned();
        if path.is_dir() || path.extension().is_none_or(|e| e != "rs") || stem == "mod" {
            continue;
        }
        assert!(
            ranks.iter().any(|(name, _)| *name == stem),
            "{} has no rank: add it to the ranks in tests/layers.rs, above the files it imports \
             and below the files that import it",
            path.display()
        );
        let source = std::fs::read_to_string(&path).expect("a readable file");
        for name in names_after(&source, prefix) {
            assert!(
                !name.is_empty(),
                "{} has a `{prefix}{{…}}` import, which layers.rs can't read: write one `use` per module",
                path.display()
            );
            if name == stem || folders.contains(&name.as_str()) {
                continue;
            }
            assert!(
                ranks.iter().any(|(n, _)| *n == name),
                "{} uses {prefix}{name}, which has no rank (not a file of this folder?)",
                path.display()
            );
            edges.push((stem.clone(), name));
        }
    }
    edges
}

fn rank_of(ranks: &[(&str, u32)], name: &str) -> u32 {
    ranks.iter().find(|(n, _)| *n == name).map(|(_, r)| *r).expect("a ranked file")
}

fn check_ranks(dir: &str, prefix: &str, ranks: &[(&str, u32)], exempt: &[(&str, &str)], folders: &[&str]) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(dir);
    let edges = file_edges(&path, prefix, ranks, folders);
    for (from, to) in &edges {
        let listed = exempt.iter().any(|(f, t)| f == from && t == to);
        assert!(
            listed || rank_of(ranks, from) > rank_of(ranks, to),
            "{from} imports {to}, which is not of lower rank ({} vs {}). Do not add an exemption: \
             move the shared code down, or rerank in tests/layers.rs if the import is right",
            rank_of(ranks, from),
            rank_of(ranks, to)
        );
    }
    for (from, to) in exempt {
        assert!(
            edges.iter().any(|(f, t)| f == from && t == to),
            "the exemption {from} -> {to} no longer exists: remove it from the list in tests/layers.rs"
        );
    }
    for (name, _) in ranks {
        assert!(path.join(format!("{name}.rs")).exists(), "{name} is ranked but is not a file of {dir}/");
    }
}

#[test]
fn top_level_files_import_only_lower_ranks() {
    let folders = ["cas", "exact", "lang", "numeric"];
    check_ranks("", "crate::", &TOP_RANKS, &TOP_EXEMPT, &folders);
}

#[test]
fn numeric_files_import_only_lower_ranks() {
    check_ranks("numeric", "crate::numeric::", &NUMERIC_RANKS, &NUMERIC_EXEMPT, &[]);
}
