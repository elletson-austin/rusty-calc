# rusty-calc

A personal math workbench: plot curves and surfaces, take partial derivatives and integrals,
and watch differential equations run. It's The Calcutorium (`../the-calcutorium`, Python),
rewritten in Rust with eframe and wgpu.

Status: the math core (`crates/mathcore`), the document layer (`crates/document`: plots,
view, actions, commands, undo) and the pure half of rendering (`crates/render`: meshes,
readout, cameras) are ported and tested. The app window runs, with the sidebar, command bar
and output log; drawing plots (the wgpu viewport) is next. See [ROADMAP.md](ROADMAP.md).

```
cargo run -p rusty-calc                      # run the app
cargo test                                   # run the tests
cargo clippy --all-targets -- -D warnings    # lint
```

The expression language is the same as the Python version:

```
z = sin(x)*cos(y)                surface
y = integrate(cos(t), t, 0, x)   antiderivative curve
diff(x^2*y, x)                   → 2*x*y
```
