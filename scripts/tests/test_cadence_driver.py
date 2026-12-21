"""Exercise the completed-stream marker patterns independently of XCTest."""

import re
import unittest
from pathlib import Path

CORE = (Path(__file__).resolve().parents[2] / "tests/ios/Performance/CoreMeasurements.swift").read_text()


class CadenceDriver(unittest.TestCase):
    def test_completed_streams_keep_all_forty_numbered_chunks(self):
        for name, template in (("lineMarker", "Line {}"),
                               ("slowMarker", "chunk {} of a very long streaming answer…")):
            source, = re.findall(rf'let {name} = #"(.*?)"#', CORE)
            pattern = re.compile(source)
            chunks = [template.format(i) for i in range(1, 41)]
            for labels in (" ".join(chunks), "\n".join(chunks)):
                self.assertEqual(pattern.findall(labels), chunks)
            for replacement in ("", chunks[9], chunks[0] + " " + chunks[0], template.format(101)):
                self.assertNotEqual(pattern.findall(" ".join([replacement] + chunks[1:])), chunks)

    def test_completed_cadences_leave_the_seeded_stop_journey_intact(self):
        self.assertIn('let cadences = ["even", "burst", "slow"]', CORE)
        self.assertIn("if cadences.contains(scenario)", CORE)
        self.assertIn("markers == expected", CORE)
        self.assertIn('observed["first-answer"]', CORE)
        self.assertIn("phone.measureStopRecovery()", CORE)
        self.assertIn("try await checkStreamCounts(invocation, prompts: 2)", CORE)

    def test_offscreen_completion_cannot_supply_a_passing_sample(self):
        phone = (Path(__file__).resolve().parents[2] / "tests/ios/Driver/Phone.swift").read_text()
        measured = CORE.split("private func measureCompletedStream", 1)[1].split("#endif", 1)[0]
        self.assertEqual(measured.count("phone.checkCompletedStream("), 2)
        before, after = measured.split("XCTAssertEqual(phone.transcriptCount(prompt), 1)")
        self.assertLess(before.index('observed["completion"] = elapsed'), before.index("phone.checkCompletedStream("))
        self.assertLess(after.index("phone.checkCompletedStream("), after.index("try attachSeconds"))
        guard = phone.split("func checkCompletedStream(", 1)[1].split("private func ", 1)[0]
        self.assertIn("settledTranscript(", guard)
        self.assertIn("frame.maxY", guard)
        self.assertIn("viewport.maxY", guard)
        self.assertIn("jump.exists && jump.isHittable", guard)
        self.assertNotIn(".tap()", guard)
        self.assertIn("hasSuffix(ending)", phone)
