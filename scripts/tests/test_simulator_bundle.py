"""Replay synthetic Xcode reports without a build, device or Simulator."""

import hashlib
import json
import runpy
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from uuid import UUID, uuid4

ROOT = Path(__file__).resolve().parents[2]
measure = runpy.run_path(str(ROOT / "scripts/measure-ios.py"))


class SimulatorBundle(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.bundle = Path(temp.name) / "result.xcresult"
        self.bundle.mkdir()
        (self.bundle / "result").write_bytes(b"retained")
        self.fixture = (ROOT / "tests/fixtures/performance/v1.json").read_bytes()
        self.udid = str(uuid4())
        self.case = "WorkloadTests/testRecovery"
        self.uid = str(uuid4())
        self.rows = [dict(case=self.case, scenario="resume", iteration=1, warmup=False,
                          status="passed", invocation=self.uid)]
        self.record = dict(scheme="GoosePerformance", destination="iOS Simulator", exit_code=0,
                           simulator_key=hashlib.sha256(UUID(self.udid).bytes).hexdigest(),
                           fixture_digest=hashlib.sha256(self.fixture).hexdigest(),
                           bundle_digest=measure["bundle_hash"](self.bundle),
                           started_ns=10**9, completed_ns=4 * 10**9)
        self.summary = dict(startTime=2, finishTime=3, result="Passed", passedTests=1,
                            totalTestCount=1, failedTests=0, skippedTests=0, expectedFailures=0,
                            devicesAndConfigurations=[dict(device=dict(deviceId=self.udid))])
        method = dict(nodeType="Test Case", nodeIdentifier=f"{self.case}()", result="Passed")
        self.tests = dict(testNodes=[dict(nodeType="UI test bundle", name="GooseUITests", children=[method])])
        self.used = set()

    def view(self, command):
        copy = Path(command[-1])
        self.assertNotEqual(copy, self.bundle)
        (copy / "database.sqlite3").touch()
        return json.dumps({"summary": self.summary, "tests": self.tests}[command[4]]).encode()

    def export(self, command, check, stdout=None):
        self.assertEqual(stdout, subprocess.DEVNULL)
        self.assertTrue(check)
        copy = Path(command[command.index("--path") + 1])
        self.assertTrue((copy / "database.sqlite3").exists())
        folder = Path(command[-1])
        folder.mkdir()
        request = dict(version=1, scenario="recovery", invocation=self.uid)
        receipt = dict(request=request, workload=json.loads(self.fixture)["scenarios"]["recovery"])
        entries = []
        for name, data in [(f"workload-recovery-{self.uid}.json", receipt),
                           (f"{self.uid}-recovery-resume-seconds.json", dict(ready=2, probe=1))]:
            (folder / name).write_text(json.dumps(data))
            entries.append(dict(exportedFileName=name, suggestedHumanReadableName=name))
        group = dict(testIdentifier=f"{self.case}()", attachments=entries)
        (folder / "manifest.json").write_text(json.dumps([group]))

    def read(self, **changes):
        with patch.object(subprocess, "check_output", side_effect=self.view), \
                patch.object(subprocess, "run", side_effect=self.export):
            return measure["read_simulator_bundle"](self.bundle, self.record | changes, self.udid,
                                                    self.fixture, [self.case], self.rows, self.used)

    def test_controller_mismatch_never_consumes_callback(self):
        receipt = dict(version=1, scenario="recovery", ready=True, invocation=self.uid,
                       **json.loads(self.fixture)["scenarios"]["recovery"])
        with self.assertRaises(ValueError):
            self.read(reset_receipts=[receipt | {"invocation": str(uuid4())}])
        self.assertFalse(self.used)
        self.read(reset_receipts=[receipt])
        self.assertEqual(self.used, {UUID(self.uid)})

    def test_replay_checks_copy_and_commits_callbacks_only_once(self):
        result, = self.read()
        self.assertEqual(result["invocation"], self.uid)
        self.assertEqual(len(result["intervals"]), 2)
        self.assertEqual(self.used, {UUID(self.uid)})
        self.assertFalse((self.bundle / "database.sqlite3").exists())
        with self.assertRaises(ValueError):
            self.read()

    def test_rejects_unrelated_capture_and_stale_xctest(self):
        for change in (dict(destination="iOS"), dict(scheme="GooseUITests"), dict(exit_code=False),
                       dict(simulator_key="other"), dict(fixture_digest="other"), dict(bundle_digest="other"),
                       dict(started_ns=3 * 10**9), dict(completed_ns=1), dict(started_ns=True)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.read(**change)
        self.summary["skippedTests"] = 1
        with self.assertRaises(ValueError):
            self.read()
        self.assertFalse(self.used)

    def test_focused_record_must_match_method_and_requested_mode(self):
        for change in (dict(case="WorkloadTests/testCode", requested_scenario="code-diff"),
                       dict(case=self.case, requested_scenario="silent"),
                       dict(case=self.case), dict(requested_scenario="resume")):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.read(**change)
            self.assertFalse(self.used)
        self.read(case=self.case, requested_scenario="resume")

    def test_changed_copy_does_not_consume_callbacks(self):
        export = self.export

        def mutate(command, check, stdout):
            export(command, check, stdout)
            (Path(command[command.index("--path") + 1]) / "result").write_bytes(b"changed")

        self.export = mutate
        with self.assertRaisesRegex(ValueError, "bundle changed"):
            self.read()
        self.assertFalse(self.used)
