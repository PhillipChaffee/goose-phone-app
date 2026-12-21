"""Exercise the Swift replay marker pattern and its snapshot checks without XCTest."""

import re
import unittest
from pathlib import Path

IOS = Path(__file__).resolve().parents[2] / "tests/ios"
CORE = (IOS / "Performance/CoreMeasurements.swift").read_text()
REPLAY = CORE.split("func testReplayAndWarmOpen()", 1)[1].split("\n}", 1)[0]


class HistoryDriver(unittest.TestCase):
    def test_numbered_markers_keep_order_boundaries_and_tool_status(self):
        source, = re.findall(r'let historyMarker = #"(.*?)"#', CORE)
        pattern = re.compile(source)

        def markers(text):
            return ["".join(m.split()) for m in pattern.findall(text)]

        for count in (50, 200, 600):
            rows = [("text\nAnswer %d", "**Question %d**", "Tool %d\nDone")[i % 3] % i
                    for i in range(1, count + 1)]
            expected = [("Answer%d", "Question%d", "Tool%dDone")[i % 3] % i
                        for i in range(1, count + 1)]
            self.assertEqual(markers("\n".join(rows)), expected)
            reordered = rows.copy()
            reordered[3], reordered[6] = reordered[6], reordered[3]
            self.assertNotEqual(markers("\n".join(reordered)), expected)
            for replacement in ("", "Tool 20 Done", "Tool 2 Queued", "Tool 2",
                                "Tool 2 Done Tool 2", "Answer 2", "Tool 2 Done Done"):
                self.assertNotEqual(markers("\n".join(rows[:1] + [replacement] + rows[2:])),
                                    expected)
        self.assertEqual(markers("Question 10 Tool 200Done Answer 600\n"),
                         ["Question10", "Tool200Done", "Answer600"])

    def test_replay_anchor_brackets_counts_without_moving_the_tap_timer(self):
        steps = [
            "let countStart = ProcessInfo.processInfo.systemUptime",
            "let priorLoads = try await replayLoads(invocation)",
            "let start = ProcessInfo.processInfo.systemUptime\n            row.tap()",
            "let elapsed = ProcessInfo.processInfo.systemUptime - start",
            "let loads = try await replayLoads(invocation)",
            'XCTAssertEqual(priorLoads, phase == "server-load" ? 1 : 2, phase)',
            'if phase == "server-load"',
            r'Replay \(invocation.uuidString) count-to-tap seconds \(start - countStart)',
        ]
        position = 0
        for step in steps:
            position = REPLAY.index(step, position) + len(step)

    def test_completion_requires_the_entire_sequence_in_one_snapshot(self):
        for count in (50, 200, 600):
            self.assertIn(f'"history-{count}"', REPLAY)
        self.assertIn('allowing: "load-delay"', REPLAY)
        self.assertIn('for phase in ["server-load", "retained-reopen"]', REPLAY)
        self.assertIn('loads - priorLoads, phase == "server-load" ? 1 : 0', REPLAY)
        self.assertIn('if sample.ready && observed["ready"] == nil', REPLAY)
        self.assertIn("if sample.ready && sample.events == expected", REPLAY)
        self.assertIn('XCTAssertEqual(last.events, expected, phase)', REPLAY)
        self.assertIn('if markers == expected { events.append("complete") }', CORE)
        self.assertIn(r'lastAnswer = "Answer\(items - items % 3)"', CORE)
