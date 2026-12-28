"""Advisory replay reports use synthetic client samples on one machine."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts/compare-performance.py"


def bundle(revision):
    data = (ROOT / "tests/fixtures/performance/v1.json").read_bytes()
    scenarios = json.loads(data)["scenarios"]
    base = dict(
        profile="client-replay", case="client-replay", scheme="client-replay",
        metric="load_to_decoded_history", method="public-acp-session-load-v1", unit="ms",
        route="loopback", cache="fresh-reset", cadence="fixture", build_mode="release",
        source_sha=revision * 40, app_hash=revision * 64, mock_revision="c" * 40,
        fixture_digest=hashlib.sha256(data).hexdigest(), fixture_bytes=len(data),
        device_key="d" * 64, machine_key="d" * 64, runner_image="e" * 64,
        device_model="test CPU", cpu="test CPU", os="Linux", power="performance",
        rust="test toolchain", xcode="not-applicable", symbols="not-applicable",
        thermal="not-applicable", trace="none", failure=None,
    )
    rows = []
    for number in (1, 2):
        run = str(uuid4())
        for count in (50, 200, 600):
            name = f"history-{count}"
            fixture = scenarios[name]
            for iteration in range(11):
                rows.append(base | dict(
                    run=run, set=number, invocation=str(uuid4()), scenario=name,
                    iteration=iteration, warmup=iteration == 0, item_count=count,
                    decoded_items=count, decoded_bytes=fixture["bytes"],
                    decoded_digest=fixture["digest"], value=100 if iteration else 500,
                ) | {"pass": True})
    return rows


class ReplayReportTests(unittest.TestCase):
    def compare(self, reference, candidate):
        with tempfile.TemporaryDirectory() as directory:
            paths = [Path(directory) / name for name in ("before.jsonl", "after.jsonl")]
            for path, rows in zip(paths, (reference, candidate)):
                path.write_text("".join(json.dumps(row) + "\n" for row in rows))
            result = subprocess.run(
                [sys.executable, "-B", SCRIPT, "--profile", "client-replay", *paths],
                capture_output=True, text=True, check=False,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            return json.loads(result.stdout)

    def test_replay_report_rejects_wrong_hardware(self):
        before, after = bundle("a"), bundle("b")
        # A fast failed attempt must stay visible without improving the timing.
        after[1].update({"pass": False, "failure": "incomplete-replay", "value": 0.01,
                         "decoded_items": None, "decoded_bytes": None, "decoded_digest": None})
        report = self.compare(before, after)
        self.assertEqual(report["status"], "comparable")
        self.assertEqual(report["item_counts"], [50, 200, 600])
        self.assertEqual(report["failures"], 1)
        groups = report["groups"]
        self.assertEqual([g["candidate_count"] for g in groups], [19, 20, 20])
        self.assertEqual(groups[0]["candidate_range"], [100, 100])
        self.assertEqual(groups[0]["candidate_failures"], 1)

        changed = [row | {"runner_image": "f" * 64} for row in after]
        self.assertEqual(self.compare(before, changed)["status"], "incomparable")
        ios = dict(after[2], scheme="GoosePerformance", method="XCTest",
                   case="CoreMeasurements/testReplayAndWarmOpen", scenario="history-50",
                   metric="server-load.ready", unit="s", device_model="iPhone16,1", os="18.4",
                   xcode="16.3", symbols="app.dSYM", trace="result.xcresult")
        for key in ("profile", "runner_image", "machine_key", "cpu", "item_count",
                    "decoded_items", "decoded_bytes", "decoded_digest"):
            del ios[key]
        self.assertEqual(self.compare(before, [ios])["status"], "incomparable")

        after[2]["decoded_items"] -= 1
        self.assertEqual(self.compare(before, after)["status"], "incomparable")
