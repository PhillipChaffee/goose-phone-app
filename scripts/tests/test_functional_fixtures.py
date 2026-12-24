import importlib.util
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("fixtures", ROOT / "scripts/performance-fixtures.py")
fixtures = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(fixtures)


class FunctionalFixtureTests(unittest.TestCase):
    def test_each_installed_case_uses_only_its_required_mocks(self):
        expected = {
            "GooseTests/testConnectSendReplayAndSwipe": {"goose": {}},
            "MobileTests/testKeyboardAndFollow": {"goose": {}, "code": {}},
            "MobileTests/testDrawerAndRefresh": {"goose": {"MOCK_FAIL_SESSION_REFRESH_ONCE": "1"}},
            "MobileTests/testPickerCancellation": {"goose": {}},
            "MobileTests/testResumeDuringApproval": {"goose": {"MOCK_DIE_ON_CLOSE": "abort"}},
            "IndependentBackendTests/testCodeWithoutGoose": {"code": {}},
            "IndependentBackendTests/testCodeWithFileWithoutGoose": {"code": {}},
            "IndependentBackendTests/testCodeWithUnreachableGoose": {"code": {}},
            "IndependentBackendTests/testGooseWithUnreachableCode": {"goose": {}},
        }
        cases = set()
        for source in (ROOT / "tests/ios/Cases").glob("*.swift"):
            for suite, method in re.findall(
                r"^\s*(?:final class (\w+): XCTestCase|func (test\w+)\()", source.read_text(), re.M
            ):
                if suite:
                    current = suite
                else:
                    cases.add(f"{current}/{method}")
        self.assertEqual(cases, set(expected))
        self.assertEqual(fixtures.functional_cases(), expected)
        for case, mocks in expected.items():
            with self.subTest(case=case):
                self.assertEqual(fixtures.functional_mocks(case), mocks)

    def test_unknown_case_cannot_start_default_mocks(self):
        for case in ("MobileTests/testUnknown", "GooseTests/testKeyboardAndFollow", ""):
            with self.subTest(case=case), self.assertRaises(ValueError):
                fixtures.functional_mocks(case)
