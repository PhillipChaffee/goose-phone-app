#!/usr/bin/env python3
"""Retain local identity evidence around a single Simulator calibration method."""

import argparse
import hashlib
import json
import os
import re
import runpy
import signal
import subprocess
import time
from contextlib import contextmanager, nullcontext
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
    MEASURE["check_xctest_verdict"](summary, tests, [case], udid)


def read_verdict(bundle, case, udid):
    summary, tests = MEASURE["read_xctest_views"](bundle)
    check_verdict(summary, tests, case, udid)
    return summary


def exported_attachments(folder, case):
    return MEASURE["exported_attachment_groups"](folder, [case])[case]


def export_pairs(bundle, case):
    return MEASURE["export_attachment_groups"](bundle, [case])[case]


def requested_scenario(case):
    if case == "WorkloadTests/testCode":
        return "code-diff"
    if case == "CoreMeasurements/testLaunchAndConnect":
        return "seeded"
    key, modes = {
        "WorkloadTests/testRecovery": ("RECOVERY", ("close", "silent", "resume")),
        "WorkloadTests/testAttachments": ("PICKER", ("image", "tray")),
        "CoreMeasurements/testStreamAndStop": ("SCENARIO", ("seeded", "answer-delay", *MEASURE["FIXTURES"]["CADENCES"])),
        "CoreMeasurements/testReplayAndWarmOpen": ("SCENARIO", ("seeded", "load-delay", *MEASURE["FIXTURES"]["HISTORIES"])),
    }[case]
    mode = os.environ.get(f"TEST_RUNNER_GOOSE_PERF_{key}", modes[0])
    if mode not in modes:
        raise ValueError("invalid mode for selected method")
    return mode


@contextmanager
def record_replay(udid, path):
    recorder = subprocess.Popen([
        "xcrun", "simctl", "io", udid, "recordVideo", "--codec=h264", str(path),
    ])
    if recorder.poll() is not None:
        raise ValueError("replay video recorder failed to start")
    try:
        yield
    finally:
        if recorder.poll() is None:
            recorder.send_signal(signal.SIGINT)
            try:
                status = recorder.wait(timeout=30)
            except subprocess.TimeoutExpired as error:
                recorder.kill()
                recorder.wait()
                raise ValueError("replay video did not finalize") from error
        else:
            raise ValueError("replay video recorder exited early")
    if status:
        raise ValueError("replay video recorder failed")


def read_resets(folder):
    attempts = {}
    for path in folder.glob("reset-*.json"):
        match = re.fullmatch(r"reset-([1-9][0-9]*)\.json", path.name)
        if not match or path.is_symlink() or not path.is_file():
            raise ValueError("invalid controller receipt path")
        attempts[int(match[1])] = MEASURE["measurement_json"](path.read_bytes())
    if not attempts:
        raise ValueError("missing controller reset receipts")
    return [attempts[n] for n in sorted(attempts)]


def run(root, revision, udid, case, out, app, *, replay_video=False, reset_dir=None):
    if case not in CASES or not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("expected a performance method and full source revision")
    if out.exists() or out.is_symlink():
        raise ValueError("output must be new")
    if reset_dir is not None and (reset_dir.is_symlink() or not reset_dir.is_dir()
                                  or any(reset_dir.iterdir())):
        raise ValueError("expected a fresh controller timing directory")
    check_revision(root, revision)
    scenario = requested_scenario(case)
    if replay_video and (case != "CoreMeasurements/testReplayAndWarmOpen"
                         or scenario not in ("seeded", "load-delay")):
        raise ValueError("replay video requires seeded or load-delay replay")
    before = simulator_app_hash(udid)
    if before != installed_app_hash(app):
        raise ValueError("installed Simulator executable differs from the build")
    out.mkdir(mode=0o700)
    bundle = out.absolute() / "result.xcresult"
    run_id = str(uuid4())
    fixture = (root / "tests/fixtures/performance/v1.json").read_bytes()
    video = bundle.parent / "replay.mp4"
    with record_replay(udid, video) if replay_video else nullcontext():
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
    if replay_video:
        record["replay_video_digest"] = MEASURE["replay_video_hash"](bundle)
    if not status:
        if reset_dir is not None:
            record["reset_receipts"] = read_resets(reset_dir)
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
    with MEASURE["verified_bundle_copy"](bundle, record["bundle_digest"]) as copy:
        timings = extract_timings(copy, record, udid, fixture)
    return record | {"measurement": timings}


def extract_timings(bundle, record, udid, fixture):
    case = record["case"]
    summary = read_verdict(bundle, case, udid)
    MEASURE["check_xctest_times"](summary, record["started_ns"], record["completed_ns"])
    pairs = export_pairs(bundle, case)
    return MEASURE["simulator_timings"](case, pairs, MEASURE["measurement_json"](fixture),
                                        record["requested_scenario"],
                                        reset_receipts=record.get("reset_receipts"))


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
    MEASURE["check_simulator_capture"](bundle, record, udid, fixture)
    if record.get("case") not in CASES or record.get("measurement") is not None:
        raise ValueError("incompatible Simulator capture")
    return extract_capture(bundle, record, udid, fixture)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", required=True)
    parser.add_argument("--simulator", required=True)
    parser.add_argument("--case", required=True, choices=CASES)
    parser.add_argument("--app", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--reset-dir", type=Path,
                        help="check receipts from a fresh controller --load-timings directory")
    parser.add_argument("--replay-video", action="store_true",
                        help="retain local Simulator video for seeded or load-delay replay")
    args = parser.parse_args()
    try:
        return run(Path(__file__).resolve().parents[1], args.revision, args.simulator,
                   args.case, args.out, args.app, replay_video=args.replay_video, reset_dir=args.reset_dir)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    raise SystemExit(main())
