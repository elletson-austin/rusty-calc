# rusty-calc

A personal math workbench: plot curves and surfaces, take partial derivatives and integrals,
and watch differential equations run. It's The Calcutorium (`../the-calcutorium`, Python),
rewritten in Rust with eframe and wgpu.

Status: the math core (`crates/mathcore`), the document layer (`crates/document`: plots,
view, actions, commands, undo) and the pure half of rendering (`crates/render`: meshes,
readout, cameras) are ported and tested. The app and its GPU code are next; see
[ROADMAP.md](ROADMAP.md).

```
cargo test                                   # run the tests
cargo clippy --all-targets -- -D warnings    # lint
```

The expression language is the same as the Python version:

```
z = sin(x)*cos(y)                surface
y = integrate(cos(t), t, 0, x)   antiderivative curve
diff(x^2*y, x)                   → 2*x*y
```
