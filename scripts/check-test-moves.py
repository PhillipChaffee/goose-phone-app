"""Compare Cargo test inventories using only the current batch of approved moves."""

import argparse
from collections import Counter
from pathlib import Path
import sys


INVENTORY = ("package", "kind", "target", "name")
FULL_INVENTORY = ("package", "target-kind", "target", "full-name")
MOVES = tuple(f"{side}_{field}" for side in ("old", "new") for field in INVENTORY) + ("reason",)


def read_rows(path: Path, header: tuple, *aliases: tuple) -> list[tuple]:
    headers = (header, *aliases)
    rows = []
    with path.open(encoding="utf-8") as source:
        for number, line in enumerate(source, 1):
            row = tuple(line.rstrip("\n").split("\t"))
            if number == 1 and row in headers:
                continue
            if row in headers or len(row) != len(header):
                raise ValueError(f"{path}:{number}: expected {len(header)} data columns")
            rows.append(row)
    return rows


def check_moves(before: list[tuple], after: list[tuple], mapping: list[tuple]) -> None:
    """Require one-to-one translations and preserve the multiplicity of unchanged tests."""
    if not before or not after:
        raise ValueError("empty test inventory")
    for row in before + after:
        if len(row) != len(INVENTORY) or not all(field.strip() for field in row):
            raise ValueError(f"invalid test identity {row!r}")

    original = Counter(before)
    actual = Counter(after)
    translations = {}
    destinations = set()
    for row in mapping:
        if len(row) != len(MOVES) or not all(field.strip() for field in row):
            raise ValueError(f"expected two complete test identities and a reason, got {row!r}")
        old, new = row[:4], row[4:8]
        if original[old] != 1 or old in translations or old in actual:
            raise ValueError(f"stale or ambiguous move source {old!r}")
        if actual[new] != 1 or new in destinations or new in original:
            raise ValueError(f"stale or ambiguous move destination {new!r}")
        translations[old] = new
        destinations.add(new)

    expected = Counter(translations.get(row, row) for row in before)
    if expected != actual:
        raise ValueError(f"missing {expected - actual}, unexpected {actual - expected}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("moves", type=Path)
    args = parser.parse_args()
    check_moves(
        read_rows(args.before, INVENTORY, FULL_INVENTORY),
        read_rows(args.after, INVENTORY, FULL_INVENTORY),
        read_rows(args.moves, MOVES),
    )


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
