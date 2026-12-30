#!/usr/bin/env python3

import sys
import zlib

PRINTABLE = ("server_url", "code_server_url", "working_dir")


def read_item(b, i):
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
        return read_item(b, i)
    return None, i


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
