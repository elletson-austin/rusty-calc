//! O8a: a line budget on the files that grew back into changelogs twice.
//! Raising a number is the user's call, not a fix.

use std::fs;

const CLAUDE_MD_BUDGET: usize = 310; // 281 when set
const ARCHITECTURE_BLOCK_BUDGET: usize = 60; // 124 when set, 50 after O7a
const START_HERE_BUDGET: usize = 36; // 33 when set

// A test reading the repo's own docs; clippy bans file reads workspace-wide, and this
// one function is the exception (no src/ code does this).
#[allow(clippy::disallowed_methods)]
fn read_root(name: &str) -> Vec<String> {
    let path = format!("{}/../../{name}", env!("CARGO_MANIFEST_DIR"));
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    text.lines().map(str::to_owned).collect()
}

fn check(what: &str, size: usize, budget: usize) {
    assert!(
        size <= budget,
        "{what} is {size} lines, over its budget of {budget}. Do not raise the budget \
         (that is the user's call): move history to docs/history.md and details to \
         docs/design/, and keep this short."
    );
}

fn heading_index(lines: &[String], starts_with: &str, file: &str) -> usize {
    lines.iter().position(|l| l.starts_with(starts_with)).unwrap_or_else(|| {
        panic!("{file} has no heading starting with {starts_with:?}: renamed? update doc_budget.rs")
    })
}

#[test]
fn claude_md_stays_short() {
    let lines = read_root("CLAUDE.md");
    check("CLAUDE.md", lines.len(), CLAUDE_MD_BUDGET);
}

#[test]
fn architecture_block_stays_short() {
    let lines = read_root("CLAUDE.md");
    let h = heading_index(&lines, "## Architecture", "CLAUDE.md");
    let open = lines[h..]
        .iter()
        .position(|l| l.starts_with("```"))
        .unwrap_or_else(|| panic!("CLAUDE.md: no fenced block under \"## Architecture\""))
        + h;
    let close = lines[open + 1..]
        .iter()
        .position(|l| l.starts_with("```"))
        .unwrap_or_else(|| panic!("CLAUDE.md: the Architecture block is never closed"))
        + open
        + 1;
    check("CLAUDE.md's architecture block", close - open - 1, ARCHITECTURE_BLOCK_BUDGET);
}

#[test]
fn start_here_stays_short() {
    let lines = read_root("ROADMAP.md");
    let h = heading_index(&lines, "## Start here", "ROADMAP.md");
    let end = lines[h + 1..].iter().position(|l| l.starts_with("## ")).map_or(lines.len(), |p| p + h + 1);
    check("ROADMAP.md's \"Start here\"", end - h, START_HERE_BUDGET);
}
