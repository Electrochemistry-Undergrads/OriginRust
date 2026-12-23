"""Tests of tools/parity-count.py (run: python3 -m unittest discover -s tools/tests)."""
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / "parity-count.py"
HEAD = """| | Done | Partial | Missing | Total |
|---|---|---|---|---|
| All rows | 0 | 0 | 0 | 0 |
| P0 | 0 | 0 | 0 | 0 |
| P1 and P2 together | 0 | 0 | 0 | 0 |

By priority alone: old.

| Feature | Origin | Argos | Status | Gap | Priority |
|---|---|---|---|---|---|
"""


def count(rows: str) -> tuple[int, str]:
    with tempfile.TemporaryDirectory() as folder:
        path = pathlib.Path(folder) / "table.md"
        path.write_text(HEAD + rows, encoding="utf-8")
        done = subprocess.run([sys.executable, str(SCRIPT), str(path)], capture_output=True, text=True, encoding="utf-8")
        return done.returncode, path.read_text(encoding="utf-8")


class ParityCount(unittest.TestCase):
    def test_a_row_with_escaped_bars_is_counted(self):
        code, text = count("| A | m | x | ✓ | | P0 |\n| B | m | `a\\|b\\|c` | ◐ | gap | P2 |\n")
        self.assertEqual(code, 0)
        self.assertIn("| All rows | 1 | 1 | 0 | 2 |", text)
        self.assertIn("| P1 and P2 together | 0 | 1 | 0 | 1 |", text)
        self.assertIn("By priority alone: 1 rows are P0, 0 are P1 and 1 are P2.", text)

    def test_a_row_that_cannot_be_read_stops_the_count(self):
        code, text = count("| A | m | x | done | | P0 |\n")
        self.assertNotEqual(code, 0)
        self.assertIn("| All rows | 0 | 0 | 0 | 0 |", text)


if __name__ == "__main__":
    unittest.main()
