"""Synthetic xcresulttool exports pending confirmation against native Xcode."""

import json
import runpy
import tempfile
import unittest
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
runner = runpy.run_path(str(ROOT / "scripts/run-simulator-measurement.py"))
CASE = "WorkloadTests/testCode"


class SimulatorExport(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name) / "export"
        self.folder.mkdir()
        self.manifest = self.folder / "manifest.json"
        self.name = f"{str(uuid4()).upper()}-code-seconds.json"
        self.raw = b'{ "ready": 3 }\n'
        (self.folder / "abc.json").write_bytes(self.raw)
        self.record = dict(exportedFileName="abc.json", suggestedHumanReadableName=self.name)
        self.screenshot = dict(exportedFileName="screen.png", suggestedHumanReadableName="Screen.png")
        (self.folder / "screen.png").write_bytes(b"PNG")
        self.group = dict(testIdentifier=f"{CASE}()", attachments=[self.record])

    def read(self, groups):
        self.manifest.write_text(json.dumps(groups))
        return runner["exported_attachments"](self.folder, CASE)

    def test_returns_logical_name_and_raw_bytes_ignoring_screenshots(self):
        self.group["attachments"].append(self.screenshot)
        self.assertEqual(self.read([self.group]), [(self.name, self.raw)])

    def test_preserves_duplicate_logical_names_for_measurement_parser(self):
        other = b'{"ready":4}'
        (self.folder / "def.json").write_bytes(other)
        self.group["attachments"].append(self.record | dict(exportedFileName="def.json"))
        self.assertCountEqual(self.read([self.group]), [(self.name, self.raw), (self.name, other)])

    def test_requires_exactly_one_group_for_selected_method(self):
        wrong = self.group | dict(testIdentifier="WorkloadTests/testRecovery()")
        for groups in ([], [wrong], [self.group, wrong], [self.group, self.group]):
            with self.subTest(groups=groups), self.assertRaises(ValueError):
                self.read(groups)

    def test_rejects_reused_export_path_even_with_distinct_names(self):
        self.group["attachments"].append(self.record | dict(suggestedHumanReadableName="other.json"))
        with self.assertRaises(ValueError):
            self.read([self.group])

    def test_rejects_symlinks_and_paths_outside_export(self):
        outside = self.folder.parent / "outside.json"
        outside.write_bytes(self.raw)
        (self.folder / "link.json").symlink_to(outside)
        for path in ("link.json", "../outside.json", str(outside)):
            self.record["exportedFileName"] = path
            with self.subTest(path=path), self.assertRaises(ValueError):
                self.read([self.group])

    def test_requires_json_evidence(self):
        for records in ([], [self.screenshot]):
            with self.subTest(records=records), self.assertRaises(ValueError):
                self.read([self.group | dict(attachments=records)])

    def test_rejects_missing_exported_file(self):
        self.record["exportedFileName"] = "missing.json"
        with self.assertRaises((ValueError, FileNotFoundError)):
            self.read([self.group])

    def test_rejects_duplicate_manifest_keys_even_when_last_value_is_valid(self):
        data = json.dumps([self.group]).replace(
            '"exportedFileName":', '"exportedFileName": "other.json", "exportedFileName":')
        self.manifest.write_text(data)
        with self.assertRaises(ValueError):
            runner["exported_attachments"](self.folder, CASE)


if __name__ == "__main__":
    unittest.main()
