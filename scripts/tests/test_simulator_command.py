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
