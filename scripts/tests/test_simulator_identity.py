"""Verify the installed Goose Mobile executable without an Xcode installation."""

import hashlib
import plistlib
import runpy
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from uuid import uuid4

measure = runpy.run_path(str(Path(__file__).resolve().parents[1] / "measure-ios.py"))


class SimulatorIdentity(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.app = Path(temporary.name) / "Goose Mobile.app"
        self.app.mkdir()
        self.binary = self.app / "goose-mobile"
        self.binary.write_bytes(b"installed binary")
        self.info = dict(CFBundleIdentifier="com.goosemobile.app", CFBundleExecutable="goose-mobile")
        self.write_info(self.info)
        self.udid = str(uuid4()).upper()
        self.lookup = self.enterContext(patch("subprocess.check_output", return_value=f"{self.app}\n"))

    def write_info(self, value):
        (self.app / "Info.plist").write_bytes(plistlib.dumps(value))

    def test_hashes_current_executable_on_explicit_simulator(self):
        for data in (b"installed binary", b"replacement"):
            self.binary.write_bytes(data)
            self.assertEqual(measure["simulator_app_hash"](self.udid), hashlib.sha256(data).hexdigest())
        self.lookup.assert_called_with(
            ["xcrun", "simctl", "get_app_container", self.udid, "com.goosemobile.app", "app"],
            text=True)

    def test_requires_explicit_udid_before_lookup(self):
        for value in ("booted", "", None, self.udid.replace("-", "")):
            with self.subTest(value=value), self.assertRaises(ValueError):
                measure["simulator_app_hash"](value)
        self.lookup.assert_not_called()

    def test_rejects_ambiguous_or_relative_container(self):
        for path in ("", "Goose.app", f"{self.app}\n{self.app}", f"{self.app}\n\n"):
            self.lookup.return_value = path
            with self.subTest(path=path), self.assertRaises(ValueError):
                measure["simulator_app_hash"](self.udid)

    def test_failed_lookup_propagates(self):
        self.lookup.side_effect = subprocess.CalledProcessError(1, "xcrun")
        with self.assertRaises(subprocess.CalledProcessError):
            measure["simulator_app_hash"](self.udid)

    def test_requires_goose_mobile_and_local_executable(self):
        for info in ([], self.info | dict(CFBundleIdentifier="other.app"),
                     self.info | dict(CFBundleExecutable="../other"),
                     self.info | dict(CFBundleExecutable="missing")):
            self.write_info(info)
            with self.subTest(info=info), self.assertRaises(ValueError):
                measure["simulator_app_hash"](self.udid)

    def test_rejects_linked_binary(self):
        target = self.binary.rename(self.app.parent / "other")
        self.binary.symlink_to(target)
        with self.assertRaises(ValueError):
            measure["installed_app_hash"](self.app)
