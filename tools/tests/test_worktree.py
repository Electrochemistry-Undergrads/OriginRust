import importlib.util
import os
import tempfile
import unittest
from unittest import mock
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
            for name in ["serde/1/fingerprint/lib-serde", "serde/1/fingerprint/lib-serde.json", "serde/1/out/libserde.rlib", "serde/1/out/serde.d",
                         "serde/2/out/libserde.rlib", "serde/3/fingerprint/invoked.timestamp", "serde/3/fingerprint/dep-lib-serde",
                         "serde/3/out/libserde.rmeta", "serde/4/fingerprint/lib-serde", "serde/4/fingerprint/lib-serde.json",
                         "argos-core/1/fingerprint/lib", "argos-core/1/out/libargos_core.rlib"]:
                file = old / "debug/build" / name
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text(name)
                os.utime(file, (1_000_000_000, 1_000_000_000))
            (old / "debug/build/serde/4/fingerprint/lib-serde").write_text("")  # compiled again at this moment
            self.assertEqual(worktree.take_over(old, new, {"serde", "not-compiled"}), 1)
            build = new / "debug/build"
            self.assertEqual(sorted(p.name for p in build.iterdir()), ["serde"])
            self.assertEqual([p.name for p in (build / "serde").iterdir()], ["1"])
            library, note = build / "serde/1/out/libserde.rlib", build / "serde/1/fingerprint/lib-serde"
            self.assertEqual(library.stat().st_mtime, 1_000_000_000)
            self.assertEqual(note.stat().st_mtime, 1_000_000_000)
            self.assertEqual(library.stat().st_nlink, 2)
            self.assertEqual(note.stat().st_nlink, 1, "cargo writes into its notes")

    def test_files_of_a_build_script_are_copied_not_linked(self):
        with tempfile.TemporaryDirectory() as folder:
            unit = Path(folder, "old/debug/build/libc/1")
            for name in ["fingerprint/run-build-script-x", "fingerprint/run-build-script-x.json", "out/helper.dll"]:
                (unit / name).parent.mkdir(parents=True, exist_ok=True)
                (unit / name).write_text(name)
            self.assertEqual(worktree.take_over(Path(folder, "old"), Path(folder, "new"), {"libc"}), 1)
            self.assertEqual((unit / "out/helper.dll").stat().st_nlink, 1)
            self.assertTrue(Path(folder, "new/debug/build/libc/1/out/helper.dll").is_file())

    def test_the_copy_for_the_libraries_has_all_manifests_and_no_code_of_ours(self):
        tree = Path(worktree.__file__).parents[1]
        with tempfile.TemporaryDirectory() as folder:
            worktree.without_code(tree, Path(folder))
            manifests = [p.relative_to(tree) for p in tree.glob("crates/*/Cargo.toml")] + [Path("Cargo.lock"), Path("Cargo.toml")]
            for name in manifests:
                self.assertEqual(Path(folder, name).read_bytes(), (tree / name).read_bytes())
            code = {p.read_text(encoding="utf-8") for p in Path(folder, "crates").rglob("*.rs")}
            self.assertEqual(code, {"fn main() {}\n"})
            self.assertTrue(Path(folder, "third-party/clap_derive/src/lib.rs").stat().st_size > 100)

    def test_libraries_of_another_rust_are_not_taken(self):
        with tempfile.TemporaryDirectory() as folder:
            tree, other, store = Path(folder, "new"), Path(folder, "other"), Path(folder, "store")
            tree.mkdir()
            (tree / "Cargo.lock").write_text(LOCK)
            for place, rust in [(store, "commit-hash: 0123"), (other / "target", worktree.compiler(tree))]:
                notes = place / "debug/build/serde/1/fingerprint"
                notes.mkdir(parents=True)
                (notes / "lib-serde").write_text(rust)
                (notes / "lib-serde.json").write_text("{}")
                (place / ".rustc_info.json").write_text(f'{{"stdout":"rustc 1\\\\n{rust}\\\\nhost: x"}}')
            self.assertFalse(worktree.made_by(store, "commit-hash: 4567"))
            (store / worktree.MADE_BY).write_text("commit-hash: 4567")
            self.assertTrue(worktree.made_by(store, "commit-hash: 4567"), "stopped before cargo wrote its note")
            with mock.patch.object(worktree, "STORE", store):
                self.assertEqual(worktree.fill(tree, [other, tree]), 1)
            taken = tree / "target/debug/build/serde/1/fingerprint/lib-serde"
            self.assertEqual(taken.read_text(), worktree.compiler(tree))


if __name__ == "__main__":
    unittest.main()
