"""Compare sanitized iOS interval records from independent runs."""

import argparse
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
IDENTITY = ("case", "scenario", "metric")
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


def key(row):
    return tuple(row[name] for name in IDENTITY)


def number(value):
    return type(value) in (float, int) and 0 <= value <= sys.float_info.max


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


def summary(rows):
    sets = defaultdict(list)
    failures = timeouts = 0
    for row in rows:
        if not row["pass"]:
            failures += 1
            timeouts += row["failure"] == "timeout"
        elif not row["warmup"]:
            sets[row["set"]].append(row["value"])
    values = [value for group in sets.values() for value in group]
    if not values:
        raise ValueError("no successful measured intervals")
    mixed = mixed_conditions(rows)
    unit = None if "unit" in mixed else next(iter(rows))["unit"]
    counts = dict(count=len(values), failures=failures, timeouts=timeouts)
    if mixed:
        return dict(unit=unit, median=None, range=None, variation=None, **counts)
    # Keep decimal readings exact through even medians and boundary comparisons.
    exact = [[Fraction(str(value)) for value in group] for group in sets.values()]
    medians = [median(group) for group in exact]
    return dict(median=median(value for group in exact for value in group),
                range=[float(v) if isinstance(v, Fraction) else v for v in (min(values), max(values))],
                unit=unit, **counts,
                variation=max(medians) - min(medians) if len(medians) >= 2 else None)


def compare_group(left, right, spec):
    if left.keys() != right.keys():
        raise ValueError("missing interval or different iteration sets")
    rows = [*left.values(), *right.values()]
    mismatches = mixed_conditions(rows)
    if spec and spec["unit"] != rows[0]["unit"] and "unit" not in mismatches:
        mismatches.append("unit")
    before, after = summary(left.values()), summary(right.values())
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
    delta = after["median"] - before["median"]
    percent = 100.0 * (delta / before["median"]) if before["median"] else None
    status = "unclassified"
    if spec and before["variation"] is not None:
        threshold = before["variation"] + Fraction(str(spec["resolution"]))
        if abs(delta) <= threshold:
            status = "within_variation"
        elif (delta > 0) == (spec["direction"] == "higher"):
            status = "improved"
        else:
            status = "regressed"
    return report | dict(status=status, absolute_change=float(delta), percent_change=percent)


def metric_index(metrics):
    specs = {}
    for metric in metrics:
        if not isinstance(metric, dict) or any(
            not isinstance(metric.get(field), str) or not metric[field].strip()
            for field in (*IDENTITY, "unit")
        ):
            raise ValueError("incomplete metric definition")
        if metric.get("direction") not in ("lower", "higher") or not number(metric.get("resolution")):
            raise ValueError("invalid direction or resolution")
        if key(metric) in specs:
            raise ValueError("duplicate metric definition")
        specs[key(metric)] = metric
    return specs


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


def compare(reference, candidate, *, control=False, metrics=None):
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


def read_samples(path):
    with path.open(encoding="utf-8") as source:
        return [measurement_json(line) for line in source]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--control", action="store_true")
    parser.add_argument("--manifest", type=Path)
    args = parser.parse_args()
    metrics = None
    default = Path(__file__).resolve().parents[1] / "tests/fixtures/performance/v1.json"
    manifest = measurement_json((args.manifest or default).read_bytes())
    if args.manifest or "metrics" in manifest:
        if not isinstance(manifest, dict) or not isinstance(manifest.get("metrics"), list):
            raise ValueError("manifest requires a metrics array")
        metrics = manifest["metrics"]
    report = compare(read_samples(args.reference), read_samples(args.candidate),
                     control=args.control, metrics=metrics)
    print(json.dumps(report, allow_nan=False, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
