//! Flows of particles (Steps 5e2, 5e3, 5e5): what the viewport runs, read from the document.

use document::actions::add_preset;
use document::{Document, LORENZ_SYSTEM, LorenzSettings, Preset};
use mathcore::{Cloud, Definitions, Method, parse_definition, parse_ode_with};
use render::DEFAULT_BOUNDS;
use render::SampleWindow;
use render::flow::{Space, flows};

/// The default 3D box.
const IN_3D: Space = Space::ThreeD(DEFAULT_BOUNDS);

#[test]
fn the_lorenz_preset_is_a_flow_like_any_other() {
    assert!(flows(&Document::default(), IN_3D).is_empty());
    let doc = add_preset(&Document::default(), Preset::Lorenz).doc;
    let fitted = Space::ThreeD(doc.view().bounds());
    let found = flows(&doc, fitted);
    assert_eq!(found.len(), 1);
    let flow = &found[0];
    assert_eq!(flow.method, Method::Rk4);
    assert_eq!((flow.dt, flow.steps), (0.005, 1));
    assert_eq!(flow.seeds.count, 100_000);
    assert_eq!(flow.seeds.cloud, Cloud::Uniform(doc.view().bounds().to_vec()));
    // dragging ρ's slider changes its constants (b, rho, sigma), not its rates' text (G4: no
    // new shader) nor its seeds: the particles stay where they are
    assert_eq!(flow.constants, [2.667, 28.0, 10.0]);
    let (rho_id, _) = doc.definition_named("rho").unwrap();
    let dragged = document::actions::slide(&doc, rho_id, 20.0).doc;
    let after = flows(&dragged, fitted).remove(0);
    assert_eq!(after.rates, flow.rates);
    assert_eq!(after.constants, [2.667, 20.0, 10.0]);
    assert_eq!(after.seeds, flow.seeds);
    // a new box starts it again
    assert_ne!(flows(&doc, IN_3D).remove(0).seeds, flow.seeds);
}

#[test]
fn the_lorenz_reach_holds_its_solutions() {
    // after the start has settled onto the attractor, every point is inside the box the
    // preset sets
    for rho in [10.0, 28.0, 50.0, 100.0] {
        let settings = LorenzSettings { rho, ..LorenzSettings::default() };
        let defs = Definitions::new(&[
            parse_definition(&format!("sigma = {}", settings.sigma)).unwrap(),
            parse_definition(&format!("rho = {rho}")).unwrap(),
            parse_definition(&format!("b = {}", settings.beta)).unwrap(),
        ])
        .unwrap();
        let system = parse_ode_with(LORENZ_SYSTEM, &defs).unwrap();
        let points = system.trajectory(Method::Rk4, 0.0, &[1.0, 1.0, 1.0], 60.0, 60_000).unwrap();
        let reach = settings.reach();
        for (t, p) in points.iter().filter(|(t, _)| *t > 10.0) {
            for (v, (lo, hi)) in p.iter().zip(reach) {
                assert!(lo <= *v && *v <= hi, "rho {rho}, t {t}: {p:?} outside {reach:?}");
            }
        }
    }
    assert_eq!(LorenzSettings::default().reach(), [(-30.0, 30.0), (-30.0, 30.0), (0.0, 60.0)]);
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
    // its rates use the definition: the WGSL reads a, and its value is the document's
    assert!(flow.rates.contains("rc_constants[0]"), "{}", flow.rates);
    assert_eq!(flow.constants, [2.0]);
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
