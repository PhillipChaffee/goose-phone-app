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

    def test_recovery_accepts_xcode_suffix_without_losing_duplicate_evidence(self):
        case = "WorkloadTests/testRecovery"
        manifest = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_bytes())
        invocation = str(uuid4()).upper()
        request = dict(version=1, invocation=invocation, scenario="recovery")
        receipt = dict(request=request, workload=manifest["scenarios"]["recovery"])
        entries = []
        for stem, payload in (
            (f"{invocation}-recovery-close-seconds", {"first-retry": 1, "ready": 2, "probe": 3}),
            (f"workload-recovery-{invocation}", receipt),
        ):
            filename = f"{len(entries)}.json"
            (self.folder / filename).write_text(json.dumps(payload))
            entries.append(dict(exportedFileName=filename, suggestedHumanReadableName=f"{stem}_0_{uuid4()}.json"))

        def parse():
            self.manifest.write_text(json.dumps([dict(testIdentifier=f"{case}()", attachments=entries)]))
            pairs = runner["exported_attachments"](self.folder, case)
            return runner["MEASURE"]["simulator_timings"](case, pairs, manifest, "close")

        self.assertEqual(parse()["invocation"], invocation)
        (self.folder / "copy.json").write_text(json.dumps(receipt))
        entries.append(dict(exportedFileName="copy.json", suggestedHumanReadableName=f"{stem}.json"))
        with self.assertRaises(ValueError):
            parse()
        entries.pop()
        for suffix in ("_0_invalid", "_0_" + "a" * 36, f"_0_{uuid4()}_extra"):
            entries[-1]["suggestedHumanReadableName"] = f"{stem}{suffix}.json"
            with self.assertRaises(ValueError):
                parse()

    def test_launch_receipts_require_distinct_timestamps_instead_of_array_order(self):
        case = "CoreMeasurements/testLaunchAndConnect"
        first, last = [f"workload-seeded-{uuid4()}.json" for _ in range(2)]
        (self.folder / "def.json").write_bytes(self.raw)
        entries = [dict(exportedFileName="abc.json", suggestedHumanReadableName=last, timestamp=2),
                   dict(exportedFileName="def.json", suggestedHumanReadableName=first, timestamp=1)]

        def read():
            self.manifest.write_text(json.dumps([dict(testIdentifier=f"{case}()", attachments=entries)]))
            return runner["exported_attachments"](self.folder, case)

        self.assertEqual([name for name, _ in read()], [first, last])
        for invalid in (None, True, 2, -1, "unknown"):
            entries[1]["timestamp"] = invalid
            with self.assertRaises(ValueError):
                read()

    def test_newest_first_launch_export_retains_only_the_relaunch(self):
        case = "CoreMeasurements/testLaunchAndConnect"
        fixture = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_bytes())
        first, last = str(uuid4()).upper(), str(uuid4()).upper()
        entries = []

        def attach(stem, payload):
            name = f"{len(entries)}.json"
            (self.folder / name).write_text(json.dumps(payload))
            entries.append(dict(exportedFileName=name, timestamp=len(entries) + 1,
                                suggestedHumanReadableName=f"{stem}_0_{uuid4()}.json"))

        for callback in (first, last):
            request = dict(version=1, scenario="seeded", invocation=callback)
            attach(f"workload-seeded-{callback}", dict(request=request, workload=fixture["scenarios"]["seeded"]))
        attach(f"{first}-launch-first-install-warmup-seconds", dict(settings=99))
        events = dict(settings=3, connect=2, resume=1)
        attach(f"{last}-launch-process-relaunch-seconds", events)

        def extract():
            group = dict(testIdentifier=f"{case}()", attachments=entries[::-1])
            self.manifest.write_text(json.dumps([group]))
            pairs = runner["exported_attachments"](self.folder, case)
            return runner["MEASURE"]["simulator_timings"](case, pairs, fixture, "seeded")

        result = extract()
        self.assertEqual(result["invocation"], last)
        self.assertEqual(result["scenario"], "process-relaunch")
        self.assertCountEqual(result["intervals"], [
            dict(metric=f"launch-process-relaunch.{key}", unit="s", value=value)
            for key, value in events.items()
        ])
        entries[0]["timestamp"] = 2.5
        with self.assertRaises(ValueError):
            extract()
        entries[0]["timestamp"] = 1
        entries.pop()
        with self.assertRaises(ValueError):
            extract()

    def test_multi_method_export_preserves_pairs_by_identifier(self):
        recovery = "WorkloadTests/testRecovery"
        (self.folder / "recovery.json").write_bytes(b"{}")
        (self.folder / "first.json").write_bytes(b"[]")
        records = [dict(exportedFileName=name, suggestedHumanReadableName=name)
                   for name in ("recovery.json", "first.json")]
        group = dict(testIdentifier=f"{recovery}()", attachments=records)
        self.manifest.write_text(json.dumps([group, self.group]))
        self.assertEqual(runner["MEASURE"]["exported_attachment_groups"](self.folder, [CASE, recovery]), {
            CASE: [(self.name, self.raw)],
            recovery: [("recovery.json", b"{}"), ("first.json", b"[]")],
        })

    def test_multi_method_export_requires_distinct_groups_and_files_with_json_per_method(self):
        recovery = "WorkloadTests/testRecovery"

        def group(case, filename):
            (self.folder / filename).write_bytes(b"{}")
            record = dict(exportedFileName=filename, suggestedHumanReadableName=filename)
            return dict(testIdentifier=f"{case}()", attachments=[record])

        other = group(recovery, "recovery.json")
        duplicate = group(recovery, "copy.json")
        extra = group("WorkloadTests/testAttachments", "picker.json")
        reused = other | dict(attachments=[other["attachments"][0] | dict(exportedFileName="abc.json")])
        for reason, groups in (
            ("missing", [self.group]),
            ("duplicate", [self.group, other, duplicate]),
            ("unrequested", [self.group, other, extra]),
            ("shared export path", [self.group, reused]),
            ("empty", [self.group, other | dict(attachments=[])]),
            ("only screenshots", [self.group, other | dict(attachments=[self.screenshot])]),
        ):
            self.manifest.write_text(json.dumps(groups))
            with self.subTest(reason=reason), self.assertRaises(ValueError):
                runner["MEASURE"]["exported_attachment_groups"](self.folder, [CASE, recovery])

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
