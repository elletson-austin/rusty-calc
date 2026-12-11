//! ODE systems (Step 5a, docs/design/odes.md): reading prime notation, and stepping by
//! Euler, RK2 (Heun) and RK4, one state or many at once.

mod common;

use common::assert_close;
use mathcore::{Definitions, Method, OdeSystem, is_ode, parse_definition, parse_ode_with, system_field};

fn ode(text: &str) -> OdeSystem {
    parse_ode_with(text, &Definitions::default()).unwrap_or_else(|e| panic!("{text}: {e}"))
}

fn refused(text: &str) -> String {
    parse_ode_with(text, &Definitions::default()).expect_err(text).to_string()
}

/// The last point of the trajectory from `start` at `t0` to `t1` in `steps` steps.
fn end(system: &OdeSystem, method: Method, t0: f64, start: &[f64], t1: f64, steps: usize) -> Vec<f64> {
    let points = system.trajectory(method, t0, start, t1, steps).unwrap();
    assert_eq!(points.len(), steps + 1, "every step is finite here");
    points.last().unwrap().1.clone()
}

#[test]
fn reading_prime_notation() {
    let s = ode("x' = y, y' = -x");
    assert_eq!(s.state(), ["x", "y"]);
    assert_eq!(s.independent(), "t");
    assert!(!s.is_one_equation());
    // the time is read from the text (R3e, decision 7): the variable on the right that is
    // neither a state variable nor a constant, t when there's none
    let s = ode("y' = x - y");
    assert_eq!(s.state(), ["y"]);
    assert_eq!(s.independent(), "x");
    assert!(s.is_one_equation());
    assert_eq!(ode("y' = t*y").independent(), "t");
    assert_eq!(ode("y' = -y").independent(), "t");
    assert_eq!(ode("x' = -x").state(), ["x"], "one equation in any name");
    // higher order: the state is y and its derivatives below the highest
    let s = ode("y'' = -y - 0.5*y'");
    assert_eq!(s.state(), ["y", "y'"]);
    assert_eq!(s.independent(), "t");
    assert_eq!(ode("y'' = -y + cos(x)").independent(), "x");
    let s = ode("x' = sin(t)*y, y' = -x, z' = x*y");
    assert_eq!(s.state(), ["x", "y", "z"]);
    assert!(s.uses_time());
    // a constant isn't the time
    let defs = Definitions::new(&[parse_definition("k = 2").unwrap()]).unwrap();
    assert_eq!(parse_ode_with("y' = k*x*y", &defs).unwrap().independent(), "x");
    // what's a system and what isn't
    assert!(is_ode("x' = y, y' = -x"));
    assert!(is_ode("  y'' = -y"));
    assert!(!is_ode("y = x^2"));
    assert!(!is_ode("a = 2"));
    assert!(!is_ode("f(x) = x^2"));
}

#[test]
fn what_isnt_a_system() {
    assert!(
        refused("x' = y, y' = z, z' = w, w' = x").contains("3"),
        "{}",
        refused("x' = y, y' = z, z' = w, w' = x")
    );
    assert!(refused("x'' = -x, y'' = -y").contains("3"), "{}", refused("x'' = -x, y'' = -y"));
    assert!(refused("x' = y, x' = 2").contains("twice"), "{}", refused("x' = y, x' = 2"));
    // two variables besides the state: one is the time, the other should be a constant
    let two = refused("y' = x*t*y");
    assert_eq!(
        two,
        "t and x are on the right, besides the state: one is the time, so define the other as a constant (x = 1)"
    );
    assert!(refused("y'' = y''").contains("y''"), "{}", refused("y'' = y''"));
    assert!(refused("t' = 1, y' = t").contains("t"), "{}", refused("t' = 1, y' = t"));
    assert!(refused("x' = y, y'").contains("="), "{}", refused("x' = y, y'"));
}

#[test]
fn definitions_inline() {
    let defs = Definitions::new(&[
        parse_definition("sigma = 10").unwrap(),
        parse_definition("rho = 28").unwrap(),
        parse_definition("b = 8/3").unwrap(),
    ])
    .unwrap();
    let lorenz = parse_ode_with("x' = sigma*(y - x), y' = x*(rho - z) - y, z' = x*y - b*z", &defs).unwrap();
    // the rates at (1, 1, 1): (0, 26, 1 − 8/3), so one Euler step of 0.01 is by hand
    let next = end(&lorenz, Method::Euler, 0.0, &[1.0, 1.0, 1.0], 0.01, 1);
    assert_close(next[0], 1.0, 0.0, 1e-15);
    assert_close(next[1], 1.26, 0.0, 1e-15);
    assert_close(next[2], 1.0 - 0.01 * 5.0 / 3.0, 0.0, 1e-15);
}

#[test]
fn exponential_decay() {
    let s = ode("y' = -y");
    let y = end(&s, Method::Rk4, 0.0, &[1.0], 1.0, 100);
    assert_close(y[0], (-1.0f64).exp(), 0.0, 1e-9);
    // backwards: from x = 0 to x = −1
    let y = end(&s, Method::Rk4, 0.0, &[1.0], -1.0, 100);
    assert_close(y[0], 1.0f64.exp(), 0.0, 1e-8);
}

#[test]
fn each_method_has_its_order() {
    // halving the step divides the error by 2^order: Euler 1, RK2 2, RK4 4
    let s = ode("y' = y*cos(x)");
    let exact = 1.0f64.sin().exp();
    for (method, order) in [(Method::Euler, 1), (Method::Rk2, 2), (Method::Rk4, 4)] {
        let error = |steps: usize| (end(&s, method, 0.0, &[1.0], 1.0, steps)[0] - exact).abs();
        let ratio = error(40) / error(80);
        let expected = f64::from(2u32.pow(order));
        assert!(
            (ratio / expected - 1.0).abs() < 0.15,
            "{method:?}: ratio {ratio}, expected about {expected}"
        );
    }
}

#[test]
fn the_oscillator_keeps_its_energy() {
    let s = ode("x' = y, y' = -x");
    let steps = 10 * 628; // ten periods, dt ≈ 0.01
    let p = end(&s, Method::Rk4, 0.0, &[1.0, 0.0], 20.0 * std::f64::consts::PI, steps);
    assert_close(p[0] * p[0] + p[1] * p[1], 1.0, 0.0, 1e-6);
    // second order, the same oscillator: y'' = −y
    let s = ode("y'' = -y");
    let p = end(&s, Method::Rk4, 0.0, &[1.0, 0.0], std::f64::consts::PI, 1000);
    assert_close(p[0], -1.0, 0.0, 1e-9);
    assert_close(p[1], 0.0, 0.0, 1e-9);
}

#[test]
fn many_states_step_like_one() {
    let s = ode("x' = y - x*x, y' = -x + sin(t)");
    let starts = [[0.5, -1.0], [2.0, 0.25], [-1.0, 3.0]];
    let mut states: Vec<f64> = starts.iter().flatten().copied().collect();
    let mut t = 0.0;
    for _ in 0..50 {
        s.step_all(Method::Rk4, t, &mut states, 0.02);
        t += 0.02;
    }
    for (k, start) in starts.iter().enumerate() {
        let alone = end(&s, Method::Rk4, 0.0, start, 1.0, 50);
        assert_close(states[2 * k], alone[0], 0.0, 1e-12);
        assert_close(states[2 * k + 1], alone[1], 0.0, 1e-12);
    }
}

#[test]
fn a_blow_up_ends_the_curve() {
    // y' = y² from y(0) = 1 is 1/(1 − x): infinite at x = 1. The steps overflow a few past
    // it (numerically there's no sharp edge), and the curve ends there.
    let s = ode("y' = y^2");
    let points = s.trajectory(Method::Rk4, 0.0, &[1.0], 2.0, 2000).unwrap();
    assert!(points.len() < 2001, "it stops");
    let (x, y) = points.last().unwrap();
    assert!(*x < 1.05 && y[0].is_finite() && y[0] > 1e3, "last point ({x}, {y:?})");
    // a bad start or step count is an error, not a panic
    assert!(s.trajectory(Method::Rk4, 0.0, &[1.0, 2.0], 1.0, 10).is_err());
    assert!(s.trajectory(Method::Rk4, 0.0, &[1.0], 1.0, 0).is_err());
    assert!(s.trajectory(Method::Rk4, 0.0, &[1.0], 1.0, usize::MAX).is_err());
}

#[test]
fn methods_by_name() {
    assert_eq!(Method::from_name("euler"), Some(Method::Euler));
    assert_eq!(Method::from_name("RK2"), Some(Method::Rk2));
    assert_eq!(Method::from_name("rk4"), Some(Method::Rk4));
    assert_eq!(Method::from_name("rk45"), None);
    for m in Method::ALL {
        assert_eq!(Method::from_name(m.name()), Some(m));
    }
}

// ---- solutions: `from` lines (5b) -------------------------------------------------

fn solution(system: &str, from: &str) -> mathcore::Solution {
    let defs = Definitions::default();
    mathcore::parse_solution_with(&ode(system), from, &defs)
        .unwrap_or_else(|e| panic!("{system} / from {from}: {e}"))
}

fn solution_refused(system: &str, from: &str) -> String {
    mathcore::parse_solution_with(&ode(system), from, &Definitions::default()).expect_err(from).to_string()
}

#[test]
fn a_system_starts_at_its_point() {
    // the oscillator from (1, 0): the unit circle, t from 0 to 10 by default, step 0.01
    let s = solution("x' = y, y' = -x", "(1, 0)");
    let points = s.points();
    assert_eq!(points.len(), 1001);
    assert_eq!(points[0], [1.0, 0.0, 0.0]);
    for p in &points {
        assert_close(p[0] * p[0] + p[1] * p[1], 1.0, 0.0, 1e-8);
        assert_eq!(p[2], 0.0, "two state variables lie in the xy plane");
    }
    // its own range, method and step, in any order
    let s = solution("x' = y, y' = -x", "(1, 0) for t from 0 to pi step 0.1 method euler");
    let points = s.points();
    assert_eq!(points.len(), 33); // ⌈π/0.1⌉ = 32 steps of π/32, and the start
    assert_eq!(s.method(), Method::Euler);
    let last = points.last().unwrap();
    assert!(last[0] < -1.0, "Euler spirals out: {last:?}");
    // three state variables: in 3D
    let s = solution("x' = -y, y' = x, z' = 1", "(1, 0, 0) for t from 0 to 1");
    assert_close(s.points().last().unwrap()[2], 1.0, 0.0, 1e-12);
}

#[test]
fn one_equation_runs_from_its_start() {
    // y' = y from (0, 1) is e^t, from t = 0 to 10 (R3e, decision 7: never the view's range)
    let s = solution("y' = y", "(0, 1)");
    assert_eq!(s.range(), (0.0, 10.0));
    let points = s.points();
    assert_eq!(points[0], [0.0, 1.0, 0.0]);
    assert_close(points.last().unwrap()[0], 10.0, 0.0, 1e-9);
    // from its own start, forward: (2, 1) runs t from 2 to 12
    assert_eq!(solution("y' = y", "(2, 1)").range(), (2.0, 12.0));
    // a range of its own, both ways from the start
    let s = solution("y' = y", "(0, 1) for t from -2 to 3");
    let points = s.points();
    assert_close(points.first().unwrap()[0], -2.0, 0.0, 1e-9);
    assert_close(points.last().unwrap()[0], 3.0, 0.0, 1e-9);
    for p in &points {
        assert_close(p[1], p[0].exp(), 1e-8, 0.0);
    }
    assert!(points.windows(2).all(|w| w[0][0] < w[1][0]), "in order along t");
    // in x when x is on the right
    let s = solution("y' = x*y", "(0, 1) for x from -1 to 1");
    assert_close(s.points().last().unwrap()[1], 0.5f64.exp(), 1e-8, 0.0);
    // second order: (t0, y0, y0'); y'' = -y from (0, 0, 1) is sin(t)
    let s = solution("y'' = -y", "(0, 0, 1) for t from -3 to 3");
    for p in s.points() {
        assert_close(p[1], p[0].sin(), 0.0, 1e-8);
    }
}

#[test]
fn what_a_from_line_refuses() {
    assert!(
        solution_refused("x' = y, y' = -x", "(1, 0, 0)").contains("2"),
        "{}",
        solution_refused("x' = y, y' = -x", "(1, 0, 0)")
    );
    assert!(solution_refused("y' = y", "(1)").contains("(t0, y0)"), "{}", solution_refused("y' = y", "(1)"));
    assert!(
        solution_refused("x' = y, y' = -x", "1, 0").contains("("),
        "{}",
        solution_refused("x' = y, y' = -x", "1, 0")
    );
    assert!(solution_refused("x' = y, y' = -x", "(1, 0) method rk45").contains("euler"));
    assert!(solution_refused("x' = y, y' = -x", "(1, 0) step 0").contains("step"));
    assert!(solution_refused("x' = y, y' = -x", "(1, 0) step 1e-9").contains("steps"));
    assert!(solution_refused("x' = y, y' = -x", "(1, 0) for x from 0 to 1").contains("variable is t"));
    assert!(solution_refused("y' = x*y", "(0, 1) for t from 0 to 1").contains("variable is x"));
    assert!(solution_refused("x' = y, y' = -x", "(a, 0)").contains("numbers"));
}

// ---- fields in the plane: `arrows` and `slopes` lines (5c) --------------------------

fn field(system: &str) -> mathcore::PlaneField {
    mathcore::plane_field(&ode(system), false).unwrap_or_else(|e| panic!("{system}: {e}"))
}

fn field_refused(system: &str) -> String {
    mathcore::plane_field(&ode(system), false).expect_err(system).to_string()
}

#[test]
fn a_systems_field_is_its_rates() {
    // the oscillator: F(x, y) = (y, −x)
    let f = field("x' = y, y' = -x");
    assert_eq!(f.at(1.0, 2.0), (2.0, -1.0));
    assert_eq!(f.at(0.0, 0.0), (0.0, 0.0), "an equilibrium");
    // state names other than x and y are drawn on the axes in order, like solutions
    assert_eq!(field("u' = 2*v, v' = u").at(3.0, 5.0), (10.0, 3.0));
}

#[test]
fn one_equations_field_is_one_and_its_slope() {
    // y' = f(x, y) is the field (1, f): a course's slope field
    let f = field("y' = x - y");
    assert_eq!(f.at(3.0, 1.0), (1.0, 2.0));
    assert_eq!(f.at(0.0, 0.0), (1.0, 0.0));
    // where f isn't defined, the slope isn't finite: the drawing leaves it out
    assert!(!field("y' = 1/x").at(0.0, 1.0).1.is_finite());
}

#[test]
fn only_fields_in_the_plane_are_drawn() {
    assert!(
        field_refused("x' = y, y' = -x, z' = 1").contains("3"),
        "{}",
        field_refused("x' = y, y' = -x, z' = 1")
    );
    // y'' = … has state (y, y'), but its field also depends on x: the phase plane is 5d's
    assert!(field_refused("y'' = -y").contains("second"), "{}", field_refused("y'' = -y"));
    // a field that changes with t would show only one moment of it
    let t = field_refused("x' = y, y' = -x + sin(t)");
    assert!(t.contains("t"), "{t}");
    // y' = f(x, y) may use x: x is a coordinate there, not time
    assert_eq!(field("y' = x").at(2.0, 0.0), (1.0, 2.0));
}

#[test]
fn a_fields_cost_is_its_systems() {
    let s = ode("x' = y, y' = -x");
    assert_eq!(mathcore::plane_field(&s, false).unwrap().cost(), s.cost());
}

// ---- the phase plane: `phase` on a line (5d) ----------------------------------------

fn phase_field(system: &str) -> Result<mathcore::PlaneField, String> {
    mathcore::plane_field(&ode(system), true).map_err(|e| e.to_string())
}

#[test]
fn a_phase_solution_is_drawn_as_y_and_y_prime() {
    // y'' = -y from y(0) = 2, y'(0) = 0: y = 2cos(x), y' = -2sin(x), the circle of radius 2
    let s = solution("y'' = -y", "(0, 2, 0) phase");
    assert!(s.is_phase());
    let points = s.points();
    assert_eq!(points[0], [2.0, 0.0, 0.0]);
    for p in &points {
        assert_close(p[0].hypot(p[1]), 2.0, 0.0, 1e-8);
    }
    // t from t0 to t0 + 10 unless given
    assert_eq!(points.len(), 1001);
    let s = solution("y'' = -y", "(0, 2, 0) for t from 0 to pi phase step 0.1");
    let last = *s.points().last().unwrap();
    assert_close(last[0], -2.0, 0.0, 1e-4); // y(π) = -2
    // without phase, the same line is the graph y(x)
    let s = solution("y'' = -y", "(0, 2, 0)");
    assert!(!s.is_phase());
}

#[test]
fn phase_is_for_second_order_equations() {
    assert!(solution_refused("y' = y", "(0, 1) phase").contains("second-order"));
    assert!(solution_refused("x' = y, y' = -x", "(1, 0) phase").contains("second-order"));
    assert!(solution_refused("y'' = -y", "(0, 1, 0) phase phase").contains("once"));
}

#[test]
fn a_phase_field_is_y_prime_and_y_double_prime() {
    // y'' = -y - 0.5y': F(y, y') = (y', -y - 0.5y')
    let f = phase_field("y'' = -y - 0.5*y'").unwrap();
    assert!(f.is_phase());
    assert_eq!(f.at(2.0, 1.0), (1.0, -2.5));
    // the pendulum
    assert_close(phase_field("y'' = -sin(y)").unwrap().at(1.0, 0.0).1, -1f64.sin(), 0.0, 1e-15);
    // a field that changes with x has no one picture
    assert!(phase_field("y'' = -y + cos(x)").unwrap_err().contains("uses x"));
    // only second order
    assert!(phase_field("y' = x - y").unwrap_err().contains("second-order"));
    assert!(phase_field("x' = y, y' = -x").unwrap_err().contains("second-order"));
    // without phase, a second-order equation's field points at phase
    assert!(field_refused("y'' = -y").contains("phase"), "{}", field_refused("y'' = -y"));
}

// ---- coverage round (O8j) ---------------------------------------------------------------

#[test]
fn a_system_knows_its_rates_and_refuses_a_second_equals() {
    let s = ode("x' = y, y' = -x");
    let rates: Vec<String> = s.rates().iter().map(ToString::to_string).collect();
    assert_eq!(rates, ["y", "-x"]);
    assert!(refused("x' = y = 2, y' = x").contains("each equation is written x' = …"));
    assert!(refused("x' y' = 2").contains("each equation is written x' = …"));
}

#[test]
fn a_solutions_settings_and_how_many_steps_it_may_take() {
    let defs = Definitions::default();
    let from = |system: &str, line: &str| mathcore::parse_solution_with(&ode(system), line, &defs).unwrap();
    // a system: t from 0 to 10 by 0.01 (rk4) unless said; 10 / 0.1 = 100 steps
    let s = from("x' = y, y' = -x", "(1, 0) step 0.1");
    assert_eq!((s.method(), s.step(), s.range()), (Method::Rk4, 0.1, (0.0, 10.0)));
    assert_eq!(s.max_steps(), 100);
    // one equation with no range: from its start, 10 forward (R3e), 1000 steps of 0.01
    let s = from("y' = y", "(0, 1)");
    assert_eq!(s.step(), mathcore::DEFAULT_STEP);
    assert_eq!(s.max_steps(), 1000);
    // a range of its own from t0 = 0: (0 - -1)/0.5 = 2 steps back and (2 - 0)/0.5 = 4 forward
    let s = from("y' = y", "(0, 1) for t from -1 to 2 step 0.5");
    assert_eq!(s.max_steps(), 6);
}

#[test]
fn a_start_that_is_not_finite_has_no_trajectory_and_a_third_order_has_no_field() {
    let s = ode("x' = y, y' = -x");
    let points = s.trajectory(Method::Rk4, 0.0, &[f64::NAN, 0.0], 1.0, 10).unwrap();
    assert!(points.is_empty());
    assert!(s.trajectory(Method::Rk4, 0.0, &[1.0, 0.0], 1.0, 0).is_err(), "no steps");
    let e = mathcore::plane_field(&ode("y''' = -y"), false).unwrap_err().to_string();
    assert!(e.contains("order 3"), "{e}");
    let e = mathcore::plane_field(&ode("y''' = -y"), true).unwrap_err().to_string();
    assert!(e.contains("phase draws"), "{e}");
}

#[test]
fn a_particle_flow_costs_what_its_system_costs() {
    let system = ode("x' = y, y' = -sin(x)");
    let flow = mathcore::particle_flow(&system, false).unwrap();
    assert_eq!(flow.cost(), system.cost());
    assert!(flow.cost() > 0.0);
    assert_eq!(flow.system(), &system);
}

#[test]
fn rk4_follows_a_pendulum_close_to_energy_conservation() {
    // y'' = -sin(y): E = y'²/2 - cos(y) is constant; from (y, y') = (1, 0), E = -cos 1
    let s = ode("y'' = -sin(y)");
    let points = s.trajectory(Method::Rk4, 0.0, &[1.0, 0.0], 10.0, 1000).unwrap();
    for (_, state) in &points {
        let energy = state[1] * state[1] / 2.0 - state[0].cos();
        assert_close(energy, -(1f64.cos()), 0.0, 1e-9);
    }
}

#[test]
fn a_system_in_x_y_z_is_a_field_in_space() {
    // R3c: whatever order the equations come in, the field's components are x', y', z'
    let field = system_field(&ode("y' = y - x*y/z, x' = 2*z/x, z' = z - 1/x")).expect("a field");
    let at = field.at(&[1.0, 2.0, 4.0]);
    assert_close(at[0], 8.0, 1e-12, 1e-12);
    assert_close(at[1], 1.5, 1e-12, 1e-12);
    assert_close(at[2], 3.0, 1e-12, 1e-12);
    // time on the right: the field changes as it goes
    let timed = system_field(&ode("x' = y, y' = z, z' = t")).unwrap_err();
    assert!(timed.to_string().contains("uses t"), "{timed}");
    // other names: which is which axis isn't said
    let named = system_field(&ode("u' = v, v' = w, w' = u")).unwrap_err();
    assert!(named.to_string().contains("u, v, w"), "{named}");
}

// ---- a named field is a system (R3e, decision 7) ------------------------------------------

#[test]
fn a_named_field_is_the_system_of_its_components() {
    let defs = Definitions::new(&[
        parse_definition("k = 2").unwrap(),
        parse_definition("F(x, y) = (y, -k*x)").unwrap(),
    ])
    .unwrap();
    let s = mathcore::system_of("F", &defs).unwrap();
    assert_eq!(
        (s.text.as_str(), s.state(), s.independent()),
        ("F", &["x".to_string(), "y".to_string()][..], "t")
    );
    assert!(!s.is_one_equation() && !s.uses_time());
    let rates: Vec<String> = s.rates().iter().map(ToString::to_string).collect();
    assert_eq!(rates, ["y", "-2*x"]);
    // it steps as the same system written in prime notation
    let written = parse_ode_with("x' = y, y' = -2*x", &defs).unwrap();
    let a = end(&s, Method::Rk4, 0.0, &[1.0, 0.0], 1.0, 100);
    let b = end(&written, Method::Rk4, 0.0, &[1.0, 0.0], 1.0, 100);
    assert_eq!(a, b);
    // a solution from a point, its field in the plane, its particles' flow
    let from = mathcore::parse_solution_with(&s, "(1, 0)", &defs).unwrap();
    assert_eq!(from.range(), (0.0, 10.0));
    assert_eq!(mathcore::plane_field(&s, false).unwrap().at(1.0, 2.0), (2.0, -2.0));
    assert!(mathcore::particle_flow(&s, false).is_ok());
    // anything else is read as prime notation
    assert_eq!(mathcore::system_of("x' = y, y' = -x", &defs).unwrap().state(), ["x", "y"]);
    assert!(mathcore::system_of("G", &defs).is_err());
}
