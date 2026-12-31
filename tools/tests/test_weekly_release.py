import importlib.util
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("weekly_release", Path(__file__).resolve().parents[1] / "weekly-release.py")
weekly = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(weekly)


class WeeklyRelease(unittest.TestCase):
    def test_the_newest_commit_that_passed_all_tests_is_released(self):
        changed = lambda commit: ["docs/a.md", "crates/calc/src/smooth.rs"]
        self.assertEqual(weekly.due(["c", "b", "a"], {"a", "b"}.__contains__, changed), "b")

    def test_nothing_is_released_without_a_tested_change_of_the_app(self):
        app, other = ["crates/app/src/app.rs"], ["README.md", "docs/perf/a.svg", "tools/check.py", "crates/calc/tests/it/main.rs", ".github/workflows/ci.yml"]
        self.assertEqual(weekly.due([], lambda c: True, lambda c: app), "")
        self.assertEqual(weekly.due(["a"], lambda c: False, lambda c: app), "")
        self.assertEqual(weekly.due(["a"], lambda c: True, lambda c: other), "")
        for file in ("Cargo.lock", "third-party/tiny-skia/src/lib.rs"):
            self.assertTrue(weekly.in_the_app(file))

    def test_the_workflow_publishes_only_after_every_build_and_window_test(self):
        text = (Path(__file__).resolve().parents[2] / ".github/workflows/packages.yml").read_text(encoding="utf-8")
        self.assertEqual(text.count("--draft=false"), 1)
        last = text.split("\n  list:\n")[1]
        self.assertIn("needs: [number, build]", last.split("steps:")[0])
        self.assertNotIn("always()", last.split("\n  tidy:\n")[0])
        self.assertIn("--draft=false", last.split("\n  tidy:\n")[0])


if __name__ == "__main__":
    unittest.main()
