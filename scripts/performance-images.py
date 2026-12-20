#!/usr/bin/env python3
"""Generate v1 picker inputs or verify one staged set and print its metadata."""

import argparse
import hashlib
import json
import os
import stat
import struct
import zlib
from pathlib import Path

WIDTH, HEIGHT = 4096, 3072


def png_chunk(tag: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))


def large_png() -> bytes:
    # Two-bit grayscale keeps the source below 4 MB while exercising full-size decode.
    header = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 2, 0, 0, 0, 0)
    stride = WIDTH // 4
    pixels = hashlib.shake_256(b"goose-picker-v1").digest(stride * HEIGHT)
    rows = b"".join(b"\0" + pixels[i:i + stride] for i in range(0, len(pixels), stride))

    # Explicit stored DEFLATE blocks keep bytes identical across zlib implementations.
    stream = bytearray(b"\x78\x01")
    for start in range(0, len(rows), 65535):
        block = rows[start:start + 65535]
        final = start + len(block) == len(rows)
        stream.extend(struct.pack("<BHH", final, len(block), 65535 - len(block)))
        stream.extend(block)
    stream.extend(struct.pack(">I", zlib.adler32(rows)))
    return (b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", header)
            + png_chunk(b"IDAT", bytes(stream)) + png_chunk(b"IEND", b""))


def generate(output_dir: Path | None = None) -> dict:
    if output_dir is not None:
        output_dir.mkdir(parents=True, exist_ok=True)

    def write(name, data):
        if output_dir is not None:
            with (output_dir / name).open("xb") as file:
                file.write(data)
        return {"name": name, "bytes": len(data), "digest": hashlib.sha256(data).hexdigest()}

    image = write("large.png", large_png())
    image.update(width=WIDTH, height=HEIGHT)

    # Images get re-encoded. Text retains the exact byte budget through the picker.
    files = []
    digest = hashlib.sha256()
    for index, size in enumerate([3_999_999] + [800_000] * 5, start=1):
        line = f"Synthetic attachment {index}\n".encode("ascii")
        data = (line * (size // len(line) + 1))[:size]
        files.append(write(f"tray-{index}.txt", data))
        digest.update(data)
    tray = {"files": files, "bytes": sum(item["bytes"] for item in files),
            "digest": digest.hexdigest()}
    return {"image": image, "tray": tray}


def _unique_object(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate manifest key")
    return obj


def read_manifest(path: Path):
    return json.loads(path.read_bytes(), object_pairs_hook=_unique_object)


def matches_fixture(actual, expected):
    # Python equality treats True, 1 and 1.0 as interchangeable.
    return json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True)


def verify(kind: str, directory: Path) -> dict:
    manifest = Path(__file__).resolve().parents[1] / "tests/fixtures/performance/v1.json"
    expected = generate()
    try:
        fixture = read_manifest(manifest)
        version = fixture["version"]
        if type(version) is not int or version != 1 or not matches_fixture(fixture["attachments"], expected):
            raise ValueError
    except (OSError, KeyError, TypeError, ValueError):
        raise ValueError("v1 manifest must match the picker generator") from None

    payload = expected[kind]
    records = [payload] if kind == "image" else payload["files"]
    # Keep all reads anchored to the same directory even if staging changes.
    root = os.open(directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        if set(os.listdir(root)) != {record["name"] for record in records}:
            raise ValueError(f"expected only the v1 {kind} file names")
        for record in records:
            name = record["name"]
            info = os.stat(name, dir_fd=root, follow_symlinks=False)
            if not stat.S_ISREG(info.st_mode):
                raise ValueError(f"{name} must be a regular file")
            fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=root)
            with os.fdopen(fd, "rb") as file:
                data = file.read(record["bytes"] + 1)
            if len(data) != record["bytes"] or hashlib.sha256(data).hexdigest() != record["digest"]:
                raise ValueError(f"{name} differs from the v1 picker input")
    finally:
        os.close(root)
    return {kind: payload}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", choices=("image", "tray"),
                        help="check an existing directory without writing files")
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    if args.verify:
        try:
            metadata = verify(args.verify, args.directory)
        except OSError:
            parser.error("cannot read the staged picker directory or its files")
        except ValueError as error:
            parser.error(str(error))
    else:
        metadata = generate(args.directory)
    print(json.dumps(metadata, indent=2))
