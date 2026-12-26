//! The `Command` type: `commands::parse` reads a line, `Display` prints it back, and the two
//! agree for every command (the round-trip property below).

use document::commands::{Command, ParseError, Removal, parse};
use document::{PlotKind, Preset, ViewMode, color_from_hex};
use mathcore::{Axis, parse_definition};
use proptest::prelude::*;

fn parsed(line: &str) -> Command {
    parse(line).unwrap_or_else(|e| panic!("parse({line:?}): {e:?}"))
}

fn message(line: &str) -> String {
    match parse(line) {
        Err(ParseError::Message(message)) => message,
        other => panic!("parse({line:?}) should fail with a message, got {other:?}"),
    }
}

#[test]
fn lines_read_as_commands() {
    let red = color_from_hex("#ff0000");
    assert_eq!(parsed("y = x^2"), Command::Plot { equation: "y = x^2".into(), colormap: false, color: None });
    assert_eq!(
        parsed("PLOT  y = x  color #ff0000"),
        Command::Plot { equation: "y = x".into(), colormap: false, color: red }
    );
    let helix = "(cos(t), sin(t), t/4) for t from 0 to 4*pi";
    assert_eq!(parsed(helix), Command::Plot { equation: helix.into(), colormap: false, color: None });
    let plot = Command::Plot { equation: helix.into(), colormap: false, color: red };
    assert_eq!(parsed(&plot.to_string()), plot);
    assert_eq!(
        parsed("contour z = x*y every 2.5 color #ff0000"),
        Command::Contour { equation: "z = x*y".into(), interval: Some(2.5), bold: None, color: red }
    );
    assert_eq!(
        parsed("contour z = x*y every auto"),
        Command::Contour { equation: "z = x*y".into(), interval: None, bold: None, color: None }
    );
    // a bold level (R3d), before or after the interval
    assert_eq!(
        parsed("contour z = x*y bold -1 every 2"),
        Command::Contour { equation: "z = x*y".into(), interval: Some(2.0), bold: Some(-1.0), color: None }
    );
    assert_eq!(parsed("f(x) = x^2"), Command::Define(parse_definition("f(x) = x^2").unwrap()));
    assert_eq!(
        parsed("slider a 0 5 step 0.1"),
        Command::Slider { name: "a".into(), lo: 0.0, hi: 5.0, step: Some(0.1) }
    );
    assert_eq!(
        parsed("slider rho -1 1"),
        Command::Slider { name: "rho".into(), lo: -1.0, hi: 1.0, step: None }
    );
    assert_eq!(parsed("remove a"), Command::Remove(Removal::Named("a".into())));
    assert_eq!(
        parsed("remove contour z = x*y"),
        Command::Remove(Removal::Plot { kind: "contour", equation: "z = x*y".into() })
    );
    assert_eq!(parsed("remove Lorenz"), Command::Remove(Removal::Preset(Preset::Lorenz)));
    assert_eq!(parsed("preset lorenz"), Command::Add(Preset::Lorenz));
    assert_eq!(parsed("add Lorenz"), Command::Add(Preset::Lorenz));
    assert_eq!(parsed("Mandelbrot"), Command::Add(Preset::Mandelbrot));
    assert_eq!(parsed("remove mandelbrot"), Command::Remove(Removal::Preset(Preset::Mandelbrot)));
    assert_eq!(parsed("view 2d"), Command::View(ViewMode::Plane(document::Plane::Xy)));
    assert_eq!(parsed("range y -1 1"), Command::Range { axis: Axis::Y, lo: -1.0, hi: 1.0 });
    assert_eq!(parsed("range AUTO"), Command::AutoRange);
    assert_eq!(parsed("range equal"), Command::EqualScales(true));
    assert_eq!(parsed("range Stretch"), Command::EqualScales(false));
    assert_eq!(parsed("types on"), Command::Types(true));
    assert_eq!(parsed("types OFF"), Command::Types(false));
    assert_eq!(parsed("scale Y 2"), Command::Scale { axis: Axis::Y, scale: 2.0 });
}

#[test]
fn bad_lines_say_why() {
    assert_eq!(message("plot"), "Usage: plot <equation>");
    assert_eq!(message("slider a 0"), "Usage: slider <name> <min> <max> [step <size>]");
    assert_eq!(message("slider a 0 x"), "'x' isn't a number.");
    assert_eq!(message("slider a 0 5 by 2"), "Usage: slider <name> <min> <max> [step <size>]");
    assert_eq!(message("y = x color red"), "'red' isn't a color. Use #rrggbb, like color #5c9efa.");
    assert_eq!(message("save x.calc"), "'save' only works in the command bar.");
    assert!(message("every = 2").contains("command word"));
    // which axis is wrong depends on the view, so `run` words it
    assert_eq!(parse("range q 1 2"), Err(ParseError::Message("Unknown axis 'q'. Use x, y, or z.".into())));
}

#[test]
fn printed_commands_look_like_typed_ones() {
    for line in [
        "plot y = x^2 color #ff8800",
        "contour z = x*y every 0.5",
        "f(x, y) = x*y",
        "slider a 0 5 step 0.1",
        "remove surface z = x*y",
        "lorenz",
        "remove lorenz",
        "view xz",
        "range x -1e-7 1e30",
        "range auto",
    ] {
        assert_eq!(parsed(line).to_string(), line);
    }
}

// ---- parse(print(cmd)) == cmd, for every kind of command ----

fn number() -> impl Strategy<Value = f64> {
    prop_oneof![
        (-20i32..20).prop_map(f64::from),
        -1e6f64..1e6,
        any::<f64>().prop_filter("finite", |x| x.is_finite()),
        prop::sample::select(vec![0.1, 1e-7, 1e-300, 1e300, 2.0 / 3.0, -0.0]),
    ]
}

fn equation() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        "y = x^2",
        "z = sin(x)*cos(y)",
        "x = y*z",
        "tan(x)",
        "z = f(x, y) - a",
        "x^2 + rho*y",
    ])
    .prop_map(String::from)
}

fn color() -> impl Strategy<Value = Option<document::Color>> {
    prop::option::of(any::<[u8; 3]>().prop_map(|[r, g, b]| document::rgb(r, g, b)))
}

fn name() -> impl Strategy<Value = String> {
    prop::sample::select(vec!["a", "k", "rho", "Phi", "f", "g"]).prop_map(String::from)
}

fn definition() -> impl Strategy<Value = mathcore::Definition> {
    prop_oneof![
        (name(), number()).prop_map(|(n, v)| format!("{n} = {}", document::shortest(v))),
        (name(), equation()).prop_map(|(n, body)| format!("{n}(x, y) = {}", body.replace(" = ", " + "))),
        name().prop_map(|n| format!("{n}(s) = s^2 + 2*pi")),
    ]
    .prop_map(|text| parse_definition(&text).unwrap())
}

fn command() -> impl Strategy<Value = Command> {
    let removal = prop_oneof![
        prop_oneof![name(), equation()].prop_map(Removal::Named),
        (prop::sample::select(vec!["curve", "surface", "contour"]), equation())
            .prop_map(|(kind, equation)| Removal::Plot { kind, equation }),
        Just(Removal::Preset(Preset::Lorenz)),
        Just(Removal::Preset(Preset::Mandelbrot)),
    ];
    let views = prop::sample::select(vec![
        ViewMode::ThreeD,
        ViewMode::Plane(document::Plane::Xy),
        ViewMode::Plane(document::Plane::Xz),
        ViewMode::Plane(document::Plane::Yz),
    ]);
    prop_oneof![
        Just(Command::Help),
        Just(Command::Clear),
        (equation(), any::<bool>(), color()).prop_map(|(equation, normed, color)| Command::Gradient {
            equation,
            normed,
            color
        }),
        (any::<bool>(), prop::option::of(prop::sample::select(PlotKind::NAMES.to_vec())), equation())
            .prop_map(|(hidden, kind, text)| Command::Hide { hidden, kind, text }),
        Just(Command::AutoRange),
        any::<bool>().prop_map(Command::EqualScales),
        any::<bool>().prop_map(Command::Types),
        Just(Command::Add(Preset::Lorenz)),
        Just(Command::Add(Preset::Mandelbrot)),
        (equation(), prop::sample::select(vec!["{0 <= x <= 2}", "{x^2 + y^2 <= 1}{y > 0}", "{z >= a}"]))
            .prop_map(|(equation, region)| Command::Restricted {
                command: Box::new(Command::Plot { equation, colormap: false, color: None }),
                region: region.to_string(),
            }),
        (equation(), any::<bool>(), color()).prop_map(|(equation, colormap, color)| Command::Plot {
            equation,
            colormap,
            color
        }),
        (equation(), prop::option::of(number()), color()).prop_map(|(equation, interval, color)| {
            Command::Contour { equation, interval, bold: None, color }
        }),
        (equation(), prop::option::of(number()), color()).prop_map(|(equation, interval, color)| {
            Command::Hessdet { equation, interval, bold: Some(0.0), color }
        }),
        (equation(), -9i32..9, color()).prop_map(|(surface, a, color)| Command::Tangent {
            text: format!("{surface} at ({a}, 2)"),
            color
        }),
        definition().prop_map(Command::Define),
        (name(), number(), number(), prop::option::of(number()))
            .prop_map(|(name, lo, hi, step)| Command::Slider { name, lo, hi, step }),
        (name(), [number(), number()], [number(), number()], prop::option::of([number(), number()]))
            .prop_map(|(name, re, im, step)| Command::ComplexSlider { name, re, im, step }),
        removal.prop_map(Command::Remove),
        prop::sample::select(vec!["diff(x^2*y, x)", "integrate(t, t, 0, 1)", "a^2"])
            .prop_map(|text| Command::Show(text.to_string())),
        prop::sample::select(vec!["solve(x^2 = 2, x)", "solve(x^3 - 2x, x)", "solve(a*t + 1 = 0, t)"])
            .prop_map(|text| Command::Solve(text.to_string())),
        prop::sample::select(vec!["integrate(x^2, x)", "integrate(1/(x^2 + 1)^2, x)"])
            .prop_map(|text| Command::Steps(text.to_string())),
        prop::sample::select(vec!["critical(f)", "critical(x^3 - 3x + y^2)", "critical(z = x^2 - y^2)"])
            .prop_map(|text| Command::Critical(text.to_string())),
        prop::sample::select(vec![
            "equilibria(x' = y, y' = -x)",
            "equilibria(F)",
            "equilibria(x' = y, y' = x - x^3 - 0.2y)"
        ])
        .prop_map(|text| Command::Equilibria(text.to_string())),
        prop::sample::select(vec![
            "extrema(f, x^2 + y^2 = 1)",
            "extrema(x*y, x + y = 2)",
            "extrema(z = x + y, y = x^2)"
        ])
        .prop_map(|text| Command::Extrema(text.to_string())),
        views.prop_map(Command::View),
        (prop::sample::select(Axis::ALL.to_vec()), number(), number())
            .prop_map(|(axis, lo, hi)| Command::Range { axis, lo, hi }),
        (prop::sample::select(Axis::ALL.to_vec()), number())
            .prop_map(|(axis, scale)| Command::Scale { axis, scale }),
    ]
}

proptest! {
    #[test]
    fn every_command_reads_back_as_printed(cmd in command()) {
        let line = cmd.to_string();
        prop_assert_eq!(parse(&line), Ok(cmd), "printed as {:?}", line);
    }
}

/// A command word alone, or with words it doesn't take, says how it's used.
#[test]
fn a_command_without_what_it_needs_says_how_its_used() {
    assert_eq!(message(""), "Type a command or an equation (try: help)");
    assert_eq!(message("   "), "Type a command or an equation (try: help)");
    assert_eq!(message("show"), "Usage: show <expression>");
    assert_eq!(message("steps"), "Usage: steps integrate(f, x)");
    assert_eq!(parsed("lorenz"), Command::Add(Preset::Lorenz));
    // only the bare word is the preset; and only `set lorenz …` is the old Lorenz setting
    assert!(matches!(parsed("lorenz rho 20"), Command::Plot { .. }));
    assert!(matches!(parsed("set x 1"), Command::Plot { .. }));
    assert!(message("set Lorenz rho 20").contains("Lorenz attractor"));
}
