import plistlib
import re
from xml.etree import ElementTree


def swift_cases(directory):
    cases = []
    for source in sorted(directory.rglob("*.swift")):
        text = source.read_text(encoding="utf-8")
        if re.search(r"^\s*#if\b", text, re.M):
            raise ValueError(f"conditional test source needs review: {source.name}")
        suite = None
        before = len(cases)
        for name, method in re.findall(
                r"^\s*(?:final class (\w+): XCTestCase\b|func (test\w+)\(\))", text, re.M):
            if name:
                suite = name
            elif suite:
                cases.append(f"{suite}/{method}")
            else:
                raise ValueError(f"missing test class in {source.name}")
        if len(cases) == before:
            raise ValueError(f"empty test source: {source.name}")
    if not cases or len(set(cases)) != len(cases):
        raise ValueError(f"missing or duplicate methods in {directory.name}")
    return sorted(cases)


def platform_cases(root):
    ios = root / "tests/ios"
    project = ios / "GooseUITests.xcodeproj"
    objects = plistlib.loads((project / "project.pbxproj").read_bytes())["objects"]
    targets = [(key, obj) for key, obj in objects.items()
               if obj.get("isa") == "PBXNativeTarget" and obj.get("name") == "GooseUITests"]
    if len(targets) != 1:
        raise ValueError("expected one iOS test target")
    target_id, target = targets[0]
    sources = [objects[objects[file]["fileRef"]]["path"]
               for phase in target["buildPhases"] if objects[phase]["isa"] == "PBXSourcesBuildPhase"
               for file in objects[phase]["files"]]
    expected = [path.relative_to(ios).as_posix() for folder in ("Driver", "Cases", "Performance")
                for path in (ios / folder).rglob("*.swift")]
    if sorted(sources) != sorted(expected):
        raise ValueError("Xcode sources differ from the iOS test files")
    functional = swift_cases(ios / "Cases")
    performance = swift_cases(ios / "Performance")
    excluded = {name.split("/")[0] for name in performance}
    if any(name.split("/")[0] in excluded for name in functional):
        raise ValueError("shared test class across iOS schemes")
    for scheme, selector in (("GooseUITests", "SkippedTests"), ("GoosePerformance", "SelectedTests")):
        path = project / f"xcshareddata/xcschemes/{scheme}.xcscheme"
        testables = ElementTree.parse(path).findall("./TestAction/Testables/TestableReference")
        if len(testables) != 1 or testables[0].get("skipped") != "NO":
            raise ValueError(f"missing or disabled test target in {scheme}")
        testable = testables[0]
        if [t.tag for t in testable] != ["BuildableReference", selector] or (
                testable[0].get("BlueprintIdentifier") != target_id):
            raise ValueError(f"unexpected scheme selection in {scheme}")
        if sorted(test.get("Identifier", "") for test in testable[1]) != sorted(excluded):
            raise ValueError(f"wrong test classes in {scheme}")
    return {"GooseUITests": functional, "GoosePerformance": performance}
