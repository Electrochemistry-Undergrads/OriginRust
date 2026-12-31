import hashlib
import importlib.util
import plistlib
import re
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("package", ROOT / "tools/package.py")
package = importlib.util.module_from_spec(spec)
spec.loader.exec_module(package)


class Package(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.out = Path(folder.name)
        self.program = self.out / "argos-app"
        self.program.write_bytes(b"program" * 1000)

    def test_the_zip_for_windows_holds_one_program(self):
        with zipfile.ZipFile(package.make_zip("windows", self.program, self.out)) as z:
            self.assertEqual(z.namelist(), ["Argos.exe"])
            self.assertEqual(z.read("Argos.exe"), self.program.read_bytes())

    def test_the_bundle_starts_the_program_and_has_its_icon(self):
        app = self.out / "Argos.app"
        package.bundle(self.program, app)
        info = plistlib.loads((app / "Contents/Info.plist").read_bytes())
        self.assertEqual((app / "Contents/MacOS" / info["CFBundleExecutable"]).read_bytes(), self.program.read_bytes())
        self.assertTrue((app / "Contents/Resources" / f"{info['CFBundleIconFile']}.icns").is_file())
        self.assertEqual(info["CFBundleShortVersionString"], package.version())

    def test_the_list_names_every_system_the_app_asks_for(self):
        source = (ROOT / "crates/app/src/updater.rs").read_text(encoding="utf-8")
        asked = re.search(r"pub const SYSTEM: &str = (.*?);", source, re.S)[1]
        self.assertEqual(set(re.findall(r'^    "([^"]+)"$', asked, re.M)) - {"linux"}, set(package.SYSTEMS))
        for system in package.SYSTEMS:
            (self.out / f"Argos-{system}.zip").write_bytes(system.encode())
        lines = dict(l.split("=", 1) for l in package.make_list(self.out, "202612311200", "abc", "v1", "2026-12-31").splitlines())
        self.assertEqual(lines["build"], "202612311200")
        for system in package.SYSTEMS:
            self.assertEqual(lines[f"{system}.file"], f"Argos-{system}.zip")
            self.assertEqual(lines[f"{system}.size"], str(len(system)))
            self.assertEqual(lines[f"{system}.sha256"], hashlib.sha256(system.encode()).hexdigest())

    def test_a_missing_file_or_a_wrong_build_number_makes_no_list(self):
        for build in ("202612311200", "5"):
            with self.assertRaises(SystemExit):
                package.make_list(self.out, build, "abc", "v1", "2026-12-31")


if __name__ == "__main__":
    unittest.main()
