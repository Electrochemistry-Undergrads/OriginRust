import contextlib
import importlib.util
import io
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

TOOLS = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("merge", TOOLS / "merge.py")
merge = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(merge)
MAIN = "refs/heads/main"


def run(folder, *args):
    who = ["-c", "user.name=t", "-c", "user.email=t@example.org"]
    return subprocess.run(["git", *who, *args], cwd=folder, capture_output=True, text=True, check=True).stdout.strip()


class Merge(unittest.TestCase):
    """The last job of ci with a real repository in a scratch folder."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(folder.cleanup)
        self.origin, self.work = Path(folder.name, "origin.git"), Path(folder.name, "work")
        run(folder.name, "init", "-q", "--bare", "-b", "main", str(self.origin))
        run(folder.name, "clone", "-q", str(self.origin), str(self.work))
        run(self.work, "config", "user.name", "t")
        run(self.work, "config", "user.email", "t@example.org")
        run(self.work, "commit", "-q", "--allow-empty", "-m", "first")
        run(self.work, "branch", "-M", "main")
        self.commit("main", "crates/a.rs", "1\n")
        self.again = []
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(self.work)

    def commit(self, branch, name, text):
        run(self.work, "checkout", "-q", branch)
        (self.work / name).parent.mkdir(parents=True, exist_ok=True)
        (self.work / name).write_text(text)
        run(self.work, "add", "-A")
        run(self.work, "commit", "-qm", f"{branch}: {name}")
        run(self.work, "push", "-q", "origin", branch)
        return run(self.work, "rev-parse", "HEAD")

    def job(self, sha, tries=1):
        with contextlib.redirect_stdout(io.StringIO()):
            good = merge.merge("claude/x", sha, "asked-for", tries, MAIN, lambda *a: self.again.append(a))
        text = run(self.origin, "log", "-1", "--format=%B", "refs/ci-result/claude/x")
        self.assertTrue(text.endswith("asked: asked-for"))
        return good, text.split("\n")[0]

    def main(self):
        return run(self.origin, "rev-parse", "main")

    def branch(self):
        run(self.work, "branch", "claude/x", "main")
        return self.commit("claude/x", "crates/b.rs", "2\n")

    def test_an_agent_pushes_github_merges_and_the_agent_gets_one_line(self):
        check = merge.check
        self.branch()
        run(self.work, "checkout", "-q", "-b", "task", "claude/x")
        (self.work / "crates/new.rs").write_text("5\n")
        out = io.StringIO()
        with mock.patch.object(check, "ROOT", self.work), contextlib.redirect_stdout(out):
            with self.assertRaises(SystemExit):
                check.push()  # not committed
            run(self.work, "add", "-A")
            run(self.work, "commit", "-qm", "feat: new")
            self.commit("main", "crates/c.rs", "3\n")
            run(self.work, "checkout", "-q", "task")
            self.assertEqual((check.push(), check.send()), (0, 0))
            sha = run(self.work, "rev-parse", "HEAD")
            self.assertEqual(run(self.origin, "rev-parse", "claude/task"), sha)
            self.assertIn(check.MARK, run(self.work, "log", "-1", "--format=%B"))
            self.assertEqual(run(self.work, "show", "HEAD:crates/c.rs"), "3", "main is merged in first")
            merge.merge("claude/task", sha, sha, 1, MAIN, None)
            self.assertEqual(check.wait(0.01), 0)
            merge.say("claude/task", sha, "failed: tests on GitHub\nleft: 1")
            self.assertEqual(check.wait(0.01), 1)
        self.assertIn(f"ok   merged: {sha}", out.getvalue())
        self.assertTrue(out.getvalue().endswith("left: 1\n"))

    def test_an_agent_can_push_again_after_github_brought_the_branch_up_to_date(self):
        check, out = merge.check, io.StringIO()
        self.branch()
        run(self.work, "checkout", "-q", "claude/x")
        with mock.patch.object(check, "ROOT", self.work), contextlib.redirect_stdout(out):
            self.assertEqual((check.push(), check.send()), (0, 0))
            sha = run(self.work, "rev-parse", "HEAD")
            self.commit("main", "crates/c.rs", "3\n")
            self.assertTrue(merge.merge("claude/x", sha, sha, 1, MAIN, lambda *a: None))
            merge.say("claude/x", sha, "failed: tests on GitHub")
            run(self.work, "checkout", "-q", "claude/x")
            self.assertEqual(check.wait(0.01), 1)
            (self.work / "crates/b.rs").write_text("corrected\n")
            run(self.work, "commit", "-qam", "fix: b")
            self.assertEqual((check.push(), check.send()), (0, 0), out.getvalue())
        self.assertEqual(run(self.origin, "rev-parse", "claude/x"), run(self.work, "rev-parse", "HEAD"))

    def test_waiting_ends_when_the_result_is_missing(self):
        check, out = merge.check, io.StringIO()
        sha = self.branch()
        run(self.work, "checkout", "-q", "claude/x")
        with mock.patch.object(check, "ROOT", self.work), contextlib.redirect_stdout(out):
            newer = self.commit("claude/x", "crates/d.rs", "4\n")
            run(self.work, "reset", "-q", "--hard", sha)
            self.assertEqual(check.wait(0.5, pause=0), 1)
            self.assertIn("newer push", out.getvalue())
            run(self.work, "push", "-q", "origin", f"{newer}:main")
            self.assertEqual(check.wait(0.5, pause=0), 0)

    def test_main_becomes_exactly_the_tested_commit(self):
        sha = self.branch()
        self.assertEqual(self.job(sha), (True, f"merged: {sha}"))
        self.assertEqual(self.main(), sha)

    def test_new_code_in_main_is_tested_together_first(self):
        sha = self.branch()
        before = self.commit("main", "crates/c.rs", "3\n")
        good, text = self.job(sha)
        self.assertTrue(good and text.startswith("testing again"), text)
        self.assertEqual(self.main(), before, "main does not move untested")
        self.assertEqual(self.again, [("claude/x", "asked-for", 2)])
        self.assertEqual(run(self.origin, "show", "claude/x:crates/c.rs"), "3")
        good, text = self.job(sha, tries=merge.TRIES)
        self.assertFalse(good or not text.startswith("failed"), text)

    def test_new_task_documents_in_main_need_no_second_test(self):
        sha = self.branch()
        self.commit("main", "docs/tasks/T1-x.md", "a brief\n")
        with mock.patch.object(merge, "lists_are_right", return_value=True):
            good, text = self.job(sha)
        self.assertTrue(good and text.startswith("merged"), text)
        self.assertEqual(self.again, [])
        self.assertEqual(run(self.origin, "show", "main:crates/b.rs") + run(self.origin, "show", "main:docs/tasks/T1-x.md"), "2a brief")

    def test_a_branch_with_task_documents_only_needs_no_second_test(self):
        run(self.work, "checkout", "-q", "-b", "claude/x", "origin/main")
        sha = self.commit("claude/x", "docs/tasks/T2.md", "brief\n")
        self.commit("main", "crates/c.rs", "3\n")
        with mock.patch.object(merge, "lists_are_right", return_value=True):
            good, text = self.job(sha)
        self.assertTrue(good and text.startswith("merged"), text)
        self.assertEqual(self.again, [])
        self.assertIn("docs/tasks/T2.md", run(self.origin, "ls-tree", "-r", "--name-only", "main"))
        self.assertIn("crates/c.rs", run(self.origin, "ls-tree", "-r", "--name-only", "main"))

    def test_a_conflict_names_the_files_and_leaves_main(self):
        run(self.work, "branch", "claude/x", "main")
        sha = self.commit("claude/x", "crates/a.rs", "mine\n")
        before = self.commit("main", "crates/a.rs", "theirs\n")
        good, text = self.job(sha)
        self.assertFalse(good)
        self.assertIn("conflict with main in crates/a.rs", text)
        self.assertEqual(self.main(), before)

    def test_a_newer_push_of_the_branch_is_not_overwritten(self):
        sha = self.branch()
        self.commit("main", "crates/c.rs", "3\n")
        newer = self.commit("claude/x", "crates/d.rs", "4\n")
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertTrue(merge.merge("claude/x", sha, "asked-for", 1, MAIN, None))
        self.assertEqual(run(self.origin, "rev-parse", "claude/x"), newer)

    def test_workflows_are_left_to_people(self):
        run(self.work, "branch", "claude/x", "main")
        sha = self.commit("claude/x", ".github/workflows/ci.yml", "x\n")
        before = self.main()
        good, text = self.job(sha)
        self.assertFalse(good)
        self.assertIn("by hand", text)
        self.assertEqual(self.main(), before)

    def test_only_the_errors_of_a_log_are_shown(self):
        log = "\n".join(f"2026-12-26T14:36:50.7550359Z {line}" for line in [
            "test a::b ... FAILED", "", "failures:", "", "---- a::b stdout ----", "thread 'a::b' panicked at x.rs:1:2:", "left: 1", "right: 2", "", "failures:", "    a::b"])
        self.assertIn("left: 1", merge.errors_in(log))
        self.assertNotIn("2026-12-26T", merge.errors_in(log))
        self.assertIn("unused", merge.errors_in("2026-12-26T14:36:50.7Z \x1b[1merror\x1b[0m: unused variable\n2026-12-26T14:36:50.7Z  --> a.rs:1\n"))


if __name__ == "__main__":
    unittest.main()
