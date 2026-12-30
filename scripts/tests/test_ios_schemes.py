import plistlib
import re
import runpy
import shutil
import tempfile
import unittest
from pathlib import Path
from xml.etree import ElementTree


ROOT = Path(__file__).resolve().parents[2]
IOS = ROOT / "tests/ios"
platform_cases = runpy.run_path(str(Path(__file__).with_name("ios_project.py")))["platform_cases"]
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


class IOSProjectTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.ios = self.root / "tests/ios"
        shutil.copytree(IOS, self.ios)

    def test_platforms_are_separate_and_complete(self):
        fixtures = runpy.run_path(str(ROOT / "scripts/performance-fixtures.py"))
        platforms = platform_cases(self.root)
        self.assertCountEqual(platforms["GooseUITests"], fixtures["functional_cases"]())
        self.assertCountEqual(platforms["GoosePerformance"], fixtures["simulator_intervals"]())
        self.assertIn("MobileTests/testDrawerAndRefresh", platforms["GooseUITests"])
        self.assertIn("WorkloadTests/testRecovery", platforms["GoosePerformance"])

    def test_empty_or_duplicate_method_and_conditional_suite_are_rejected(self):
        source = self.ios / "Cases/GooseTests.swift"
        original = source.read_text()
        for change in ("", original + original, "#if targetEnvironment(simulator)\n" + original + "#endif\n"):
            with self.subTest(length=len(change)), self.assertRaises(ValueError):
                source.write_text(change)
                platform_cases(self.root)

    def test_omitted_source_is_rejected(self):
        project = self.ios / "GooseUITests.xcodeproj/project.pbxproj"
        project.write_text(project.read_text().replace("Cases/GooseTests.swift", "Driver/Other.swift"))
        with self.assertRaises(ValueError):
            platform_cases(self.root)

    def test_swapped_repeated_or_disabled_scheme_selection_is_rejected(self):
        schemes = self.ios / "GooseUITests.xcodeproj/xcshareddata/xcschemes"
        for path in schemes.glob("*.xcscheme"):
            original = path.read_text()
            for old, new in [('skipped="NO"', 'skipped="YES"'),
                             ("WorkloadTests", "MobileTests"),
                             ("WorkloadTests", "CoreMeasurements")]:
                with self.subTest(path=path.name, change=new), self.assertRaises(ValueError):
                    path.write_text(original.replace(old, new))
                    platform_cases(self.root)
            path.write_text(original)
