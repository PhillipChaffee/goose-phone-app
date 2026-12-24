"""Record one functional check or recheck an entire Simulator milestone locally."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import runpy
import subprocess
import time
from uuid import UUID, uuid4

RUNNER = runpy.run_path(str(Path(__file__).with_name("run-simulator-measurement.py")))
MEASURE = RUNNER["MEASURE"]
FIXTURES = MEASURE["FIXTURES"]
check_revision = MEASURE["check_revision"]
installed_app_hash = MEASURE["installed_app_hash"]
simulator_app_hash = MEASURE["simulator_app_hash"]
bundle_hash = MEASURE["bundle_hash"]
FIXTURE = "tests/fixtures/performance/v1.json"
STANDARD = "17-large-light"
PILOT = "GooseTests/testConnectSendReplayAndSwipe"
FROZEN_REVISION = "89b9fff4ed351269f0476c2d61e453bb1cedbfe3"
KEYBOARD = "MobileTests/testKeyboardAndFollow"
CODE_CASES = {
    "IndependentBackendTests/testCodeWithoutGoose",
    "IndependentBackendTests/testCodeWithFileWithoutGoose",
    "IndependentBackendTests/testCodeWithUnreachableGoose",
}
LAUNCH = "CoreMeasurements/testLaunchAndConnect"
REPLAY = "CoreMeasurements/testReplayAndWarmOpen"
CONTROLS = {(REPLAY, "load-delay"), ("CoreMeasurements/testStreamAndStop", "answer-delay")}


def slots(revision):
    cells = [f"{model}-{size}-{theme}" for model in ("se", "17")
             for size in ("large", "axxxl") for theme in ("light", "dark")]
    code_cells = cells if revision == FROZEN_REVISION else [STANDARD, "se-axxxl-dark"]
    matrix = {case: code_cells for case in CODE_CASES}
    matrix[KEYBOARD] = cells
    functional = {(case, cell) for case in FIXTURES["functional_cases"]()
                  for cell in matrix.get(case, [STANDARD])}
    timings = {(case, "seeded" if case == LAUNCH else mode)
               for case, modes in FIXTURES["simulator_intervals"]().items() for mode in modes}
    return functional | timings | CONTROLS


def check_functional(bundle, record, udid):
    with MEASURE["verified_bundle_copy"](bundle, record["bundle_digest"]) as copy:
        summary, tests = MEASURE["read_xctest_views"](copy)
        MEASURE["check_xctest_verdict"](summary, tests, [record["case"]], udid)
        MEASURE["check_xctest_times"](summary, record["started_ns"], record["completed_ns"])


def functional(root, revision, app, udid, case, configuration, out):
    if (case not in FIXTURES["functional_cases"]() or (case, configuration) not in slots(revision)
            or out.exists() or out.is_symlink()):
        raise ValueError("expected a functional matrix entry and fresh output")
    check_revision(root, revision)
    before = simulator_app_hash(udid)
    if before != installed_app_hash(app):
        raise ValueError("installed Simulator executable differs from the build")
    out.mkdir(mode=0o700)
    bundle = out.absolute() / "result.xcresult"
    run = str(uuid4())
    started = time.time_ns()
    status = subprocess.run([
        "xcodebuild", "test", "-project", "tests/ios/GooseUITests.xcodeproj",
        "-scheme", "GooseUITests", "-destination", f"platform=iOS Simulator,id={udid}",
        "-parallel-testing-enabled", "NO", f"-only-testing:GooseUITests/{case}",
        "-resultBundlePath", str(bundle),
    ], cwd=root).returncode
    completed = time.time_ns()
    if before != simulator_app_hash(udid):
        raise ValueError("installed Simulator executable changed")
    check_revision(root, revision)
    record = dict(run=run, source_sha=revision, scheme="GooseUITests", case=case,
                  configuration=configuration, destination="iOS Simulator",
                  simulator_key=hashlib.sha256(UUID(udid).bytes).hexdigest(),
                  app_hash=before, bundle_id=MEASURE["BUNDLE_ID"], exit_code=status,
                  fixture_digest=MEASURE["file_hash"](root / FIXTURE),
                  started_ns=started, completed_ns=completed, bundle_digest=bundle_hash(bundle))
    RUNNER["write_record"](out / "run.json", record)
    MEASURE["require_success"](case, status)
    check_functional(bundle, record, udid)


def extract(folder, record, udid, fixture):
    bundle = folder / "result.xcresult"
    if record["scheme"] == "GooseUITests":
        check_functional(bundle, record, udid)
        return None
    MEASURE["check_simulator_capture"](bundle, record, udid, fixture)
    capture = folder / "capture.json"
    if capture.is_symlink() or not capture.is_file():
        raise ValueError("missing original performance record")
    original = MEASURE["measurement_json"](capture.read_bytes())
    if json.dumps(original, sort_keys=True) != json.dumps(record | {"measurement": None}, sort_keys=True):
        raise ValueError("capture differs from run")
    return RUNNER["extract_capture"](bundle, original, udid, fixture)["measurement"]


def review(records, revision, app_hash, devices, fixture, read):
    """Require one fresh, verified result per slot. Publish no simulator identifiers."""
    manifest = MEASURE["measurement_json"](fixture)
    FIXTURES["validate"](manifest)
    keys = {name: hashlib.sha256(UUID(uid).bytes).hexdigest() for name, uid in devices.items()}
    if set(keys) != {"17", "se"} or len(set(keys.values())) != 2:
        raise ValueError("expected two distinct Simulators")
    identity = dict(source_sha=revision, app_hash=app_hash, bundle_id=MEASURE["BUNDLE_ID"],
                    fixture_digest=hashlib.sha256(fixture).hexdigest(), destination="iOS Simulator")
    pending = slots(revision)
    results = dict(functional=[], performance=[], controls=[])
    seen = set()
    windows = []

    def reserve(value):
        if value in seen:
            raise ValueError("reused run, bundle or invocation")
        seen.add(value)

    for index, record in enumerate(records):
        case = record["case"]
        functional_case = case in FIXTURES["functional_cases"]()
        mode = record["configuration" if functional_case else "requested_scenario"]
        key = case, mode
        if key not in pending:
            raise ValueError("unexpected or duplicate milestone result")
        pending.remove(key)
        model = mode.split("-")[0] if functional_case else "17"
        scheme = "GooseUITests" if functional_case else "GoosePerformance"
        expected = identity | dict(scheme=scheme, simulator_key=keys[model])
        if (any(record.get(k) != v for k, v in expected.items())
                or any(type(record.get(k)) is not int for k in ("started_ns", "completed_ns"))
                or not 0 < record["started_ns"] <= record["completed_ns"]
                or not re.fullmatch("[a-f0-9]{64}", record["bundle_digest"])):
            raise ValueError("mismatched Simulator capture")
        MEASURE["require_success"](case, record["exit_code"])
        windows.append((record["started_ns"], record["completed_ns"], case))
        reserve(UUID(record["run"]))
        reserve(record["bundle_digest"])
        row = dict(case=case, bundle_digest=record["bundle_digest"], run=record["run"])
        measurement = read(index, record, devices[model], fixture)
        if functional_case:
            results["functional"].append(row | dict(configuration=mode))
            continue
        if (case == REPLAY and mode in ("seeded", "load-delay")
                and not record.get("replay_video_digest")):
            raise ValueError("missing replay recording")
        if (not record.get("reset_receipts")
                or json.dumps(measurement, sort_keys=True) != json.dumps(record["measurement"], sort_keys=True)):
            raise ValueError("missing resets or changed timing extraction")
        for receipt in record["reset_receipts"]:
            reserve(UUID(receipt["invocation"]))
        if record["reset_receipts"][-1]["invocation"] != measurement["invocation"]:
            raise ValueError("wrong retained callback")
        group = "controls" if key in CONTROLS else "performance"
        results[group].append(row | measurement)

    if pending:
        raise ValueError(f"missing milestone results: {sorted(pending)}")
    windows.sort()
    if windows[0][2] != PILOT or any(a[1] > b[0] for a, b in zip(windows, windows[1:])):
        raise ValueError("expected a separate pilot followed by serial checks")
    for rows in results.values():
        rows.sort(key=lambda row: (row["case"], row.get("configuration", row.get("scenario"))))
    return identity | results


def verify(directory, revision, app_hash, devices, fixture):
    folders = sorted(directory.iterdir())
    records = []
    for folder in folders:
        path = folder / "run.json"
        if folder.is_symlink() or not folder.is_dir() or path.is_symlink() or not path.is_file():
            raise ValueError("expected only completed capture directories")
        records.append(MEASURE["measurement_json"](path.read_bytes()))
    return review(records, revision, app_hash, devices, fixture,
                  lambda index, *args: extract(folders[index], *args))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    single = commands.add_parser("functional")
    single.add_argument("--case", required=True, choices=sorted(FIXTURES["functional_cases"]()))
    single.add_argument("--configuration", required=True)
    single.add_argument("--simulator", required=True)
    single.add_argument("--out", required=True, type=Path)
    full = commands.add_parser("verify")
    full.add_argument("--se", required=True)
    full.add_argument("--large", required=True)
    full.add_argument("--captures", required=True, type=Path)
    for command in (single, full):
        command.add_argument("--revision", required=True)
        command.add_argument("--app", required=True, type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[1]
    if args.action == "functional":
        functional(root, args.revision, args.app, args.simulator, args.case, args.configuration, args.out)
    else:
        check_revision(root, args.revision)
        result = verify(args.captures, args.revision, installed_app_hash(args.app),
                        {"17": args.large, "se": args.se}, (root / FIXTURE).read_bytes())
        check_revision(root, args.revision)
        print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from error
