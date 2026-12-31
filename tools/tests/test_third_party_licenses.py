"""Regressions for the licence texts written into the program (tools/third-party-licenses.py)."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
import unittest.mock

SPEC = importlib.util.spec_from_file_location("third_party_licenses", Path(__file__).resolve().parents[1] / "third-party-licenses.py")
LICENCES = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(LICENCES)
MIT_TEXT = "Permission is hereby granted, free of charge.\n"
MIT_TEMPLATE = "MIT License\n\nCopyright (c) {{AUTHORS}}\n\n" + MIT_TEXT


def package(folder, name, version="1.0.0", licence="MIT", files=None, authors=None):
    """A made-up package in folder: its licence files are written, the others are not."""
    path = Path(folder) / f"{name}-{version}"
    path.mkdir(parents=True, exist_ok=True)
    for file_name, text in (files or {}).items():
        target = path / file_name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, encoding="utf-8")
    return LICENCES.Package(name, version, licence, authors or [], f"https://example.org/{name}", path, LICENCES.licence_files(path))


class ExpressionTests(unittest.TestCase):
    def test_permissive_alternatives_pass(self):
        for expr in ["MIT", "MIT OR Apache-2.0", "MIT OR GPL-2.0", "MIT/Apache-2.0", "(MIT OR Apache-2.0) AND Zlib", "Apache-2.0 WITH LLVM-exception"]:
            with self.subTest(expr=expr):
                LICENCES.check_licence("made-up", expr)

    def test_copyleft_alone_or_in_an_and_fails_and_names_the_package(self):
        for expr in ["GPL-3.0-only", "LGPL-2.1-or-later", "AGPL-3.0", "MPL-2.0", "MIT AND GPL-3.0-only", "(MIT OR Apache-2.0) AND MPL-2.0"]:
            with self.subTest(expr=expr), self.assertRaises(LICENCES.LicenceError) as caught:
                LICENCES.check_licence("made-up", expr)
            self.assertIn("made-up", str(caught.exception))

    def test_unknown_licence_fails_and_names_the_package(self):
        with self.assertRaises(LICENCES.LicenceError) as caught:
            LICENCES.check_licence("made-up-package", "Frobnitz-1.0")
        self.assertIn("made-up-package", str(caught.exception))
        self.assertIn("Frobnitz-1.0", str(caught.exception))

    def test_broken_or_missing_expressions_fail(self):
        for expr in ["", "MIT OR", "(MIT", "MIT Apache-2.0", "MIT WITH"]:
            with self.subTest(expr=expr), self.assertRaises(LICENCES.LicenceError):
                LICENCES.check_licence("made-up", expr)


class EncodingTests(unittest.TestCase):
    def test_cargo_output_is_read_as_utf8(self):
        # on Windows the default encoding is the ANSI code page, which garbles UTF-8 author names
        with unittest.mock.patch.object(LICENCES.subprocess, "run") as run:
            run.return_value = unittest.mock.Mock(returncode=0, stdout="")
            LICENCES.cargo("metadata")
        self.assertEqual(run.call_args.kwargs["encoding"], "utf-8")


class PackageTests(unittest.TestCase):
    def test_licence_files_take_the_licence_names_and_the_licenses_folder_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            pkg = package(tmp, "made-up", files={"LICENSE-MIT": "a", "COPYING": "b", "NOTICE": "c", "README.md": "d", "LICENSES/Zlib.txt": "e", "src/LICENSE.rs": "f"})
            self.assertEqual([p.name for p in pkg.files], ["COPYING", "LICENSE-MIT", "NOTICE", "Zlib.txt"])

    def test_select_skips_the_workspace_and_names_a_package_cargo_does_not_know(self):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "made-up-1.0.0").mkdir()
            self.select_case(tmp)

    def select_case(self, tmp):
        metadata = {
            "workspace_members": ["path+file:///repo/crates/app#argos-app@0.1.0"],
            "packages": [
                {"id": "path+file:///repo/crates/app#argos-app@0.1.0", "name": "argos-app", "version": "0.1.0", "license": "MIT OR Apache-2.0",
                 "authors": [], "repository": None, "homepage": None, "manifest_path": "/repo/crates/app/Cargo.toml"},
                {"id": "registry+x#made-up@1.0.0", "name": "made-up", "version": "1.0.0", "license": "MIT", "authors": ["Ann Author <ann@example.org>"],
                 "repository": "https://example.org/made-up", "homepage": None, "manifest_path": f"{tmp}/made-up-1.0.0/Cargo.toml"},
            ],
        }
        found = LICENCES.select_packages(metadata, {("argos-app", "0.1.0"), ("made-up", "1.0.0")})
        self.assertEqual([p.name for p in found], ["made-up"])
        self.assertEqual(found[0].authors, ["Ann Author"])
        with self.assertRaises(LICENCES.LicenceError):
            LICENCES.select_packages(metadata, {("missing", "9.9.9")})

    def test_tree_lines_give_name_and_version_of_path_and_registry_packages(self):
        lines = ["made-up v1.0.0|MIT|", "clap_derive v4.6.7 (/repo/third-party/clap_derive)|MIT OR Apache-2.0|", "argos-app v0.1.0 (/repo/crates/app)||", ""]
        self.assertEqual(LICENCES.tree_pairs(lines), {("made-up", "1.0.0"), ("clap_derive", "4.6.7"), ("argos-app", "0.1.0")})


class BuildTests(unittest.TestCase):
    def test_equal_texts_are_written_once_with_every_user(self):
        with tempfile.TemporaryDirectory() as tmp:
            same = "Same licence text.\n"
            first = package(tmp, "first", files={"LICENSE": same})
            second = package(tmp, "second", "2.0.0", files={"LICENCE.txt": same + "\n"})
            text, count, without_file = LICENCES.build([first, second], [], None, Path(tmp))
            self.assertEqual(text.count("Same licence text."), 1)
            self.assertIn("first 1.0.0 (LICENSE)", text)
            self.assertIn("second 2.0.0 (LICENCE.txt)", text)
            self.assertEqual((count, without_file), (2, 0))

    def test_a_package_without_a_licence_file_gets_the_standard_text_with_its_authors(self):
        with tempfile.TemporaryDirectory() as tmp:
            spdx = Path(tmp) / "spdx"
            spdx.mkdir()
            (spdx / "MIT.txt").write_text(MIT_TEMPLATE, encoding="utf-8")
            bare = package(tmp, "bare", licence="MIT", authors=["Ann Author", "Bob Builder"])
            text, count, without_file = LICENCES.build([bare], [], None, spdx)
            self.assertIn("Copyright (c) Ann Author, Bob Builder", text)
            self.assertIn("No licence file in the package", text)
            self.assertEqual((count, without_file), (1, 1))

    def test_a_missing_standard_text_fails_and_names_the_package(self):
        with tempfile.TemporaryDirectory() as tmp:
            bare = package(tmp, "bare", licence="Zlib")
            with self.assertRaises(LICENCES.LicenceError) as caught:
                LICENCES.build([bare], [], None, Path(tmp))
            self.assertIn("bare", str(caught.exception))
            self.assertIn("Zlib.txt", str(caught.exception))

    def test_one_bad_package_fails_the_whole_file_and_every_problem_is_named(self):
        with tempfile.TemporaryDirectory() as tmp:
            bad = package(tmp, "gplonly", licence="GPL-3.0-only", files={"LICENSE": "x\n"})
            worse = package(tmp, "unknown", licence="Frobnitz-1.0", files={"LICENSE": "y\n"})
            with self.assertRaises(LICENCES.LicenceError) as caught:
                LICENCES.build([bad, worse], [], None, Path(tmp))
            self.assertIn("gplonly", str(caught.exception))
            self.assertIn("unknown", str(caught.exception))

    def test_own_files_and_a_missing_rust_licence_are_written_as_sections(self):
        with tempfile.TemporaryDirectory() as tmp:
            own = Path(tmp) / "LICENSE-MIT"
            own.write_text(MIT_TEXT, encoding="utf-8")
            text, _, _ = LICENCES.build([], [("Argos", [own])], None, Path(tmp))
            self.assertIn("Argos\n  Licence files: LICENSE-MIT [1]", text)
            self.assertIn("COPYRIGHT-library.html was not found", text)
            self.assertIn("used by: Argos (LICENSE-MIT)", text)


if __name__ == "__main__":
    unittest.main()
