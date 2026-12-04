//! Shared by the ratchet tests (O8b, O8c): the `.rs` files under every crate's `src/`.

use std::fs;
use std::path::{Path, PathBuf};

/// (path relative to the workspace root, with `/`, text) of each `.rs` file under
/// `crates/*/src/`, sorted by path. A test reading the repo's own source; clippy bans file
/// reads workspace-wide, and these two functions are the exception.
#[allow(clippy::disallowed_methods)]
pub fn source_files() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    let mut crates: Vec<PathBuf> = fs::read_dir(root.join("crates"))
        .expect("crates/ exists")
        .map(|e| e.expect("a readable entry").path())
        .collect();
    crates.sort();
    for krate in crates {
        let mut dirs = vec![krate.join("src")];
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            for entry in entries {
                let path = entry.expect("a readable entry").path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = fs::read_to_string(&path).expect("a readable file");
                    let rel = path.strip_prefix(&root).expect("under the root");
                    found.push((rel.to_string_lossy().replace('\\', "/"), text));
                }
            }
        }
    }
    found.sort();
    assert!(found.len() > 50, "found only {} source files: is the path right?", found.len());
    found
}
