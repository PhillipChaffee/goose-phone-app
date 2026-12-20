import hashlib
import json
import re
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts/performance-images.py"


class AttachmentFixtures(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.output = Path(directory.name) / "attachments"
        self.metadata = self.generate(self.output)

    def generate(self, directory):
        return json.loads(subprocess.check_output([sys.executable, SCRIPT, directory]))

    def verified_bytes(self, record):
        data = (self.output / record["name"]).read_bytes()
        self.assertEqual(len(data), record["bytes"])
        self.assertEqual(hashlib.sha256(data).hexdigest(), record["digest"])
        return data

    def test_generated_inputs_match_the_versioned_manifest(self):
        manifest = json.loads((ROOT / "tests/fixtures/performance/v1.json").read_text())
        self.assertEqual(self.metadata, manifest["attachments"])

    def test_large_png_has_complete_decodable_rows(self):
        image = self.metadata["image"]
        self.assertEqual((image["width"], image["height"]), (4096, 3072))
        png = self.verified_bytes(image)
        self.assertEqual(png[:8], b"\x89PNG\r\n\x1a\n")
        offset = 8
        for kind in (b"IHDR", b"IDAT", b"IEND"):
            length, tag = struct.unpack_from(">I4s", png, offset)
            self.assertEqual(tag, kind)
            offset += 8
            data = png[offset:offset + length]
            offset += length
            self.assertEqual(struct.unpack_from(">I", png, offset)[0], zlib.crc32(tag + data))
            offset += 4
            if kind == b"IHDR":
                self.assertEqual(struct.unpack(">IIBBBBB", data), (4096, 3072, 2, 0, 0, 0, 0))
            elif kind == b"IDAT":
                rows = zlib.decompress(data)
                self.assertEqual(len(rows), 3072 * 1025)
                self.assertEqual(rows[::1025], bytes(3072))
                self.assertNotEqual(rows[:1025], rows[1025:2050])
        self.assertEqual(offset, len(png))

    def test_text_tray_reaches_picker_count_and_nearly_both_byte_limits(self):
        source = (ROOT / "src/attach.rs").read_text()
        limits = {key: int(value) for key, value in re.findall(
            r"const (MAX_\w+): \w+ = ([\d_]+);", source)}
        tray = self.metadata["tray"]
        contents = [self.verified_bytes(item) for item in tray["files"]]
        self.assertEqual(len(contents), limits["MAX_ATTACHMENTS"])
        self.assertEqual(len(set(contents)), len(contents))
        self.assertTrue(all(item["name"].endswith(".txt") for item in tray["files"]))
        self.assertTrue(all(data.isascii() for data in contents))
        self.assertEqual(max(map(len, contents)), limits["MAX_FILE_BYTES"] - 1)
        joined = b"".join(contents)
        self.assertEqual(len(joined), limits["MAX_TOTAL_BYTES"] - 1)
        self.assertEqual(tray["bytes"], len(joined))
        self.assertEqual(tray["digest"], hashlib.sha256(joined).hexdigest())

    def test_repeatable_across_directories(self):
        self.assertEqual(self.metadata, self.generate(self.output.with_name("copy")))
