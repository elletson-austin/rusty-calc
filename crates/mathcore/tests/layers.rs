//! mathcore's concerns stay separate (docs/design/organization.md, O6): each folder of
//! `src/` uses only itself and the folders below it. One crate, so the compiler can't hold
//! this; this test does, by reading the `crate::…` paths in each file.
#![allow(clippy::disallowed_methods, reason = "a test that reads mathcore's own source files")]

use std::path::Path;

/// Each folder, and what it may use besides itself. The top (the files directly in `src/`)
/// and the feature folders (`FEATURES`) may use everything.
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
// files of the top (in `src/` or a feature folder), and within `numeric/`, where the folder rule can't see a cycle.
// A file may import (`crate::…`) only files of lower rank. Ranks come from the imports
// as they are; the exemption lists (edges that go up or sideways) are empty since O7b,
// and stay so: an edge that goes up is moved down, never listed. A list may only shrink.

/// The top: the files directly in `src/`, and those of the feature folders (O9c), named by
/// their module path. `lib.rs` re-exports everything and is the top. A feature folder's
/// `mod.rs` only declares its files, so it has no rank. `ode/solution.rs` and `work_out/`
/// are the insides of `ode.rs` and `work_out.rs` and count as them.
const TOP_RANKS: [(&str, u32); 48] = [
    ("types::value", 0),
    ("settled", 0),
    ("derivatives::implicit", 0),
    ("derivatives::jacobian", 0),
    ("derivatives::paths", 1),
    ("vectors::operations", 2),
    ("derivatives::taylor", 0),
    ("plot::axis", 0),
    ("vectors::shaped", 1),
    ("matrix::value", 1),
    ("definitions::grid", 1),
    ("definitions::set", 2),
    ("matrix::eigen", 4),
    ("matrix::numbers", 2),
    ("derivatives::linearization", 0),
    ("work_out", 3),
    ("definitions::parse", 4),
    ("plot::equation", 5),
    ("vectors::field", 6),
    ("plot::parametric", 6),
    ("plot::sampling", 7),
    ("plot::tangent", 8),
    ("plot::restrict", 8),
    ("critical::proven", 8),
    ("critical::curves", 9),
    ("critical::hessdet", 8),
    ("critical::exact", 9),
    ("exact_points", 8),
    ("constrained::curves", 8),
    ("constrained::exact", 9),
    ("critical::numeric", 10),
    ("critical::space", 10),
    ("equilibria", 10),
    ("constrained::numeric", 10),
    ("constrained::space", 10),
    ("plot::meaning", 8),
    ("solve_call", 8),
    ("ode", 8),
    ("risch_checks", 8),
    ("types::formula", 9),
    ("types::rules", 1),
    ("maps::map", 9),
    ("maps::diagram", 10),
    ("maps::run", 11),
    ("maps::coloring", 12),
    ("critical::measured", 11),
    ("constrained::measured", 11),
    ("lib", 13),
];

/// (from, to): `from` imports `to`, which is not of lower rank. Remove a line when the
/// import goes; never add one (give the file a better rank, or move the code).
const TOP_EXEMPT: [(&str, &str); 0] = [];

/// The folders of `src/` that group the top's files by feature.
const FEATURES: [&str; 9] =
    ["constrained", "critical", "definitions", "derivatives", "maps", "matrix", "plot", "types", "vectors"];

const NUMERIC_RANKS: [(&str, u32); 31] = [
    ("grid", 1),
    ("iterate", 1),
    ("ticks", 1),
    ("random", 1),
    ("special", 1),
    ("quadrature", 1),
    ("coefficient", 1),
    ("adaptive", 4),
    ("alternating", 5),
    ("contours", 2),
    ("scalar", 2),
    ("complex", 3),
    ("roots", 4),
    ("root_sum::unwind", 4),
    ("root_sum", 5),
    ("compile", 6),
    ("lanes", 7),
    ("measured", 8),
    ("dual", 7),
    ("bounded", 7),
    ("find_constrained", 8),
    ("find_critical", 7),
    ("find_space", 8),
    ("float_field", 1),
    ("find_constrained_space", 9),
    ("find_roots", 7),
    ("wgsl::writer", 1),
    ("wgsl::complex", 7),
    ("wgsl", 8),
    ("complex_scalar", 6),
    ("ode", 7),
];

const NUMERIC_EXEMPT: [(&str, &str); 0] = [];

/// The identifier `text` starts with.
fn word(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_ascii_alphanumeric() && c != '_');
    &text[..end.unwrap_or(text.len())]
}

/// Every `.rs` file of `dir` and of its feature folders, under its module path (`plot::axis`).
/// `mod.rs` is left out, after checking that it imports nothing.
fn ranked_files(dir: &Path, features: &[&str]) -> Vec<(String, std::path::PathBuf)> {
    let mut files = Vec::new();
    for folder in std::iter::once("").chain(features.iter().copied()) {
        let inside = dir.join(folder.replace("::", "/"));
        for entry in std::fs::read_dir(inside).expect("the folder exists") {
            let path = entry.expect("a readable entry").path();
            if path.is_dir() || path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).expect("a file name");
            if stem == "mod" {
                let source = std::fs::read_to_string(&path).expect("a readable file");
                assert!(
                    folder.is_empty() || !source.contains("use "),
                    "{} only declares its files",
                    path.display()
                );
                continue;
            }
            let name = if folder.is_empty() { stem.to_owned() } else { format!("{folder}::{stem}") };
            files.push((name, path));
        }
    }
    files
}

/// The subfolders of `dir`, as module paths (`root_sum`), however deep.
fn subfolders(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut left = vec![String::new()];
    while let Some(folder) = left.pop() {
        for entry in std::fs::read_dir(dir.join(folder.replace("::", "/"))).expect("the folder exists") {
            let path = entry.expect("a readable entry").path();
            if path.is_dir() {
                let name = path.file_name().and_then(|s| s.to_str()).expect("a folder name");
                let name = if folder.is_empty() { name.to_owned() } else { format!("{folder}::{name}") };
                found.push(name.clone());
                left.push(name);
            }
        }
    }
    found
}

/// Every edge (from, to) between the ranked files of `dir`, and the ranks check: panics on a
/// file without a rank, an unreadable import.
fn file_edges(
    dir: &Path,
    prefix: &str,
    ranks: &[(&str, u32)],
    features: &[&str],
    skipped: &[&str],
) -> Vec<(String, String)> {
    let mut edges = Vec::new();
    for (stem, path) in ranked_files(dir, features) {
        assert!(
            ranks.iter().any(|(name, _)| *name == stem),
            "{} has no rank: add it to the ranks in tests/layers.rs, above the files it imports \
             and below the files that import it",
            path.display()
        );
        let source = std::fs::read_to_string(&path).expect("a readable file");
        // a folder beside a file of its name (`root_sum.rs`, `root_sum/`) holds that file's
        // insides: the file uses them (it declares them), so it ranks above them
        let parent = stem.rsplit_once("::").map(|(p, _)| p).filter(|p| ranks.iter().any(|(n, _)| n == p));
        if let Some(parent) = parent {
            edges.push((parent.to_owned(), stem.clone()));
        }
        // a relative path would reach a file of the folder (or the parent) unseen
        let globs = if parent.is_some() { 0 } else { source.matches("use super::*;").count() };
        assert!(
            !stem.contains("::") || source.matches("super::").count() == globs,
            "{} reaches a file with `super::`: write `crate::…`",
            path.display()
        );
        for (at, _) in source.match_indices(prefix) {
            let mut rest = &source[at + prefix.len()..];
            let mut name = word(rest).to_owned();
            if features.contains(&name.as_str()) {
                rest = rest[name.len()..].strip_prefix("::").unwrap_or_default();
                let inside = format!("{name}::{}", word(rest));
                // `root_sum::Range` is an item of root_sum.rs, not a file in root_sum/
                let is_file = |n: &str| ranks.iter().any(|(ranked, _)| *ranked == n);
                if !is_file(&name) || is_file(&inside) {
                    name = inside;
                }
            }
            assert!(
                !name.is_empty() && !name.ends_with("::"),
                "{} has a `{prefix}…{{…}}` import, which layers.rs can't read: write one `use` per module",
                path.display()
            );
            if name == stem || skipped.contains(&name.as_str()) {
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

fn check_ranks(
    dir: &str,
    prefix: &str,
    ranks: &[(&str, u32)],
    exempt: &[(&str, &str)],
    features: &[&str],
    skipped: &[&str],
) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(dir);
    let edges = file_edges(&path, prefix, ranks, features, skipped);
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
        let file = format!("{}.rs", name.replace("::", "/"));
        assert!(path.join(file).exists(), "{name} is ranked but is not a file of {dir}/");
    }
}

#[test]
fn top_level_files_import_only_lower_ranks() {
    let skipped = ["cas", "exact", "lang", "numeric"];
    check_ranks("", "crate::", &TOP_RANKS, &TOP_EXEMPT, &FEATURES, &skipped);
}

#[test]
fn numeric_files_import_only_lower_ranks() {
    let numeric = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("numeric");
    let folders = subfolders(&numeric);
    let folders: Vec<&str> = folders.iter().map(String::as_str).collect();
    check_ranks("numeric", "crate::numeric::", &NUMERIC_RANKS, &NUMERIC_EXEMPT, &folders, &[]);
}
