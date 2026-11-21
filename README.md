# rusty-calc

A personal math workbench: plot curves and surfaces, take partial derivatives and integrals,
and watch differential equations run. It's The Calcutorium (`../the-calcutorium`, Python),
rewritten in Rust with eframe and wgpu.

Status: the math core (`crates/mathcore`), the document layer (`crates/document`: plots,
view, actions, commands, undo) and the pure half of rendering (`crates/render`: meshes,
readout, cameras) are ported and tested. The app runs: sidebar, command bar, output log, and
the wgpu viewport drawing curves, surfaces and contours in 3D and 2D. Screenshot tests check the
pixels at 1× and 1.5×, and parity tests check messages, math, meshes and the hover readout
against the Python version. What's left is using it for coursework before retiring the Python
version. See [ROADMAP.md](ROADMAP.md).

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

## Saving

A saved scene is a text file of the same commands you'd type, so it's easy to read, edit
by hand, and keep in git next to your homework. **File → Save** (Ctrl+S) or `save hw3`
writes `hw3.calc`; **File → Open…** (Ctrl+O) or `open hw3` reads one back, and opening can
be undone. Anything that would throw away unsaved changes asks first.

```
# The Calcutorium, format 1
plot z = sin(x)*cos(y) color #5c9efa
contour z = sin(x)*cos(y) every 0.5 color #fa7361
add lorenz
set lorenz rho 20
view xy
range x -5 5
range y -2.5 2.5
```

Blank lines and `#` comments are ignored. A bad line is reported with its line number and
the rest still load. The file holds what you made (plots, colors, contour spacing,
simulation settings, the view and its ranges), not where the camera was. Saving rewrites
the file from the scene, so comments and `show` lines in a hand-written file aren't kept:
opening such a file says which lines those are.

`save hw4` puts `hw4.calc` next to the file you have open (or in Documents if none is).
Undo goes back across an Open or New, and the window title and Save follow it back to the
previous file. `rusty-calc hw3.calc` opens a file at startup.
