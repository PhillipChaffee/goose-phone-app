"""Synthetic recovery timings and workload receipts from XCTest."""

import json
import runpy
import unittest
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
measure = runpy.run_path(str(ROOT / "scripts/measure-ios.py"))


class RecoveryAttachments(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_bytes())
        self.invocation = str(uuid4()).upper()
        self.request = dict(invocation=self.invocation, scenario="recovery", version=1)
        self.resume = {"ready": 2, "probe": 0.1}
        self.loss = self.resume | {"first-retry": 0}

    def records(self, mode, events):
        receipt = dict(request=self.request, workload=self.manifest["scenarios"]["recovery"])
        return [
            (f"workload-recovery-{self.invocation}.json", json.dumps(receipt).encode()),
            (f"{self.invocation}-recovery-{mode}-seconds.json", json.dumps(events).encode()),
        ]

    def parse(self, records, mode):
        return measure["parse_recovery_attachments"](
            iter(records), self.invocation, self.manifest, mode=mode)

    def test_intervals_have_independent_start_times(self):
        for mode, events in (("resume", self.resume), ("close", self.loss),
                             ("silent", self.loss | {"first-retry": 95})):
            with self.subTest(mode=mode):
                self.assertEqual(self.parse(reversed(self.records(mode, events)), mode),
                                 {f"recovery-{mode}": events})

    def test_retry_required_only_for_loss(self):
        for mode, events in (("resume", self.loss), ("close", self.resume), ("silent", self.resume)):
            with self.subTest(mode=mode), self.assertRaises(ValueError):
                self.parse(self.records(mode, events), mode)

    def test_mode_must_be_known_and_match_timing(self):
        with self.assertRaises(ValueError):
            self.parse(self.records("close", self.loss), "silent")
        with self.assertRaises(ValueError):
            self.parse(self.records("offline", self.loss), "offline")

    def test_requires_one_receipt_and_one_timing_for_current_invocation(self):
        receipt, timing = self.records("close", self.loss)
        stale = timing[0].replace(self.invocation, str(uuid4())), timing[1]
        for records in ([receipt], [timing], [receipt, timing, timing], [receipt, stale]):
            with self.assertRaises(ValueError):
                self.parse(records, "close")
        current = self.request
        for change in (dict(invocation=str(uuid4())), dict(scenario="seeded")):
            self.request = current | change
            with self.assertRaises(ValueError):
                self.parse(self.records("close", self.loss), "close")

    def test_requires_complete_finite_nonnegative_intervals(self):
        for field in self.loss:
            partial = self.loss.copy()
            del partial[field]
            with self.assertRaises(ValueError):
                self.parse(self.records("silent", partial), "silent")
            for value in (True, -1, float("inf"), float("nan"), None, "1"):
                with self.subTest(field=field, value=value), self.assertRaises(ValueError):
                    self.parse(self.records("silent", self.loss | {field: value}), "silent")
