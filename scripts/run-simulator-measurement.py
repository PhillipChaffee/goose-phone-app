#!/usr/bin/env python3
"""Retain local identity evidence around a single Simulator calibration method."""

import argparse
import hashlib
import json
import math
import os
import re
import runpy
import shutil
import subprocess
import tempfile
import time
from pathlib import Path
from uuid import UUID, uuid4

MEASURE = runpy.run_path(str(Path(__file__).with_name("measure-ios.py")))
check_revision = MEASURE["check_revision"]
installed_app_hash = MEASURE["installed_app_hash"]
simulator_app_hash = MEASURE["simulator_app_hash"]
bundle_hash = MEASURE["bundle_hash"]
SCHEME = "GoosePerformance"
CASES = (
    "CoreMeasurements/testLaunchAndConnect",
    "CoreMeasurements/testReplayAndWarmOpen",
    "CoreMeasurements/testStreamAndStop",
    "WorkloadTests/testRecovery",
    "WorkloadTests/testAttachments",
    "WorkloadTests/testCode",
)


def run_xctest(root, udid, case, bundle):
    return subprocess.run([
        "xcodebuild", "test", "-project", "tests/ios/GooseUITests.xcodeproj",
        "-scheme", SCHEME, "-destination", f"platform=iOS Simulator,id={udid}",
        "-parallel-testing-enabled", "NO", f"-only-testing:GooseUITests/{case}",
        "-resultBundlePath", str(bundle),
    ], cwd=root).returncode


def check_verdict(summary, tests, case, udid):
    counts = dict(totalTestCount=1, passedTests=1, failedTests=0, skippedTests=0, expectedFailures=0)
    if (not isinstance(summary, dict) or summary.get("result") != "Passed"
            or any(type(summary.get(k)) is not int or summary[k] != v for k, v in counts.items())):
        raise ValueError("expected one passing test without skips or failures")
    configs = summary.get("devicesAndConfigurations")
    if not isinstance(configs, list) or len(configs) != 1 or not isinstance(configs[0], dict):
        raise ValueError("expected one Simulator configuration")
    config = configs[0]
    for field, expected in counts.items():
        if field in config and (type(config[field]) is not int or config[field] != expected):
            raise ValueError(f"Simulator configuration disagrees with summary on {field}")
    device = config.get("device")
    if (not isinstance(device, dict) or not isinstance(device.get("deviceId"), str)
            or device["deviceId"].lower() != udid.lower()):
        raise ValueError("wrong Simulator in test summary")

    if not isinstance(tests, dict):
        raise ValueError("missing XCTest details")
    if "devices" in tests:
        devices = tests["devices"]
        if (not isinstance(devices, list) or len(devices) != 1 or not isinstance(devices[0], dict)
                or str(devices[0].get("deviceId")).lower() != udid.lower()):
            raise ValueError("wrong Simulator in XCTest details")

    def methods(nodes, target=None):
        if not isinstance(nodes, list):
            raise ValueError("invalid XCTest tree")
        for node in nodes:
            if not isinstance(node, dict) or not isinstance(node.get("nodeType"), str):
                raise ValueError("invalid XCTest node")
            kind = node["nodeType"]
            if kind == "Failure Message" or node.get("result", "Passed") != "Passed":
                raise ValueError("unexpected non-passing XCTest node")
            if kind in ("Repetition", "Test Case Run", "Retry"):
                raise ValueError("unexpected repeated XCTest execution")
            if kind == "Test Case":
                yield target, node.get("nodeIdentifier"), node.get("result")
            parent = node.get("name") if kind in ("Unit test bundle", "UI test bundle") else target
            yield from methods(node.get("children", []), parent)

    if list(methods(tests.get("testNodes"))) != [
        ("GooseUITests", f"{case}()", "Passed")
    ]:
        raise ValueError("expected one pass for the selected GooseUITests method")


def read_verdict(bundle, case, udid):
    def view(name):
        data = subprocess.check_output([
            "xcrun", "xcresulttool", "get", "test-results", name, "--path", str(bundle)
        ])
        return MEASURE["measurement_json"](data)

    summary = view("summary")
    check_verdict(summary, view("tests"), case, udid)
    return summary


def exported_attachments(folder, case):
    manifest = folder / "manifest.json"
    if folder.is_symlink() or manifest.is_symlink() or not manifest.is_file():
        raise ValueError("missing attachment manifest")
    groups = MEASURE["measurement_json"](manifest.read_bytes())
    if (not isinstance(groups, list) or len(groups) != 1 or not isinstance(groups[0], dict)
            or groups[0].get("testIdentifier") != f"{case}()"
            or not isinstance(groups[0].get("attachments"), list)):
        raise ValueError("expected one attachment group for the selected method")
    pairs = []
    receipt_times = {}
    paths = set()
    for entry in groups[0]["attachments"]:
        if not isinstance(entry, dict):
            raise ValueError("invalid attachment entry")
        name = entry.get("suggestedHumanReadableName")
        filename = entry.get("exportedFileName")
        if (not isinstance(filename, str) or not filename or Path(filename).name != filename
                or filename in paths or not isinstance(name, str)):
            raise ValueError("invalid or reused export path")
        paths.add(filename)
        if not name.endswith(".json"):
            continue
        path = folder / filename
        if path.is_symlink() or not path.is_file():
            raise ValueError("missing exported JSON")
        # Xcode 27.2 decorates logical names. Preserve every occurrence for validation.
        name = re.sub(r"_0_[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}\.json\Z",
                      ".json", name)
        if case == "CoreMeasurements/testLaunchAndConnect" and name.startswith("workload-"):
            receipt_times[len(pairs)] = entry.get("timestamp")
        pairs.append((name, path.read_bytes()))
    if len(receipt_times) > 1:
        times = receipt_times.values()
        if (any(type(t) not in (int, float) or not 0 < t < math.inf for t in times)
                or len(set(times)) != len(receipt_times)):
            raise ValueError("ambiguous launch receipt chronology")
        ordered = [pairs[i] for i in sorted(receipt_times, key=receipt_times.get)]
        for i, pair in zip(receipt_times, ordered):
            pairs[i] = pair
    if not pairs:
        raise ValueError("missing measurement attachments")
    return pairs


def export_pairs(bundle, case):
    with tempfile.TemporaryDirectory() as parent:
        folder = Path(parent) / "attachments"
        subprocess.run(["xcrun", "xcresulttool", "export", "attachments",
                        "--path", str(bundle), "--output-path", str(folder)], check=True)
        return exported_attachments(folder, case)


def requested_scenario(case):
    if case == "WorkloadTests/testCode":
        return "code-diff"
    if case == "CoreMeasurements/testLaunchAndConnect":
        return "seeded"
    key, modes = {
        "WorkloadTests/testRecovery": ("RECOVERY", ("close", "silent", "resume")),
        "WorkloadTests/testAttachments": ("PICKER", ("image", "tray")),
        "CoreMeasurements/testStreamAndStop": ("SCENARIO", ("seeded", "answer-delay")),
        "CoreMeasurements/testReplayAndWarmOpen": ("SCENARIO", ("seeded", "load-delay")),
    }[case]
    mode = os.environ.get(f"TEST_RUNNER_GOOSE_PERF_{key}", modes[0])
    if mode not in modes:
        raise ValueError("invalid mode for selected method")
    return mode


def run(root, revision, udid, case, out, app):
    if case not in CASES or not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("expected a performance method and full source revision")
    if out.exists() or out.is_symlink():
        raise ValueError("output must be new")
    check_revision(root, revision)
    scenario = requested_scenario(case)
    before = simulator_app_hash(udid)
    if before != installed_app_hash(app):
        raise ValueError("installed Simulator executable differs from the build")
    out.mkdir(mode=0o700)
    bundle = out.absolute() / "result.xcresult"
    run_id = str(uuid4())
    fixture = (root / "tests/fixtures/performance/v1.json").read_bytes()
    started = time.time_ns()
    status = run_xctest(root, udid, case, bundle)
    completed = time.time_ns()
    if before != simulator_app_hash(udid):
        raise ValueError("installed Simulator executable changed")
    check_revision(root, revision)
    if completed < started:
        raise ValueError("inconsistent Simulator run times")
    record = dict(run=run_id, source_sha=revision, scheme=SCHEME, case=case, requested_scenario=scenario,
                  destination="iOS Simulator", simulator_key=hashlib.sha256(UUID(udid).bytes).hexdigest(),
                  fixture_digest=hashlib.sha256(fixture).hexdigest(), measurement=None,
                  app_hash=before, bundle_id=MEASURE["BUNDLE_ID"], exit_code=status,
                  started_ns=started, completed_ns=completed, bundle_digest=bundle_hash(bundle))
    if not status:
        # Preserve the command window even if xcresulttool rejects the bundle.
        write_record(out / "capture.json", record)
        record = extract_capture(bundle, record, udid, fixture)
    write_record(out / "run.json", record)
    return status


def write_record(path, record):
    with path.open("x", encoding="utf-8") as target:
        json.dump(record, target, indent=2, sort_keys=True)
        target.write("\n")


def extract_capture(bundle, record, udid, fixture):
    # Xcode 27.2 can create database.sqlite3 on its first summary read.
    # Never let the tool index the retained evidence.
    digest = record["bundle_digest"]
    with tempfile.TemporaryDirectory() as scratch:
        copy = Path(scratch) / "result.xcresult"
        shutil.copytree(bundle, copy, symlinks=True)
        if bundle_hash(copy) != digest:
            raise ValueError("copied bundle does not match capture")
        index = copy / "database.sqlite3"
        indexed = index.exists()
        timings = extract_timings(copy, record, udid, fixture)
        if not indexed and index.is_file() and not index.is_symlink():
            index.rename(Path(scratch) / index.name)
        if bundle_hash(copy) != digest or bundle_hash(bundle) != digest:
            raise ValueError("bundle changed while extracting results")
    return record | {"measurement": timings}


def extract_timings(bundle, record, udid, fixture):
    case = record["case"]
    summary = read_verdict(bundle, case, udid)
    start, finish = summary.get("startTime"), summary.get("finishTime")
    if (type(start) not in (int, float) or type(finish) not in (int, float)
            or not record["started_ns"] / 1e9 <= start <= finish <= record["completed_ns"] / 1e9):
        raise ValueError("XCTest times outside this capture")
    pairs = export_pairs(bundle, case)
    return MEASURE["simulator_timings"](case, pairs, MEASURE["measurement_json"](fixture),
                                        record["requested_scenario"])


def recheck_capture(out, udid, fixture, expected_digest):
    """Replay extraction only, using the independently retained capture checksum."""
    path = out / "capture.json"
    if path.is_symlink() or not path.is_file():
        raise ValueError("missing original capture")
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected_digest:
        raise ValueError("capture digest mismatch")
    record = MEASURE["measurement_json"](data)
    bundle = out / "result.xcresult"
    if (not isinstance(record, dict) or type(record.get("exit_code")) is not int
            or record["exit_code"] != 0 or record.get("measurement") is not None
            or record.get("case") not in CASES or record.get("scheme") != SCHEME
            or record.get("destination") != "iOS Simulator"
            or record.get("simulator_key") != hashlib.sha256(UUID(udid).bytes).hexdigest()
            or record.get("fixture_digest") != hashlib.sha256(fixture).hexdigest()
            or record.get("bundle_digest") != bundle_hash(bundle)):
        raise ValueError("incompatible Simulator capture")
    return extract_capture(bundle, record, udid, fixture)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--simulator", required=True)
    parser.add_argument("--case", required=True, choices=CASES)
    parser.add_argument("--app", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    try:
        return run(Path(__file__).resolve().parents[1], args.revision, args.simulator,
                   args.case, args.out, args.app)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    raise SystemExit(main())
