"""Check synthetic xcresulttool summary and tests reports without Xcode."""

import runpy
import unittest
from pathlib import Path
from unittest.mock import patch
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
runner = runpy.run_path(str(ROOT / "scripts/run-simulator-measurement.py"))
check_verdict = runner["check_verdict"]
CASE = "WorkloadTests/testCode"


class SimulatorVerdict(unittest.TestCase):
    def setUp(self):
        self.udid = str(uuid4()).upper()
        self.device = {"device": {"deviceId": self.udid}}
        self.summary = dict(result="Passed", totalTestCount=1, passedTests=1,
                            failedTests=0, skippedTests=0, expectedFailures=0,
                            devicesAndConfigurations=[self.device])
        self.method = dict(nodeType="Test Case", name="testCode()",
                           nodeIdentifier="WorkloadTests/testCode()", result="Passed")
        self.suite = dict(nodeType="Test Suite", name="WorkloadTests", children=[self.method])
        self.bundle = dict(nodeType="Unit test bundle", name="GooseUITests", children=[self.suite])
        self.plan = dict(nodeType="Test Plan", name="GoosePerformance", children=[self.bundle])
        self.tests = {"testNodes": [self.plan]}

    def check(self):
        return check_verdict(self.summary, self.tests, CASE, self.udid)

    def test_one_pass_for_requested_method_and_simulator(self):
        self.assertIsNone(self.check())

    def test_full_method_inventory_is_order_independent_and_exact(self):
        recovery = dict(self.method, nodeIdentifier="WorkloadTests/testRecovery()")
        self.suite["children"].insert(0, recovery)
        self.summary.update(totalTestCount=2, passedTests=2)
        expected = [CASE, "WorkloadTests/testRecovery"]

        def verify():
            runner["MEASURE"]["check_xctest_verdict"](self.summary, self.tests, expected, self.udid)

        verify()
        with self.assertRaises(ValueError):
            self.check()  # The focused wrapper must still reject extra methods.
        for wrong in (self.method["nodeIdentifier"], "MobileTests/testKeyboardAndFollow()", None, []):
            with self.subTest(identifier=wrong), patch.dict(recovery, nodeIdentifier=wrong):
                with self.assertRaises(ValueError):
                    verify()
        for children in ([self.method], [self.method, recovery, recovery]):
            with patch.dict(self.suite, children=children), self.assertRaises(ValueError):
                verify()
        with patch.dict(self.suite, children=[dict(recovery, children=[self.method])]):
            with self.assertRaises(ValueError):
                verify()
        with patch.dict(self.device, passedTests=1), self.assertRaises(ValueError):
            verify()
        with patch.dict(recovery, result="Skipped"), self.assertRaises(ValueError):
            verify()
        with patch.dict(recovery, children=[dict(nodeType="Retry", result="Passed")]):
            with self.assertRaises(ValueError):
                verify()

    def test_empty_or_duplicate_expectations_cannot_authorize_a_run(self):
        self.summary.update(totalTestCount=0, passedTests=0)
        self.suite["children"] = []
        for cases in ([], [CASE, CASE]):
            self.summary.update(totalTestCount=len(cases), passedTests=len(cases))
            self.suite["children"] = [self.method] * len(cases)
            with self.subTest(cases=cases), self.assertRaises(ValueError):
                runner["MEASURE"]["check_xctest_verdict"](self.summary, self.tests, cases, self.udid)

    def test_summary_requires_exact_integer_counts(self):
        for field in ("totalTestCount", "passedTests", "failedTests", "skippedTests",
                      "expectedFailures"):
            count = self.summary[field]
            for value in (1 - count, 2, bool(count), float(count), str(count), None):
                with self.subTest(field=field, value=value), patch.dict(self.summary):
                    self.summary[field] = value
                    with self.assertRaises(ValueError):
                        self.check()
            with self.subTest(missing=field), patch.dict(self.summary):
                del self.summary[field]
                with self.assertRaises(ValueError):
                    self.check()

    def test_reported_configuration_counts_must_agree_with_summary(self):
        for field in ("totalTestCount", "passedTests", "failedTests", "skippedTests",
                      "expectedFailures"):
            count = self.summary[field]
            with patch.dict(self.device, {field: count}):
                self.assertIsNone(self.check())
            for value in (1 - count, bool(count), float(count), None):
                with self.subTest(field=field, value=value), patch.dict(self.device, {field: value}):
                    with self.assertRaises(ValueError):
                        self.check()

    def test_summary_and_method_must_both_pass(self):
        for source, report in (("summary", self.summary), ("method", self.method)):
            for status in ("Failed", "Skipped", "Expected Failure", "Unknown", True, None):
                with self.subTest(source=source, status=status), patch.dict(report):
                    report["result"] = status
                    with self.assertRaises(ValueError):
                        self.check()
            with self.subTest(missing=source), patch.dict(report):
                del report["result"]
                with self.assertRaises(ValueError):
                    self.check()

    def test_summary_requires_only_the_requested_simulator(self):
        other = {"device": {"deviceId": str(uuid4())}}
        for devices in ([], [other], [self.device, other], [{"device": {}}], None):
            with self.subTest(devices=devices):
                self.summary["devicesAndConfigurations"] = devices
                with self.assertRaises(ValueError):
                    self.check()

    def test_display_name_cannot_substitute_for_method_identifier(self):
        for identifier in ("WorkloadTests/testCodeExtra()", "OtherTests/testCode()", None):
            with self.subTest(identifier=identifier):
                self.method["nodeIdentifier"] = identifier
                with self.assertRaises(ValueError):
                    self.check()

    def test_method_requires_goose_ui_test_bundle(self):
        self.bundle["name"] = "OtherGooseUITests"
        with self.assertRaises(ValueError):
            self.check()

    def test_summary_cannot_hide_missing_or_extra_methods(self):
        other = dict(self.method, name="testRecovery()", nodeIdentifier="WorkloadTests/testRecovery()")
        for methods in ([], [self.method, other], [self.method, self.method.copy()]):
            with self.subTest(methods=methods):
                self.suite["children"] = methods
                with self.assertRaises(ValueError):
                    self.check()

    def test_retry_is_not_a_single_pass(self):
        self.method["children"] = [
            dict(nodeType="Repetition", name="Run 1", result="Failed"),
            dict(nodeType="Repetition", name="Run 2", result="Passed"),
        ]
        with self.assertRaises(ValueError):
            self.check()

    def test_contradictory_tree_evidence_is_rejected(self):
        for node, changes in (
            (self.bundle, dict(result="Failed")),
            (self.method, dict(children=[dict(nodeType="Failure Message", result="Failed")])),
            (self.tests, dict(devices=[dict(deviceId=str(uuid4()))])),
        ):
            with self.subTest(changes=changes), patch.dict(node, changes), self.assertRaises(ValueError):
                self.check()

    def test_malformed_tree_cannot_confirm_a_pass(self):
        for nodes in (None, [], [None], [{"children": "invalid"}]):
            with self.subTest(nodes=nodes):
                self.tests["testNodes"] = nodes
                with self.assertRaises(ValueError):
                    self.check()


if __name__ == "__main__":
    unittest.main()
