"""Source checks for the XCTest picker interval. Native coverage lives in testAttachments."""

import unittest
from pathlib import Path


class PickerDriver(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = Path(__file__).resolve().parents[2] / "tests/ios/Driver/Phone.swift"
        method = source.read_text().split("func measurePickerReturn(", 1)[1]
        cls.selection, cls.interval = method.split("let start = clock.systemUptime", 1)

    def test_cell_and_matching_child_labels_count_as_one_file(self):
        self.assertIn("let matches = app.cells.matching(", self.selection)
        self.assertIn("guard matches.count == 1", self.selection)
        self.assertIn("reachable(matches.element)", self.selection)
        self.assertIn("matches.element.tap()", self.selection)

    def test_open_can_outlive_cancel_before_first_return_query(self):
        self.assertIn('let open = app.buttons["Open"]', self.selection)
        self.assertIn("while cancel.exists || open.exists {", self.selection)
        self.assertIn("open.tap()", self.selection)
        self.assertTrue(self.interval.lstrip().startswith("let onFirstQuery = target.exists"))
