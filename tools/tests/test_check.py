import contextlib
import importlib.util
import io
import re
import json
import sys
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("check", Path(__file__).resolve().parents[1] / "check.py")
check = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(check)


def message(level, text, spans=({},)):
    return json.dumps({"reason": "compiler-message", "message": {"level": level, "message": text, "rendered": text, "spans": list(spans)}})


class Check(unittest.TestCase):
    def test_before_a_push_the_changed_crates_are_tested_and_of_the_app_the_changed_modules(self):
        files = ["crates/core/src/book.rs", "crates/app/src/app/ui_tests/live.rs", "crates/app/src/app.rs"]
        self.assertEqual(check.tests_before_a_push(files, check.crates_of(files)), [["-p", "argos-core"], ["-p", "argos-app", "--", "live"]])
        self.assertEqual(check.tests_before_a_push(files[2:], check.crates_of(files[2:])), [])
        self.assertEqual(check.tests_before_a_push(["Cargo.lock"], ["--workspace"]), [])

    def test_the_mark_is_the_one_github_looks_for(self):
        self.assertIn(check.MARK, (check.ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8"))

    def test_github_runs_every_test_that_push_leaves_out(self):
        ci = (check.ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        self.assertIn('branches: [main, "claude/**"]', ci)
        self.assertRegex(ci, r"(?m)- run: cargo \$\{\{ matrix\.cargo \}\}$")
        parts = [line.split() for line in re.findall(r"(?m)^ +cargo: test (.+)$", ci)]
        others = [p for p in parts if p[0] == "--workspace"]
        named = sorted(crate for p in parts if p not in others for crate in p[1::2])
        for p in parts:
            self.assertEqual(set(p[1::2] if p in others else p[::2]), {"--exclude"} if p in others else {"-p"})
        self.assertEqual(len(others), 1)
        # A crate is tested by name, or it is in the part for all others: none is left out, and none is tested twice.
        self.assertEqual(named, sorted(others[0][2::2]))
        self.assertIn("argos-app", named)

    def test_github_optimises_our_crates_as_it_runs_every_test(self):
        self.assertRegex((check.ROOT / "Cargo.toml").read_text(encoding="utf-8"), r"(?ms)^\[profile\.dev\]$[^\[]*^opt-level = 0$")
        for name in ("ci", "windows"):
            text = (check.ROOT / f".github/workflows/{name}.yml").read_text(encoding="utf-8")
            self.assertRegex(text, r"(?m)^ +CARGO_PROFILE_DEV_OPT_LEVEL: 1\b")

    def test_a_named_run_without_any_test_fails(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            checks = check.Checks(Path(folder, "check.log"))
            said = [sys.executable, "-c", "print('test result: ok. 0 passed; 0 failed')"]
            self.assertTrue(checks.step("run tests", said, "tests"))
            self.assertFalse(checks.step("run tests", said, "tests", some=True))
        self.assertIn("nothing was tested", out.getvalue())

    def test_a_named_test_needs_only_its_own_program(self):
        six = [a for n in ("app", "calc", "cli", "core", "io", "mcp") for a in ("-p", f"argos-{n}")]
        self.assertEqual(check.tests_named("sort_selected_rows", six), ["-p", "argos-core", "--test", "it"])
        # The app has no library; a full path works as well as a part of it.
        self.assertEqual(check.tests_named("every_window_of_the_app", six), ["-p", "argos-app", "--bins"])
        self.assertEqual(check.tests_named("sort_selected_rows", ["-p", "argos-app"]), ["-p", "argos-core", "--test", "it"], "not in a changed crate")
        # Nothing found: all changed crates, as without a name.
        self.assertEqual(check.tests_named("no_such_test_anywhere", six), six)

    def test_only_the_given_files_are_formatted_and_not_those_marked_to_stay(self):
        with tempfile.TemporaryDirectory(dir=check.ROOT / "crates") as folder:
            files = [Path(folder, n) for n in ("a.rs", "graph_tables.rs", "broken.rs")]
            for file, text in zip(files, ("fn  a( ){}\n", "fn  a( ){}\n", "fn a( {\n")):
                file.write_bytes(text.encode())
            check.format_code([f.relative_to(check.ROOT).as_posix() for f in files])
            self.assertEqual([f.read_bytes() for f in files], [b"fn a() {}\n", b"fn  a( ){}\n", b"fn a( {\n"])
        self.assertIn(f'edition = "{check.EDITION}"', (check.ROOT / "Cargo.toml").read_text(encoding="utf-8"))

    def test_files_belong_to_crates(self):
        self.assertEqual(check.crates_of(["crates/calc/src/fft.rs", "crates/app/Cargo.toml", "docs/a.md"]), ["-p", "argos-app", "-p", "argos-calc"])
        self.assertEqual(check.crates_of(["docs/tasks/T1.md"]), [])
        self.assertEqual(check.crates_of(["crates/calc/src/fft.rs", "Cargo.lock"]), ["--workspace"])
        self.assertEqual(check.crates_of(["crates/gone/src/lib.rs"]), [])
        self.assertEqual(check.crates_of(["third-party/no-such-library/src/lib.rs"]), [])

    def test_a_change_in_a_test_compiles_the_tests(self):
        for name in ["crates/cli/tests/it/analyze.rs", "crates/app/src/app/ui_tests.rs", "crates/app/src/app/ui_tests/a.rs", "crates/io/src/excel/tests.rs", "crates/app/examples/a.rs"]:
            self.assertTrue(check.TEST_CODE.search(name), name)
        for name in ["crates/calc/src/latest.rs", "crates/calc/src/ttest.rs", "crates/io/src/spec.rs", "docs/tests/a.rs"]:
            self.assertFalse(check.TEST_CODE.search(name), name)

    def test_only_documents_that_nothing_reads_skip_the_compiler(self):
        skip = check.ONLY_READ_BY_PEOPLE.fullmatch
        self.assertTrue(skip("docs/tasks/T1.md") and skip("HANDOFF.md"))
        for name in ["docs/spec/ui-command-map.md", "crates/app/README.md", "installer/README.md", "tools/check.py", "docs/tasksx/a"]:
            self.assertFalse(skip(name), name)

    def test_no_code_reads_the_documents_that_skip_the_compiler(self):
        root = check.ROOT
        for path in (root / "crates").rglob("*.rs"):
            for line in path.read_text(encoding="utf-8").splitlines():
                code = line.split("//")[0]
                if any(word in code for word in ("include_str!", "include_bytes!", "fs::read", "File::open")):
                    for word in ("docs/tasks", "docs/archive", "docs/perf", "HANDOFF.md", "README.md", "CONTRIBUTING.md", "ATTRIBUTION.md"):
                        self.assertNotIn(word, code, path)

    def test_errors_of_the_compiler_once_and_without_warnings(self):
        out = "\n".join([message("error", "E1"), message("error", "E1"), message("warning", "W"), message("error", "aborting", ()), "plain"])
        errors, text = check.compiler_errors(out)
        self.assertEqual(errors, ["E1"])
        self.assertIn("W", text)
        self.assertIn("plain", text)

    def test_failed_tests_with_their_messages(self):
        out = ("test a ... ok\ntest b::c ... FAILED\n\nfailures:\n\n---- b::c stdout ----\nthread panicked at x.rs:1:2:\nleft: 1\n\n"
               "---- d stdout ----\nother\n\nfailures:\n    b::c\n    d\n\ntest result: FAILED. 3 passed; 2 failed; 0 ignored\n"
               "test result: ok. 4 passed; 0 failed;\n")
        failed, note = check.test_failures(out)
        self.assertEqual(failed, ["b::c\nthread panicked at x.rs:1:2:\nleft: 1", "d\nother"])
        self.assertEqual(note, "7 tests")

    def test_a_program_that_crashed_is_reported(self):
        failed, _ = check.test_failures("running 1 test\nerror: test failed, to rerun pass `-p x`\n\nCaused by:\n  process didn't exit successfully (signal: 11)\n")
        self.assertIn("signal: 11", "\n".join(failed))

    def test_long_reports_are_cut(self):
        text = check.short(["\n".join(f"line {i}" for i in range(100))] * 20)
        self.assertLess(len(text.splitlines()), check.SHOWN * (check.LINES + 1) + 2)
        self.assertIn("12 more in the log", text)


if __name__ == "__main__":
    unittest.main()
