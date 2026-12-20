#!/usr/bin/env python3
"""Retain local identity evidence around a single Simulator calibration method."""

import argparse
import hashlib
import json
import re
import runpy
import subprocess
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
    device = configs[0].get("device")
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


def run(root, revision, udid, case, out, app):
    if case not in CASES or not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("expected a performance method and full source revision")
    if out.exists() or out.is_symlink():
        raise ValueError("output must be new")
    check_revision(root, revision)
    before = simulator_app_hash(udid)
    if before != installed_app_hash(app):
        raise ValueError("installed Simulator executable differs from the build")
    out.mkdir(mode=0o700)
    bundle = out.absolute() / "result.xcresult"
    run_id = str(uuid4())
    started = time.time_ns()
    status = run_xctest(root, udid, case, bundle)
    completed = time.time_ns()
    if before != simulator_app_hash(udid):
        raise ValueError("installed Simulator executable changed")
    check_revision(root, revision)
    if completed < started:
        raise ValueError("inconsistent Simulator run times")
    if status:
        digest = bundle_hash(bundle)
    else:
        digest, summary = MEASURE["read_bundle"](bundle, lambda path: read_verdict(path, case, udid))
        start, finish = summary.get("startTime"), summary.get("finishTime")
        if (type(start) not in (int, float) or type(finish) not in (int, float)
                or not started / 1e9 <= start <= finish <= completed / 1e9):
            raise ValueError("XCTest times outside this capture")
    record = dict(run=run_id, source_sha=revision, scheme=SCHEME, case=case,
                  destination="iOS Simulator", simulator_key=hashlib.sha256(UUID(udid).bytes).hexdigest(),
                  app_hash=before, bundle_id=MEASURE["BUNDLE_ID"], exit_code=status,
                  started_ns=started, completed_ns=completed, bundle_digest=digest)
    with (out / "run.json").open("x", encoding="utf-8") as target:
        json.dump(record, target, indent=2, sort_keys=True)
        target.write("\n")
    return status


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
