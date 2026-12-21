"""Synthetic companion readings through the capture and retained-result gate."""

import runpy
import unittest
from pathlib import Path
from uuid import uuid4

measure = runpy.run_path(str(Path(__file__).resolve().parents[1] / "measure-ios.py"))
inventory = measure["FIXTURES"]["phone_observations"]()
STREAM = "CoreMeasurements/testStreamAndStop"
PICKER = "WorkloadTests/testAttachments"
RECOVERY = "WorkloadTests/testRecovery"


class PhoneObservations(unittest.TestCase):
    def check(self, case, modes, change=None, *, failed=None, units=None):
        required = {(case, mode): inventory[case][mode] for mode in modes}
        if units is not None:
            required[case, modes[0]] = units
        rows = []
        for iteration in (0, 1):
            for mode in modes:
                fields = required[case, mode]
                values = dict.fromkeys(fields, 1)
                if "duplicate-actions" in fields:
                    values["duplicate-actions"] = 0
                if "duration" in fields:
                    values["duration"] = 30 + iteration
                if change and (mode, iteration) == change[:2]:
                    self.assertTrue(change[2].keys() <= fields.keys())
                    values.update(change[2])
                rows.append(dict(case=case, scenario=mode, iteration=iteration, warmup=iteration == 0,
                                 invocation=str(uuid4()), status="passed", intervals=[
                                     dict(metric=k, unit=unit, value=values[k]) for k, unit in fields.items()
                                 ]))
        if failed:
            for row in rows:
                if row["scenario"] == failed:
                    row.update(status="timeout")
                    del row["intervals"]
        measure["check_cases"](rows[::-1], [case], 1, set(), required)

    def test_valid_zero_hitches_and_independent_draft_pause(self):
        self.check(STREAM, ["seeded"], ("seeded", 1, {
            "scroll.hitches": 0, "scroll.hitch-time": 0, "draft.longest-pause": 3,
        }))
        self.check(PICKER, ["image"], ("image", 1, {"app.peak": 20}))
        self.check(RECOVERY, list(inventory[RECOVERY]))

    def test_missing_window_does_not_silently_pass_or_mask_timeouts(self):
        with self.assertRaisesRegex(ValueError, "windows"):
            self.check(RECOVERY, ["stream-window"])
        with self.assertRaises(measure["FailedCases"]) as failure:
            self.check(RECOVERY, ["idle-window", "stream-window"], failed="idle-window")
        self.assertCountEqual([(r["iteration"], r["status"]) for r in failure.exception.rows],
                              [(0, "timeout"), (1, "timeout")])

    def test_recovery_duplicate_is_a_functional_failure(self):
        with self.assertRaises(measure["FailedCases"]) as failure:
            self.check(RECOVERY, ["close"], ("close", 1, {"duplicate-actions": 2}))
        row, = failure.exception.rows
        self.assertEqual((row["case"], row["scenario"], row["iteration"], row["status"]),
                         (RECOVERY, "close", 1, "failed"))

    def test_bad_unit_or_partial_process_inventory(self):
        fields = inventory[PICKER]["image"]
        for units in ({"app.peak": "bytes"}, fields | {"webcontent.before": "MB"}):
            with self.assertRaisesRegex(ValueError, "phone observation"):
                self.check(PICKER, ["image"], units=units)

    def test_invalid_passing_observations(self):
        for case, mode, change in (
            (STREAM, "seeded", {"scroll.duration": 0}),
            (STREAM, "seeded", {"scroll.hitches": 0}),
            (STREAM, "seeded", {"scroll.hitches": 1.5}),
            (STREAM, "seeded", {"scroll.hitch-time": 2}),
            (STREAM, "seeded", {"scroll.worst-stall": 2}),
            (PICKER, "image", {"app.before": 2}),
            (PICKER, "image", {"webcontent.settled": 2}),
            (PICKER, "image", {"app.peak": 1.5}),
            (RECOVERY, "idle-window", {"duration": 0}),
            (RECOVERY, "stream-window", {"duration": 34}),
            (RECOVERY, "silent", {"duplicate-actions": 1}),
            (RECOVERY, "close", {"reconnects": 0.5}),
        ):
            for iteration in (0, 1):
                with self.subTest(mode=mode, change=change, iteration=iteration):
                    with self.assertRaises(ValueError):
                        self.check(case, list(inventory[case]), (mode, iteration, change))
