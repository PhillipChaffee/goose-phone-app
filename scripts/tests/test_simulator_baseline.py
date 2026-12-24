"""Check the complete Simulator milestone without launching Xcode."""

import hashlib
import json
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import Mock, patch
from uuid import UUID, uuid4

ROOT = Path(__file__).resolve().parents[2]
baseline = runpy.run_path(str(ROOT / "scripts/simulator-baseline.py"))
REVISION = "c" * 40
APP = "a" * 64
FIXTURE = (ROOT / "tests/fixtures/performance/v1.json").read_bytes()


class SimulatorBaseline(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.devices = {model: str(uuid4()) for model in ("se", "17")}
        self.make_records(REVISION)

    def make_records(self, revision):
        self.records = []
        self.slots = baseline["slots"](revision)
        pilot = "GooseTests/testConnectSendReplayAndSwipe"
        ordered = sorted(self.slots, key=lambda slot: (slot[0] != pilot, slot))
        for index, (case, cell) in enumerate(ordered):
            functional = cell.startswith(("17-", "se-"))
            model = cell.split("-")[0] if functional else "17"
            device = self.devices[model]
            record = dict(
                source_sha=revision, scheme="GooseUITests" if functional else "GoosePerformance",
                app_hash=APP, case=case, run=str(uuid4()), started_ns=2*index+1, completed_ns=2*index+2,
                exit_code=0, bundle_id="com.goosemobile.app", destination="iOS Simulator",
                simulator_key=hashlib.sha256(UUID(device).bytes).hexdigest(),
                fixture_digest=hashlib.sha256(FIXTURE).hexdigest(),
                bundle_digest=hashlib.sha256(str(index).encode()).hexdigest(),
            )
            if functional:
                record["configuration"] = cell
            else:
                invocation = str(uuid4())
                mode = "process-relaunch" if case.endswith("testLaunchAndConnect") else cell
                ordinary = "seeded" if mode in ("answer-delay", "load-delay") else mode
                fields = json.loads(FIXTURE)["simulator_intervals"][case][ordinary]
                record.update(requested_scenario=cell, reset_receipts=[dict(invocation=invocation)],
                              measurement=dict(scenario=mode, invocation=invocation, intervals=[
                                  dict(metric=name, unit=unit, value=0.1) for name, unit in fields.items()
                              ]))
                if case.endswith("testReplayAndWarmOpen") and cell in ("seeded", "load-delay"):
                    record["replay_video_digest"] = "a" * 64
            self.records.append(record)

    def verify(self, revision=REVISION):
        def extract(folder, record, device, fixture):
            self.assertIn(device, self.devices.values())
            self.assertEqual(fixture, FIXTURE)
            return record.get("measurement")

        return baseline["review"](self.records, revision, APP, self.devices, FIXTURE, extract)

    def test_full_reference_includes_only_ordinary_intervals(self):
        result = self.verify()
        self.assertEqual(len(result["functional"]), 19)
        all_cells = {f"{model}-{size}-{theme}" for model in ("17", "se")
                     for size in ("large", "axxxl") for theme in ("light", "dark")}
        for case in baseline["FIXTURES"]["functional_cases"]():
            actual = {row["configuration"] for row in result["functional"] if row["case"] == case}
            if case == "MobileTests/testKeyboardAndFollow":
                self.assertEqual(actual, all_cells)
            elif case.startswith("IndependentBackendTests/testCode"):
                self.assertEqual(actual, {"17-large-light", "se-axxxl-dark"})
            else:
                self.assertEqual(actual, {"17-large-light"})
        self.assertEqual(sum(len(row["intervals"]) for row in result["controls"]), 12)
        self.assertEqual(len(result["performance"]), 15)
        self.assertEqual(len(result["controls"]), 2)
        self.assertEqual(sum(len(row["intervals"]) for row in result["performance"]), 78)
        for uid in self.devices.values():
            self.assertNotIn(uid, json.dumps(result))
        self.assertEqual(self.verify(), result)
        self.records.reverse()
        self.assertEqual(self.verify(), result)

    def test_frozen_revision_requires_all_37_original_functional_records(self):
        revision = json.loads((ROOT / "docs/refactor/protected.json").read_text())["base"]
        self.make_records(revision)
        self.assertEqual(len(self.verify(revision)["functional"]), 37)
        self.records.pop(next(i for i, record in enumerate(self.records)
                              if record["case"].startswith("IndependentBackendTests/testCode")
                              and record["configuration"] == "17-large-dark"))
        with self.assertRaisesRegex(ValueError, "missing milestone results"):
            self.verify(revision)

    def test_missing_duplicate_extra_or_replaced_slots_fail(self):
        for index in (0, -1):
            with self.subTest(index=index):
                original = self.records.pop(index)
                with self.assertRaises(ValueError):
                    self.verify()
                self.records.append(self.records[2])
                with self.assertRaises(ValueError):
                    self.verify()
                self.records.pop()
                self.records.insert(index, original)
        self.records.append(self.records[0])
        with self.assertRaises(ValueError):
            self.verify()

    def test_changed_identity_or_reused_evidence_fails(self):
        first, other = self.records[1:3]
        for field, value in dict(source_sha="b"*40, scheme="GooseUITests", destination="iOS",
                                 simulator_key="d"*64, app_hash="b"*64, bundle_id="com.other",
                                 started_ns=0, completed_ns=False, exit_code=False,
                                 fixture_digest="d"*64, run=other["run"],
                                 bundle_digest=other["bundle_digest"], reset_receipts=[]).items():
            with self.subTest(field=field), patch.dict(first, {field: value}), self.assertRaises(ValueError):
                self.verify()
        with patch.dict(self.devices, {"se": self.devices["17"]}), self.assertRaises(ValueError):
            self.verify()

    def test_reused_warmup_or_wrong_retained_callback_fails(self):
        first, other = self.records[1:3]
        original = first["reset_receipts"]
        for receipts in (other["reset_receipts"] + original, other["reset_receipts"]):
            with patch.dict(first, reset_receipts=receipts), self.assertRaises(ValueError):
                self.verify()

    def test_requires_replay_video_and_correct_configuration(self):
        record = next(r for r in self.records if "replay_video_digest" in r)
        with patch.dict(record, replay_video_digest=None), self.assertRaises(ValueError):
            self.verify()
        record = next(r for r in self.records if r.get("configuration") == "se-large-dark")
        with patch.dict(record, configuration="17-large-dark"), self.assertRaises(ValueError):
            self.verify()

    def test_functional_wrapper_refuses_changed_install_and_checks_both_views(self):
        verify = Mock()
        run = baseline["functional"]
        case = "GooseTests/testConnectSendReplayAndSwipe"
        app = self.root / "Goose.app"
        with patch.dict(run.__globals__, check_revision=Mock(), installed_app_hash=Mock(return_value=APP),
                        simulator_app_hash=Mock(side_effect=[APP, "b"*64, APP, APP]),
                        bundle_hash=Mock(return_value="d"*64), check_functional=verify), \
                patch("subprocess.run", return_value=Mock(returncode=0)) as command:
            args = ROOT, REVISION, app, self.devices["17"], case, "17-large-light"
            with self.assertRaises(ValueError):
                run(*args, self.root / "replaced")
            verify.assert_not_called()
            out = self.root / "pilot"
            run(*args, out)
            record = json.loads((out / "run.json").read_bytes())
            self.assertEqual(record["configuration"], "17-large-light")
            self.assertEqual(record["app_hash"], APP)
            self.assertIn("-only-testing:GooseUITests/" + case, command.call_args.args[0])
            verify.assert_called_once()
            with self.assertRaises(ValueError):
                run(*args, out)

    def test_pilot_must_precede_the_matrix(self):
        with patch.dict(self.records[0], started_ns=5, completed_ns=6), self.assertRaises(ValueError):
            self.verify()

    def test_reopen_original_bundles_and_detect_post_capture_changes(self):
        measure = baseline["MEASURE"]
        runner = baseline["RUNNER"]
        views = {}
        for index, record in enumerate(self.records):
            folder = self.root / str(index)
            bundle = folder / "result.xcresult"
            bundle.mkdir(parents=True)
            (bundle / "results").write_text(str(index))
            record["bundle_digest"] = measure["bundle_hash"](bundle)
            views[index] = record
            if "replay_video_digest" in record:
                (folder / "replay.mp4").write_bytes(b"synthetic movie")
                record["replay_video_digest"] = measure["replay_video_hash"](bundle)
            if "measurement" in record:
                (folder / "capture.json").write_text(json.dumps(record | {"measurement": None}))
            (folder / "run.json").write_text(json.dumps(record))

        def xcode(bundle):
            record = views[int((bundle / "results").read_text())]
            device = self.devices[record["configuration"].split("-")[0]]
            summary = dict(totalTestCount=1, passedTests=1, skippedTests=0, failedTests=0,
                           expectedFailures=0, result="Passed", startTime=record["started_ns"]/1e9,
                           finishTime=record["completed_ns"]/1e9,
                           devicesAndConfigurations=[dict(device=dict(deviceId=device))])
            case = dict(nodeType="Test Case", result="Passed", nodeIdentifier=record["case"]+"()")
            tree = dict(nodeType="UI test bundle", name="GooseUITests", children=[case])
            return summary, dict(testNodes=[tree])

        def timings(bundle, record, udid, fixture):
            return views[int((bundle / "results").read_text())]["measurement"]

        with patch.dict(measure, read_xctest_views=xcode), \
                patch.dict(runner["extract_capture"].__globals__, extract_timings=timings):
            args = self.root, REVISION, APP, self.devices, FIXTURE
            self.assertEqual(baseline["verify"](*args), self.verify())
            for path in (self.root/"0/result.xcresult/results", self.root/"1/result.xcresult/results",
                         self.root/"1/capture.json", next(self.root.glob("*/replay.mp4"))):
                original = path.read_bytes()
                path.write_bytes(original + b"x")
                with self.subTest(path=path), self.assertRaises(ValueError):
                    baseline["verify"](*args)
                path.write_bytes(original)
