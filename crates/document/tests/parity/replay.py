"""Regenerate python_log.txt from the Python version, for tests/parity.rs.

From the-calcutorium's folder:
    uv run python -I ../rusty-calc/crates/document/tests/parity/replay.py
"""

import pathlib
import sys

here = pathlib.Path(__file__).parent
sys.path.insert(0, str(pathlib.Path.cwd()))
from the_calcutorium.app import App, run_command  # noqa: E402

app = App()
log = []
app.message.subscribe(lambda level, text: log.append(f"{level}: {text}"))
for line in (here / "commands.txt").read_text(encoding="utf-8").splitlines():
    run_command(app, line)
(here / "python_log.txt").write_text("\n".join(log) + "\n", encoding="utf-8", newline="\n")
