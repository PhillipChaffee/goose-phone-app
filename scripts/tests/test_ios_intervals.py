"""Map synthetic XCTest attachments to simulator interval rows."""

import json
import runpy
import unittest
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
measure = runpy.run_path(str(ROOT / "scripts/measure-ios.py"))
LAUNCH = "CoreMeasurements/testLaunchAndConnect"
STREAM = "CoreMeasurements/testStreamAndStop"
REPLAY = "CoreMeasurements/testReplayAndWarmOpen"
RECOVERY = "WorkloadTests/testRecovery"
PICKER = "WorkloadTests/testAttachments"
CODE = "WorkloadTests/testCode"


class SimulatorIntervals(unittest.TestCase):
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

    def parse(self, case, scenario, records, invocation=None):
        return measure["simulator_intervals"](
            case, scenario, reversed(records), invocation or self.invocation, self.manifest)

    def check_rows(self, rows, phases):
        self.assertIsInstance(rows, list)
        self.assertCountEqual(rows, [
            dict(metric=f"{phase}.{field}", unit="s", value=value)
            for phase, events in phases.items() for field, value in events.items()
        ])

    def test_manifest_covers_all_ordinary_simulator_modes(self):
        registry = self.manifest.get("simulator_intervals", {})
        self.assertEqual({case: set(modes) for case, modes in registry.items()}, {
            LAUNCH: {"first-install", "process-relaunch"}, REPLAY: {"seeded", "history-50", "history-200", "history-600"},
            STREAM: {"seeded", "even", "burst", "slow"}, RECOVERY: {"resume", "close", "silent"},
            PICKER: {"image", "tray"}, CODE: {"code-diff"},
        })
        units = [unit for modes in registry.values() for fields in modes.values()
                 for unit in fields.values()]
        self.assertEqual(units, ["s"] * 90)

    def test_phone_observations_are_separate_from_simulator_and_signed_results(self):
        phone = self.manifest.get("phone_observations", {})
        self.assertEqual(set(phone), {LAUNCH, STREAM, PICKER, RECOVERY})
        self.assertEqual(set(phone[LAUNCH]), {"first-install", "process-relaunch"})
        self.assertEqual(phone[STREAM]["seeded"], {
            "scroll.hitch-time": "s", "scroll.duration": "s", "scroll.hitches": "count",
            "scroll.worst-stall": "s", "draft.longest-pause": "s",
        })
        self.assertEqual(phone[PICKER]["image"], {
            "app.before": "bytes", "app.peak": "bytes", "app.settled": "bytes", "app.idle": "s",
            "webcontent.before": "bytes", "webcontent.peak": "bytes",
            "webcontent.settled": "bytes", "webcontent.idle": "s",
        })
        for mode in ("idle-window", "stream-window"):
            self.assertEqual(phone[RECOVERY][mode], {
                "duration": "s", "energy": "J", "wakeups": "count",
                "requests": "count", "reconnects": "count",
            })
        for case, modes in phone.items():
            for mode, fields in modes.items():
                simulator = self.manifest["simulator_intervals"][case].get(mode, {})
                self.assertTrue(fields.keys().isdisjoint(simulator))
        with self.assertRaisesRegex(ValueError, "metrics array"):
            measure["required_intervals"](self.manifest, self.manifest["simulator_intervals"])

    def test_reject_incomplete_or_mislabelled_phone_inventory(self):
        for case, mode, field, replacement in (
            (LAUNCH, "first-install", "os.launch", None),
            (STREAM, "seeded", "scroll.hitch-time", "ms"),
            (PICKER, "image", "app.settled", "MB"),
            (PICKER, "image", "webcontent.peak", None),
            (STREAM, "seeded", "scroll.duration", None),
            (RECOVERY, "idle-window", "energy", None),
            (RECOVERY, "stream-window", "wakeups", "s"),
            (RECOVERY, "silent", "duplicate-actions", None),
        ):
            with self.subTest(case=case, mode=mode, field=field):
                manifest = json.loads(json.dumps(self.manifest))
                fields = manifest["phone_observations"][case][mode]
                if replacement is None:
                    del fields[field]
                else:
                    fields[field] = replacement
                with self.assertRaises(ValueError):
                    measure["FIXTURES"]["validate"](manifest)

    def test_manifest_rejects_omitted_modes_and_wrong_units(self):
        registry = self.manifest["simulator_intervals"]
        for case, mode in ((PICKER, "tray"), (RECOVERY, "silent")):
            fields = registry[case].pop(mode)
            with self.subTest(mode=mode), self.assertRaises(ValueError):
                measure["FIXTURES"]["validate"](self.manifest)
            registry[case][mode] = fields
        registry[PICKER]["image"]["picker-image.cycle-8"] = "ms"
        with self.assertRaises(ValueError):
            measure["FIXTURES"]["validate"](self.manifest)

    def test_parser_drift_cannot_change_declared_intervals(self):
        from unittest.mock import patch
        parser = measure["_simulator_intervals"].__globals__
        metrics = self.manifest["simulator_intervals"][CODE]["code-diff"]
        complete = {name.removeprefix("code."): 1 for name in metrics}
        for fields in ({"diff": 1}, complete | {"unknown": 2}):
            with patch.dict(parser, parse_code_attachments=lambda *_: {"code": fields}):
                with self.assertRaises(ValueError):
                    self.parse(CODE, "code-diff", [])

    def test_launch_only_emits_retained_callback_and_requires_matching_type(self):
        warmup = str(uuid4()).upper()
        first = self.records({"launch-first-install-warmup": {"settings": 99}},
                             invocation=warmup)
        for scenario, other, prefix, ids in (
            ("first-install", "process-relaunch", [], [self.invocation]),
            ("process-relaunch", "first-install", first, [warmup, self.invocation]),
        ):
            phases = {f"launch-{scenario}": dict(settings=1, connect=2, resume=3)}
            records = prefix + self.records(phases)
            self.check_rows(self.parse(LAUNCH, scenario, records, ids), phases)
            with self.assertRaises(ValueError):
                self.parse(LAUNCH, other, records, ids)

    def test_stream_and_stop(self):
        phases = {"stream": {"local-echo": 0, "first-answer": 0.2, "completion": 3},
                  "stop": {"recovery": 0.5}}
        records = self.records(phases)
        self.check_rows(self.parse(STREAM, "seeded", records), phases)
        for case, scenario in ((REPLAY, "seeded"), ("unknown", "seeded"), (STREAM, "image")):
            with self.subTest(case=case, scenario=scenario), self.assertRaises(ValueError):
                self.parse(case, scenario, records)
        with self.assertRaises(ValueError):
            self.parse(STREAM, "seeded", records + [records[-1]])
        with self.assertRaises(ValueError):
            self.parse(STREAM, "answer-delay", self.records(phases, "answer-delay"))

    def test_replay_preserves_distinct_load_and_reopen_metrics(self):
        events = {"question": 1, "completed-tool": 2, "answer": 3, "ready": 4}
        phases = {"server-load": events, "retained-reopen": events | {"ready": 0.5}}
        self.check_rows(self.parse(REPLAY, "seeded", self.records(phases)), phases)
        with self.assertRaises(ValueError):
            self.parse(REPLAY, "load-delay", self.records(phases, "load-delay"))

    def test_numbered_history_requires_complete_ordered_replay_in_both_phases(self):
        events = {"question": 0.1, "completed-tool": 0.2, "answer": 2, "complete": 3, "ready": 1}
        for mode in ("history-50", "history-200", "history-600"):
            phases = {"server-load": events, "retained-reopen": events | {"complete": 2}}
            self.check_rows(self.parse(REPLAY, mode, self.records(phases, mode)), phases)
            for phase in phases:
                for invalid in (events | {"complete": 1}, events | {"answer": 0},
                                {k: v for k, v in events.items() if k != "complete"}):
                    with self.subTest(mode=mode, phase=phase), self.assertRaises(ValueError):
                        self.parse(REPLAY, mode, self.records(phases | {phase: invalid}, mode))
            with self.assertRaises(ValueError):
                self.parse(REPLAY, mode, self.records(phases))

    def test_completed_cadences_cannot_replace_stop_or_each_other(self):
        phases = {"stream": {"local-echo": 0.1, "first-answer": 0.3, "completion": 2}}
        for mode in ("even", "burst", "slow"):
            records = self.records(phases, mode)
            self.check_rows(self.parse(STREAM, mode, records), phases)
            with self.assertRaises(ValueError):
                self.parse(STREAM, "even" if mode != "even" else "burst", records)
            with self.assertRaises(ValueError):
                self.parse(STREAM, mode, self.records(phases | {"stop": {"recovery": 1}}, mode))
        with self.assertRaises(ValueError):
            self.parse(STREAM, "seeded", self.records(phases))

    def test_recovery_modes(self):
        for mode in ("close", "silent", "resume"):
            events = {"ready": 2, "probe": 0.3}
            if mode != "resume":
                events["first-retry"] = 1
            phases = {f"recovery-{mode}": events}
            records = self.records(phases, "recovery")
            self.check_rows(self.parse(RECOVERY, mode, records), phases)
            with self.assertRaises(ValueError):
                self.parse(RECOVERY, "silent" if mode == "close" else "close", records)

    def test_picker_modes(self):
        for mode, field, count in (("image", "cycle", 10), ("tray", "file", 6)):
            phase = f"picker-{mode}"
            phases = {phase: {f"{field}-{i}": i / 10 for i in range(1, count + 1)}}
            records = self.records(phases)
            metadata = self.manifest["attachments"][mode]
            records.append((f"{self.invocation}-{phase}-input.json", json.dumps(metadata).encode()))
            self.check_rows(self.parse(PICKER, mode, records), phases)
            with self.assertRaises(ValueError):
                self.parse(PICKER, "tray" if mode == "image" else "image", records)

    def test_code_requires_diff_scenario(self):
        phases = {"code": {"cold-content": 5, "cold-ready": 6, "cached": 1, "fresh": 2,
                           "ready": 3, "echo": 0.1, "first-answer": 0.2, "complete": 0.3,
                           "diff": 0}}
        records = self.records(phases, "code-diff")
        self.check_rows(self.parse(CODE, "code-diff", records), phases)
        with self.assertRaises(ValueError):
            self.parse(CODE, "seeded", records)
        self.manifest["scenarios"]["code-diff"]["digest"] = "0" * 64
        with self.assertRaises(ValueError):
            self.parse(CODE, "code-diff", self.records(phases, "code-diff"))


if __name__ == "__main__":
    unittest.main()
