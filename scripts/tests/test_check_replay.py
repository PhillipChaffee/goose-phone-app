"""Check replay timing evidence with synthetic XCTest and controller records."""

import json
import runpy
import tempfile
import unittest
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
from unittest.mock import Mock, patch
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
check = runpy.run_path(str(ROOT / "scripts/check-replay.py"))
FIXTURE = (ROOT / "tests/fixtures/performance/v1.json").read_bytes()


class ReplayEvidence(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.uid = str(uuid4()).upper()
        self.receipt = dict(version=1, ready=True, invocation=self.uid, scenario="load-delay",
                            **json.loads(FIXTURE)["scenarios"]["load-delay"])
        self.events = [dict(method="session/list", sessionId=None)]
        self.times = []
        for index, name in enumerate(("certificate", "target")):
            self.events.append(dict(method="session/load", sessionId=name))
            start = 1_000_000_000 * index
            self.times.append(dict(invocation=self.uid, sessionId=name, dispatch_ns=start,
                                   dispatch_complete_ns=start + 500_000,
                                   ack_send_start_ns=start + 504_827_000,
                                   ack_queued_ns=start + 508_000_000))
        self.activities = [dict(title=f"Replay {self.uid} count-to-tap seconds 0.021654")]
        self.capture = dict(case="CoreMeasurements/testReplayAndWarmOpen",
                            requested_scenario="load-delay", measurement=dict(
                                invocation=self.uid, scenario="load-delay", intervals=[
                                    dict(metric="retained-reopen.answer", unit="s", value=0.001),
                                    dict(metric="server-load.answer", unit="s", value=0.368298)]))

    def evaluate(self, allowance=20_000_000):
        (self.folder / "reset-2.json").write_text(json.dumps(self.receipt))
        for name, rows in (("requests", self.events), ("load", self.times)):
            (self.folder / f"{name}-2.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
        activities = dict(testRuns=[dict(activities=self.activities)])
        return check["replay_bound"](self.capture, FIXTURE, self.folder, activities, allowance)

    def test_delayed_answer_uses_target_dispatch_and_initial_open_only(self):
        result = self.evaluate()
        self.assertEqual(result["observation_ns"], 389_952_000)
        self.assertEqual(result["pre_send_ns"], 504_827_000)
        self.assertEqual(result["ordering"], "before-enqueue")

    def test_no_allowance_or_equality_does_not_establish_order(self):
        for value in (None, 114_875_000, 114_875_001):
            self.assertEqual(self.evaluate(value)["ordering"], "unresolved")
        self.assertEqual(self.evaluate(114_874_999)["ordering"], "before-enqueue")
        with self.assertRaises(ValueError):
            self.evaluate(-1)

    def test_ambiguous_or_unrelated_activity(self):
        title = self.activities[0]["title"]
        for names in ([], [title, title], [title.lower()], [title.replace("0.021654", "NaN")]):
            self.activities = [dict(title=x) for x in names]
            with self.assertRaises(ValueError):
                self.evaluate()

    def test_missing_or_invalid_pre_send_reading(self):
        target = self.times[1]
        for value in (None, True, 1.5, 900_000_000, 1_400_000_000, 1_510_000_000):
            target["ack_send_start_ns"] = value
            with self.assertRaises(ValueError):
                self.evaluate()
        del target["ack_send_start_ns"]
        with self.assertRaises(ValueError):
            self.evaluate()

    def test_mixed_attempts_do_not_supply_evidence(self):
        for record in (self.receipt, *self.times):
            record["invocation"] = str(uuid4())
            with self.assertRaises(ValueError):
                self.evaluate()
            record["invocation"] = self.uid
        (self.folder / "reset-3.json").write_text(json.dumps(self.receipt))
        with self.assertRaises(ValueError):
            self.evaluate()

    def test_two_distinct_successful_loads_in_request_order_and_no_prompt(self):
        original = self.events
        for events in (original[::-1], original[:2], original + original[2:],
                       original + [dict(method="session/prompt", sessionId="target")]):
            self.events = events
            with self.assertRaises(ValueError):
                self.evaluate()
        self.events = original
        self.times[1]["sessionId"] = self.events[2]["sessionId"] = "certificate"
        with self.assertRaises(ValueError):
            self.evaluate()

    def test_wrong_workload_and_warm_reopen_cannot_substitute(self):
        self.capture["requested_scenario"] = "seeded"
        with self.assertRaises(ValueError):
            self.evaluate()
        self.capture["requested_scenario"] = "load-delay"
        self.capture["measurement"]["intervals"].pop()
        with self.assertRaises(ValueError):
            self.evaluate()

    def test_cli_rechecks_original_capture_and_reads_nested_activity(self):
        self.evaluate()
        export = self.folder / "activities.json"
        export.write_text(json.dumps(dict(testRuns=[dict(activities=[
            dict(title="UI test", childActivities=self.activities)])])))
        argv = ["check-replay.py", "--out", str(self.folder), "--simulator", "synthetic",
                "--capture-digest", "b" * 64, "--activities", str(export),
                "--reset-dir", str(self.folder), "--uncertainty-ns", "20000000"]
        recheck = Mock(return_value=self.capture)
        with patch.dict(check["RUNNER"], recheck_capture=recheck), patch("sys.argv", argv):
            output = StringIO()
            with redirect_stdout(output):
                check["main"]()
            recheck.assert_called_once_with(self.folder, "synthetic", FIXTURE, "b" * 64)
            self.assertEqual(json.loads(output.getvalue())["ordering"], "before-enqueue")

    def test_missing_controller_file_and_duplicate_json_keys_are_rejected(self):
        self.evaluate()
        path = self.folder / "load-2.jsonl"
        data = path.read_text()
        path.unlink()
        for contents in (None, "", data.replace('{"invocation"', '{"invocation":"x","invocation"')):
            if contents is not None:
                path.write_text(contents)
            with self.assertRaises(ValueError):
                check["target_delay"](self.folder, self.receipt)

    def test_only_trial_13_can_use_a_single_pair_without_controller_receipts(self):
        self.evaluate()
        (self.folder / "reset-2.json").unlink()
        with self.assertRaises(ValueError):
            check["target_delay"](self.folder, self.receipt)
        trial = dict(source_sha=check["TRIAL_13"])
        self.assertEqual(check["target_delay"](self.folder, self.receipt, **trial), 504_827_000)
        with self.assertRaises(ValueError):
            check["target_delay"](self.folder, self.receipt | {"invocation": str(uuid4())}, **trial)
        (self.folder / "load-1.jsonl").touch()
        with self.assertRaises(ValueError):
            check["target_delay"](self.folder, self.receipt, **trial)
