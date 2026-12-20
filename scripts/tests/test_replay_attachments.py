"""Synthetic XCTest attachments for replay and stream calibration."""

import json
import runpy
import unittest
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
measure = runpy.run_path(str(ROOT / "scripts/measure-ios.py"))


def encode(value):
    return json.dumps(value).encode()


class ReplayAttachments(unittest.TestCase):
    def setUp(self):
        self.manifest = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_bytes())
        self.invocation = str(uuid4()).upper()
        self.request = dict(invocation=self.invocation, scenario="seeded", version=1)
        self.workload = self.manifest["scenarios"]["seeded"]
        self.receipt = dict(request=self.request, workload=self.workload)
        self.load = {"question": 0.1, "completed-tool": 0.2, "answer": 0.3, "ready": 0}
        self.reopen = {"question": 0.1, "completed-tool": 0.1, "answer": 0.1, "ready": 1}
        self.records = [
            (f"workload-seeded-{self.invocation}.json", encode(self.receipt)),
            (f"{self.invocation}-server-load-seconds.json", encode(self.load)),
            (f"{self.invocation}-retained-reopen-seconds.json", encode(self.reopen)),
        ]

    def parse(self, records):
        return measure["parse_replay_attachments"](iter(records), self.invocation, self.manifest)

    def reject(self, index, data):
        records = self.records.copy()
        records[index] = records[index][0], data
        with self.assertRaises(ValueError):
            self.parse(records)

    def test_seconds_allow_ties_and_independent_readiness(self):
        self.assertEqual(self.parse(reversed(self.records)),
                         {"server-load": self.load, "retained-reopen": self.reopen})

    def test_load_delay_needs_a_matching_receipt_and_explicit_selection(self):
        parse = measure["parse_replay_attachments"]
        request = self.request | {"scenario": "load-delay"}
        workload = self.manifest["scenarios"]["load-delay"]
        delayed = [(f"workload-load-delay-{self.invocation}.json",
                    encode(dict(request=request, workload=workload))), *self.records[1:]]
        with self.assertRaises(ValueError):
            self.parse(delayed)
        self.assertEqual(parse(delayed, self.invocation, self.manifest, scenario="load-delay"),
                         self.parse(self.records))
        with self.assertRaises(ValueError):
            parse(self.records, self.invocation, self.manifest, scenario="load-delay")
        with self.assertRaises(ValueError):
            parse(delayed, self.invocation, self.manifest, scenario="answer-delay")
        self.manifest["scenarios"]["load-delay"]["load_delay_ms"] = 0
        delayed[0] = delayed[0][0], encode(dict(request=request, workload=workload))
        with self.assertRaises(ValueError):
            parse(delayed, self.invocation, self.manifest, scenario="load-delay")

    def test_stream_needs_answer_evidence_and_stop_recovery(self):
        parse = measure["parse_stream_attachments"]
        stream = {"local-echo": 0.2, "first-answer": 0.8, "completion": 1.7}
        stop = {"recovery": 0.3}
        records = [self.records[0], (f"{self.invocation}-stream-seconds.json", encode(stream)),
                   (f"{self.invocation}-stop-seconds.json", encode(stop))]
        self.assertEqual(parse(records, self.invocation, self.manifest),
                         {"stream": stream, "stop": stop})
        for invalid in (records[:-1], records + [records[1]], self.records):
            with self.assertRaises(ValueError):
                parse(invalid, self.invocation, self.manifest)
        for index, value in [(1, {"local-echo": 0.2, "completion": 0.4}),
                             (1, stream | {"first-answer": 0.1}),
                             (1, stream | {"completion": 0.4}),
                             (2, {"recovery": -1}), (2, {"recovery": True})]:
            with self.subTest(value=value), self.assertRaises(ValueError):
                changed = records.copy()
                changed[index] = changed[index][0], encode(value)
                parse(changed, self.invocation, self.manifest)
        request = self.request | {"scenario": "answer-delay"}
        workload = self.manifest["scenarios"]["answer-delay"]
        records[0] = (f"workload-answer-delay-{self.invocation}.json",
                      encode(dict(request=request, workload=workload)))
        with self.assertRaises(ValueError):
            parse(records, self.invocation, self.manifest)
        self.assertEqual(parse(records, self.invocation, self.manifest, scenario="answer-delay"),
                         {"stream": stream, "stop": stop})

    def test_requires_one_of_each_attachment_for_this_invocation(self):
        for index, (name, data) in enumerate(self.records):
            with self.assertRaises(ValueError):
                self.parse(self.records[:index] + self.records[index + 1:])
            with self.assertRaises(ValueError):
                self.parse(self.records + [(name, data)])
            with self.assertRaises(ValueError):
                self.parse(self.records + [(name.replace(self.invocation, str(uuid4())), data)])
        with self.assertRaises(ValueError):
            self.parse(self.records[:2] + [(self.records[2][0].replace("seconds", "ms"),
                                            self.records[2][1])])

    def test_requires_uuid_even_when_all_names_and_receipt_agree(self):
        old = self.invocation
        self.invocation = "bad-id"
        with self.assertRaises(ValueError):
            self.parse([(name.replace(old, "bad-id"), data.replace(old.encode(), b"bad-id"))
                        for name, data in self.records])

    def test_receipt_must_match_seeded_reset_and_manifest_exactly(self):
        for change in [dict(version=True), dict(version=2), dict(invocation=str(uuid4())),
                       dict(scenario="recovery"), dict(extra=1)]:
            self.reject(0, encode(dict(self.receipt, request=self.request | change)))
        for change in [dict(chunks=False), dict(items=3.0), dict(bytes=0),
                       dict(digest="f" * 64), dict(extra=1)]:
            self.reject(0, encode(dict(self.receipt, workload=self.workload | change)))
        self.reject(0, encode(dict(self.receipt, extra=1)))
        self.reject(0, encode(dict(request=self.request)))
        self.manifest["version"] = 2
        self.reject(0, encode(dict(self.receipt, request=dict(self.request, version=2))))

    def test_malformed_json_and_duplicate_keys_even_in_nested_objects(self):
        self.reject(0, self.records[0][1].replace(b'"items":', b'"items":3,"items":'))
        self.reject(1, b'{"ready":0,' + self.records[1][1][1:])
        for data in (b'[]', b'{', b'null', b'\xff', "{}", None):
            self.reject(2, data)

    def test_requires_all_and_only_ordered_replay_events(self):
        for event in self.load:
            partial = self.load.copy()
            del partial[event]
            self.reject(1, encode(partial))
        for change in [dict(extra=0), dict(question=0.21), dict(answer=0.19)]:
            self.reject(1, encode(self.load | change))

    def test_seconds_must_be_finite_nonnegative_numbers(self):
        for value in (None, True, "1", -0.01, float("nan"), float("inf"), 10**400):
            self.reject(2, encode(dict(self.reopen, ready=value)))
