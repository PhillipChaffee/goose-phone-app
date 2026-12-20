#!/usr/bin/env python3
"""Generate the v1 picker inputs and print their byte counts and SHA-256 digests."""

import argparse
import hashlib
import json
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


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output_dir", type=Path)
    print(json.dumps(generate(parser.parse_args().output_dir), indent=2))
