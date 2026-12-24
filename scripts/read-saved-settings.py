#!/usr/bin/env python3
"""Read allowed text fields from a local Goose Mobile settings file.

dioxus-sdk-storage 0.7 stores hex-encoded, zlib-compressed CBOR. The allowlist
protects credentials even if the settings serializer changes.

Usage: read-saved-settings.py <file> <key>...
Each present text field is printed as key<TAB>value. Exit codes are 0 for
success, 2 for invalid usage, 3 for an unreadable file and 4 for invalid data.
"""

import sys
import zlib

# Limit output to endpoint and directory fields. Never print keys or pins.
PRINTABLE = ("server_url", "code_server_url", "working_dir")


def read_item(b, i):
    """Read one CBOR item at `b[i:]`. Returns `(value, next_index)`.

    Enough of RFC 8949 to walk a serde struct and skip anything unexpected
    without desyncing: every major type consumes its argument correctly, so a
    field that is one day a number or a list costs a `None`, not a wrong
    answer for the field after it.
    """
    init = b[i]
    i += 1
    major, ai = init >> 5, init & 0x1F
    if ai < 24:
        arg = ai
    elif ai == 24:
        arg = b[i]
        i += 1
    elif ai == 25:
        arg = int.from_bytes(b[i : i + 2], "big")
        i += 2
    elif ai == 26:
        arg = int.from_bytes(b[i : i + 4], "big")
        i += 4
    elif ai == 27:
        arg = int.from_bytes(b[i : i + 8], "big")
        i += 8
    else:
        # 28-30 are reserved; 31 is indefinite length, which ciborium does not
        # emit for a serde struct. Either means this is not the file we think.
        raise ValueError(f"unsupported CBOR additional information {ai}")

    if major == 0:
        return arg, i
    if major == 1:
        return -1 - arg, i
    if major == 2:
        return b[i : i + arg], i + arg
    if major == 3:
        return b[i : i + arg].decode("utf-8"), i + arg
    if major == 4:
        out = []
        for _ in range(arg):
            v, i = read_item(b, i)
            out.append(v)
        return out, i
    if major == 5:
        out = {}
        for _ in range(arg):
            k, i = read_item(b, i)
            v, i = read_item(b, i)
            if isinstance(k, str):
                out[k] = v
        return out, i
    if major == 6:
        return read_item(b, i)  # a tag; the value is the item it wraps
    return None, i  # major 7: simple values and floats, argument already eaten


def main(argv):
    if len(argv) < 3:
        print("usage: read-saved-settings.py <file> <key>...", file=sys.stderr)
        return 2
    path, wanted = argv[1], argv[2:]

    try:
        with open(path, encoding="ascii") as fh:
            hexed = fh.read().strip()
    except OSError:
        return 3

    try:
        fields, _ = read_item(zlib.decompress(bytes.fromhex(hexed)), 0)
    except (ValueError, IndexError, zlib.error, UnicodeDecodeError):
        return 4
    if not isinstance(fields, dict):
        return 4

    for key in wanted:
        if key not in PRINTABLE:
            print(f"refusing to print {key!r}: not in the allowlist", file=sys.stderr)
            return 2
        value = fields.get(key)
        if isinstance(value, str):
            print(f"{key}\t{value}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
