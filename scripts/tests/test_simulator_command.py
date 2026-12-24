import json
import os
import re
import runpy
import subprocess
import unittest
from pathlib import Path
from unittest.mock import Mock, patch
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]


class SimulatorCommand(unittest.TestCase):
    def setUp(self):
        self.script = runpy.run_path(str(ROOT / "scripts/run-simulator-measurement.py"))

    def test_case_list_tracks_the_performance_scheme_methods(self):
        cases = {
            f"{source.stem}/{method}"
            for source in (ROOT / "tests/ios/Performance").glob("*.swift")
            for method in re.findall(r"func (test\w+)\(\)", source.read_text())
        }
        self.assertEqual(len(cases), 6)
        self.assertCountEqual(self.script["CASES"], cases)

    def test_only_the_requested_simulator_method_runs(self):
        udid = str(uuid4()).upper()
        case = "WorkloadTests/testRecovery"
        bundle = Path("/tmp/test output/result.xcresult")
        with patch.object(subprocess, "run") as launch:
            launch.return_value.returncode = 65
            self.assertEqual(self.script["run_xctest"](ROOT, udid, case, bundle), 65)
        launch.assert_called_once()
        command, = launch.call_args.args
        self.assertEqual(command[:2], ["xcodebuild", "test"])
        self.assertEqual(launch.call_args.kwargs["cwd"], ROOT)
        self.assertEqual(command[command.index("-destination") + 1], f"platform=iOS Simulator,id={udid}")
        self.assertEqual(command[command.index("-scheme") + 1], "GoosePerformance")
        self.assertEqual(command[command.index("-parallel-testing-enabled") + 1], "NO")
        self.assertEqual(command[command.index("-resultBundlePath") + 1], str(bundle))
        self.assertEqual([arg for arg in command if arg.startswith("-only-testing")],
                         [f"-only-testing:GooseUITests/{case}"])

    def test_verdict_reads_both_views_of_the_same_bundle(self):
        bundle = Path("/tmp/output with spaces/result.xcresult")
        udid = str(uuid4()).upper()
        case = "WorkloadTests/testCode"
        read = self.script["read_verdict"]
        with patch.dict(read.__globals__) as scope, patch.object(subprocess, "check_output") as get:
            verify = scope["check_verdict"] = Mock()
            get.side_effect = [b'{"result":"Passed"}', b'{"testNodes":[]}']
            read(bundle, case, udid)
            verify.assert_called_once_with({"result": "Passed"}, {"testNodes": []}, case, udid)
            self.assertEqual([call.args[0] for call in get.call_args_list], [
                ["xcrun", "xcresulttool", "get", "test-results", view, "--path", str(bundle)]
                for view in ("summary", "tests")
            ])
            get.side_effect = [b'{"result":"Failed","result":"Passed"}', b'{}']
            with self.assertRaises(ValueError):
                read(bundle, case, udid)

    def test_one_export_for_all_methods_and_cleanup_after_failure(self):
        bundle = Path("/tmp/two methods.xcresult")
        cases = ["WorkloadTests/testCode", "WorkloadTests/testRecovery"]
        export = self.script["MEASURE"]["export_attachment_groups"]
        folders = []

        def extract(command, check, stdout=None):
            self.assertEqual(stdout, subprocess.DEVNULL)
            self.assertTrue(check)
            self.assertEqual(command[:-1], ["xcrun", "xcresulttool", "export", "attachments",
                                            "--path", str(bundle), "--output-path"])
            folder = Path(command[-1])
            folders.append(folder)
            folder.mkdir()
            groups = []
            for index, case in enumerate(cases):
                name = f"{index}.json"
                (folder / name).write_bytes(case.encode())
                groups.append(dict(testIdentifier=f"{case}()", attachments=[
                    dict(exportedFileName=name, suggestedHumanReadableName="timing.json")
                ]))
            (folder / "manifest.json").write_text(json.dumps(groups))

        with patch.object(subprocess, "run", side_effect=extract) as command:
            self.assertEqual(export(bundle, cases), {
                case: [("timing.json", case.encode())] for case in cases
            })
            command.assert_called_once()
            with self.assertRaises(ValueError):
                export(bundle, cases[:1])
        self.assertEqual(len(folders), 2)
        self.assertFalse(any(folder.exists() for folder in folders))

    def test_export_reads_a_fresh_directory_and_removes_it_afterwards(self):
        bundle = Path("/tmp/output with spaces/result.xcresult")
        case = "WorkloadTests/testCode"
        export = self.script["export_pairs"]
        def extract(command, check, stdout=None):
            self.assertEqual(stdout, subprocess.DEVNULL)
            self.assertTrue(check)
            self.assertEqual(command[:-1], ["xcrun", "xcresulttool", "export", "attachments",
                                            "--path", str(bundle), "--output-path"])
            Path(command[-1]).mkdir()
        scope = self.script["MEASURE"]["export_attachment_groups"].__globals__
        with patch.object(subprocess, "run", side_effect=extract), patch.dict(scope):
            reader = scope["exported_attachment_groups"] = Mock(return_value={case: [("a.json", b"{}")]})
            self.assertEqual(export(bundle, case), reader.return_value[case])
        folder, methods = reader.call_args.args
        self.assertEqual(methods, [case])
        self.assertFalse(folder.exists())

    def test_modes_follow_the_requested_method(self):
        scenario = self.script["requested_scenario"]
        with patch.dict(os.environ, {}, clear=True):
            self.assertEqual(scenario("WorkloadTests/testAttachments"), "image")
            self.assertEqual(scenario("WorkloadTests/testRecovery"), "close")
            self.assertEqual(scenario("CoreMeasurements/testStreamAndStop"), "seeded")
            os.environ.update(TEST_RUNNER_GOOSE_PERF_SCENARIO="answer-delay",
                              TEST_RUNNER_GOOSE_PERF_RECOVERY="silent", TEST_RUNNER_GOOSE_PERF_PICKER="tray")
            self.assertEqual(scenario("WorkloadTests/testAttachments"), "tray")
            self.assertEqual(scenario("WorkloadTests/testRecovery"), "silent")
            self.assertEqual(scenario("CoreMeasurements/testStreamAndStop"), "answer-delay")
            self.assertEqual(scenario("CoreMeasurements/testLaunchAndConnect"), "seeded")
            self.assertEqual(scenario("WorkloadTests/testCode"), "code-diff")

    def test_large_workloads_are_scoped_to_the_requested_method(self):
        scenario = self.script["requested_scenario"]
        replay = "CoreMeasurements/testReplayAndWarmOpen"
        stream = "CoreMeasurements/testStreamAndStop"
        for case, other, modes in ((replay, stream, ("history-50", "history-200", "history-600")),
                                   (stream, replay, ("even", "burst", "slow"))):
            for mode in modes:
                with patch.dict(os.environ, TEST_RUNNER_GOOSE_PERF_SCENARIO=mode):
                    self.assertEqual(scenario(case), mode)
                    with self.assertRaises(ValueError):
                        scenario(other)

    def test_unrecognized_modes_cannot_enter_run_metadata(self):
        with patch.dict(os.environ, TEST_RUNNER_GOOSE_PERF_RECOVERY="unknown"):
            with self.assertRaises(ValueError):
                self.script["requested_scenario"]("WorkloadTests/testRecovery")
