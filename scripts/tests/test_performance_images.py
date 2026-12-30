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

    def stage(self, kind):
        directory = self.output.with_name(kind)
        directory.mkdir()
        for path in self.output.glob("*.png" if kind == "image" else "*.txt"):
            path.rename(directory / path.name)
        return directory

    def verify(self, kind, directory, script=SCRIPT):
        return subprocess.run([sys.executable, script, "--verify", kind, directory],
                              capture_output=True, text=True, timeout=10)

    def assert_rejected(self, kind, directory, reason, script=SCRIPT):
        result = self.verify(kind, directory, script)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertIn(reason, result.stderr)
        self.assertNotIn(str(directory), result.stderr)

    def test_verify_reports_only_the_staged_inputs_without_writing(self):
        for kind in ("image", "tray"):
            with self.subTest(kind=kind):
                directory = self.stage(kind)
                before = {p.name: p.stat().st_mtime_ns for p in directory.iterdir()}
                result = self.verify(kind, directory)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(json.loads(result.stdout), {kind: self.metadata[kind]})
                self.assertEqual(before, {p.name: p.stat().st_mtime_ns for p in directory.iterdir()})

    def test_verify_requires_exact_names_and_separate_directories(self):
        self.assert_rejected("tray", self.output, "names")
        tray = self.stage("tray")
        (tray / "tray-1.txt").rename(tray / "TRAY-1.TXT")
        self.assert_rejected("tray", tray, "names")
        (tray / "tray-2.txt").unlink()
        self.assert_rejected("tray", tray, "names")
        missing = self.output.with_name("missing")
        self.assert_rejected("image", missing, "directory")
        self.assertFalse(missing.exists())

    def test_verify_rejects_changed_bytes_even_at_the_expected_size(self):
        for kind, name in (("image", "large.png"), ("tray", "tray-6.txt")):
            with self.subTest(kind=kind):
                directory = self.stage(kind)
                path = directory / name
                data = path.read_bytes()
                altered = data[:-1] + bytes([data[-1] ^ 1])
                path.write_bytes(altered)
                self.assert_rejected(kind, directory, name)
                self.assertEqual(path.read_bytes(), altered)

    def test_verify_rejects_directory_and_file_symlinks(self):
        image = self.stage("image")
        alias = self.output.with_name("alias")
        alias.symlink_to(image, target_is_directory=True)
        self.assert_rejected("image", alias, "directory")
        path = image / "large.png"
        target = path.rename(self.output / path.name)
        path.symlink_to(target)
        self.assert_rejected("image", image, "regular file")

    def test_verify_checks_generator_against_the_versioned_manifest(self):
        tray = self.stage("tray")
        script = self.output / "scripts" / SCRIPT.name
        script.parent.mkdir()
        script.write_bytes(SCRIPT.read_bytes())
        manifest = self.output / "tests/fixtures/performance/v1.json"
        manifest.parent.mkdir(parents=True)
        valid = json.dumps({"version": 1, "attachments": self.metadata})
        manifest.write_text('{"version": 2, ' + valid[1:])
        self.assert_rejected("tray", tray, "manifest", script)
        manifest.write_text(valid.replace("3999999", "3999999.0", 1))
        self.assert_rejected("tray", tray, "manifest", script)
        self.metadata["tray"]["digest"] = "0" * 64
        manifest.write_text(json.dumps({"version": 1, "attachments": self.metadata}))
        self.assert_rejected("tray", tray, "manifest", script)
