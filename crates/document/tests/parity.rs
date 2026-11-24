//! The same commands give the same messages as the Python version.
//!
//! `parity/commands.txt` is run through a Session, and its log is compared line by line
//! with `parity/python_log.txt`, which the Python version produced (`parity/replay.py`
//! regenerates it). Deliberate differences are listed in `KNOWN_DIFFERENCES`.

use document::{Level, Session};

/// (Python's line, Rust's line). Each one is explained in docs/python-differences.md.
const KNOWN_DIFFERENCES: [(&str, &str); 5] = [
    // numbers are exact (Track C, C1b): 1/3 is the fraction, not a decimal
    ("info: 1/3 = 0.3333333333333333", "info: 1/3 = 1/3"),
    // wrong argument counts are parse errors, so they say where
    (
        "error: Can't plot 'sin(x, 2)': sin() can't take 2 argument(s)",
        "error: Can't plot 'sin(x, 2)': sin() can't take 2 argument(s) (at position 0)",
    ),
    // plots are matched by meaning: with `z = x*y` and `contour x*y` both plotted,
    // `remove x*y` means either, so it asks (Python matched the text, so only the contour)…
    (
        "info: Removed x*y (contour)",
        "error: 'x*y' is plotted more than one way. Use 'remove surface x*y' or 'remove contour x*y'.",
    ),
    // …and the next line, `remove contour x*y`, removes it, rather than finding it gone
    ("error: No contour 'x*y'", "info: Removed x*y (contour)"),
    // ranges work in 3D: they set the walls of the box that plots are cut off at
    ("error: Ranges only apply in 2D views. Switch with 'view xy' first.", "info: Set x range to [1, 2]."),
];

#[test]
fn messages_match_the_python_version() {
    let commands = include_str!("parity/commands.txt");
    let python_log = include_str!("parity/python_log.txt");

    let mut session = Session::new();
    for line in commands.lines() {
        session.run_command(line);
    }
    let rust_log: Vec<String> = session
        .log()
        .iter()
        .map(|m| {
            let level = match m.level {
                Level::Info => "info",
                Level::Error => "error",
            };
            format!("{level}: {}", m.text)
        })
        .collect();

    let expected: Vec<&str> = python_log
        .lines()
        .map(|line| KNOWN_DIFFERENCES.iter().find(|(py, _)| *py == line).map_or(line, |(_, rust)| *rust))
        .collect();
    for (i, (rust, python)) in rust_log.iter().zip(&expected).enumerate() {
        assert_eq!(rust, python, "message {} of the log differs", i + 1);
    }
    assert_eq!(rust_log.len(), expected.len(), "different number of messages");
}
