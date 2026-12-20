"""Bind one exported XCTest method result to its actual reset callbacks."""

import json
import runpy
import unittest
from pathlib import Path
from uuid import UUID, uuid4

ROOT = Path(__file__).resolve().parents[2]
measure = runpy.run_path(str(ROOT / "scripts/measure-ios.py"))


class SimulatorCase(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_bytes())
        self.ids = [str(uuid4()).upper(), str(uuid4()).upper()]
        self.row = dict(case="CoreMeasurements/testLaunchAndConnect", scenario="process-relaunch",
                        iteration=1, warmup=False, status="passed")
        self.attachments = []
        for index, invocation in enumerate(self.ids):
            request = dict(version=1, scenario="seeded", invocation=invocation)
            receipt = dict(request=request, workload=self.manifest["scenarios"]["seeded"])
            phase = "process-relaunch" if index else "first-install-warmup"
            times = dict(settings=2, connect=3, resume=1) if index else dict(settings=99)
            self.attachments.extend([
                (f"workload-seeded-{invocation}.json", json.dumps(receipt).encode()),
                (f"{invocation}-launch-{phase}-seconds.json", json.dumps(times).encode()),
            ])

    def read(self, used, **changes):
        return measure["simulator_case"](self.row | changes, self.attachments, self.ids,
                                         self.manifest, used)

    def test_only_the_retained_callback_supplies_values(self):
        used = set()
        row = self.read(used)
        self.assertEqual(row["invocation"], self.ids[-1])
        self.assertEqual(used, set(map(UUID, self.ids)))
        self.assertEqual(len(row["intervals"]), 3)
        self.assertEqual(sorted(item["value"] for item in row["intervals"]), [1, 2, 3])
        self.assertFalse(row["warmup"])

    def test_recovery_warmup_and_measurement_feed_case_validation(self):
        callbacks, rows = set(), []
        case = "WorkloadTests/testRecovery"
        for iteration, invocation in enumerate(self.ids):
            request = dict(version=1, scenario="recovery", invocation=invocation)
            receipt = dict(request=request, workload=self.manifest["scenarios"]["recovery"])
            pairs = [
                (f"workload-recovery-{invocation}.json", json.dumps(receipt).encode()),
                (f"{invocation}-recovery-resume-seconds.json", b'{"ready":2,"probe":1}'),
            ]
            row = dict(case=case, scenario="resume", iteration=iteration,
                       warmup=iteration == 0, status="passed")
            rows.append(measure["simulator_case"](row, pairs, invocation, self.manifest, callbacks))
        required = {(case, "resume"): {"recovery-resume.ready": "s", "recovery-resume.probe": "s"}}
        retained = set()
        measure["check_cases"](rows, [case], 1, retained, required)
        self.assertEqual(retained, set(map(UUID, self.ids)))
        self.assertEqual(retained, callbacks)

    def test_rejects_reuse_including_discarded_callbacks(self):
        for invocation in self.ids:
            used = {UUID(invocation)}
            with self.assertRaises(ValueError):
                self.read(used)
            self.assertEqual(used, {UUID(invocation)})

    def test_invalid_evidence_never_consumes_ids(self):
        for changes in (dict(status="skipped"), dict(intervals=[]), dict(invocation=self.ids[0]),
                        dict(scenario="first-install"), dict(iteration=0), dict(warmup=True)):
            used = set()
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                self.read(used, **changes)
            self.assertFalse(used)
