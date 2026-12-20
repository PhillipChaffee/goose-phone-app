"""Static checks for the shared Xcode schemes before Simulator discovery."""

import plistlib
import re
import unittest
from pathlib import Path
from xml.etree import ElementTree


IOS = Path(__file__).resolve().parents[2] / "tests/ios"
PROJECT = IOS / "GooseUITests.xcodeproj"


class SharedSchemes(unittest.TestCase):
    def setUp(self):
        project = plistlib.loads((PROJECT / "project.pbxproj").read_bytes())
        self.objects = project["objects"]
        targets = self.objects[project["rootObject"]]["targets"]
        self.target, = [key for key in targets if self.objects[key]["name"] == "GooseUITests"]

    def test_replay_driver_and_fixture_are_built_into_the_ui_tests(self):
        def files(kind):
            return [
                self.objects[self.objects[file]["fileRef"]]["path"]
                for phase in self.objects[self.target]["buildPhases"]
                if self.objects[phase]["isa"] == kind
                for file in self.objects[phase]["files"]
            ]

        sources = files("PBXSourcesBuildPhase")
        for folder in ("Driver", "Cases", "Performance"):
            for source in (IOS / folder).rglob("*.swift"):
                self.assertEqual(sources.count(source.relative_to(IOS).as_posix()), 1, source)
        resources = files("PBXResourcesBuildPhase")
        self.assertEqual(resources.count("../fixtures/performance/v1.json"), 1)

    def test_performance_classes_are_exclusive_to_the_performance_scheme(self):
        classes = [
            name for source in (IOS / "Performance").rglob("*.swift")
            for name in re.findall(r"^\s*(?:final\s+)?class\s+(\w+)\s*:\s*XCTestCase\b",
                                   source.read_text(), re.MULTILINE)
        ]
        self.assertIn("CoreMeasurements", classes)
        self.assertIn("WorkloadTests", classes)
        workloads = (IOS / "Performance/WorkloadTests.swift").read_text()
        for method in ("testRecovery", "testAttachments", "testCode"):
            self.assertRegex(workloads, rf"(?m)^\s*func\s+{method}\(\)")
        for scheme, selection, forbidden in (
            ("GooseUITests", "SkippedTests", "SelectedTests"),
            ("GoosePerformance", "SelectedTests", "SkippedTests"),
        ):
            with self.subTest(scheme=scheme):
                tree = ElementTree.parse(PROJECT / "xcshareddata/xcschemes" / f"{scheme}.xcscheme")
                entry, = tree.findall("./BuildAction/BuildActionEntries/BuildActionEntry")
                self.assertEqual(entry.get("buildForTesting"), "YES")
                self.assertIsNone(tree.find("./TestAction/TestPlans"))
                testable, = tree.findall("./TestAction/Testables/TestableReference")
                self.assertEqual(testable.get("skipped"), "NO")
                self.assertEqual(testable.get("parallelizable"), "NO")
                for parent in (entry, testable):
                    reference, = parent.findall("BuildableReference")
                    self.assertEqual(reference.get("BlueprintIdentifier"), self.target)
                    self.assertEqual(reference.get("ReferencedContainer"), f"container:{PROJECT.name}")
                self.assertIsNone(testable.find(forbidden))
                selected = testable.findall(f"{selection}/Test")
                self.assertCountEqual([test.get("Identifier") for test in selected], classes)
