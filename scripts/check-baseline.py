"""Compare synthetic protected paths and passing cases for one test target."""

from collections import Counter
import os
from pathlib import Path
import re
import subprocess
import sys


def verify(files: list[str], passed: list[str], expected: list[str]) -> None:
    """Each target needs a nonempty expectation and exactly the reviewed multiplicities."""
    if files:
        raise ValueError(f"changed protected paths {files!r}")
    if not expected or any(not name.strip() for name in expected):
        raise ValueError("missing expected test names")
    required = Counter(expected)
    actual = Counter(passed)
    if required != actual:
        raise ValueError(f"missing {required - actual}, unexpected {actual - required}")


def changed_paths(root: Path, base: str, paths: list[str]) -> list[str]:
    """Return repository-relative changed names, rejecting an unverifiable comparison."""
    if not re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", base):
        raise ValueError(f"expected a full base commit ID, got {base!r}")
    if not paths:
        raise ValueError("empty protected paths")
    protected = set()
    for path in paths:
        name = path.removesuffix("/")
        if any(part in ("", ".", "..") for part in name.split("/")) or "\0" in name:
            raise ValueError(f"invalid protected path {path!r}")
        protected.add(name)

    def git(*args):
        result = subprocess.run(
            ["git", "--literal-pathspecs", *args], cwd=root, capture_output=True
        )
        if result.returncode:
            raise ValueError(f"cannot compare against {base}: {os.fsdecode(result.stderr).strip()}")
        return os.fsdecode(result.stdout)

    def names(*args):
        return set(git(*args, "-z", "--", *sorted(protected)).split("\0")) - {""}

    if git("rev-parse", "--verify", f"{base}^{{commit}}").strip() != base:
        raise ValueError(f"unavailable base commit {base}")
    missing = protected - names("ls-tree", "-r", "-t", "--name-only", base)
    if missing:
        raise ValueError(f"protected paths absent from {base}: {sorted(missing)!r}")

    # A staged or unstaged restoration can conceal a change in another layer.
    diff = ("diff", "--no-renames", "--name-only")
    changed = names(*diff, base, "HEAD")
    changed.update(names(*diff, "--cached", base))
    changed.update(names(*diff, base))
    changed.update(names("ls-files", "--others"))
    return sorted(changed)


if __name__ == "__main__":
    sys.exit("Baseline uncalibrated. Verification requires a reviewed revision and passing cases.")
