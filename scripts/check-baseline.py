"""Inspect baseline candidates or verify the frozen mobile reference."""

import argparse
import hashlib
from collections import Counter, defaultdict
import json
import os
from pathlib import Path
import plistlib
import re
import runpy
import subprocess
import sys
from xml.etree import ElementTree


def verify(files: list[str], passed: list[str], expected: list[str]) -> None:
    """Each target needs a nonempty expectation and exactly the reviewed multiplicities."""
    if files:
        raise ValueError(f"changed protected paths {files!r}")
    if not expected or any(not name.strip() for name in expected):
        raise ValueError("missing expected test names")
    required = Counter(expected)
    actual = Counter(passed)
    if required != actual:
        raise ValueError(f"missing {required - actual}, unexpected {actual - required}")


def changed_paths(root: Path, base: str, paths: list[str]) -> list[str]:
    """Return repository-relative changed names, rejecting an unverifiable comparison."""
    if not re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", base):
        raise ValueError(f"expected a full base commit ID, got {base!r}")
    if not paths:
        raise ValueError("empty protected paths")
    protected = set()
    for path in paths:
        name = path.removesuffix("/")
        if any(part in ("", ".", "..") for part in name.split("/")) or "\0" in name:
            raise ValueError(f"invalid protected path {path!r}")
        protected.add(name)

    def git(*args):
        result = subprocess.run(
            ["git", "--literal-pathspecs", *args], cwd=root, capture_output=True
        )
        if result.returncode:
            raise ValueError(f"cannot compare against {base}: {os.fsdecode(result.stderr).strip()}")
        return os.fsdecode(result.stdout)

    def names(*args):
        return set(git(*args, "-z", "--", *sorted(protected)).split("\0")) - {""}

    if git("rev-parse", "--verify", f"{base}^{{commit}}").strip() != base:
        raise ValueError(f"unavailable base commit {base}")
    missing = protected - names("ls-tree", "-r", "-t", "--name-only", base)
    if missing:
        raise ValueError(f"protected paths absent from {base}: {sorted(missing)!r}")

    # A staged or unstaged restoration can conceal a change in another layer.
    diff = ("diff", "--no-renames", "--name-only")
    changed = names(*diff, base, "HEAD")
    changed.update(names(*diff, "--cached", base))
    changed.update(names(*diff, base))
    changed.update(names("ls-files", "--others"))
    return sorted(changed)


def rust_cases(rows):
    """Exclude private unit tests while retaining full identities across Cargo targets."""
    groups = defaultdict(list)
    app = ("goose-mobile", "bin", "goose-mobile")
    for package, kind, target, name in rows:
        key = package, kind, target
        if kind == "test" or (key == app and name.startswith("behavior::")):
            groups[key].append(name)
    if app not in groups or len(groups) < 2:
        raise ValueError("missing behavior or integration targets")
    cases = []
    for (package, kind, target), names in sorted(groups.items()):
        if len(set(names)) != len(names) or not all(n.strip() for n in names):
            raise ValueError(f"duplicate or empty case in {package} {target}")
        cases.append(dict(package=package, kind=kind, target=target, names=sorted(names)))
    return cases


def check_rust_cases(expected, rows, run):
    if rust_cases(rows) != expected:
        raise ValueError("changed protected Cargo targets or names")
    for case in expected:
        prefix = "behavior::" if case["kind"] == "bin" else None
        passed = run(**case, prefix=prefix)
        verify([], passed, case["names"])


def swift_cases(directory):
    # Only inventory the project's ordinary XCTest declarations. Native
    # discovery and actual bundle verdicts are required separately.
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
    verify([], sources, [path.relative_to(ios).as_posix() for folder in ("Driver", "Cases", "Performance")
                         for path in (ios / folder).rglob("*.swift")])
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
        verify([], [test.get("Identifier") for test in testable[1]], sorted(excluded))
    return {"GooseUITests": functional, "GoosePerformance": performance}


def candidate_files(root, cases):
    files = ["tests/behavior", "tests/fixtures", "tests/ios/Cases", "tests/ios/Performance",
             "crates/mock-goose-server/examples/ios_sessions.rs",
             "crates/mock-goose-server/examples/ios_sessions/tests.rs"]
    for case in cases:
        if case["kind"] != "test":
            continue
        directory = Path("crates") / case["package"] / "tests"
        target = directory / case["target"]
        files.append(f"{target}.rs")
        if (root / target).is_dir():
            files.append(str(target))
        if (root / directory / "fixtures").is_dir():
            files.append(str(directory / "fixtures"))
    return sorted(set(files))


MANIFEST = "docs/refactor/protected.json"
REPORT = "docs/refactor/mac-verification-results.md"


def git_bytes(root, *args):
    result = subprocess.run(["git", *args], cwd=root, capture_output=True)
    if result.returncode:
        raise ValueError(f"cannot verify baseline history: {os.fsdecode(result.stderr).strip()}")
    return result.stdout


def commit(root, revision):
    if not isinstance(revision, str) or not re.fullmatch("[0-9a-f]{40}", revision):
        raise ValueError("expected a full baseline commit SHA")
    git_bytes(root, "cat-file", "-e", revision + "^{commit}")
    return revision


def check_reference(root, manifest):
    base = commit(root, manifest["base"])
    report = commit(root, manifest["report_commit"])
    digest = manifest["simulator_summary_sha256"]
    if base == report or not isinstance(digest, str) or not re.fullmatch("[0-9a-f]{64}", digest):
        raise ValueError("expected separate source, report and Simulator summary identities")
    git_bytes(root, "merge-base", "--is-ancestor", base, report)
    git_bytes(root, "merge-base", "--is-ancestor", report, "HEAD")
    evidence = git_bytes(root, "show", f"{report}:{REPORT}")
    # The log is cumulative. An older trial can include a valid-looking
    # checksum even when it failed before producing a usable summary.
    parent = report + "^"
    previous = (git_bytes(root, "show", f"{parent}:{REPORT}")
                if git_bytes(root, "ls-tree", parent, "--", REPORT) else b"")
    added = evidence[len(previous):]
    if (hashlib.sha256(evidence).hexdigest() != manifest["report_sha256"]
            or not evidence.startswith(previous)
            or base.encode() not in added or digest.encode() not in added
            or not git_bytes(root, "show", f"HEAD:{REPORT}").startswith(evidence)
            or not (root / REPORT).read_bytes().startswith(evidence)):
        raise ValueError("changed or unrelated Simulator report")


def unique_fields(pairs):
    if len(dict(pairs)) != len(pairs):
        raise ValueError("duplicate baseline manifest field")
    return dict(pairs)


def read_manifest(root, trusted_revision=None):
    path = root / MANIFEST
    if not path.is_file() or path.is_symlink():
        raise ValueError("Baseline uncalibrated. A reviewed Simulator manifest is required.")
    # On the first pull request the base branch has no manifest yet. Pin
    # the introduction in this history as well as any existing trusted copy.
    if git_bytes(root, "rev-parse", "--is-shallow-repository").strip() != b"false":
        raise ValueError("fetch full history to verify the baseline manifest")
    additions = git_bytes(root, "log", "--reverse", "--format=%H", "--diff-filter=A",
                          "HEAD", "--", MANIFEST).splitlines()
    if len(additions) != 1:
        raise ValueError("missing or reintroduced baseline manifest")
    introduction = additions[0].decode()
    if changed_paths(root, introduction, [MANIFEST]):
        raise ValueError("changed baseline manifest")
    data = path.read_bytes()
    if trusted_revision is not None:
        trusted = commit(root, trusted_revision)
        if git_bytes(root, "ls-tree", trusted, "--", MANIFEST):
            if data != git_bytes(root, "show", f"{trusted}:{MANIFEST}"):
                raise ValueError("manifest differs from trusted branch")
        elif git_bytes(root, "log", "-1", "--format=%H", trusted, "--", MANIFEST):
            raise ValueError("missing trusted manifest")
    manifest = json.loads(data, object_pairs_hook=unique_fields)
    fields = {"files", "cases", "platforms", "base", "report_commit",
              "simulator_summary_sha256", "report_sha256"}
    if not isinstance(manifest, dict) or manifest.keys() != fields:
        raise ValueError("invalid baseline manifest")
    check_reference(root, manifest)
    git_bytes(root, "merge-base", "--is-ancestor", manifest["report_commit"], introduction)
    changes = changed_paths(root, manifest["base"], manifest["files"])
    if changes:
        raise ValueError(f"changed protected paths {changes}")
    return manifest


def compare_inventory(manifest, actual):
    for field in ("files", "platforms", "cases"):
        if not manifest[field] or actual[field] != manifest[field]:
            raise ValueError(f"changed protected {field}")


def verify_baseline(root, trusted_revision=None):
    manifest = read_manifest(root, trusted_revision)
    actual = inventory(root, True, manifest)
    if read_manifest(root, trusted_revision) != manifest:
        raise ValueError("manifest changed during verification")
    return dict(base=manifest["base"], verified=actual["candidate_revision"],
                rust=sum(len(case["names"]) for case in actual["cases"]),
                schemes={name: len(cases) for name, cases in actual["platforms"].items()})


def inventory(root, run_rust, manifest=None):
    """Print a review candidate only. Never infer a measured SHA or signed proof."""
    scripts = root / "scripts"
    measure = runpy.run_path(str(scripts / "measure-ios.py"))
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    if manifest is None:
        measure["check_revision"](root, revision)
    output = subprocess.check_output([sys.executable, "-B", scripts / "test-inventory.py"],
                                     cwd=root, text=True)
    rows = [line.split("\t") for line in output.splitlines()]
    cases = rust_cases(rows)
    platforms = platform_cases(root)
    fixture = measure["FIXTURES"]
    verify([], platforms["GooseUITests"], sorted(fixture["functional_cases"]()))
    verify([], platforms["GoosePerformance"], sorted(fixture["simulator_intervals"]()))
    files = candidate_files(root, cases)
    if manifest is not None:
        compare_inventory(manifest, dict(files=files, platforms=platforms, cases=cases))
    if run_rust:
        runner = runpy.run_path(str(scripts / "baseline-rust.py"))
        check_rust_cases(cases, rows, runner["run_cases"])
    if manifest is None:
        measure["check_revision"](root, revision)
    elif git_bytes(root, "rev-parse", "HEAD").decode().strip() != revision:
        raise ValueError("revision changed during verification")
    changes = changed_paths(root, revision, files)
    if changes:
        raise ValueError(f"changed candidate paths: {changes}")
    return dict(candidate_revision=revision, rust_executed=run_rust, files=files,
                cases=cases, platforms=platforms)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("inventory").add_argument("--run-rust", action="store_true")
    commands.add_parser("verify").add_argument("--trusted-revision")
    args = parser.parse_args()
    try:
        root = Path(__file__).resolve().parents[1]
        os.chdir(root)
        result = (verify_baseline(root, args.trusted_revision) if args.action == "verify"
                  else inventory(root, args.run_rust))
        print(json.dumps(result, indent=2))
    except (ValueError, OSError, KeyError, ElementTree.ParseError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
