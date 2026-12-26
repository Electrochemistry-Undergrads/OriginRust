import importlib.util
import os
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("worktree", Path(__file__).resolve().parents[1] / "worktree.py")
worktree = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(worktree)

LOCK = """
[[package]]
name = "argos-core"
dependencies = [
 "clap",
 "serde 1.0.1",
]

[[package]]
name = "clap"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = [
 "patched",
]

[[package]]
name = "patched"

[[package]]
name = "serde"
source = "registry+https://github.com/rust-lang/crates.io-index"
"""


class Worktree(unittest.TestCase):
    def test_only_libraries_without_anything_of_ours_are_shared(self):
        self.assertEqual(worktree.shared_libraries(LOCK), {"serde"})

    def test_the_real_lock_file_has_libraries_but_no_crate_of_ours(self):
        names = worktree.shared_libraries((Path(worktree.__file__).parents[1] / "Cargo.lock").read_text(encoding="utf-8"))
        self.assertGreater(len(names), 200)
        self.assertFalse([n for n in names if n.startswith("argos") or n in ("clap", "clap_derive")])

    def test_finished_libraries_are_linked_and_unfinished_or_own_ones_left(self):
        with tempfile.TemporaryDirectory() as folder:
            old, new = Path(folder, "old"), Path(folder, "new")
            for name in ["serde/1/fingerprint/lib-serde", "serde/1/out/libserde.rlib", "serde/1/out/serde.d", "serde/2/out/libserde.rlib",
                         "argos-core/1/fingerprint/lib", "argos-core/1/out/libargos_core.rlib"]:
                file = old / "debug/build" / name
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text(name)
                os.utime(file, (1_000_000_000, 1_000_000_000))
            self.assertEqual(worktree.take_over(old, new, {"serde", "not-compiled"}), 1)
            build = new / "debug/build"
            self.assertEqual(sorted(p.name for p in build.iterdir()), ["serde"])
            self.assertEqual([p.name for p in (build / "serde").iterdir()], ["1"])
            library, note = build / "serde/1/out/libserde.rlib", build / "serde/1/fingerprint/lib-serde"
            self.assertEqual(library.stat().st_mtime, 1_000_000_000)
            self.assertEqual(note.stat().st_mtime, 1_000_000_000)
            self.assertEqual(library.stat().st_nlink, 2)
            self.assertEqual(note.stat().st_nlink, 1, "cargo writes into its notes")


if __name__ == "__main__":
    unittest.main()
