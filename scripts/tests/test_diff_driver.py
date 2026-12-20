"""Exercise the driver's anchored accessibility patterns without XCTest."""

import re
import unittest
from pathlib import Path

PHONE = (Path(__file__).resolve().parents[2] / "tests/ios/Driver/Phone.swift").read_text()


def pattern(name):
    source, = re.findall(rf'let {name} = #"(.*?)"#', PHONE)
    return re.compile(source)


class DiffDriver(unittest.TestCase):
    def test_summary_keeps_the_exact_filename_with_separate_or_grouped_stats(self):
        summary = pattern("diffSummary")
        for suffix in ("", " added +20 −0 Viewed", "added+20−0", ", added, +20, −0",
                       " +20 −0", "\nadded\n+20\n−0\nViewed"):
            with self.subTest(suffix=suffix):
                match = summary.search("fixture-100.txt" + suffix)
                self.assertEqual(match.group(1), "fixture-100.txt")
        self.assertEqual(summary.search("fixture-101.txt added +20 −0").group(1), "fixture-101.txt")
        for label in ("fixture-100.txt.bak", "fixture-100.txt extra", "fixture-100Xtxt",
                      "fixture-100.txt fixture-101.txt", "Index: fixture-100.txt"):
            self.assertIsNone(summary.search(label), label)

    def test_boundaries_allow_a_grouped_sign_but_never_prefixes(self):
        boundary = pattern("diffBoundary")
        for number in (1, 20):
            line = f"File 100 line {number}"
            for prefix in ("", "+", "+ "):
                self.assertEqual(boundary.search(prefix + line).group(1), line)
        for label in ("File 100 line 10", "+File 100 line 200", "-File 100 line 1",
                      "File 99 line 1", "File 100 line 20 extra"):
            self.assertIsNone(boundary.search(label), label)

    def test_one_snapshot_must_establish_all_review_observations_after_the_tap(self):
        method = PHONE.split("func measureCodeDiff()", 1)[1].split("func checkCodeKeyboard", 1)[0]
        interval = method.split("let start = clock.systemUptime", 1)[1]
        self.assertTrue(interval.lstrip().startswith("diff.tap()"))
        self.assertEqual(interval.count(".tap()"), 1)
        snapshot = interval.split("if let snapshot = try? web.snapshot() {", 1)[1]
        self.assertIn('let expected = (1...100).map { String(format: "fixture-%03d.txt", $0) }', method)
        for check in ('totals == ["100 files · +2000 −0"]', 'progress == ["0 of 100 files reviewed"]',
                      'names == expected', 'names.last == "fixture-100.txt"',
                      'lines == ["File 100 line 1", "File 100 line 20"]'):
            self.assertIn(check, snapshot.split("return clock.systemUptime - start", 1)[0])
