//! The commands typed as a whole call, `solve(x^2 = 2, x)`. Each may hold an `=`, but it's
//! no definition, so they're read before anything else is. What they print is worked out in
//! their own modules (`actions`, `critical_points`, `equilibria_rows`,
//! `constrained_extrema`).

use super::Command;

/// `line` as `solve(…)`, `critical(…)`, `equilibria(…)` or `extrema(…)`, if it starts as
/// one: any case, the call kept as typed after a lower-case name.
pub(super) fn parse(line: &str) -> Option<Command> {
    // `solve(x^2 = 2, x)` (C4)
    call(line, "solve")
        .map(Command::Solve)
        // `critical(x^2 + y^2)`: the surface may have an `=` too (`critical(z = f(x, y))`)
        .or_else(|| call(line, "critical").map(Command::Critical))
        // `equilibria(x' = y, y' = -x)`: a system has its `=`s
        .or_else(|| call(line, "equilibria").map(Command::Equilibria))
        // `extrema(x + y, x^2 + y^2 = 1)`: the constraint has an `=` too
        .or_else(|| call(line, "extrema").map(Command::Extrema))
}

/// `line` with its name in lower case, if it starts with `name(`.
fn call(line: &str, name: &str) -> Option<String> {
    let start = line.get(..=name.len())?;
    let word = start.strip_suffix('(').filter(|word| word.eq_ignore_ascii_case(name))?;
    Some(format!("{name}{}", &line[word.len()..]))
}
