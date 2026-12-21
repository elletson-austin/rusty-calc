//! The Lorenz preset's numbers (presets.rs): an old `lorenz` line's settings, and the box
//! the preset sets.

use document::LorenzSettings;

fn old(text: &str) -> LorenzSettings {
    LorenzSettings::from_old_line(text).unwrap_or_else(|| panic!("{text} is an old lorenz line"))
}

#[test]
fn an_old_line_reads_every_setting_in_any_order_and_case() {
    let s = old("Lorenz SIGMA 12 rho 20 Beta 2.5 dt 0.002 steps 4 num_points 2000 seed 3");
    assert_eq!(s, LorenzSettings { sigma: 12.0, rho: 20.0, beta: 2.5, step: 0.008, count: 2000, seed: 3 });
    assert_eq!(old("lorenz"), LorenzSettings::default());
    assert_eq!(LorenzSettings::from_old_line("plot lorenz"), None);
    assert_eq!(LorenzSettings::from_old_line(""), None);
}

/// A setting that doesn't read, or would break a bound, keeps the default.
#[test]
fn a_bad_setting_keeps_the_default() {
    let default = LorenzSettings::default();
    for bad in [
        "lorenz num_points 2.5",
        "lorenz num_points -1",
        "lorenz num_points 1e7",
        "lorenz seed 0.5",
        "lorenz seed -3",
        "lorenz seed 1e17",
        "lorenz rho inf",
        "lorenz rho x",
        "lorenz dt 0",
        "lorenz steps 0",
        "lorenz dt 1e300 steps 1e300",
        "lorenz rho",
    ] {
        assert_eq!(old(bad), default, "{bad}");
    }
    // the edges are allowed
    assert_eq!(old("lorenz num_points 1000000").count, 1_000_000);
    assert_eq!(old("lorenz num_points 0").count, 0);
    assert_eq!(old("lorenz seed 9007199254740992").seed, 1 << 53);
    // dt and steps multiply, each defaulting on its own (0.001 × 5)
    assert_eq!(old("lorenz dt 0.002").step, 0.002 * 5.0);
    assert_eq!(old("lorenz steps 2").step, 0.001 * 2.0);
}

#[test]
fn the_box_reaches_past_the_attractor_in_tens() {
    // w = |ρ| + 2, h = 2|ρ| + 4, each rounded up to tens
    assert_eq!(LorenzSettings::default().reach(), [(-30.0, 30.0), (-30.0, 30.0), (0.0, 60.0)]);
    let at = |rho: f64| LorenzSettings { rho, ..LorenzSettings::default() }.reach();
    assert_eq!(at(20.0), [(-30.0, 30.0), (-30.0, 30.0), (0.0, 50.0)]);
    assert_eq!(at(-20.0), at(20.0));
    assert_eq!(at(8.0), [(-10.0, 10.0), (-10.0, 10.0), (0.0, 20.0)]);
}
