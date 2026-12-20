"""Synthetic Code measurements and workload receipts from XCTest."""

import json
import runpy
import unittest
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
measure = runpy.run_path(str(ROOT / "scripts/measure-ios.py"))


class CodeAttachments(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_bytes())
        self.invocation = str(uuid4()).upper()
        self.request = dict(invocation=self.invocation, scenario="code-diff", version=1)
        self.workload = self.manifest["scenarios"]["code-diff"]
        self.events = {"cold-content": 5, "cold-ready": 6, "cached": 1, "fresh": 2,
                       "ready": 3, "echo": 0.1, "first-answer": 0.2, "complete": 0.3, "diff": 0}

    def records(self, events):
        receipt = dict(request=self.request, workload=self.workload)
        return [
            (f"workload-code-diff-{self.invocation}.json", json.dumps(receipt).encode()),
            (f"{self.invocation}-code-seconds.json", json.dumps(events).encode()),
        ]

    def parse(self, records):
        return measure["parse_code_attachments"](iter(records), self.invocation, self.manifest)

    def test_cold_open_reopen_send_and_diff_have_independent_starts(self):
        tied = self.events | {"cold-ready": 5, "ready": 2, "echo": 0.2, "complete": 0.2}
        for events in (self.events, tied):
            self.assertEqual(self.parse(reversed(self.records(events))), {"code": events})

    def test_requires_order_within_each_interval_and_distinct_cached_content(self):
        for change in ({"cold-ready": 4}, {"cached": 2}, {"cached": 3}, {"ready": 1},
                       {"echo": 0.3}, {"complete": 0.1}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.parse(self.records(self.events | change))

    def test_requires_v1_diff_size_even_when_receipt_agrees(self):
        for field, value in (("files", 99), ("changed_lines", 2001)):
            original = self.workload[field]
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.workload[field] = value
                self.parse(self.records(self.events))
            self.workload[field] = original

    def test_rejects_receipt_with_different_diff_digest(self):
        self.workload = self.workload | {"digest": "0" * 64}
        with self.assertRaises(ValueError):
            self.parse(self.records(self.events))

    def test_requires_one_matching_receipt_and_timing(self):
        receipt, timing = self.records(self.events)
        stale = timing[0].replace(self.invocation, str(uuid4())), timing[1]
        for records in ([receipt], [timing], [receipt, receipt, timing],
                        [receipt, timing, timing], [receipt, stale]):
            with self.assertRaises(ValueError):
                self.parse(records)
        current = self.request
        for change in (dict(invocation=str(uuid4())), dict(scenario="seeded")):
            with self.assertRaises(ValueError):
                self.request = current | change
                self.parse(self.records(self.events))

    def test_requires_exact_finite_nonnegative_timings(self):
        with self.assertRaises(ValueError):
            self.parse(self.records(self.events | {"other": 1}))
        for field in self.events:
            partial = self.events.copy()
            del partial[field]
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.parse(self.records(partial))
            for value in (True, -1, float("inf"), float("nan"), None, "1"):
                with self.subTest(field=field, value=value), self.assertRaises(ValueError):
                    self.parse(self.records(self.events | {field: value}))
