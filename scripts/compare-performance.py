"""Compare sanitized measurement records from independent runs."""

import argparse
import hashlib
import json
import re
import runpy
import sys
from collections import defaultdict
from fractions import Fraction
from pathlib import Path
from statistics import median
from uuid import UUID


FIXTURES = runpy.run_path(str(Path(__file__).with_name("performance-fixtures.py")))
IDENTITY = FIXTURES["IDENTITY"]
key = FIXTURES["key"]
number = FIXTURES["number"]
metric_index = FIXTURES["metric_index"]
BUILD = ("source_sha", "app_hash", "symbols")
INVOCATION_CONDITIONS = (
    "build_mode", "scheme", "device_model", "device_key", "os", "xcode", "rust",
    "mock_revision", "fixture_digest", "fixture_bytes",
)
CONDITIONS = (
    "unit", *INVOCATION_CONDITIONS, "cadence", "route", "cache", "power", "thermal", "method",
)


def _unique_object(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate measurement JSON key")
    return obj


def measurement_json(data):
    return json.loads(data, object_pairs_hook=_unique_object)


def check_build_hashes(row):
    for name, size in (("source_sha", 40), ("mock_revision", 40), ("app_hash", 64),
                       ("fixture_digest", 64)):
        if not re.fullmatch(rf"[a-f0-9]{{{size}}}", row[name]):
            raise ValueError(f"invalid {name}")


def validate(row):
    required = (*IDENTITY, *BUILD, *CONDITIONS, "run", "invocation", "set", "iteration",
                "warmup", "pass", "failure", "value", "trace")
    if not isinstance(row, dict) or set(required).difference(row):
        raise ValueError("incomplete interval")
    for name in (*IDENTITY, *BUILD, *CONDITIONS, "run", "invocation", "trace"):
        if name != "fixture_bytes" and not (isinstance(row[name], str) and row[name].strip()):
            raise ValueError(f"invalid {name}")
    check_build_hashes(row)
    for name in ("set", "iteration", "fixture_bytes"):
        if type(row[name]) is not int or row[name] < 0:
            raise ValueError(f"invalid {name}")
    if type(row["pass"]) is not bool or type(row["warmup"]) is not bool:
        raise ValueError("pass and warmup must be booleans")
    if row["pass"]:
        if row["failure"] is not None or not number(row["value"]):
            raise ValueError("invalid successful interval")
    elif not (isinstance(row["failure"], str) and row["failure"].strip()
              and (row["value"] is None or number(row["value"]))):
        raise ValueError("invalid failed interval")


def energy_window(case, scenario):
    return case == "WorkloadTests/testRecovery" and scenario in ("idle-window", "stream-window")


def check_phone_samples(samples, failed):
    """Pair windows within one input before calculating any per-metric median."""
    windows = defaultdict(dict)
    readings = []
    for invocation, rows in samples.items():
        first = rows[0]
        case, scenario = first["case"], first["scenario"]
        slot = first["set"], first["warmup"], first["iteration"]
        values = {row["metric"]: row["value"] for row in rows}
        if FIXTURES["duplicated_action"](case, scenario, values):
            failed.add(invocation)
        if energy_window(case, scenario):
            windows[slot][scenario] = invocation
        units = {row["metric"]: row["unit"] for row in rows}
        readings.append((invocation, ((case, scenario), slot, values, units)))

    for pair in windows.values():
        if len(pair) != 2:
            raise ValueError("missing paired energy window")
        if failed.intersection(pair.values()):
            failed.update(pair.values())
            continue
        rows = [row for uid in pair.values() for row in samples[uid]]
        if any(not number(row.get("brightness")) or row["brightness"] > 1 for row in rows):
            raise ValueError("expected energy window brightness between 0 and 1")
        shared = ("device_key", "device_model", "os", "build_mode", "route", "power", "brightness")
        conditions = {tuple(row[k] for k in shared) for row in rows}
        if len(conditions) != 1:
            raise ValueError("inconsistent energy window conditions")
    FIXTURES["check_phone_observations"](reading for uid, reading in readings if uid not in failed)


def index(rows):
    if not rows:
        raise ValueError("empty input")
    groups = defaultdict(dict)
    runs, invocations, slots = {}, {}, {}
    failed = set()
    phone = defaultdict(list)
    inventory = FIXTURES["phone_observations"]()
    for row in rows:
        validate(row)
        run, invocation = UUID(row["run"]), UUID(row["invocation"])
        slot = row["set"], row["warmup"], row["iteration"]
        if runs.setdefault(slot[0], run) != run:
            raise ValueError("multiple runs in one set")
        context = (row["set"], row["iteration"], row["case"], row["scenario"])
        identity = context, row["warmup"], tuple(row[field] for field in INVOCATION_CONDITIONS)
        if invocations.setdefault(invocation, identity) != identity:
            raise ValueError("inconsistent invocation identity")
        if slots.setdefault(context, invocation) != invocation:
            raise ValueError("different invocations for the same measurement slot")
        if not row["pass"]:
            failed.add(invocation)
        if row["scenario"] in inventory.get(row["case"], {}):
            phone[invocation].append(row)
        group = groups[key(row)]
        if slot in group:
            raise ValueError("repeated interval")
        group[slot] = row
    if len(set(runs.values())) != len(runs) or set(runs.values()) & invocations.keys():
        raise ValueError("overlapping run identities")
    if len({tuple(row[field] for field in BUILD) for row in rows}) != 1:
        raise ValueError("mixed build identities")
    check_phone_samples(phone, failed)
    by_scenario = {}
    for (case, scenario, _), group in groups.items():
        if by_scenario.setdefault((case, scenario), group.keys()) != group.keys():
            raise ValueError("missing metric within invocation")
        for slot, row in group.items():
            if row["pass"] and UUID(row["invocation"]) in failed:
                group[slot] = row | {"pass": False, "failure": "failed-invocation"}
    return groups, set(runs.values()) | invocations.keys()


def mixed_conditions(rows):
    return [field for field in CONDITIONS if len({row[field] for row in rows}) != 1]


def summary(rows, *, allow_failed=False):
    sets = defaultdict(list)
    failures = timeouts = 0
    for row in rows:
        if not row["pass"]:
            failures += 1
            timeouts += row["failure"] == "timeout"
        elif not row["warmup"]:
            sets[row["set"]].append(row["value"])
    values = [value for group in sets.values() for value in group]
    if not values and not allow_failed:
        raise ValueError("no successful measured intervals")
    mixed = mixed_conditions(rows)
    unit = None if "unit" in mixed else next(iter(rows))["unit"]
    counts = dict(count=len(values), failures=failures, timeouts=timeouts)
    if mixed or not values:
        return dict(unit=unit, median=None, range=None, variation=None, **counts)
    # Keep decimal readings exact through even medians and boundary comparisons.
    exact = [[Fraction(str(value)) for value in group] for group in sets.values()]
    medians = [median(group) for group in exact]
    return dict(median=median(value for group in exact for value in group),
                range=[float(v) if isinstance(v, Fraction) else v for v in (min(values), max(values))],
                unit=unit, **counts,
                variation=max(medians) - min(medians) if len(medians) >= 2 else None)


def compare_group(left, right, spec, *, allow_failed=False):
    if left.keys() != right.keys():
        raise ValueError("missing interval or different iteration sets")
    rows = [*left.values(), *right.values()]
    mismatches = mixed_conditions(rows)
    if spec and spec["unit"] != rows[0]["unit"] and "unit" not in mismatches:
        mismatches.append("unit")
    before = summary(left.values(), allow_failed=allow_failed)
    after = summary(right.values(), allow_failed=allow_failed)
    report = {field: rows[0][field] for field in IDENTITY}
    report["unit"] = before["unit"] if before["unit"] == after["unit"] else None
    for side, stats in (("reference", before), ("candidate", after)):
        report.update({f"{side}_{name}": float(value) if isinstance(value, Fraction) else value
                       for name, value in stats.items()})
    report.update(failures=before["failures"] + after["failures"],
                  timeouts=before["timeouts"] + after["timeouts"])
    if mismatches:
        return report | dict(status="incomparable", mismatches=mismatches,
                             absolute_change=None, percent_change=None)
    if before["median"] is None or after["median"] is None:
        return report | dict(status="no_successful_samples", absolute_change=None, percent_change=None)
    delta = after["median"] - before["median"]
    percent = 100.0 * (delta / before["median"]) if before["median"] else None
    status = "unclassified"
    if spec and before["variation"] is not None and (not allow_failed or after["variation"] is not None):
        threshold = before["variation"] + Fraction(str(spec["resolution"]))
        if abs(delta) <= threshold:
            status = "within_variation"
        elif (delta > 0) == (spec["direction"] == "higher"):
            status = "improved"
        else:
            status = "regressed"
    return report | dict(status=status, absolute_change=float(delta), percent_change=percent)


def scroll_hitch_ratios(groups):
    """Derive a diagnostic only after validating both metrics and their shared slots."""
    scope = ("CoreMeasurements/testStreamAndStop", "seeded")
    times = groups.get((*scope, "scroll.hitch-time"))
    if not times:
        return None
    durations = groups[(*scope, "scroll.duration")]
    ratios = {}
    for slot, hitch in times.items():
        duration = durations[slot]
        value = None
        if hitch["pass"] and not hitch["warmup"]:
            value = Fraction(str(hitch["value"])) / Fraction(str(duration["value"]))
        # A changed denominator method or condition also invalidates a comparison.
        paired = {k: (hitch[k], duration[k]) for k in CONDITIONS if k != "unit"}
        ratios[slot] = hitch | paired | dict(metric="scroll.hitch-ratio", unit="s/s", value=value)
    return ratios


def require_phone_profile(reference, candidate):
    if any(isinstance(row, dict) and row.get("profile") == "client-replay"
           for rows in (reference, candidate) for row in rows):
        raise ValueError("use the client-replay profile for client measurements")


def compare(reference, candidate, *, control=False, metrics=None):
    require_phone_profile(reference, candidate)
    left, left_ids = index(reference)
    right, right_ids = index(candidate)
    # Equal Python numbers can have different decimal strings in summary().
    if control and (reference != candidate or any(
        str(a["value"]) != str(b["value"]) for a, b in zip(reference, candidate)
    )):
        raise ValueError("control requires identical inputs")
    if not control and left_ids & right_ids:
        raise ValueError("overlapping runs or invocations")
    specs = metric_index(metrics) if metrics is not None else {}
    if left.keys() != right.keys() or (metrics is not None and specs.keys() != left.keys()):
        raise ValueError("missing or unexpected interval group")
    # Energy and wakeups are totals. Pooling different window lengths
    # would make a shorter run look cheaper at exactly the same rate.
    duration = ("WorkloadTests/testRecovery", "idle-window", "duration")
    windows = [row for side in (left, right) for row in side.get(duration, {}).values()
               if row["pass"] and not row["warmup"]]
    if len({row["value"] for row in windows}) > 1:
        raise ValueError("different measured energy window durations")
    if len({row["brightness"] for row in windows}) > 1:
        raise ValueError("different measured energy window brightness")
    groups = [compare_group(left[k], right[k], specs.get(k)) for k in sorted(left)]
    report = {"groups": groups}
    ratios = scroll_hitch_ratios(left)
    if ratios is not None:
        report["scroll_hitch_ratio"] = compare_group(ratios, scroll_hitch_ratios(right), None)
    for side, rows in (("reference", reference), ("candidate", candidate)):
        report[side] = {field: rows[0][field] for field in ("source_sha", "app_hash")}
    if len(groups) == 1:
        report.update(groups[0])
    return report


REPLAY_COUNTS = (50, 200, 600)
REPLAY_METHOD = {
    "profile": "client-replay", "case": "client-replay", "scheme": "client-replay",
    "metric": "load_to_decoded_history", "unit": "ms", "build_mode": "release",
    "method": "public-acp-session-load-v1", "route": "loopback", "cache": "fresh-reset",
    "cadence": "fixture", "xcode": "not-applicable", "symbols": "not-applicable",
    "thermal": "not-applicable", "trace": "none",
}
REPLAY_HARDWARE = ("machine_key", "runner_image", "cpu")
REPLAY_FIELDS = {
    *IDENTITY, *BUILD, *CONDITIONS, *REPLAY_METHOD, *REPLAY_HARDWARE, "run",
    "invocation", "set", "iteration", "warmup", "pass", "failure", "value",
    "item_count", "decoded_items", "decoded_digest", "decoded_bytes",
}


def check_decoded_workload(row, scenario):
    decoded = row["decoded_items"], row["decoded_bytes"], row["decoded_digest"]
    if not row["pass"]:
        if decoded != (None, None, None) or not re.fullmatch(r"[a-z][a-z0-9-]{0,63}", row["failure"]):
            raise ValueError("invalid diagnostic fields for a failed replay")
        return
    if (type(decoded[0]) is not int or type(decoded[1]) is not int
            or decoded != (scenario["items"], scenario["bytes"], scenario["digest"])):
        raise ValueError("successful interval did not decode the complete workload")


def check_replay_row(row, fixture, scenarios):
    if not isinstance(row, dict) or row.get("profile") != "client-replay":
        raise ValueError("expected client-replay profile throughout")
    if set(row) != REPLAY_FIELDS:
        raise ValueError("unexpected or missing client-replay fields")
    validate(row)
    if any(row[name] != value for name, value in REPLAY_METHOD.items()):
        raise ValueError("changed client-replay method or build configuration")
    count = row["item_count"]
    if type(count) is not int or count not in REPLAY_COUNTS or row["scenario"] != f"history-{count}":
        raise ValueError("unknown replay workload")
    if (row["fixture_digest"], row["fixture_bytes"]) != fixture:
        raise ValueError("different synthetic replay fixture")
    if (row["machine_key"] != row["device_key"] or row["cpu"] != row["device_model"]
            or not all(isinstance(row[k], str) and re.fullmatch(r"[0-9a-f]{64}", row[k])
                       for k in ("runner_image", "machine_key"))):
        raise ValueError("invalid replay hardware identity")
    check_decoded_workload(row, scenarios[row["scenario"]])


def validate_replay_rows(rows):
    """Validate the public, synthetic measurement fields before publishing any rows."""
    if not rows:
        raise ValueError("empty client-replay artifact")
    manifest = Path(__file__).resolve().parents[1] / "tests/fixtures/performance/v1.json"
    data = manifest.read_bytes()
    scenarios = measurement_json(data)["scenarios"]
    fixture = hashlib.sha256(data).hexdigest(), len(data)
    for row in rows:
        check_replay_row(row, fixture, scenarios)


def replay_groups(rows):
    """A complete invocation inventory includes failed attempts and every warmup."""
    validate_replay_rows(rows)
    groups, ids = index(rows)
    expected_slots = {(n, i == 0, i) for n in (1, 2) for i in range(11)}
    expected_groups = {("client-replay", f"history-{n}", REPLAY_METHOD["metric"])
                       for n in REPLAY_COUNTS}
    if groups.keys() != expected_groups or any(set(g) != expected_slots for g in groups.values()):
        raise ValueError("incomplete replay workload, warmup or measurement set")
    return groups, ids


def compare_replay(reference, candidate, *, control=False):
    """Compare one synthetic method on a single stable runner across revisions."""
    report = {"profile": "client-replay"}
    try:
        left, left_ids = replay_groups(reference)
        right, right_ids = replay_groups(candidate)
        report["item_counts"] = list(REPLAY_COUNTS)
        if control:
            if reference != candidate or any(str(a["value"]) != str(b["value"])
                                             for a, b in zip(reference, candidate)):
                raise ValueError("control requires identical inputs")
        elif left_ids & right_ids:
            raise ValueError("overlapping runs or invocations")
        rows = [*reference, *candidate]
        changed = [k for k in (*CONDITIONS, *REPLAY_HARDWARE)
                   if any(row[k] != rows[0][k] for row in rows)]
        if changed:
            return report | {"status": "incomparable", "mismatches": changed}
        groups = []
        for n in REPLAY_COUNTS:
            identity = "client-replay", f"history-{n}", REPLAY_METHOD["metric"]
            # Only the observed difference between reference set medians is used.
            spec = {"direction": "lower", "resolution": 0, "unit": "ms"}
            group = compare_group(left[identity], right[identity], spec, allow_failed=True)
            group["item_count"] = n
            if control:
                group.update(failures=group["candidate_failures"], timeouts=group["candidate_timeouts"])
            groups.append(group)
        report.update(status="comparable", groups=groups,
                      failures=sum(not row["pass"] for row in (candidate if control else rows)))
        for name, side in (("reference", reference), ("candidate", candidate)):
            report[name] = {k: side[0][k] for k in ("source_sha", "app_hash", "fixture_digest",
                                                     "machine_key", "runner_image", "build_mode")}
            report[name]["failures"] = sum(not row["pass"] for row in side)
        return report
    except ValueError as error:
        return report | {"status": "incomparable", "reason": str(error)}


MAX_REPLAY_ROWS = len(REPLAY_COUNTS) * 2 * 11
MAX_REPLAY_LINE = 16 * 1024
MAX_REPLAY_BYTES = 512 * 1024


def replay_lines(source):
    """Bound an advisory JSONL stream before parsing each row."""
    rows = []
    total = 0
    while line := source.readline(MAX_REPLAY_LINE + 1):
        total += len(line)
        if len(rows) == MAX_REPLAY_ROWS or len(line) > MAX_REPLAY_LINE or total > MAX_REPLAY_BYTES:
            raise ValueError("client-replay input exceeds its row or byte budget")
        rows.append(measurement_json(line))
    return rows


def read_replay(path):
    with path.open("rb") as source:
        return replay_lines(source)


def read_samples(path):
    with path.open(encoding="utf-8") as source:
        return [measurement_json(line) for line in source]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--profile", choices=("ios", "client-replay"), default="ios")
    parser.add_argument("--control", action="store_true")
    parser.add_argument("--manifest", type=Path)
    args = parser.parse_args()
    if args.profile == "client-replay":
        if args.manifest:
            parser.error("client-replay uses the versioned synthetic fixture")
        report = compare_replay(read_replay(args.reference), read_replay(args.candidate), control=args.control)
        print(json.dumps(report, allow_nan=False, indent=2))
        return
    reference, candidate = read_samples(args.reference), read_samples(args.candidate)
    metrics = None
    default = Path(__file__).resolve().parents[1] / "tests/fixtures/performance/v1.json"
    data = (args.manifest or default).read_bytes()
    manifest = measurement_json(data)
    if not isinstance(manifest, dict):
        raise ValueError("expected a fixture or metrics manifest")
    if args.manifest or "metrics" in manifest:
        metrics = FIXTURES["calibrated_metrics"](manifest)
    if metrics is not None and "version" in manifest:
        digest = hashlib.sha256(data).hexdigest()
        for rows in (reference, candidate):
            if any(not isinstance(row, dict) or row.get("fixture_digest") != digest
                   or row.get("fixture_bytes") != len(data) for row in rows):
                raise ValueError("samples do not match the calibrated fixture")
    report = compare(reference, candidate, control=args.control, metrics=metrics)
    print(json.dumps(report, allow_nan=False, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
