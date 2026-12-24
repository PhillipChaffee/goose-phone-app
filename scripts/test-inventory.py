"""Write a sorted Cargo inventory or run one unambiguous test."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys


def cargo(*args: str) -> str:
    result = subprocess.run(
        ["cargo", "--color", "never", *args], stdout=subprocess.PIPE,
        stderr=None if args[0] == "metadata" else subprocess.STDOUT, text=True
    )
    if result.returncode:
        sys.stderr.write(result.stdout)
        raise SystemExit(result.returncode)
    return result.stdout


def heading(line: str) -> tuple[str, str, str]:
    if line.startswith("Doc-tests "):
        return "doctest", line.removeprefix("Doc-tests "), ""
    match = re.fullmatch(r"Running (unittests )?(.+?\.rs) \((.+)\)", line)
    if not match:
        raise ValueError(f"unknown Cargo heading {line!r}")
    unit, source, executable = match.groups()
    name = re.sub(r"-[0-9a-f]+(?:\.exe)?$", "", Path(executable).name)
    kind = "lib" if source.endswith("/lib.rs") else "bin"
    return kind if unit else "test", name, source


def parse_listing(lines: list[str], package: str) -> list[tuple[str, str, str, str]]:
    return parse_targets(lines, package, None)


def parse_targets(lines, package, expected):
    rows = []
    seen = set()
    target = None
    for raw in lines:
        line = raw.strip()
        if line.startswith(("Running ", "Doc-tests ")):
            kind, name, source = heading(line)
            if expected is not None:
                # Cargo changes hyphens to underscores for unit-test executables.
                kinds = {"lib", "bin"} if kind in ("lib", "bin") else {kind}
                matches = [
                    key for key, path in expected.items()
                    if key[0] in kinds
                    and name in (key[1], key[1].replace("-", "_"))
                    and (not source or Path(path).match(source))
                ]
                if len(matches) != 1:
                    raise ValueError(f"{package}: unresolved heading {line!r}")
                kind, name = matches[0]
            target = kind, name
            seen.add(target)
        elif line.endswith(": test"):
            if target is None:
                raise ValueError(f"{package}: test without a heading")
            rows.append((package, *target, line.removesuffix(": test")))
        elif re.fullmatch(r"\d+ tests?, \d+ benchmarks?", line):
            target = None
    missing = set(expected or {}) - seen
    if missing:
        raise ValueError(f"{package}: missing targets {sorted(missing)}")
    if not seen:
        raise ValueError(f"{package}: missing Cargo headings")
    populated = {(kind, name) for _, kind, name, _ in rows}
    empty = sorted(name for kind, name in seen - populated if kind == "test")
    if empty:
        raise ValueError(f"{package}: empty integration targets {empty}")
    return sorted(rows)


def package_rows(package):
    expected = {}
    for target in package["targets"]:
        if target["test"]:
            expected[target["kind"][0], target["name"]] = target["src_path"]
        if target["doctest"]:
            expected["doctest", target["name"]] = target["src_path"]
    name = package["name"]
    listing = cargo("test", "--locked", "-p", name, "--", "--list")
    return parse_targets(listing.splitlines(), name, expected)


def select_one(names: list[str], requested: str) -> str:
    matches = [name for name in names if name == requested]
    if not matches:
        matches = [name for name in names if name.endswith("::" + requested)]
    if len(matches) != 1:
        raise ValueError(f"{requested!r}: {len(matches)} matches, expected one")
    return matches[0]


def check_one(name: str, results: list[tuple[str, str]]) -> None:
    if results != [(name, "ok")]:
        raise ValueError(f"expected exactly one pass for {name!r}, got {results!r}")


def run_one(args):
    target = ("--test", args.test) if args.test else ("--bin", args.package)
    command = ("test", "--locked", "-p", args.package, *target, "--")
    listing = cargo(*command, "--list")
    rows = parse_listing(listing.splitlines(), args.package)
    name = select_one([row[-1] for row in rows], args.name)
    output = cargo(*command, "--exact", name, "--test-threads=1")
    results = re.findall(r"^test (.+?)(?: - should panic)? \.\.\. (\S+).*$", output, re.MULTILINE)
    try:
        check_one(name, results)
    except ValueError:
        sys.stderr.write(output)
        raise
    print(name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    one = parser.add_subparsers().add_parser("one")
    one.add_argument("name")
    one.add_argument("--package", default="goose-mobile")
    one.add_argument("--test")
    args = parser.parse_args()
    if hasattr(args, "name"):
        run_one(args)
        return
    metadata = json.loads(cargo("metadata", "--locked", "--no-deps", "--format-version", "1"))
    rows = [row for package in metadata["packages"] for row in package_rows(package)]
    for row in sorted(rows):
        print(*row, sep="\t")


if __name__ == "__main__":
    try:
        main()
    except ValueError as error:
        sys.exit(str(error))
