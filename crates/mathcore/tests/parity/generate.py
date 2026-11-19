"""Regenerate python_results.txt from the Python version, for tests/parity.rs.

From the-calcutorium's folder:
    uv run python -I ../rusty-calc/crates/mathcore/tests/parity/generate.py
"""

import math
import pathlib
import sys

import numpy as np

here = pathlib.Path(__file__).parent
sys.path.insert(0, str(pathlib.Path.cwd()))
from the_calcutorium.mathcore import (  # noqa: E402
    MathError, compile_expr, contour_levels, diff, expand_calculus, parse, simplify, to_string,
)


def number(value: float) -> str:
    return repr(float(value))  # nan, inf, -inf, or the shortest round-trip digits


def run(fields: list[str]) -> str:
    kind, *args = fields
    try:
        if kind == "diff":
            f, var = args
            return to_string(diff(parse(f), var))
        if kind == "show":
            (expr,) = args
            return to_string(simplify(expand_calculus(parse(expr))))
        if kind == "eval":
            expr, inputs, values = args
            names = () if inputs == "-" else tuple(inputs.split(","))
            point = () if values == "-" else tuple(float(v) for v in values.split(","))
            with np.errstate(all="ignore"):
                return number(compile_expr(parse(expr), names)(*point))
        if kind == "levels":
            span, interval = args
            lo, hi = (float(v) for v in span.split(","))
            levels = contour_levels(np.array([lo, hi]), None if interval == "auto" else float(interval))
            return ",".join(number(c) for c in levels)
    except MathError:
        return "error"
    raise ValueError(f"unknown case: {fields}")


lines = []
for line in (here / "cases.txt").read_text(encoding="utf-8").splitlines():
    if line.strip() and not line.startswith("#"):
        lines.append(run([field.strip() for field in line.split(";")]))
(here / "python_results.txt").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
print(f"{len(lines)} results")
