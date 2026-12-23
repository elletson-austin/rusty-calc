# rusty-calc

A personal math workbench: The CAS included is a personal project for me, it is the CAS that may be stupid but it never lies about what it doesn't know and can not prove. I am doing this because I need somewhere for my claude pro subscription to go and this is a very interesting seemingly endless hole to throw my tokens at. I do not have the pressure of any commercial gain nor any pressure from my peers since I believe no one will ever even see this project but one thing that I think is interesting is that I can just outright try stuff other projects won't. I can say outright that a computation is too costly instead of giving a wrong answer. It doesn't need to seem powerful it just needs to tell me the truth and I don't really care about anything else. I don't trust this code which is why I want it to take a polygraph in the form of formal verification and a boatload of unit tests.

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

A saved scene is a text file of the lines you wrote, so it's easy to read, edit by hand,
and keep in git next to your homework. **File → Save** (Ctrl+S) or `save hw3` writes
`hw3.calc`; **File → Open…** (Ctrl+O) or `open hw3` reads one back, and opening can be
undone. Anything that would throw away unsaved changes asks first.

```
# The Calcutorium, format 1
a = 2
z = x^2 + a*y^2
    plot color #5c9efa
    contour 5 color #fa7361 hidden
# problem 3: the tangent at (1, 2)
    tangent at (1, 2) color #66d980
lorenz rho 20
# ---- settings ----
slider a 0 5 step 0.1
view xy
range x -5 5
```

Every line is written back exactly as it was: comments, blank lines, indentation (4
spaces per level) and lines with errors too. A line that draws ends with its color, and
`hidden` if it's hidden. Opening keeps a bad line (it draws nothing until it's fixed) and
says which lines have errors. After the last `# ---- settings ----` line come the slider
ranges and the view; anything else there is reported and skipped. The file holds what you
made, not where the camera was.

`save hw4` puts `hw4.calc` next to the file you have open (or in Documents if none is).
Undo goes back across an Open or New, and the window title and Save follow it back to the
previous file. `rusty-calc hw3.calc` opens a file at startup.
