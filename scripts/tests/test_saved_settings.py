"""Check what the command-line saved-settings reader can disclose."""

import subprocess
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

READER = Path(__file__).resolve().parents[1] / "read-saved-settings.py"


class SavedSettingsTests(unittest.TestCase):
    def test_saved_settings_never_export_credentials(self):
        settings = {
            "server_url": "http://localhost:3285",
            "code_server_url": "http://localhost:4399",
            "working_dir": "/tmp/mock",
            "secret_key": "mock-secret",
            "code_password": "mock-code-secret",
        }
        # All fixture strings fit in CBOR's single-byte text-length form.
        cbor = bytearray([0xA0 + len(settings)])
        for pair in settings.items():
            for text in pair:
                raw = text.encode("ascii")
                self.assertLess(len(raw), 24)
                cbor.append(0x60 + len(raw))
                cbor.extend(raw)

        with tempfile.TemporaryDirectory() as directory:
            saved = Path(directory, "settings")
            saved.write_text(zlib.compress(cbor).hex(), encoding="ascii")
            command = [sys.executable, str(READER), str(saved)]
            permitted = ["server_url", "code_server_url", "working_dir"]
            output = subprocess.run(
                [*command, *permitted], capture_output=True, text=True, check=True
            )
            self.assertEqual(
                output.stdout.splitlines(), [f"{key}\t{settings[key]}" for key in permitted]
            )
            for secret in ("secret_key", "code_password"):
                with self.subTest(secret=secret):
                    refused = subprocess.run(
                        [*command, secret], capture_output=True, text=True, check=False
                    )
                    self.assertEqual(refused.returncode, 2)
                    self.assertEqual(refused.stdout, "")
                    self.assertNotIn(settings[secret], refused.stderr)
