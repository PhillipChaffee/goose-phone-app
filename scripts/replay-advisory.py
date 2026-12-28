"""Publish validated synthetic samples and select a compatible trusted workflow run."""
import argparse
import hashlib
import io
import json
import os
import platform
from pathlib import Path
import re
import runpy
import subprocess
import tempfile
import zipfile


PERFORMANCE = runpy.run_path(str(Path(__file__).with_name("compare-performance.py")))
MAX_ARTIFACT_BYTES = 2 * 1024 * 1024


def api(path):
    return subprocess.check_output(["gh", "api", path])


def pages(path, key):
    page = 1
    while True:
        entries = json.loads(api(f"{path}?per_page=100&page={page}"))[key]
        yield from entries
        if len(entries) < 100:
            return
        page += 1


def artifact_name(row, run_id, attempt):
    return "-".join((
        "client-replay", row["source_sha"], row["fixture_digest"][:16], row["machine_key"][:16],
        row["build_mode"], row["app_hash"][:16], str(run_id), str(attempt),
    ))


def successful_runs(repo, branch):
    path = f"repos/{repo}/actions/workflows/replay-benchmark.yml/runs"
    for run in pages(path, "workflow_runs"):
        origin = run.get("head_repository") or {}
        if (run["event"] in ("schedule", "workflow_dispatch") and run["head_branch"] == branch
                and origin.get("full_name") == repo and run["conclusion"] == "success"
                and str(run["id"]) != os.environ["GITHUB_RUN_ID"]):
            yield run


def download_archive(path):
    """Stop the download at the byte limit even if its advertised size is wrong."""
    args = ["gh", "api", path]
    with tempfile.TemporaryFile() as errors, subprocess.Popen(
            args, stdout=subprocess.PIPE, stderr=errors) as process:
        data = process.stdout.read(MAX_ARTIFACT_BYTES + 1)
        if len(data) > MAX_ARTIFACT_BYTES:
            process.kill()
            raise ValueError("unexpected archive size")
        if code := process.wait():
            errors.seek(0)
            diagnostic = errors.read(4096)
            if re.search(rb"\(HTTP (?:404|410)\)", diagnostic):
                raise ValueError("previously listed artifact no longer available")
            raise subprocess.CalledProcessError(code, args, stderr=diagnostic)
    return data


def samples_from_artifact(repo, artifact):
    if not 0 < artifact["size_in_bytes"] <= MAX_ARTIFACT_BYTES:
        raise ValueError("unexpected artifact size")
    data = download_archive(f"repos/{repo}/actions/artifacts/{artifact['id']}/zip")
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        samples = [entry for entry in archive.infolist() if entry.filename == "current.jsonl"]
        if len(samples) != 1 or samples[0].file_size > PERFORMANCE["MAX_REPLAY_BYTES"]:
            raise ValueError("expected one sanitized sample file")
        with archive.open(samples[0]) as source:
            return PERFORMANCE["replay_lines"](source)


def previous_report(current, repo, branch):
    sample = current[0]
    for run in successful_runs(repo, branch):
        prefix = "-".join(("client-replay", run["head_sha"], sample["fixture_digest"][:16],
                           sample["machine_key"][:16], sample["build_mode"], ""))
        suffix = f"-{run['id']}-{run['run_attempt']}"
        path = f"repos/{repo}/actions/runs/{run['id']}/artifacts"
        for artifact in pages(path, "artifacts"):
            if (artifact["expired"] or not artifact["name"].startswith(prefix)
                    or not artifact["name"].endswith(suffix)):
                continue
            try:
                previous = samples_from_artifact(repo, artifact)
                report = PERFORMANCE["compare_replay"](previous, current)
                if (report["status"] == "comparable" and previous[0]["source_sha"] == run["head_sha"]
                        and artifact_name(previous[0], run["id"], run["run_attempt"]) == artifact["name"]
                        and not report["reference"]["failures"]):
                    return report | {"reference_run_id": run["id"], "reference_attempt": run["run_attempt"]}
            except (ValueError, zipfile.BadZipFile):
                continue
    return None


def governor_profile(cpu_root):
    settings = {p.parent.parent.name: p.read_text().strip()
                for p in cpu_root.glob("cpu[0-9]*/cpufreq/scaling_governor")}
    values = sorted(set(settings.values()))
    if len(values) > 1:
        layout = json.dumps(settings, sort_keys=True, separators=(",", ":")).encode()
        values.append("assignment-" + hashlib.sha256(layout).hexdigest())
    return values


def machine_environment():
    """Read the dedicated machine's provisioned image digest and current Linux conditions."""
    if os.uname().machine != "x86_64" or os.uname().sysname != "Linux":
        raise ValueError("client replay requires the dedicated Linux x86_64 runner")
    image = os.environ.get("REPLAY_RUNNER_IMAGE", "").removeprefix("sha256:")
    if not re.fullmatch("[0-9a-f]{64}", image):
        raise ValueError("the runner must provide its provisioned REPLAY_RUNNER_IMAGE digest")
    machine_id = Path("/etc/machine-id").read_text().strip()
    if not re.fullmatch("[0-9a-f]{32}", machine_id):
        raise ValueError("missing stable machine identity")
    cpu = next(line.partition(":")[2].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
               if line.startswith("model name"))
    governors = governor_profile(Path("/sys/devices/system/cpu"))
    profile = Path("/sys/firmware/acpi/platform_profile")
    power = ([profile.read_text().strip()] if profile.exists() else []) + governors
    if not power:
        raise ValueError("the dedicated runner did not expose a power profile or governor")
    fields = {
        "REPLAY_RUNNER_IMAGE": image,
        "REPLAY_MACHINE_KEY": hashlib.sha256(("goose-replay:" + machine_id).encode()).hexdigest(),
        "REPLAY_CPU": cpu,
        "REPLAY_OS": f"{platform.freedesktop_os_release()['PRETTY_NAME']} / Linux {os.uname().release}",
        "REPLAY_POWER": "/".join(power),
        "REPLAY_RUST": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "REPLAY_MOCK_REVISION": subprocess.check_output(
            ["git", "log", "-1", "--format=%H", "--", "Cargo.lock", "Cargo.toml",
             "crates/mock-goose-server/src", "crates/mock-goose-server/Cargo.toml",
             "scripts/performance-fixtures.py", "tests/fixtures/performance/v1.json"], text=True).strip(),
    }
    if any(not v or "\n" in v or "\r" in v for v in fields.values()):
        raise ValueError("invalid dedicated runner metadata")
    with Path(os.environ["GITHUB_ENV"]).open("a", encoding="utf-8") as env:
        for k, v in fields.items():
            print(f"{k}={v}", file=env)


def without_history(control, status, reason):
    """Retain the measured side of a control without claiming a historical reference."""
    groups = []
    for group in control["groups"]:
        measured = {k: v for k, v in group.items() if not k.startswith("reference_")}
        groups.append(measured | {"status": status, "absolute_change": None, "percent_change": None})
    return {k: v for k, v in control.items() if k != "reference"} | {
        "status": status, "reason": reason, "groups": groups,
    }


def publish(samples, destination):
    rows = PERFORMANCE["read_replay"](samples)
    PERFORMANCE["validate_replay_rows"](rows)
    with Path("target/release/examples/replay_bench").open("rb") as binary:
        binary_digest = hashlib.file_digest(binary, "sha256").hexdigest()
    expected = {"source_sha": os.environ["GITHUB_SHA"], "app_hash": binary_digest, "machine_key": os.environ["REPLAY_MACHINE_KEY"],
                "cpu": os.environ["REPLAY_CPU"], "runner_image": os.environ["REPLAY_RUNNER_IMAGE"],
                "mock_revision": os.environ["REPLAY_MOCK_REVISION"], "power": os.environ["REPLAY_POWER"],
                "os": os.environ["REPLAY_OS"], "rust": os.environ["REPLAY_RUST"]}
    if any(row[k] != v for row in rows for k, v in expected.items()):
        raise ValueError("measurement identity differs from this runner's provenance")
    destination.mkdir()
    (destination / "current.jsonl").write_text(
        "".join(json.dumps(row, allow_nan=False, separators=(",", ":")) + "\n" for row in rows))
    name = artifact_name(rows[0], os.environ["GITHUB_RUN_ID"], os.environ["GITHUB_RUN_ATTEMPT"])
    with Path(os.environ["GITHUB_OUTPUT"]).open("a") as output:
        print(f"name={name}", file=output)
    report = PERFORMANCE["compare_replay"](rows, rows, control=True)
    if report["status"] == "comparable":
        try:
            previous = previous_report(rows, os.environ["GITHUB_REPOSITORY"], os.environ["DEFAULT_BRANCH"])
        except (OSError, ValueError, subprocess.CalledProcessError):
            report = without_history(report, "incomparable", "trusted artifact history unavailable")
        else:
            if previous is None:
                status = "failed" if report["failures"] else "reference"
                report = without_history(report, status, "no previous compatible successful artifact")
            else:
                report = previous
    (destination / "comparison.json").write_text(json.dumps(report, indent=2, allow_nan=False) + "\n")
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a") as summary:
        print(f"Client replay: **{report['status']}**. Candidate failures: "
              f"{sum(not row['pass'] for row in rows)}.", file=summary)
    return report["status"] in ("reference", "comparable") and all(row["pass"] for row in rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("environment")
    compare = commands.add_parser("publish")
    compare.add_argument("samples", type=Path)
    compare.add_argument("destination", type=Path)
    args = parser.parse_args()
    if args.command == "environment":
        machine_environment()
    elif not publish(args.samples, args.destination):
        raise SystemExit(1)
