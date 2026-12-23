"""Check the delayed replay ordering bound from one retained Simulator capture."""

import argparse
import json
import re
import runpy
import subprocess
from fractions import Fraction
from math import ceil
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUNNER = runpy.run_path(str(ROOT / "scripts/run-simulator-measurement.py"))
measurement_json = RUNNER["MEASURE"]["measurement_json"]
REPLAY = "CoreMeasurements/testReplayAndWarmOpen"
TRIAL_13 = "1b5bdd1791ddbda49999bad986cb2a0ffb86f97c"


def activity_seconds(export, invocation):
    runs = export.get("testRuns") if isinstance(export, dict) else None
    if not isinstance(runs, list) or len(runs) != 1 or not isinstance(runs[0], dict):
        raise ValueError("expected one XCTest activity run")

    def titles(activities):
        if not isinstance(activities, list):
            raise ValueError("invalid XCTest activity list")
        for activity in activities:
            if not isinstance(activity, dict):
                raise ValueError("invalid XCTest activity")
            title = activity.get("title")
            if isinstance(title, str) and "count-to-tap seconds" in title:
                yield title
            yield from titles(activity.get("childActivities", []))

    anchors = list(titles(runs[0].get("activities")))
    if len(anchors) != 1:
        raise ValueError("expected one replay count-to-tap activity")
    prefix = f"Replay {invocation} count-to-tap seconds "
    match = re.fullmatch(re.escape(prefix) + r"([0-9]+(?:\.[0-9]+)?(?:[eE][+-]?[0-9]{1,3})?)", anchors[0])
    if not match:
        raise ValueError("activity differs from the measured invocation")
    return Fraction(match[1])


def target_delay(folder, expected, *, source_sha=None):
    if folder.is_symlink() or not folder.is_dir():
        raise ValueError("expected the original controller directory")
    # Trial 13 retained the XCTest receipt but predates separate controller receipts.
    if source_sha == TRIAL_13 and not any(folder.glob("reset-*.json")):
        logs = list(folder.glob("load-*.jsonl"))
        attempt = logs[0].stem.removeprefix("load-") if len(logs) == 1 else ""
        if not re.fullmatch("[1-9][0-9]*", attempt) or len(list(folder.glob("requests-*.jsonl"))) != 1:
            raise ValueError("expected a single trial 13 log pair")
    else:
        receipts = RUNNER["read_resets"](folder)
        if json.dumps(receipts, sort_keys=True) != json.dumps([expected], sort_keys=True):
            raise ValueError("expected one matching delayed replay reset")
        # A failed startup can leave logs without a reset. Pair by attempt, never by mtime.
        attempt = next(folder.glob("reset-*.json")).stem.removeprefix("reset-")

    def records(kind):
        path = folder / f"{kind}-{attempt}.jsonl"
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"missing replay {kind} log")
        for line in path.read_bytes().splitlines():
            row = measurement_json(line)
            if not isinstance(row, dict):
                raise ValueError(f"invalid replay {kind} record")
            yield row

    sessions = []
    for event in records("requests"):
        if event == {"method": "session/list", "sessionId": None}:
            continue
        sid = event.get("sessionId")
        if event.get("method") != "session/load" or not isinstance(sid, str) or not sid:
            raise ValueError("unexpected replay request")
        sessions.append(sid)
    loads = list(records("load"))
    if len(loads) != 2 or len(sessions) != 2 or sessions[0] == sessions[1]:
        raise ValueError("expected two distinct replay loads")

    previous = 0
    for sid, row in zip(sessions, loads):
        if row.get("invocation") != expected["invocation"] or row.get("sessionId") != sid:
            raise ValueError("replay timing differs from reset or request order")
        times = [row.get(k) for k in ("dispatch_ns", "dispatch_complete_ns",
                                      "ack_send_start_ns", "ack_queued_ns")]
        if (any(type(t) is not int for t in times)
                or not previous <= times[0] <= times[1] <= times[2] <= times[3]):
            raise ValueError("missing or unordered replay timestamps")
        # Use the same scheduling tolerance as the mock workload test.
        if times[2] - times[1] < 490_000_000:
            raise ValueError("load did not exhibit the delayed acknowledgement")
        previous = times[3]
    return loads[1]["ack_send_start_ns"] - loads[1]["dispatch_ns"]


def replay_bound(capture, fixture, folder, activities, uncertainty_ns=None):
    """Use independently elapsed durations. The two clocks have unrelated origins."""
    measured = capture["measurement"]
    if (capture["case"] != REPLAY or capture["requested_scenario"] != "load-delay"
            or measured["scenario"] != "load-delay"):
        raise ValueError("expected the delayed replay method")
    if uncertainty_ns is not None and (type(uncertainty_ns) is not int or uncertainty_ns < 0):
        raise ValueError("expected nonnegative timing uncertainty in nanoseconds")
    invocation = measured["invocation"]
    expected = dict(version=1, invocation=invocation, ready=True, scenario="load-delay",
                    **measurement_json(fixture)["scenarios"]["load-delay"])
    delay = target_delay(folder, expected, source_sha=capture.get("source_sha"))
    count = activity_seconds(activities, invocation)
    answers = [r for r in measured["intervals"] if r["metric"] == "server-load.answer"]
    if len(answers) != 1 or answers[0]["unit"] != "s":
        raise ValueError("expected one initial answer in seconds")
    # Round up so fractional nanoseconds cannot turn a tie into a pass.
    observation = ceil((count + Fraction(str(answers[0]["value"]))) * 1_000_000_000)
    earlier = uncertainty_ns is not None and observation + uncertainty_ns < delay
    return dict(observation_ns=observation, pre_send_ns=delay, uncertainty_ns=uncertainty_ns,
                ordering="before-enqueue" if earlier else "unresolved")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True, help="original capture directory")
    parser.add_argument("--simulator", required=True)
    parser.add_argument("--capture-digest", required=True)
    parser.add_argument("--activities", type=Path, required=True, help="xcresulttool activities JSON")
    parser.add_argument("--reset-dir", type=Path, required=True)
    parser.add_argument("--uncertainty-ns", type=int, help="justified bound for comparable clocks")
    args = parser.parse_args()
    fixture = (ROOT / "tests/fixtures/performance/v1.json").read_bytes()
    try:
        capture = RUNNER["recheck_capture"](args.out, args.simulator, fixture, args.capture_digest)
        activities = measurement_json(args.activities.read_bytes())
        result = replay_bound(capture, fixture, args.reset_dir, activities, args.uncertainty_ns)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    main()
