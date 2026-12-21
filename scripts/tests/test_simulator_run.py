"""Exercise Simulator capture provenance without Xcode or an installed app."""

import hashlib
import json
import runpy
import signal
import subprocess
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import Mock, patch
from uuid import UUID, uuid4

ROOT = Path(__file__).resolve().parents[2]
runner = runpy.run_path(str(ROOT / "scripts/run-simulator-measurement.py"))
run = runner["run"]
CASE = "WorkloadTests/testCode"
REPLAY = "CoreMeasurements/testReplayAndWarmOpen"
REVISION = "a" * 40
APP_HASH = "b" * 64


class SimulatorRun(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.out = Path(temporary.name).resolve() / "capture"
        self.bundle = self.out / "result.xcresult"
        self.record = self.out / "run.json"
        self.udid = str(uuid4()).upper()
        self.exit_code = 0
        self.revision = Mock(return_value=None)
        self.app_hash = Mock(return_value=APP_HASH)
        self.built_hash = Mock(return_value=APP_HASH)
        self.xctest = Mock(side_effect=self.write_result)
        self.verdict = Mock(side_effect=lambda *_: dict(startTime=self.started_ns / 1e9,
                                                        finishTime=self.completed_ns / 1e9))
        self.invocation = str(uuid4()).upper()
        self.fixture = (ROOT / "tests/fixtures/performance/v1.json").read_bytes()
        request = dict(version=1, invocation=self.invocation, scenario="code-diff")
        workload = json.loads(self.fixture)["scenarios"]["code-diff"]
        self.reset_receipt = request | workload | {"ready": True}
        events = {"cold-content": 1, "cold-ready": 1, "cached": 1, "fresh": 3,
                  "ready": 3, "echo": 1, "first-answer": 2, "complete": 3, "diff": 1}
        self.exports = Mock(return_value=[
            (f"workload-code-diff-{self.invocation}.json", json.dumps(dict(request=request, workload=workload)).encode()),
            (f"{self.invocation}-code-seconds.json", json.dumps(events).encode()),
        ])
        mocks = patch.dict(run.__globals__, check_revision=self.revision,
                           read_verdict=self.verdict, export_pairs=self.exports,
                           installed_app_hash=self.built_hash,
                           simulator_app_hash=self.app_hash, run_xctest=self.xctest)
        mocks.start()
        self.addCleanup(mocks.stop)

    def write_result(self, root, udid, case, bundle):
        self.started_ns = time.time_ns()
        bundle.mkdir()
        (bundle / "Info.plist").write_bytes(b"synthetic result")
        self.completed_ns = time.time_ns()
        return self.exit_code

    def capture(self, case=CASE):
        return run(ROOT, REVISION, self.udid, case, self.out, ROOT / "original.app")

    def capture_with_resets(self, *responses):
        folder = self.out.parent / f"{self.out.name}-resets"
        folder.mkdir()

        def write_resets(*args):
            for index, response in enumerate(responses, 1):
                (folder / f"reset-{index}.json").write_text(response)
            return self.write_result(*args)

        self.xctest.side_effect = write_resets
        return run(ROOT, REVISION, self.udid, CASE, self.out, ROOT / "original.app",
                   reset_dir=folder)

    def test_stale_reset_directory_never_starts_xctest(self):
        folder = self.out.parent / "resets"
        folder.mkdir()
        (folder / "reset-1.json").write_text(json.dumps(self.reset_receipt))
        with self.assertRaises(ValueError):
            run(ROOT, REVISION, self.udid, CASE, self.out, ROOT / "original.app", reset_dir=folder)
        self.xctest.assert_not_called()

    def test_capture_retains_controller_reset_matching_xctest(self):
        self.assertEqual(self.capture_with_resets(json.dumps(self.reset_receipt)), 0)
        capture = json.loads((self.out / "capture.json").read_bytes())
        self.assertEqual(capture["reset_receipts"], [self.reset_receipt])
        self.assertIs(capture["reset_receipts"][0]["ready"], True)

    def test_recheck_rejects_explicit_null_controller_evidence(self):
        self.capture_with_resets(json.dumps(self.reset_receipt))
        path = self.out / "capture.json"
        capture = json.loads(path.read_bytes())
        path.write_text(json.dumps(capture | {"reset_receipts": None}))
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        with self.assertRaises(ValueError):
            runner["recheck_capture"](self.out, self.udid, self.fixture, digest)

    def test_read_resets_orders_numeric_attempts_across_failed_starts(self):
        self.out.mkdir()
        for attempt in (10, 2):
            (self.out / f"reset-{attempt}.json").write_text(json.dumps({"attempt": attempt}))
        self.assertEqual(runner["read_resets"](self.out), [{"attempt": 2}, {"attempt": 10}])

    def test_capture_rejects_invalid_or_unmatched_controller_resets(self):
        valid = json.dumps(self.reset_receipt)
        other = json.dumps(self.reset_receipt | {"invocation": str(uuid4()).upper()})
        cases = {
            "wrong-invocation": [other],
            "wrong-workload": [json.dumps(self.reset_receipt | {"files": 99})],
            "numeric-ready": [json.dumps(self.reset_receipt | {"ready": 1})],
            "duplicate-key": ['{"ready": false, ' + valid[1:]],
            "extra": [valid, other],
            "missing": [],
        }
        for name, responses in cases.items():
            with self.subTest(case=name):
                self.out = self.out.parent / name
                with self.assertRaises(ValueError):
                    self.capture_with_resets(*responses)
                self.assertFalse((self.out / "run.json").exists())

    def capture_video(self, case=REPLAY, scenario="seeded"):
        with patch.dict("os.environ", TEST_RUNNER_GOOSE_PERF_SCENARIO=scenario):
            return run(ROOT, REVISION, self.udid, case, self.out, ROOT / "original.app",
                       replay_video=True)

    @patch("subprocess.Popen")
    def test_replay_video_binds_finalized_footage_to_capture_and_run(self, popen):
        video = self.out / "replay.mp4"
        footage = b"synthetic replay footage"
        recorder = popen.return_value
        recorder.poll.return_value = None

        def finalize(*args, **kwargs):
            recorder.send_signal.assert_called_once_with(signal.SIGINT)
            self.xctest.assert_called_once_with(ROOT, self.udid, REPLAY, self.bundle)
            video.write_bytes(footage)
            return 0

        recorder.wait.side_effect = finalize
        with patch.dict(run.__globals__, extract_timings=Mock(return_value={"scenario": "seeded"})):
            self.assertEqual(self.capture_video(), 0)
            popen.assert_called_once()
            self.assertEqual(list(map(str, popen.call_args.args[0])), [
                "xcrun", "simctl", "io", self.udid, "recordVideo", "--codec=h264", str(video)])
            recorder.wait.assert_called_once()
            digest = hashlib.sha256(footage).hexdigest()
            self.assertEqual(json.loads(self.record.read_bytes())["replay_video_digest"], digest)
            checksum = hashlib.sha256((self.out / "capture.json").read_bytes()).hexdigest()
            rechecked = runner["recheck_capture"](self.out, self.udid, self.fixture, checksum)
            self.assertEqual(rechecked["replay_video_digest"], digest)
            video.write_bytes(b"replacement footage")
            with self.assertRaises(ValueError):
                runner["recheck_capture"](self.out, self.udid, self.fixture, checksum)
            self.xctest.assert_called_once()

    @patch("subprocess.Popen")
    def test_replay_video_rejects_other_methods_and_history_sizes(self, popen):
        for case, scenario in ((CASE, "seeded"), (REPLAY, "history-50")):
            with self.subTest(case=case, scenario=scenario), self.assertRaises(ValueError):
                self.capture_video(case, scenario)
            popen.assert_not_called()
            self.xctest.assert_not_called()

    @patch("subprocess.Popen")
    def test_load_delay_replay_rejects_recorder_that_exited_before_stop(self, popen):
        recorder = popen.return_value
        recorder.poll.return_value = 0
        recorder.wait.return_value = 0
        with self.assertRaises(ValueError):
            self.capture_video(scenario="load-delay")
        popen.assert_called_once()
        recorder.send_signal.assert_not_called()
        self.assertFalse(self.record.exists())

    @patch("subprocess.Popen")
    def test_recorder_exiting_during_xctest_invalidates_capture(self, popen):
        recorder = popen.return_value
        recorder.poll.side_effect = [None, 0]
        with self.assertRaisesRegex(ValueError, "exited early"):
            self.capture_video()
        self.xctest.assert_called_once()
        recorder.send_signal.assert_not_called()
        self.assertFalse(self.record.exists())

    @patch("subprocess.Popen")
    def test_recorder_timeout_reaps_child_without_repeating_xctest(self, popen):
        recorder = popen.return_value
        recorder.poll.return_value = None
        recorder.wait.side_effect = [subprocess.TimeoutExpired("simctl", 30), -9]
        with self.assertRaisesRegex(ValueError, "did not finalize"):
            self.capture_video(scenario="load-delay")
        recorder.kill.assert_called_once()
        self.assertEqual(recorder.wait.call_count, 2)
        self.xctest.assert_called_once()
        self.assertFalse(self.record.exists())

    @patch("subprocess.Popen")
    def test_empty_recording_cannot_confirm_success(self, popen):
        recorder = popen.return_value
        recorder.poll.return_value = None
        recorder.wait.return_value = 0

        def empty_recording(*args):
            (self.out / "replay.mp4").touch()
            return self.write_result(*args)

        self.xctest.side_effect = empty_recording
        with self.assertRaisesRegex(ValueError, "missing replay video"):
            self.capture_video()
        self.assertFalse(self.record.exists())

    def test_record_binds_one_case_to_the_installed_app_and_result(self):
        self.assertEqual(self.capture(), 0)
        self.xctest.assert_called_once_with(ROOT, self.udid, CASE, self.bundle)
        self.revision.assert_called_with(ROOT, REVISION)
        self.app_hash.assert_called_with(self.udid)
        raw = self.record.read_text()
        self.assertNotIn(self.udid.lower(), raw.lower())
        record = json.loads(raw)
        self.assertNotEqual(UUID(record["run"]), UUID(self.udid))
        self.assertEqual(record["scheme"], "GoosePerformance")
        self.assertEqual(record["destination"], "iOS Simulator")
        self.assertEqual(record["simulator_key"], hashlib.sha256(UUID(self.udid).bytes).hexdigest())
        self.assertEqual(record["case"], CASE)
        self.assertEqual(record["source_sha"], REVISION)
        self.assertEqual(record["app_hash"], APP_HASH)
        self.assertEqual(record["bundle_digest"], runner["bundle_hash"](self.bundle))
        self.assertEqual(record["exit_code"], 0)
        self.assertGreater(record["started_ns"], 0)
        self.assertLessEqual(record["started_ns"], self.started_ns)
        self.assertGreaterEqual(record["completed_ns"], self.completed_ns)

        self.assertEqual(record["fixture_digest"], hashlib.sha256(self.fixture).hexdigest())
        self.assertEqual(record["measurement"]["invocation"], self.invocation)
        self.assertEqual(record["measurement"]["scenario"], "code-diff")
        self.assertEqual(len(record["measurement"]["intervals"]), 9)

    def test_missing_intervals_in_passing_bundle_fail(self):
        self.exports.return_value.pop()
        with self.assertRaises(ValueError):
            self.capture()
        self.assertFalse(self.record.exists())

    def test_recheck_requires_integer_exit_code_and_start_time(self):
        self.capture()
        path = self.out / "capture.json"
        record = json.loads(path.read_bytes())
        for change in (dict(exit_code=False), dict(started_ns=True)):
            raw = json.dumps(record | change).encode()
            path.write_bytes(raw)
            with self.subTest(change=change), self.assertRaises(ValueError):
                runner["recheck_capture"](self.out, self.udid, self.fixture, hashlib.sha256(raw).hexdigest())

    def test_recheck_retained_capture_after_extraction_error(self):
        self.exports.side_effect = ValueError("private export path")
        with self.assertRaisesRegex(ValueError, "private export"):
            self.capture()
        self.assertFalse(self.record.exists())
        path = self.out / "capture.json"
        raw = path.read_bytes()
        self.assertNotIn(self.udid.encode(), raw)
        self.assertNotIn(b"private", raw)
        record = json.loads(raw)
        self.assertEqual(record["bundle_digest"], runner["bundle_hash"](self.bundle))
        self.assertIsNone(record["measurement"])
        self.assertEqual(record["exit_code"], 0)
        self.exports.side_effect = None

        def recheck(udid=self.udid, fixture=self.fixture):
            return runner["recheck_capture"](self.out, udid, fixture, hashlib.sha256(raw).hexdigest())

        self.assertEqual(recheck()["measurement"]["invocation"], self.invocation)
        self.assertEqual(path.read_bytes(), raw)
        self.assertFalse(self.record.exists())
        with self.assertRaises(ValueError):
            recheck(str(uuid4()))
        with self.assertRaises(ValueError):
            recheck(fixture=self.fixture + b" ")
        path.write_bytes(raw + b" ")
        with self.assertRaises(ValueError):
            recheck()
        path.write_bytes(raw)
        self.verdict.side_effect = None
        self.verdict.return_value = dict(startTime=1, finishTime=2)
        with self.assertRaisesRegex(ValueError, "outside"):
            recheck()
        self.verdict.reset_mock()
        (self.bundle / "Info.plist").write_bytes(b"changed")
        with self.assertRaises(ValueError):
            recheck()
        self.verdict.assert_not_called()
        self.xctest.assert_called_once()

    def test_xcode_can_index_a_verified_copy_without_changing_original(self):
        def index(bundle, case, udid):
            (bundle / "database.sqlite3").write_bytes(b"new Xcode index")
            return dict(startTime=self.started_ns / 1e9, finishTime=self.completed_ns / 1e9)

        self.verdict.side_effect = index
        self.assertEqual(self.capture(), 0)
        copy = self.verdict.call_args.args[0]
        self.assertNotEqual(copy, self.bundle)
        self.assertEqual(copy.suffix, ".xcresult")
        self.exports.assert_called_once_with(copy, CASE)
        self.assertFalse(copy.exists())
        self.assertFalse((self.bundle / "database.sqlite3").exists())
        self.assertEqual(json.loads(self.record.read_bytes())["bundle_digest"],
                         runner["bundle_hash"](self.bundle))
        checksum = hashlib.sha256((self.out / "capture.json").read_bytes()).hexdigest()
        runner["recheck_capture"](self.out, self.udid, self.fixture, checksum)
        self.assertFalse((self.bundle / "database.sqlite3").exists())
        self.xctest.assert_called_once()

    def test_existing_database_remains_part_of_verified_copy(self):
        def indexed(*args):
            self.write_result(*args)
            (self.bundle / "database.sqlite3").write_bytes(b"original")
            return 0

        def replace(bundle, case):
            (bundle / "database.sqlite3").write_bytes(b"replacement")
            return self.exports.return_value

        self.xctest.side_effect = indexed
        self.exports.side_effect = replace
        with self.assertRaises(ValueError):
            self.capture()
        self.assertEqual((self.bundle / "database.sqlite3").read_bytes(), b"original")
        self.assertFalse(self.record.exists())

    def test_index_appearing_in_source_during_export_invalidates_capture(self):
        def change(bundle, case):
            (self.bundle / "database.sqlite3").write_bytes(b"new index")
            return self.exports.return_value

        self.exports.side_effect = change
        with self.assertRaises(ValueError):
            self.capture()
        self.assertFalse(self.record.exists())

    def test_bundle_cannot_change_during_export(self):
        def change(bundle, case):
            (bundle / "Info.plist").write_bytes(b"changed")
            return self.exports.return_value
        self.exports.side_effect = change
        with self.assertRaises(ValueError):
            self.capture()

    def test_success_requires_the_requested_method_and_destination(self):
        self.verdict.side_effect = ValueError("unexpected test")
        with self.assertRaisesRegex(ValueError, "unexpected test"):
            self.capture()
        self.verdict.assert_called_once()
        copy, case, udid = self.verdict.call_args.args
        self.assertEqual((case, udid), (CASE, self.udid))
        self.assertNotEqual(copy, self.bundle)
        self.assertFalse(copy.exists())

    def test_stale_or_malformed_test_times_cannot_confirm_a_pass(self):
        self.verdict.side_effect = None
        for index, report in enumerate(({}, dict(startTime=1, finishTime=2),
                                        dict(startTime=2, finishTime=1),
                                        dict(startTime=True, finishTime=None))):
            self.out = self.out.parent / str(index)
            self.verdict.return_value = report
            with self.subTest(report=report), self.assertRaises(ValueError):
                self.capture()

    def test_result_must_remain_unchanged_during_verification(self):
        def change(bundle, case, udid):
            (bundle / "Info.plist").write_bytes(b"changed")
            return {}
        self.verdict.side_effect = change
        with self.assertRaises(ValueError):
            self.capture()

    def test_failed_xctest_preserves_result_and_exit_code(self):
        self.exit_code = 65
        self.assertEqual(self.capture(), 65)
        path = self.out / "capture.json"
        self.assertFalse(path.exists())
        raw = self.record.read_bytes()
        path.write_bytes(raw)
        with self.assertRaises(ValueError):
            runner["recheck_capture"](self.out, self.udid, self.fixture, hashlib.sha256(raw).hexdigest())
        self.verdict.assert_not_called()
        self.exports.assert_not_called()
        record = json.loads(self.record.read_text())
        self.assertEqual(record["exit_code"], 65)
        self.assertEqual(record["requested_scenario"], "code-diff")
        self.assertIsNone(record["measurement"])
        self.assertEqual(record["bundle_digest"], runner["bundle_hash"](self.bundle))

    def test_existing_output_is_never_reused(self):
        self.out.mkdir()
        self.record.write_text("previous capture")
        with self.assertRaises(ValueError):
            self.capture()
        self.xctest.assert_not_called()
        self.assertEqual(self.record.read_text(), "previous capture")

    def test_unknown_case_never_starts_xctest(self):
        with self.assertRaises(ValueError):
            self.capture("WorkloadTests/testUnknown")
        self.xctest.assert_not_called()

    def test_dirty_source_never_starts_xctest(self):
        self.revision.side_effect = ValueError("dirty checkout")
        with self.assertRaises(ValueError):
            self.capture()
        self.xctest.assert_not_called()

    def test_stale_install_never_starts_xctest(self):
        self.built_hash.return_value = "d" * 64
        with self.assertRaises(ValueError):
            self.capture()
        self.xctest.assert_not_called()

    def test_source_changed_during_xctest_invalidates_result(self):
        self.revision.side_effect = [None, ValueError("changed checkout")]
        with self.assertRaises(ValueError):
            self.capture()
        self.xctest.assert_called_once()
        self.assertFalse(self.record.exists())

    def test_changed_executable_invalidates_result(self):
        self.app_hash.side_effect = [APP_HASH, "c" * 64]
        with self.assertRaises(ValueError):
            self.capture()
        self.xctest.assert_called_once()
        self.assertFalse(self.record.exists())

    def test_missing_result_cannot_produce_a_record(self):
        self.xctest.side_effect = None
        self.xctest.return_value = 0
        with self.assertRaises(ValueError):
            self.capture()
        self.xctest.assert_called_once()
        self.assertFalse(self.record.exists())
