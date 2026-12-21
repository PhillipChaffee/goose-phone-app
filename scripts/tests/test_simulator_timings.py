"""Recover callback identity from chronological XCTest attachment names."""

import json
import runpy
import unittest
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
measure = runpy.run_path(str(ROOT / "scripts/measure-ios.py"))
LAUNCH = "CoreMeasurements/testLaunchAndConnect"
REPLAY = "CoreMeasurements/testReplayAndWarmOpen"
STREAM = "CoreMeasurements/testStreamAndStop"


class SimulatorTimings(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_bytes())
        self.invocation = str(uuid4()).upper()

    def records(self, phases, workload="seeded", invocation=None):
        invocation = invocation or self.invocation
        request = dict(version=1, invocation=invocation, scenario=workload)
        receipt = dict(request=request, workload=self.manifest["scenarios"][workload])
        return [
            (f"workload-{workload}-{invocation}.json", json.dumps(receipt).encode()),
            *((f"{invocation}-{phase}-seconds.json", json.dumps(events).encode())
              for phase, events in phases.items()),
        ]

    def parse(self, case, records, scenario="seeded"):
        return measure["simulator_timings"](case, iter(records), self.manifest, scenario)

    def check_result(self, result, scenario, phases):
        self.assertEqual(result, dict(invocation=self.invocation, scenario=scenario, intervals=[
            dict(metric=f"{phase}.{field}", unit="s", value=value)
            for phase, events in phases.items() for field, value in sorted(events.items())
        ]))

    def test_controller_order_includes_discarded_launch_callbacks(self):
        ids = [str(uuid4()).upper(), str(uuid4()).upper(), self.invocation]
        records = []
        for phase, uid in zip(("first-install", "process-relaunch"), ids):
            records.extend(self.records({f"launch-{phase}-warmup": dict(settings=99)}, invocation=uid))
        retained = {"launch-process-relaunch": dict(settings=1, connect=2, resume=3)}
        records.extend(self.records(retained))
        resets = [dict(version=1, ready=True, scenario="seeded", invocation=uid,
                       **self.manifest["scenarios"]["seeded"]) for uid in ids]

        def parse(receipts):
            return measure["simulator_timings"](LAUNCH, records, self.manifest, "seeded",
                                               reset_receipts=receipts)

        self.check_result(parse(resets), "process-relaunch", retained)
        for bad in ([resets[1], resets[0], resets[2]], resets[1:],
                    [resets[0] | dict(items=0), *resets[1:]],
                    [resets[0] | dict(version=True), *resets[1:]]):
            with self.assertRaises(ValueError):
                parse(bad)

    def test_launch_uses_receipt_order_and_validates_warmups(self):
        events = dict(settings=1, connect=2, resume=3)
        first = {"launch-first-install": events}
        self.check_result(self.parse(LAUNCH, self.records(first)), "first-install", first)
        warmup = self.records({"launch-first-install-warmup": dict(settings=99)},
                              invocation=str(uuid4()))
        retained = {"launch-process-relaunch": events}
        records = self.records(retained)
        self.check_result(self.parse(LAUNCH, warmup + records), "process-relaunch", retained)
        for bad in (records, records + warmup, warmup[:1] + records, warmup * 2 + records):
            with self.assertRaises(ValueError):
                self.parse(LAUNCH, bad)
        with self.assertRaises(ValueError):
            self.parse(LAUNCH, warmup + records, "process-relaunch")

    def test_numbered_history_receipts_survive_callback_discovery(self):
        events = {"question": 1, "completed-tool": 2, "answer": 3, "complete": 4, "ready": 3}
        phases = {"server-load": events, "retained-reopen": events}
        for scenario in ("history-50", "history-200", "history-600"):
            with self.subTest(scenario=scenario):
                records = self.records(phases, scenario)
                self.check_result(self.parse(REPLAY, records, scenario), scenario, phases)
                with self.assertRaises(ValueError):
                    self.parse(REPLAY, records * 2, scenario)

    def test_calibration_controls_require_matching_method_and_receipt(self):
        events = {"question": 1, "completed-tool": 2, "answer": 3, "ready": 4}
        replay = {"server-load": events, "retained-reopen": events}
        stream = {"stream": {"local-echo": 0, "first-answer": 1, "completion": 2},
                  "stop": {"recovery": 3}}
        for case, control, phases in ((REPLAY, "load-delay", replay),
                                      (STREAM, "answer-delay", stream)):
            for scenario in ("seeded", control):
                records = self.records(phases, scenario)
                self.check_result(self.parse(case, records, scenario), scenario, phases)
            for bad in (records[1:], records * 2, self.records(phases),
                        records + self.records(phases, control, str(uuid4()))):
                with self.assertRaises(ValueError):
                    self.parse(case, bad, control)
            with self.assertRaises(ValueError):
                self.parse(STREAM if case == REPLAY else REPLAY, records, control)

    def test_modes_are_distinct_from_workload_names(self):
        recovery = {"recovery-resume": dict(ready=2, probe=1)}
        result = self.parse("WorkloadTests/testRecovery", self.records(recovery, "recovery"), "resume")
        self.check_result(result, "resume", recovery)
        picker = {"picker-tray": {f"file-{i}": i for i in range(1, 7)}}
        records = self.records(picker)
        inputs = json.dumps(self.manifest["attachments"]["tray"]).encode()
        records.append((f"{self.invocation}-picker-tray-input.json", inputs))
        self.check_result(self.parse("WorkloadTests/testAttachments", records, "tray"), "tray", picker)

    def test_code_diff_requires_exact_receipt_identity(self):
        phases = {"code": {"cold-content": 1, "cold-ready": 2, "cached": 1, "fresh": 2,
                           "ready": 3, "echo": 0, "first-answer": 1, "complete": 2, "diff": 3}}
        records = self.records(phases, "code-diff")
        case = "WorkloadTests/testCode"
        self.check_result(self.parse(case, records, "code-diff"), "code-diff", phases)
        name, data = records[0]
        for bad in [(name, data.replace(self.invocation.encode(), str(uuid4()).encode())),
                    (name + ".json", data), ("extra/" + name, data)]:
            with self.assertRaises(ValueError):
                self.parse(case, [bad, records[1]], "code-diff")


if __name__ == "__main__":
    unittest.main()
