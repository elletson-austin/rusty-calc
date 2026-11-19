"""Regenerate readout_python.txt from the Python version, for tests/parity.rs.

From the-calcutorium's folder:
    uv run python -I ../rusty-calc/crates/render/tests/parity/readout_cases.py "$(pwd)" > ../rusty-calc/crates/render/tests/parity/readout_python.txt
"""

import sys
sys.path.insert(0, sys.argv[1])
from the_calcutorium.mathcore import parse_equation
from the_calcutorium.render.readout import readout
from the_calcutorium.scene import Contour, graph
C = (1.0, 0.0, 0.0)
plots = [graph(parse_equation(t), C) for t in
         ["y = x^2", "x = y^2", "y = 1/x", "z = x/y", "y = integrate(cos(t), t, 0, x)", "x = y - 10z", "y = 1000sin(x)", "y = 3"]]
plots.append(Contour(parse_equation("z = x^2 + y^2"), C))
cases = [("xy", (1.23456, -0.5), 0.01), ("xy", (0.0, 0.0), 1.0), ("yz", (1.0, 3.0), 1.0),
         ("xz", (2.5, -1.5), 0.001), ("xy", (1234.5, -0.4), 5.0), ("xy", (-3.14159, 2.0), 1e-5),
         ("xy", (0.30000000000000004, 1e-7), 0.1), ("yz", (-0.04, 7.777777), 0.003)]
for plane, point, step in cases:
    lines = readout(plots, plane, point, step)
    print(" | ".join(l.text + (f" @({l.marker[0]!r}, {l.marker[1]!r})" if l.marker else "") for l in lines))
