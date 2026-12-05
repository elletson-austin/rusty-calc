//! The messages of a fixed list of commands stay the same.
//!
//! `regression/commands.txt` is run through a Session, and its log is compared line by line
//! with `regression/expected_log.txt`. These began as a comparison with the old Python
//! version, retired on 2026-12-04 (docs/design/organization.md, O8i); the log now holds
//! what Rust says today, including the places it was changed on purpose (exact fractions,
//! parse errors that say where, plots matched by meaning, ranges in 3D).

use document::{Level, Session};

#[test]
fn command_messages_stay_the_same() {
    let commands = include_str!("regression/commands.txt");
    let expected_log = include_str!("regression/expected_log.txt");

    let mut session = Session::new();
    for line in commands.lines() {
        session.run_command(line);
    }
    let actual: Vec<String> = session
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

    let expected: Vec<&str> = expected_log.lines().collect();
    for (i, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
        assert_eq!(actual, expected, "message {} of the log differs", i + 1);
    }
    assert_eq!(actual.len(), expected.len(), "different number of messages");
}
