"""Synthetic evidence for one XCTest launch measurement."""

import json
import runpy
import unittest
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
measure = runpy.run_path(str(ROOT / "scripts/measure-ios.py"))


def encode(value):
    return json.dumps(value).encode()


class LaunchAttachments(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_bytes())
        self.ids = [str(uuid4()).upper() for _ in range(3)]
        self.retained = dict(settings=0.8, connect=0.2, resume=0)
        self.records = [
            *self.pair(self.ids[0], "first-install-warmup", dict(settings=2)),
            *self.pair(self.ids[1], "process-relaunch-warmup", dict(settings=1)),
            *self.pair(self.ids[2], "process-relaunch", self.retained),
        ]

    def pair(self, invocation, kind, seconds):
        request = dict(version=1, scenario="seeded", invocation=invocation)
        receipt = dict(request=request, workload=self.manifest["scenarios"]["seeded"])
        return [(f"workload-seeded-{invocation}.json", encode(receipt)),
                (f"{invocation}-launch-{kind}-seconds.json", encode(seconds))]

    def parse(self, records, ids):
        return measure["parse_launch_attachments"](iter(records), ids, self.manifest)

    def test_only_the_last_launch_contributes_seconds(self):
        first = self.pair(self.ids[0], "first-install", self.retained)
        self.assertEqual(self.parse(first, self.ids[:1]), {"launch-first-install": self.retained})
        for records, ids in [(self.records[:2] + self.records[4:], self.ids[::2]),
                             (self.records, tuple(self.ids))]:
            self.assertEqual(self.parse(reversed(records), ids),
                             {"launch-process-relaunch": self.retained})

    def test_requires_distinct_ordered_callback_uuids(self):
        for ids in ([], None, set(self.ids), self.ids[::-1], self.ids[1:], self.ids[:2]):
            with self.subTest(ids=ids), self.assertRaises(ValueError):
                self.parse(self.records, ids)
        for invocation in ("invalid", self.ids[0], self.ids[0].lower()):
            records = self.records[:2] + self.pair(invocation, "process-relaunch", self.retained)
            with self.assertRaises(ValueError):
                self.parse(records, [self.ids[0], invocation])

    def test_requires_exactly_one_receipt_and_timing_per_callback(self):
        for index, record in enumerate(self.records):
            with self.assertRaises(ValueError):
                self.parse(self.records[:index] + self.records[index + 1:], self.ids)
            with self.assertRaises(ValueError):
                self.parse(self.records + [record], self.ids)
        with self.assertRaises(ValueError):
            self.parse(self.records + [("unexpected.json", b"{}")], self.ids)

    def test_launch_kind_and_warmup_must_match_position(self):
        for index, old, new in [(1, "first-install", "process-relaunch"),
                                (3, "-warmup", ""), (5, "relaunch", "relaunch-warmup")]:
            records = self.records.copy()
            name, data = records[index]
            records[index] = name.replace(old, new), data
            with self.assertRaises(ValueError):
                self.parse(records, self.ids)

    def reject(self, index, data):
        records = self.records.copy()
        records[index] = records[index][0], data
        with self.assertRaises(ValueError):
            self.parse(records, self.ids)

    def test_every_receipt_matches_the_seeded_reset(self):
        for index in (0, 2, 4):
            self.reject(index, self.records[index - 2][1])
            receipt = json.loads(self.records[index][1])
            for change in [dict(request=dict(receipt["request"], version=True)),
                           dict(request=dict(receipt["request"], scenario="recovery")),
                           dict(workload=dict(receipt["workload"], digest="f" * 64)),
                           dict(extra=1)]:
                self.reject(index, encode(receipt | change))

    def test_requires_exact_fields_and_finite_nonnegative_seconds(self):
        self.reject(1, encode(self.retained))
        for index in (1, 3, 5):
            self.reject(index, b'{"settings":1,"settings":2}')
            self.reject(index, "{}")
            seconds = json.loads(self.records[index][1])
            self.reject(index, encode(dict(seconds, extra=0)))
            for field in seconds:
                partial = seconds.copy()
                del partial[field]
                self.reject(index, encode(partial))
                for value in (True, None, "1", -1, float("nan"), float("inf"), 10**400):
                    self.reject(index, encode(partial | {field: value}))
