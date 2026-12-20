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
    record = dict(run=run_id, source_sha=revision, scheme=SCHEME, case=case,
                  destination="iOS Simulator", simulator_key=hashlib.sha256(UUID(udid).bytes).hexdigest(),
                  app_hash=before, bundle_id=MEASURE["BUNDLE_ID"], exit_code=status,
                  started_ns=started, completed_ns=completed, bundle_digest=bundle_hash(bundle))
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
