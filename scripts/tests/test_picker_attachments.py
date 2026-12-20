"""Synthetic XCTest evidence for image cycles and the near-limit text tray."""

import json
import runpy
import unittest
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
measure = runpy.run_path(str(ROOT / "scripts/measure-ios.py"))


class PickerAttachments(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_bytes())
        self.invocation = str(uuid4()).upper()
        self.request = dict(invocation=self.invocation, scenario="seeded", version=1)
        self.events = {
            "image": {f"cycle-{i}": (10 - i) / 10 for i in range(1, 11)},
            "tray": {f"file-{i}": i for i in range(1, 7)},
        }

    def records(self, mode, events=None):
        receipt = dict(request=self.request, workload=self.manifest["scenarios"]["seeded"])
        prefix = f"{self.invocation}-picker-{mode}"
        metadata = self.manifest["attachments"][mode]
        return [
            (f"workload-seeded-{self.invocation}.json", json.dumps(receipt).encode()),
            (f"{prefix}-input.json", json.dumps(metadata, sort_keys=True).encode()),
            (f"{prefix}-seconds.json", json.dumps(
                self.events[mode] if events is None else events).encode()),
        ]

    def parse(self, records, mode):
        return measure["parse_picker_attachments"](
            iter(records), self.invocation, self.manifest, mode=mode)

    def test_independent_seconds_for_each_cycle_or_file(self):
        for mode, events in self.events.items():
            self.assertEqual(self.parse(reversed(self.records(mode)), mode),
                             {f"picker-{mode}": events})

    def test_requires_exactly_one_of_each_record_for_this_mode_and_invocation(self):
        records = self.records("image")
        for mode in ("tray", "unknown"):
            with self.assertRaises(ValueError):
                self.parse(records, mode)
        for index, (name, data) in enumerate(records):
            rest = records[:index] + records[index + 1:]
            stale = name.replace(self.invocation, str(uuid4()))
            for bad in (rest, records + [(name, data)], rest + [(stale, data)],
                        rest + [(name, data.decode())]):
                with self.subTest(name=name), self.assertRaises(ValueError):
                    self.parse(bad, "image")
        self.request["scenario"] = "recovery"
        with self.assertRaises(ValueError):
            self.parse(self.records("image"), "image")

    def test_requires_exact_finite_nonnegative_intervals(self):
        for mode, events in self.events.items():
            field = next(iter(events))
            partial = events.copy()
            del partial[field]
            for bad in (partial, events | {"extra": 0}, [],
                        *(events | {field: value} for value in
                          (True, -1, None, "1", float("nan"), float("inf")))):
                with self.subTest(mode=mode, bad=bad), self.assertRaises(ValueError):
                    self.parse(self.records(mode, bad), mode)

    def test_rejects_duplicate_keys_even_when_values_agree(self):
        records = self.records("tray")
        for index, key in ((1, b'"name": "tray-1.txt"'), (2, b'"file-1": 1')):
            name, data = records[index]
            duplicate = data.replace(key, key + b", " + key)
            with self.assertRaises(ValueError):
                self.parse(records[:index] + [(name, duplicate)] + records[index + 1:], "tray")

    def test_input_and_manifest_must_independently_match_generated_metadata(self):
        for mode in self.events:
            records = self.records(mode)
            metadata = self.manifest["attachments"][mode]
            item = metadata if mode == "image" else metadata["files"][0]
            for key, value in (("bytes", float(item["bytes"])), ("digest", "0" * 64),
                               ("name", "other.txt")):
                original = item[key]
                item[key] = value
                changed = self.records(mode)
                for evidence in (records, changed):
                    with self.subTest(mode=mode, key=key), self.assertRaises(ValueError):
                        self.parse(evidence, mode)
                item[key] = original
                with self.subTest(mode=mode, key=key), self.assertRaises(ValueError):
                    self.parse(changed, mode)
        self.manifest["attachments"]["tray"]["files"].reverse()
        with self.assertRaises(ValueError):
            self.parse(self.records("tray"), "tray")
