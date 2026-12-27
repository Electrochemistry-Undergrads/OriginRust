"""The integration tests of a crate are one program, so a file without its `mod` line would never run."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class IntegrationTests(unittest.TestCase):
    def test_every_file_is_part_of_the_program(self):
        programs = sorted(ROOT.glob("crates/*/tests/it/main.rs"))
        self.assertTrue(programs)
        for main in programs:
            listed = re.findall(r"^mod (\w+);$", main.read_text(encoding="utf-8"), re.M)
            files = [f.stem for f in main.parent.glob("*.rs") if f != main]
            self.assertEqual(sorted(listed), sorted(files), main)


if __name__ == "__main__":
    unittest.main()
