"""Check one protected Cargo target per invocation, using stable libtest output."""

from pathlib import Path
import re
import runpy
import subprocess


verify = runpy.run_path(str(Path(__file__).with_name("check-baseline.py")))["verify"]
heading = runpy.run_path(str(Path(__file__).with_name("test-inventory.py")))["heading"]
RESULT = re.compile(r"test (\S+)(?: - should panic)? \.\.\. (ok|ignored(?:, .*)?)")
SUMMARY = re.compile(
    r"test result: ok\. (\d+) passed; 0 failed; (\d+) ignored; 0 measured; "
    r"\d+ filtered out; finished in \d+(?:\.\d+)?s"
)


def expected_names(names: list[str], prefix: str | None) -> set[str]:
    if not names or len(set(names)) != len(names) or prefix == "":
        raise ValueError("empty or duplicate test selection")
    for name in names:
        if not re.fullmatch(r"\w+(?:::\w+)*", name) or not name.startswith(prefix or ""):
            raise ValueError(f"invalid test selection {name!r} for prefix {prefix!r}")
    return set(names)


def parse_results(output: str, kind: str, target: str, names: list[str],
                  prefix: str | None = None) -> list[str]:
    """Require one complete run. A prefix protects additions as well as removals."""
    lines = [line.strip() for line in output.splitlines() if line.strip()]
    headings = [i for i, line in enumerate(lines) if line.startswith(("Running ", "Doc-tests "))]
    if len(headings) != 1:
        raise ValueError(f"{target}: expected one Cargo heading")
    start = headings[0]
    actual_kind, actual_target, _ = heading(lines[start])
    if actual_kind != kind or actual_target not in (target, target.replace("-", "_")):
        raise ValueError(f"expected {kind} {target}, got {lines[start]}")

    if any(line.startswith(("running ", "test ")) for line in lines[:start]):
        raise ValueError(f"{target}: results before Cargo heading")
    run = lines[start + 1:]
    count = re.fullmatch(r"running (\d+) tests?", run[0]) if run else None
    summary = SUMMARY.fullmatch(run[-1]) if run else None
    if not count or not summary or int(count[1]) != len(run) - 2:
        raise ValueError(f"{target}: incomplete or unsuccessful test run")

    expected = expected_names(names, prefix)
    passed = []
    ignored = 0
    for line in run[1:-1]:
        result = RESULT.fullmatch(line)
        if not result:
            raise ValueError(f"{target}: unexpected result {line!r}")
        name, status = result.groups()
        protected = name.startswith(prefix) if prefix is not None else name in expected
        if status != "ok":
            if protected:
                raise ValueError(f"{target}: skipped {name}")
            ignored += 1
        elif protected:
            passed.append(name)

    if (int(summary[1]), int(summary[2])) != (int(count[1]) - ignored, ignored):
        raise ValueError(f"{target}: inconsistent result totals")
    verify([], passed, names)
    return passed


def run_cases(package: str, kind: str, target: str, names: list[str],
              prefix: str | None = None) -> list[str]:
    """Cargo headings omit the package, so scope each capture with -p."""
    expected_names(names, prefix)
    if kind not in ("bin", "lib", "test"):
        raise ValueError(f"{package}: invalid target kind {kind!r}")
    selector = ["--lib"] if kind == "lib" else [f"--{kind}", target]
    filters = [prefix] if prefix is not None else ["--exact", *names]
    command = [
        "cargo", "test", "--locked", "-p", package, *selector, "--color", "never",
        "--", "--format", "pretty", "--color", "never", "--test-threads=1", *filters,
    ]
    result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if result.returncode:
        raise ValueError(f"{package} {target}: cargo test exited {result.returncode}\n{result.stdout}")
    return parse_results(result.stdout, kind, target, names, prefix)
