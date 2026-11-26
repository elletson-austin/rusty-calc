//! Flows of particles (Step 5e2): what the viewport runs, read from the document, and the
//! note when the box cuts the Lorenz attractor off.

use document::actions::{add_simulation, update_simulation};
use document::{Document, LorenzAttractor, Simulation};
use mathcore::{Cloud, Definitions, Method, parse_ode_with};
use render::SampleWindow;
use render::flow::{LORENZ_SPREAD, Space, flows, lorenz_note};
use render::{Bounds, DEFAULT_BOUNDS};

/// The default 3D box.
const IN_3D: Space = Space::ThreeD(DEFAULT_BOUNDS);

fn with_lorenz() -> Document {
    add_simulation(&Document::default(), Simulation::Lorenz).doc
}

#[test]
fn the_lorenz_line_is_a_flow() {
    assert!(flows(&Document::default(), IN_3D).is_empty());
    let doc = with_lorenz();
    let (id, lorenz) = doc.lorenz().unwrap();
    let found = flows(&doc, IN_3D);
    assert_eq!(found.len(), 1);
    let flow = &found[0];
    assert_eq!(flow.id, id);
    let lorenz_rates =
        parse_ode_with(&lorenz.system_text(), &Definitions::default()).unwrap().wgsl_rates().unwrap();
    assert_eq!(flow.rates, lorenz_rates);
    assert_eq!(flow.method, Method::Rk4);
    assert_eq!((flow.dt, flow.steps), (lorenz.dt, lorenz.steps));
    assert_eq!(flow.color, doc.line(id).unwrap().color);
    assert_eq!(flow.seeds.count, 100_000);
    assert_eq!(flow.seeds.cloud, Cloud::Normal { sigma: LORENZ_SPREAD, within: DEFAULT_BOUNDS.to_vec() });
    // hidden, it isn't run
    assert!(flows(&doc.with_hidden(id, true).unwrap(), IN_3D).is_empty());
}

#[test]
fn what_restarts_a_flow_and_what_doesnt() {
    let doc = with_lorenz();
    let before = flows(&doc, IN_3D).remove(0);
    // ρ changes the system, not the seeds: the particles stay where they are
    let rho = flows(&update_simulation(&doc, Simulation::Lorenz, &[("rho", 20.0)]).doc, IN_3D).remove(0);
    assert_ne!(rho.rates, before.rates);
    assert_eq!(rho.seeds, before.seeds);
    // the count, the seed and the box are the seeds: a new one starts again
    for (name, value) in [("num_points", 10.0), ("seed", 3.0)] {
        let changed = update_simulation(&doc, Simulation::Lorenz, &[(name, value)]).doc;
        assert_ne!(flows(&changed, IN_3D).remove(0).seeds, before.seeds, "{name}");
    }
    let bigger: Bounds = [(-30.0, 30.0), (-30.0, 30.0), (0.0, 60.0)];
    assert_ne!(flows(&doc, Space::ThreeD(bigger)).remove(0).seeds, before.seeds);
}

#[test]
fn the_lorenz_reach_holds_its_solutions() {
    // after the start has settled onto the attractor, every point is inside the reach
    for rho in [10.0, 28.0, 50.0, 100.0] {
        let lorenz = LorenzAttractor::default().with_param("rho", rho).unwrap();
        let system = parse_ode_with(&lorenz.system_text(), &Definitions::default()).unwrap();
        let points = system.trajectory(Method::Rk4, 0.0, &[1.0, 1.0, 1.0], 60.0, 60_000).unwrap();
        let reach = lorenz.reach();
        for (t, p) in points.iter().filter(|(t, _)| *t > 10.0) {
            for (v, (lo, hi)) in p.iter().zip(reach) {
                assert!(lo <= *v && *v <= hi, "rho {rho}, t {t}: {p:?} outside {reach:?}");
            }
        }
    }
    let at_28 = LorenzAttractor::default().reach();
    assert_eq!(at_28, [(-30.0, 30.0), (-30.0, 30.0), (0.0, 60.0)]);
}

#[test]
fn a_note_when_the_box_cuts_lorenz_off() {
    let lorenz = LorenzAttractor::default();
    let note = lorenz_note(&lorenz, DEFAULT_BOUNDS).expect("the default box is too small");
    assert!(note.contains("start again"), "{note}");
    assert!(note.contains("range x -30 30, range y -30 30, range z 0 60"), "{note}");
    assert_eq!(lorenz_note(&lorenz, lorenz.reach()), None);
    assert_eq!(lorenz_note(&lorenz, [(-50.0, 50.0), (-40.0, 40.0), (-5.0, 70.0)]), None);
}

// ---- particles lines (Step 5e3) ---------------------------------------------------------

/// A document read from a file's text.
fn doc_of(text: &str) -> Document {
    document::load_script(&Document::default(), text).doc
}

fn xy(h: (f64, f64), v: (f64, f64)) -> Space {
    Space::Plane(SampleWindow { plane: document::Plane::Xy, h_range: h, v_range: v })
}

#[test]
fn a_particles_line_is_a_flow() {
    let doc =
        doc_of("a = 2\nx' = a*y, y' = -x\n    particles 500 speed trails 8 method euler step 0.05 seed 7\n");
    let found = flows(&doc, IN_3D);
    assert_eq!(found.len(), 1);
    let flow = &found[0];
    // its rates use the definition: the WGSL is the document's, read with a = 2
    assert!(flow.rates.contains("2.0f"), "{}", flow.rates);
    assert_eq!((flow.method, flow.dt, flow.steps), (Method::Euler, 0.05, 1));
    assert!(flow.speed);
    assert_eq!(flow.trails, 8);
    // in the plane: x and y from the box, z kept near 0
    assert_eq!(flow.within, [(-10.0, 10.0), (-10.0, 10.0), (-1.0, 1.0)]);
    assert_eq!(flow.seeds.cloud, Cloud::Uniform(vec![(-10.0, 10.0), (-10.0, 10.0)]));
    assert_eq!((flow.seeds.count, flow.seeds.seed), (500, 7));
    // in the xy view: the window's ranges, and a new window starts it again
    let window = flows(&doc, xy((-3.0, 3.0), (-2.0, 2.0))).remove(0);
    assert_eq!(window.within, [(-3.0, 3.0), (-2.0, 2.0), (-1.0, 1.0)]);
    assert_ne!(window.seeds, flow.seeds);
}

#[test]
fn where_each_flow_runs() {
    let doc = doc_of(
        "x' = y, y' = z, z' = -x\n    particles\ny' = x - y\n    particles\ny'' = -y\n    particles phase\n",
    );
    assert_eq!(flows(&doc, IN_3D).len(), 3);
    // three variables run only in 3D, with the whole box
    let three = &flows(&doc, IN_3D)[0];
    assert_eq!(three.within, DEFAULT_BOUNDS);
    assert_eq!(flows(&doc, xy((-5.0, 5.0), (-5.0, 5.0))).len(), 2);
    // not in the xz or yz views
    let xz =
        Space::Plane(SampleWindow { plane: document::Plane::Xz, h_range: (-5.0, 5.0), v_range: (-5.0, 5.0) });
    assert!(flows(&doc, xz).is_empty());
    // hidden, it isn't run
    let (id, _) = doc.plots().next().unwrap();
    assert_eq!(flows(&doc.with_hidden(id, true).unwrap(), IN_3D).len(), 2);
}
