"""Validate iOS capture identity and discovery with an injected test runner."""

import argparse
import hashlib
import json
import math
import plistlib
import re
import runpy
import shutil
import subprocess
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path
from uuid import UUID, uuid4


COMPARATOR = runpy.run_path(str(Path(__file__).with_name("compare-performance.py")))
FIXTURES = COMPARATOR["FIXTURES"]
measurement_json = COMPARATOR["measurement_json"]
BUNDLE_ID = "com.goosemobile.app"
RUNS = (
    ("GooseUITests", "functional", 1),
    ("GoosePerformance", "performance-1", 10),
    ("GoosePerformance", "performance-2", 10),
)


def file_hash(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def bundle_hash(bundle):
    digest = hashlib.sha256()
    if not bundle.is_dir() or bundle.is_symlink():
        raise ValueError("expected a new result directory")
    files = 0
    for item in sorted(bundle.rglob("*")):
        if item.is_symlink():
            raise ValueError("unexpected linked result")
        if item.is_file():
            files += 1
            digest.update(item.relative_to(bundle).as_posix().encode() + b"\0")
            digest.update(bytes.fromhex(file_hash(item)))
    if not files:
        raise ValueError("empty result bundle")
    return digest.hexdigest()


def check_revision(root, revision):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=root, text=True).strip()

    if git("rev-parse", "HEAD") != revision or git("status", "--porcelain", "--untracked-files=all"):
        raise ValueError("measurement requires a clean checkout of the requested revision")


def build_identity(build):
    fields = ("source_sha", "bundle_id", "build_mode", "app_hash", "fixture_digest",
              "mock_revision", "signing_mode", "xcode", "rust")
    if (not isinstance(build, dict) or build.get("bundle_id") != BUNDLE_ID
            or build.get("build_mode") != "release"):
        raise ValueError("unexpected release build identity")
    for field in fields:
        if not isinstance(build.get(field), str) or not build[field].strip():
            raise ValueError(f"missing build field {field}")
    COMPARATOR["check_build_hashes"](build)
    return {field: build[field] for field in fields}


def installed_app_hash(app: Path) -> str:
    info = plistlib.loads((app / "Info.plist").read_bytes())
    if not isinstance(info, dict):
        raise ValueError("unexpected application identity")
    executable = info.get("CFBundleExecutable")
    if (info.get("CFBundleIdentifier") != BUNDLE_ID or not isinstance(executable, str)
            or not executable or Path(executable).name != executable):
        raise ValueError("unexpected application identity")
    binary = app / executable
    if binary.is_symlink() or not binary.is_file():
        raise ValueError("missing application executable")
    return file_hash(binary)


def simulator_app_hash(udid: str) -> str:
    if not isinstance(udid, str) or str(UUID(udid)) != udid.lower():
        raise ValueError("expected an explicit simulator UUID")
    output = subprocess.check_output(
        ["xcrun", "simctl", "get_app_container", udid, BUNDLE_ID, "app"], text=True)
    paths = output.splitlines()
    if len(paths) != 1 or not Path(paths[0]).is_absolute():
        raise ValueError("expected one absolute simulator application path")
    return installed_app_hash(Path(paths[0]))


def check_build(root, revision, app):
    build = build_identity(measurement_json(Path(f"{app}.build.json").read_bytes()))
    fixture = (root / "tests/fixtures/performance/v1.json").read_bytes()
    required = dict(source_sha=revision,
                    app_hash=installed_app_hash(app),
                    fixture_digest=hashlib.sha256(fixture).hexdigest())
    if any(build[k] != v for k, v in required.items()):
        raise ValueError("application or fixture does not match build record")
    # A matching executable digest also identifies an ad hoc Simulator build.
    info = plistlib.loads((app / "Info.plist").read_bytes())
    if info.get("CFBundleSupportedPlatforms") != ["iPhoneOS"]:
        raise ValueError("expected an iPhoneOS device build")
    requirement = f'anchor apple generic and identifier "{BUNDLE_ID}"'
    if subprocess.call(["/usr/bin/codesign", "--verify", "--strict", "--deep",
                        "-R", requirement, str(app.resolve())]) != 0:
        raise ValueError("invalid application signature")
    return build, measurement_json(fixture)


def check_mocks(runner, build):
    if runner.mock_revision() != build["mock_revision"]:
        raise ValueError("running mocks do not match the pinned build")


def _measurement_records(attachments, invocation, manifest, scenario, phases):
    if not isinstance(invocation, str) or str(UUID(invocation)) != invocation.lower():
        raise ValueError("invalid measurement invocation UUID")
    scenarios = manifest.get("scenarios") if isinstance(manifest, dict) else None
    workload = scenarios.get(scenario) if isinstance(scenarios, dict) else None
    counts = {"items", "chunks", "interval_ms", "batch", "files", "changed_lines",
              "answer_delay_ms", "load_delay_ms", "bytes"}
    if (not isinstance(workload, dict) or workload.keys() != counts | {"digest"}
            or type(manifest.get("version")) is not int or manifest["version"] != 1
            or not isinstance(workload["digest"], str)
            or not re.fullmatch(r"[0-9a-f]{64}", workload["digest"])
            or workload["load_delay_ms"] != (500 if scenario == "load-delay" else 0)
            or workload["answer_delay_ms"] != (500 if scenario == "answer-delay" else 0)
            or any(type(workload[k]) is not int or workload[k] < 0 for k in counts)):
        raise ValueError("invalid measurement manifest")

    receipt = f"workload-{scenario}-{invocation}.json"
    pending = {receipt, *(f"{invocation}-{phase}-seconds.json" for phase in phases)}
    records = {}
    for name, data in attachments:
        if not isinstance(name, str) or name not in pending or not isinstance(data, bytes):
            raise ValueError("unexpected, repeated or invalid measurement attachment")
        pending.remove(name)
        records[name] = measurement_json(data)
    if pending:
        raise ValueError("missing measurement attachment")

    request = dict(version=1, scenario=scenario, invocation=invocation)
    evidence = records[receipt]
    # Python equality alone accepts booleans and floats in integer fields.
    if (evidence != dict(request=request, workload=workload)
            or type(evidence["request"]["version"]) is not int
            or any(type(evidence["workload"][k]) is not int for k in counts)):
        raise ValueError("measurement receipt differs from requested workload")

    seconds = {}
    for phase, fields in phases.items():
        events = records[f"{invocation}-{phase}-seconds.json"]
        if (not isinstance(events, dict) or events.keys() != fields
                or not all(COMPARATOR["number"](value) for value in events.values())):
            raise ValueError(f"invalid measurements for {phase}")
        seconds[phase] = events
    return seconds


def parse_launch_attachments(attachments, invocations, manifest):
    """Validate every callback in reset order and return only the retained launch."""
    if (not isinstance(invocations, (list, tuple)) or not invocations
            or any(not isinstance(item, str) for item in invocations)
            or len({item.lower() for item in invocations}) != len(invocations)):
        raise ValueError("expected distinct launch invocations in callback order")

    pending = {}
    for name, data in attachments:
        if not isinstance(name, str) or name in pending:
            raise ValueError("invalid or repeated launch attachment")
        pending[name] = data

    # XCTest can discard the first install and retain a process relaunch.
    for index, invocation in enumerate(invocations):
        phase = "launch-first-install" if index == 0 else "launch-process-relaunch"
        fields = {"settings", "connect", "resume"}
        if index < len(invocations) - 1:
            phase += "-warmup"
            fields = {"settings"}
        names = (f"workload-seeded-{invocation}.json", f"{invocation}-{phase}-seconds.json")
        pair = [(name, pending.pop(name)) for name in names if name in pending]
        seconds = _measurement_records(pair, invocation, manifest, "seeded", {phase: fields})
    if pending:
        raise ValueError("unexpected launch attachment")
    return seconds


def parse_replay_attachments(attachments, invocation, manifest, *, scenario="seeded"):
    if scenario not in ("seeded", "load-delay", *FIXTURES["HISTORIES"]):
        raise ValueError("unexpected replay scenario")
    fields = {"question", "completed-tool", "answer", "ready"}
    if scenario in FIXTURES["HISTORIES"]:
        fields.add("complete")
    seconds = _measurement_records(attachments, invocation, manifest, scenario,
                                   {"server-load": fields, "retained-reopen": fields})
    for events in seconds.values():
        complete = events.get("complete", events["answer"])
        if not events["question"] <= events["completed-tool"] <= events["answer"] <= complete:
            raise ValueError("invalid replay order")
    return seconds


def parse_stream_attachments(attachments, invocation, manifest, *, scenario="seeded"):
    if scenario not in ("seeded", "answer-delay", *FIXTURES["CADENCES"]):
        raise ValueError("unexpected stream scenario")
    phases = {"stream": {"local-echo", "first-answer", "completion"}}
    if scenario not in FIXTURES["CADENCES"]:
        phases["stop"] = {"recovery"}
    seconds = _measurement_records(attachments, invocation, manifest, scenario, phases)
    events = seconds["stream"]
    if not events["local-echo"] <= events["first-answer"] <= events["completion"]:
        raise ValueError("invalid stream order")
    return seconds


def parse_recovery_attachments(attachments, invocation, manifest, *, mode):
    """Retry, readiness and probe durations have independent start times."""
    if mode not in ("close", "silent", "resume"):
        raise ValueError("unexpected recovery mode")
    fields = {"ready", "probe"}
    if mode != "resume":
        fields.add("first-retry")
    return _measurement_records(attachments, invocation, manifest, "recovery",
                                {f"recovery-{mode}": fields})


def parse_code_attachments(attachments, invocation, manifest):
    """Cold open, reopen, send and diff durations each have their own start."""
    fields = {"cold-content", "cold-ready", "cached", "fresh", "ready",
              "echo", "first-answer", "complete", "diff"}
    seconds = _measurement_records(attachments, invocation, manifest, "code-diff", {"code": fields})
    workload = manifest["scenarios"]["code-diff"]
    if workload["files"] != 100 or workload["changed_lines"] != 2000:
        raise ValueError("unexpected Code diff size")

    events = seconds["code"]
    if events["cold-content"] > events["cold-ready"]:
        raise ValueError("invalid Code cold open order")
    if not events["cached"] < events["fresh"] <= events["ready"]:
        raise ValueError("invalid Code reopen order")
    if not events["echo"] <= events["first-answer"] <= events["complete"]:
        raise ValueError("invalid Code send order")
    return seconds


def parse_picker_attachments(attachments, invocation, manifest, *, mode):
    """Each selection starts its own interval against the pinned v1 inputs."""
    if mode == "image":
        fields = {f"cycle-{i}" for i in range(1, 11)}
    elif mode == "tray":
        fields = {f"file-{i}" for i in range(1, 7)}
    else:
        raise ValueError("unexpected picker mode")

    phase = f"picker-{mode}"
    input_name = f"{invocation}-{phase}-input.json"
    inputs = []
    records = []
    for name, data in attachments:
        if name == input_name:
            inputs.append(data)
        else:
            records.append((name, data))
    if len(inputs) != 1 or not isinstance(inputs[0], bytes):
        raise ValueError("expected one picker input attachment")
    seconds = _measurement_records(records, invocation, manifest, "seeded", {phase: fields})

    # Sorted JSON preserves array order and distinguishes 4096 from 4096.0.
    pinned = FIXTURES["attachment_metadata"]()
    if json.dumps(manifest.get("attachments"), sort_keys=True) != json.dumps(pinned, sort_keys=True):
        raise ValueError("picker manifest differs from generated inputs")
    if json.dumps(measurement_json(inputs[0]), sort_keys=True) != json.dumps(pinned[mode], sort_keys=True):
        raise ValueError("picker input differs from manifest")
    return seconds


def simulator_intervals(case, scenario, attachments, invocation, manifest):
    """Decode ordinary Simulator timings, keeping calibration controls separate."""
    if scenario in ("load-delay", "answer-delay"):
        raise ValueError("unexpected Simulator calibration control")
    return _simulator_intervals(case, scenario, attachments, invocation, manifest)


def check_reset_receipts(records, receipts):
    """Match controller responses to ordered XCTest receipts, including warm-ups."""
    expected = []
    for name, data in records:
        if name.startswith("workload-"):
            evidence = measurement_json(data)
            if (not isinstance(evidence, dict) or not isinstance(evidence.get("request"), dict)
                    or not isinstance(evidence.get("workload"), dict)):
                raise ValueError("invalid XCTest workload receipt")
            expected.append(evidence["request"] | evidence["workload"] | {"ready": True})
    if not expected or json.dumps(receipts, sort_keys=True) != json.dumps(expected, sort_keys=True):
        raise ValueError("controller resets differ from ordered XCTest receipts")


def simulator_timings(case, attachments, manifest, scenario, *, reset_receipts=None):
    """Receipt order preserves XCTest's discarded callbacks before the retained launch."""
    records = list(attachments)
    callbacks = []
    for name, _ in records:
        if not isinstance(name, str):
            raise ValueError("invalid Simulator attachment name")
        receipt = re.fullmatch(r"workload-[a-z0-9-]+-([0-9A-Fa-f-]{36})\.json", name)
        if receipt:
            callbacks.append(receipt[1])

    if case == "CoreMeasurements/testLaunchAndConnect":
        if scenario != "seeded":
            raise ValueError("unexpected launch workload")
        scenario = "first-install" if len(callbacks) == 1 else "process-relaunch"
        invocation = callbacks
    else:
        if len(callbacks) != 1:
            raise ValueError("expected one Simulator workload receipt")
        invocation = callbacks[0]

    intervals = _simulator_intervals(case, scenario, records, invocation, manifest)
    if reset_receipts is not None:
        check_reset_receipts(records, reset_receipts)
    return dict(invocation=callbacks[-1], scenario=scenario, intervals=intervals)


def _simulator_intervals(case, scenario, attachments, invocation, manifest):
    FIXTURES["validate"](manifest)
    args = attachments, invocation, manifest
    if case == "CoreMeasurements/testLaunchAndConnect":
        phases = parse_launch_attachments(*args)
        if f"launch-{scenario}" not in phases:
            raise ValueError("retained launch differs from requested scenario")
    elif case == "CoreMeasurements/testStreamAndStop":
        phases = parse_stream_attachments(*args, scenario=scenario)
    elif case == "CoreMeasurements/testReplayAndWarmOpen":
        phases = parse_replay_attachments(*args, scenario=scenario)
    elif case == "WorkloadTests/testRecovery":
        phases = parse_recovery_attachments(*args, mode=scenario)
    elif case == "WorkloadTests/testAttachments":
        phases = parse_picker_attachments(*args, mode=scenario)
    elif case == "WorkloadTests/testCode" and scenario == "code-diff":
        phases = parse_code_attachments(*args)
    else:
        raise ValueError("unknown Simulator method or scenario")
    intervals = [
        dict(metric=f"{phase}.{field}", unit="s", value=value)
        for phase, events in phases.items()
        for field, value in sorted(events.items())
    ]
    ordinary = {"load-delay": "seeded", "answer-delay": "seeded"}.get(scenario, scenario)
    check_intervals(intervals, manifest["simulator_intervals"][case][ordinary])
    return intervals


def simulator_case(row, attachments, invocation, manifest, used_callbacks):
    """Construct a case from exported evidence. Share used_callbacks across bundles."""
    if (not isinstance(row, dict)
            or row.keys() != {"case", "scenario", "iteration", "warmup", "status"}
            or row["status"] != "passed" or type(row["iteration"]) is not int
            or row["iteration"] < 0 or row["warmup"] is not (row["iteration"] == 0)):
        raise ValueError("invalid Simulator result")
    intervals = simulator_intervals(row["case"], row["scenario"], attachments, invocation, manifest)
    callbacks = [invocation] if isinstance(invocation, str) else invocation
    ids = set(map(UUID, callbacks))
    if ids & used_callbacks:
        raise ValueError("reused Simulator callback")
    used_callbacks.update(ids)
    return dict(row, invocation=callbacks[-1], intervals=intervals)


def simulator_cases(rows, groups, manifest, used_callbacks):
    """Validate a single pass per method before reserving any callback IDs."""
    if not isinstance(rows, list) or not all(isinstance(row, dict) for row in rows):
        raise ValueError("invalid Simulator results")
    cases = [row.get("case") for row in rows]
    check_case_names(cases)
    if not isinstance(groups, dict) or groups.keys() != set(cases):
        raise ValueError("Simulator attachments differ from results")
    pending = used_callbacks.copy()
    results = []
    for original in rows:
        row = original.copy()
        invocation = row.pop("invocation", None)
        pairs = groups[row["case"]]
        if row["case"] == "CoreMeasurements/testLaunchAndConnect":
            receipts = [name for name, _ in pairs if name.startswith("workload-")]
            if (not isinstance(invocation, (list, tuple))
                    or receipts != [f"workload-seeded-{uid}.json" for uid in invocation]):
                raise ValueError("launch receipts differ from reset order")
        results.append(simulator_case(row, pairs, invocation, manifest, pending))
    used_callbacks.update(pending)
    return results


def required_intervals(manifest, expected):
    metrics = FIXTURES["calibrated_metrics"](manifest)
    if manifest.keys() == {"metrics"} and set(expected) == FIXTURES["simulator_intervals"]().keys():
        raise ValueError("full device collection requires the calibrated v1 fixture")
    required = {}
    for (case, scenario, metric), spec in FIXTURES["metric_index"](metrics).items():
        required.setdefault((case, scenario), {})[metric] = spec["unit"]
    if {case for case, _ in required} != set(expected):
        raise ValueError("manifest metrics do not match performance cases")
    return required


def check_intervals(intervals, required):
    if not isinstance(intervals, list):
        raise ValueError("missing intervals")
    pending = required.copy()
    values = {}
    for interval in intervals:
        if not isinstance(interval, dict) or interval.keys() != {"metric", "unit", "value"}:
            raise ValueError("invalid interval fields")
        metric = interval["metric"]
        if (not isinstance(metric, str) or metric not in pending
                or interval["unit"] != pending.pop(metric)
                or not COMPARATOR["number"](interval["value"])):
            raise ValueError("unexpected, repeated or invalid interval")
        values[metric] = interval["value"]
    if pending:
        raise ValueError("incomplete interval set")
    return values


class FailedCases(ValueError):
    def __init__(self, rows):
        super().__init__("unsuccessful case")
        self.rows = rows


def unavailable_readings(row, metrics):
    """Keep only declared names and fixed reasons in the local failure log."""
    if "unavailable" not in row:
        return {}
    missing = row["unavailable"]
    if (not isinstance(missing, dict) or not missing or not missing.keys() <= metrics.keys()
            or any(reason not in ("missing-trace", "unsupported") for reason in missing.values())):
        raise ValueError("invalid unavailable observations")
    intervals = row.get("intervals", [])
    if (not isinstance(intervals, list)
            or any(not isinstance(item, dict) or not isinstance(item.get("metric"), str)
                   or item["metric"] in missing for item in intervals)):
        raise ValueError("conflicting unavailable observations")
    return missing


def capture_cases(summary, manifest):
    """Join separately measured phone fields to this bundle's successful invocations."""
    cases = summary.get("cases")
    if summary["scheme"] != "GoosePerformance" or "phone_observations" not in manifest:
        if "phone_observations" in summary:
            raise ValueError("unexpected phone observations")
        return cases
    readings = summary.get("phone_observations", [])
    if not isinstance(readings, list) or not isinstance(cases, list):
        raise ValueError("missing case or phone inventory")
    pending = {}
    for reading in readings:
        if not isinstance(reading, dict) or not isinstance(reading.get("invocation"), str):
            raise ValueError("missing phone observation identity")
        uid = UUID(reading["invocation"])
        if uid in pending or reading.get("run") != summary["run"]:
            raise ValueError("repeated or unrelated phone observation")
        pending[uid] = reading

    results = []
    for case in cases:
        if not isinstance(case, dict) or not isinstance(case.get("invocation"), str):
            raise ValueError("missing case identity")
        name, mode = case.get("case"), case.get("scenario")
        if not isinstance(name, str) or not isinstance(mode, str):
            raise ValueError("missing case or scenario")
        fields = manifest["phone_observations"].get(name, {}).get(mode)
        if not fields or case.get("status") != "passed":
            results.append(case)
            continue
        reading = pending.pop(UUID(case["invocation"]), None)
        if (reading is None or type(reading.get("iteration")) is not int
                or type(reading.get("warmup")) is not bool
                or any(reading.get(k) != case.get(k) for k in ("case", "scenario", "iteration", "warmup"))):
            raise ValueError("missing or mismatched phone observation")
        # Companion measurements cannot stand in for XCTest intervals or vice versa.
        native = manifest["simulator_intervals"][name].get(mode, {})
        check_intervals(case.get("intervals"), native)
        if "unavailable" in case:
            raise ValueError("unexpected unavailable field in XCTest data")
        missing = unavailable_readings(reading, fields)
        measured = reading.get("intervals", [])
        check_intervals(measured, {k: unit for k, unit in fields.items() if k not in missing})
        result = dict(case, intervals=case["intervals"] + measured)
        if missing:
            result["unavailable"] = missing
        results.append(result)
    if pending:
        raise ValueError("unmatched phone observations")
    return results


def check_cases(cases, expected, iterations, used, required=None):
    scenarios = required if required is not None else {(case, None) for case in expected}
    first = 0 if required is not None else 1
    pending = {(key, i) for key in scenarios for i in range(first, iterations + 1)}
    if not isinstance(cases, list) or not pending:
        raise ValueError("missing case inventory")
    failures = []
    readings = []
    for row in cases:
        if not isinstance(row, dict) or row.get("status") not in ("passed", "failed", "timeout", "skipped"):
            raise ValueError("unknown case outcome")
        case, iteration = row.get("case"), row.get("iteration")
        scenario = row.get("scenario") if required is not None else None
        key = case, scenario
        if (not isinstance(case, str) or type(iteration) is not int
                or (required is not None and not isinstance(scenario, str))
                or (key, iteration) not in pending or row.get("warmup") is not (iteration == 0)):
            raise ValueError("unexpected or repeated measurement")
        pending.remove((key, iteration))
        status = row["status"]
        metrics = required[key] if required is not None else {}
        missing = unavailable_readings(row, metrics)
        if status == "passed":
            if row.get("failure") is not None:
                raise ValueError("passing case reported a failure")
            if missing:
                # XCTest can pass while a companion instrument has no trace.
                remaining = {name: unit for name, unit in metrics.items() if name not in missing}
                check_intervals(row.get("intervals", []), remaining)
                status = "failed"
            elif required is not None:
                values = check_intervals(row.get("intervals"), metrics)
                readings.append((key, iteration, values, required[key]))
                # A duplicated action invalidates recovery even if XCTest passed.
                if FIXTURES["duplicated_action"](case, scenario, values):
                    status = "failed"
        if not isinstance(row.get("invocation"), str):
            raise ValueError("missing invocation UUID")
        invocation = UUID(row["invocation"])
        if invocation in used:
            raise ValueError("repeated invocation")
        used.add(invocation)
        if status != "passed":
            if status == "failed" and row.get("failure") == "timeout":
                status = "timeout"
            diagnostic = dict(case=case, scenario=scenario, iteration=iteration,
                              invocation=str(invocation), warmup=row["warmup"], status=status,
                              metrics=metrics)
            if missing:
                diagnostic["unavailable"] = missing
            failures.append(diagnostic)
    if failures:
        raise FailedCases(failures)
    if pending:
        raise ValueError("incomplete measurement set")
    if readings:
        FIXTURES["check_phone_observations"](readings)


def check_case_names(names):
    if (not isinstance(names, list) or not names
            or any(not isinstance(name, str) or not name.strip() for name in names)
            or len(names) != len(set(names))):
        raise ValueError("invalid expected cases")


def check_expected(expected, manifest):
    for scheme, _, _ in RUNS:
        check_case_names(expected.get(scheme))
    if "simulator_intervals" in manifest and set(expected["GooseUITests"]) != FIXTURES["functional_cases"]().keys():
        raise ValueError("unexpected functional inventory")


def check_xctest_verdict(summary, tests, cases, udid):
    check_case_names(cases)
    counts = dict(totalTestCount=len(cases), passedTests=len(cases), failedTests=0, skippedTests=0, expectedFailures=0)
    if (not isinstance(summary, dict) or summary.get("result") != "Passed"
            or any(type(summary.get(k)) is not int or summary[k] != v for k, v in counts.items())):
        raise ValueError("expected all XCTest methods to pass without skips or failures")
    configs = summary.get("devicesAndConfigurations")
    if not isinstance(configs, list) or len(configs) != 1 or not isinstance(configs[0], dict):
        raise ValueError("expected one XCTest configuration")
    config = configs[0]
    for field, expected in counts.items():
        if field in config and (type(config[field]) is not int or config[field] != expected):
            raise ValueError(f"XCTest configuration disagrees with summary on {field}")
    device = config.get("device")
    if (not isinstance(device, dict) or not isinstance(device.get("deviceId"), str)
            or device["deviceId"].lower() != udid.lower()):
        raise ValueError("wrong device in XCTest summary")

    if not isinstance(tests, dict):
        raise ValueError("missing XCTest details")
    if "devices" in tests:
        devices = tests["devices"]
        if (not isinstance(devices, list) or len(devices) != 1 or not isinstance(devices[0], dict)
                or not isinstance(devices[0].get("deviceId"), str)
                or devices[0]["deviceId"].lower() != udid.lower()):
            raise ValueError("wrong device in XCTest details")

    def methods(nodes, target=None, inside_case=False):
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
                identifier = node.get("nodeIdentifier")
                if (inside_case or target != "GooseUITests" or node.get("result") != "Passed"
                        or not isinstance(identifier, str)):
                    raise ValueError("invalid XCTest method")
                yield identifier
            parent = node.get("name") if kind in ("Unit test bundle", "UI test bundle") else target
            yield from methods(node.get("children", []), parent, inside_case or kind == "Test Case")

    if sorted(methods(tests.get("testNodes"))) != sorted(f"{case}()" for case in cases):
        raise ValueError("XCTest methods differ from expected inventory")


def check_xctest_times(summary, started_ns, completed_ns):
    start, finish = summary.get("startTime"), summary.get("finishTime")
    if (type(start) not in (int, float) or type(finish) not in (int, float)
            or not started_ns / 1e9 <= start <= finish <= completed_ns / 1e9):
        raise ValueError("XCTest times outside this capture")


def read_xctest_views(bundle):
    def view(name):
        data = subprocess.check_output([
            "xcrun", "xcresulttool", "get", "test-results", name, "--path", str(bundle)
        ])
        return measurement_json(data)

    return view("summary"), view("tests")


def exported_attachment_groups(folder, cases):
    """Keep every logical attachment in its original method, including duplicates."""
    check_case_names(cases)
    remaining = {f"{case}()": case for case in cases}
    manifest = folder / "manifest.json"
    if folder.is_symlink() or manifest.is_symlink() or not manifest.is_file():
        raise ValueError("missing attachment manifest")
    groups = measurement_json(manifest.read_bytes())
    if not isinstance(groups, list):
        raise ValueError("invalid attachment manifest")
    result = {}
    paths = set()
    for group in groups:
        if (not isinstance(group, dict) or not isinstance(group.get("attachments"), list)
                or not isinstance(group.get("testIdentifier"), str)):
            raise ValueError("invalid attachment group")
        case = remaining.pop(group["testIdentifier"], None)
        if case is None:
            raise ValueError("unexpected or repeated attachment group")
        result[case] = _attachment_pairs(folder, case, group["attachments"], paths)
    if remaining:
        raise ValueError("missing attachment group")
    return result


def _attachment_pairs(folder, case, entries, paths):
    pairs = []
    receipt_times = {}
    for entry in entries:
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


def export_attachment_groups(bundle, cases):
    with tempfile.TemporaryDirectory() as parent:
        folder = Path(parent) / "attachments"
        # Xcode prints local paths here. Keep stdout reserved for the JSON summary.
        subprocess.run(["xcrun", "xcresulttool", "export", "attachments",
                        "--path", str(bundle), "--output-path", str(folder)],
                       check=True, stdout=subprocess.DEVNULL)
        return exported_attachment_groups(folder, cases)


@contextmanager
def verified_bundle_copy(bundle, digest):
    # Xcode 27.2 can create database.sqlite3 on its first summary read.
    # Never let the tool index the retained evidence.
    with tempfile.TemporaryDirectory() as scratch:
        copy = Path(scratch) / bundle.name
        shutil.copytree(bundle, copy, symlinks=True)
        if bundle_hash(copy) != digest:
            raise ValueError("copied bundle does not match capture")
        index = copy / "database.sqlite3"
        indexed = index.exists()
        yield copy
        if not indexed and index.is_file() and not index.is_symlink():
            index.rename(Path(scratch) / index.name)
        if bundle_hash(copy) != digest or bundle_hash(bundle) != digest:
            raise ValueError("bundle changed while extracting results")


def read_bundle(bundle, read_summary):
    digest = bundle_hash(bundle)
    with verified_bundle_copy(bundle, digest) as copy:
        summary = read_summary(copy)
    if not isinstance(summary, dict):
        raise ValueError("missing test summary")
    return digest, summary


def require_success(operation, code):
    if type(code) is not int or code != 0:
        raise ValueError(f"{operation} requires a successful exit code")


def replay_video_hash(bundle):
    video = bundle.parent / "replay.mp4"
    if video.is_symlink() or not video.is_file() or not video.stat().st_size:
        raise ValueError("missing replay video")
    return file_hash(video)


def check_simulator_capture(bundle, record, udid, fixture):
    if (not isinstance(record, dict) or record.get("scheme") != "GoosePerformance"
            or record.get("destination") != "iOS Simulator"
            or record.get("simulator_key") != hashlib.sha256(UUID(udid).bytes).hexdigest()
            or record.get("fixture_digest") != hashlib.sha256(fixture).hexdigest()
            or any(type(record.get(k)) is not int for k in ("started_ns", "completed_ns"))
            or not 0 < record["started_ns"] <= record["completed_ns"]
            or record.get("bundle_digest") != bundle_hash(bundle)):
        raise ValueError("incompatible Simulator capture")
    require_success("GoosePerformance", record.get("exit_code"))
    if "reset_receipts" in record and not isinstance(record["reset_receipts"], list):
        raise ValueError("invalid controller reset evidence")
    if "replay_video_digest" in record and record["replay_video_digest"] != replay_video_hash(bundle):
        raise ValueError("replay video digest mismatch")


def read_simulator_bundle(bundle, record, udid, fixture, cases, rows, used_callbacks):
    """Replay a retained Simulator performance bundle against independent reset records."""
    check_simulator_capture(bundle, record, udid, fixture)
    if "case" in record or "requested_scenario" in record:
        if (cases != [record.get("case")] or not isinstance(rows, list) or len(rows) != 1
                or not isinstance(rows[0], dict)):
            raise ValueError("focused Simulator method mismatch")
        scenario = "seeded" if cases[0] == "CoreMeasurements/testLaunchAndConnect" else rows[0].get("scenario")
        if record.get("requested_scenario") != scenario:
            raise ValueError("focused Simulator scenario mismatch")
    with verified_bundle_copy(bundle, record["bundle_digest"]) as copy:
        summary, tests = read_xctest_views(copy)
        check_xctest_verdict(summary, tests, cases, udid)
        check_xctest_times(summary, record["started_ns"], record["completed_ns"])
        groups = export_attachment_groups(copy, cases)
    if "reset_receipts" in record:
        if len(cases) != 1:
            raise ValueError("expected one method for controller reset evidence")
        check_reset_receipts(groups[cases[0]], record["reset_receipts"])
    return simulator_cases(rows, groups, measurement_json(fixture), used_callbacks)


def verify_capture(out, build, device, fixture, expected, read_summary):
    """Recheck retained results against independently supplied build and case evidence."""
    build = build_identity(build)
    data = fixture.read_bytes()
    if hashlib.sha256(data).hexdigest() != build["fixture_digest"]:
        raise ValueError("fixture differs from measured build")
    manifest = measurement_json(data)
    check_expected(expected, manifest)
    required = required_intervals(manifest, expected["GoosePerformance"])
    used = set()
    installed = None
    previous_end = 0
    sets = []
    for scheme, label, iterations in RUNS:
        path = out / f"{label}.json"
        if path.is_symlink() or not path.is_file():
            raise ValueError("missing capture record")
        record = measurement_json(path.read_bytes())
        bundle = out / f"{label}.xcresult"
        digest, summary = read_bundle(bundle, read_summary)
        identity = build.copy()
        identity.update(scheme=scheme, device=device, expected=expected[scheme],
                        iterations=iterations, bundle_digest=digest)
        if not isinstance(record, dict) or any(record.get(k) != v for k, v in identity.items()):
            raise ValueError("capture does not match the requested build or scheme")
        require_success("install", record.get("install_exit_code"))
        require_success(scheme, record.get("exit_code"))
        if any(type(record.get(field)) is not int for field in
               ("iterations", "installed_ns", "started_ns", "completed_ns")):
            raise ValueError("invalid capture metadata")
        if installed is None:
            installed = record["installed_ns"]
        if (installed <= 0 or record["installed_ns"] != installed
                or not max(installed, previous_end) <= record["started_ns"] <= record["completed_ns"]):
            raise ValueError("inconsistent installation or capture times")
        previous_end = record["completed_ns"]
        if (not isinstance(record.get("run"), str) or type(summary.get("started_ns")) is not int
                or any(summary.get(k) != record[k] for k in ("run", "scheme", "device", "started_ns"))):
            raise ValueError("unrelated bundle summary")
        run = UUID(record["run"])
        if run in used:
            raise ValueError("repeated run")
        used.add(run)
        cases = capture_cases(summary, manifest)
        check_cases(cases, expected[scheme], iterations, used,
                    required if scheme == "GoosePerformance" else None)
        check_xctest_verdict(summary.get("xctest_summary"), summary.get("xctest_tests"),
                             expected[scheme], device)
        check_xctest_times(summary["xctest_summary"], record["started_ns"], record["completed_ns"])
        if scheme == "GoosePerformance":
            sets.append((record, cases))
    return len(data), sets


def _sample_bytes(out, build, device, fixture, expected, read_summary, observations, *,
                   device_model, os_version, symbols):
    fixture_bytes, sets = verify_capture(out, build, device, fixture, expected, read_summary)
    if not isinstance(observations, dict):
        raise ValueError("expected observations keyed by invocation")
    remaining = observations.copy()
    samples = []
    device_key = hashlib.sha256(device.encode()).hexdigest()
    for n, (record, cases) in enumerate(sets, start=1):
        common = {k: record[k] for k in ("source_sha", "app_hash", "build_mode", "scheme",
                                         "xcode", "rust", "mock_revision", "fixture_digest", "run")}
        common.update(set=n, trace=record["bundle_digest"], device_key=device_key,
                      device_model=device_model, os=os_version, symbols=symbols,
                      fixture_bytes=fixture_bytes)
        for case in cases:
            observed = remaining.pop(case["invocation"], None)
            if not isinstance(observed, dict):
                raise ValueError("missing invocation observations")
            methods = observed.get("methods")
            if not isinstance(methods, dict) or methods.keys() != {i["metric"] for i in case["intervals"]}:
                raise ValueError("observation methods do not match measured intervals")
            context = {k: case[k] for k in ("case", "scenario", "iteration", "warmup", "invocation")}
            context.update({k: observed.get(k) for k in ("cadence", "route", "cache", "power", "thermal")})
            if COMPARATOR["energy_window"](case["case"], case["scenario"]):
                context["brightness"] = observed.get("brightness")
            for interval in case["intervals"]:
                samples.append(common | context | interval | {
                    "method": methods[interval["metric"]], "pass": True, "failure": None,
                })
    if remaining:
        raise ValueError("unexpected invocation observations")
    # verify_capture already checked each set against the pinned metric
    # inventory. Also require the combined observations to compare to self.
    control = COMPARATOR["compare"](samples, samples, control=True)
    if any(group["absolute_change"] != 0 for group in control["groups"]):
        raise ValueError("reference control requires comparable observations for every metric")
    # Sidecars are local. A reference may leave the machine, so reject
    # accidental identifiers even when both sets use the same label.
    destination = device.casefold()
    for row in samples:
        for value in row.values():
            if not isinstance(value, str):
                continue
            if destination in value.casefold() or "://" in value or re.search(r":\d{1,5}\b", value):
                raise ValueError("reference contains a device identifier or endpoint")
        if not re.fullmatch(r"[A-Za-z][A-Za-z0-9 _-]*", row["route"]):
            raise ValueError("expected a route class")
        if "/" in row["symbols"] or "\\" in row["symbols"]:
            raise ValueError("expected a symbols label")
    return b"".join((json.dumps(row, allow_nan=False, sort_keys=True) + "\n").encode()
                    for row in samples)


def export_samples(out, build, device, fixture, expected, read_summary, observations, *,
                   device_model, os_version, symbols):
    """Export complete verified sets for local comparison using per-invocation observations."""
    data = _sample_bytes(out, build, device, fixture, expected, read_summary, observations,
                         device_model=device_model, os_version=os_version, symbols=symbols)
    path = out / "samples.jsonl"
    with path.open("xb") as target:
        target.write(data)
    return path


def verify_samples(out, build, device, fixture, expected, read_summary, observations, *,
                   device_model, os_version, symbols, expected_digest):
    """Check the retained export against a trusted SHA-256 and fresh bundle reads."""
    path = out / "samples.jsonl"
    if path.is_symlink() or not path.is_file():
        raise ValueError("missing or linked samples")
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != expected_digest:
        raise ValueError("sample digest mismatch")
    rebuilt = _sample_bytes(out, build, device, fixture, expected, read_summary, observations,
                            device_model=device_model, os_version=os_version, symbols=symbols)
    if data != rebuilt:
        raise ValueError("samples differ from verified capture")
    return path


def collect(revision: str, app: Path, device: str, out: Path, *, runner, root: Path, expected) -> Path:
    """Require three fresh runner results and retain local bundle identity records."""
    check_revision(root, revision)
    build, manifest = check_build(root, revision, app)
    check_mocks(runner, build)
    check_expected(expected, manifest)
    required = required_intervals(manifest, expected["GoosePerformance"])
    if not device.strip() or out.exists() or out.is_symlink():
        raise ValueError("missing destination or reused output directory")
    out.mkdir(parents=True, mode=0o700)
    install_exit = runner.install(app, device)
    require_success("install", install_exit)
    installed_ns = time.time_ns()
    used = set()
    for scheme, label, iterations in RUNS:
        check_revision(root, revision)
        check_mocks(runner, build)
        if runner.installed_hash(device) != build["app_hash"]:
            raise ValueError("installed application changed")
        bundle = out / f"{label}.xcresult"
        if bundle.exists() or bundle.is_symlink():
            raise ValueError("reused result bundle")
        run = uuid4()
        if run in used:
            raise ValueError("reused run")
        used.add(run)
        start = time.time_ns()
        exit_code = runner.run(scheme, device, bundle, str(run), iterations)
        end = time.time_ns()
        digest, summary = read_bundle(bundle, runner.read_summary)
        started = summary.get("started_ns")
        if (summary.get("run") != str(run) or summary.get("scheme") != scheme
                or summary.get("device") != device or type(started) is not int
                or not start <= started <= end):
            raise ValueError("stale or unrelated result")
        check_mocks(runner, build)
        if runner.installed_hash(device) != build["app_hash"]:
            raise ValueError("runner replaced the measured application")
        check_revision(root, revision)
        try:
            check_cases(capture_cases(summary, manifest), expected[scheme], iterations, used,
                        required if scheme == "GoosePerformance" else None)
        except FailedCases as error:
            with (out / f"{label}.failures.jsonl").open("x", encoding="utf-8") as target:
                for row in error.rows:
                    diagnostic = dict(row, run=str(run), scheme=scheme, source_sha=revision,
                                      bundle_digest=digest)
                    target.write(json.dumps(diagnostic, sort_keys=True) + "\n")
            raise
        check_xctest_verdict(summary.get("xctest_summary"), summary.get("xctest_tests"),
                             expected[scheme], device)
        check_xctest_times(summary["xctest_summary"], started, end)
        # A failed command can still leave a complete, passing-looking bundle.
        # Check after case validation so genuine failure diagnostics survive.
        require_success(scheme, exit_code)
        record = dict(build, run=str(run), scheme=scheme, device=device,
                      install_exit_code=install_exit, exit_code=exit_code,
                      installed_ns=installed_ns, started_ns=started, completed_ns=end,
                      expected=expected[scheme],
                      bundle_digest=digest, iterations=iterations)
        with (out / f"{label}.json").open("x", encoding="utf-8") as target:
            json.dump(record, target, sort_keys=True)
    return out


def main(argv=None, *, root=Path(__file__).resolve().parents[1]):
    parser = argparse.ArgumentParser(description="Verify a retained iOS build without installation.")
    parser.add_argument("--check-app", action="store_true", required=True)
    parser.add_argument("--app", required=True, type=Path)
    parser.add_argument("--revision", required=True)
    args = parser.parse_args(argv)
    check_revision(root, args.revision)
    check_build(root, args.revision, args.app)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from error
