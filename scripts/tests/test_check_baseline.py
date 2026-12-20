"""Exercise baseline comparisons without a reviewed app revision or signed samples."""

import importlib.util
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).parents[1] / "check-baseline.py"
spec = importlib.util.spec_from_file_location("baseline", SCRIPT)
baseline = importlib.util.module_from_spec(spec)
spec.loader.exec_module(baseline)


class PassingCases(unittest.TestCase):
    def test_protected_case_cannot_disappear(self):
        for actual in ([], ["A"], ["A", "A"], ["A", "A", "B"], ["A", "C"]):
            with self.subTest(actual=actual), self.assertRaises(ValueError):
                baseline.verify([], actual, ["A", "B"])
        baseline.verify([], ["B", "A"], ["A", "B"])
        baseline.verify([], ["B", "A", "A"], ["A", "B", "A"])
        for expected in ([], [" "]):
            with self.assertRaises(ValueError):
                baseline.verify([], expected, expected)

    def test_cli_cannot_certify_an_uncalibrated_baseline(self):
        result = subprocess.run(
            [sys.executable, SCRIPT, "verify"], capture_output=True, text=True
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("uncalibrated", result.stderr)


class ProtectedPaths(unittest.TestCase):
    def git(self, *args):
        return subprocess.run(
            ["git", "-c", "user.name=Test", "-c", "user.email=test@example.org",
             "-c", "commit.gpgSign=false", *args],
            cwd=self.root, capture_output=True, text=True, check=True,
        ).stdout.strip()

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        self.git("init")
        self.fixture = self.root / "fixtures" / "case[1]"
        self.fixture.parent.mkdir()
        self.fixture.write_bytes(b"A")
        self.adapter = self.fixture.with_name("case1")
        self.adapter.write_bytes(b"A")
        self.git("add", ".")
        self.git("commit", "-m", "base")
        self.base = self.git("rev-parse", "HEAD")

    def changes(self, *paths):
        return baseline.changed_paths(self.root, self.base, list(paths))

    def test_adapter_only_change_does_not_match_literal_fixture(self):
        self.adapter.write_bytes(b"B")
        self.git("commit", "-am", "adapter")
        self.assertEqual(self.changes("fixtures/case[1]"), [])
        self.assertEqual(self.changes("fixtures/"), ["fixtures/case1"])

    def test_one_byte_change_is_visible_in_each_layer_even_when_restored(self):
        name = "fixtures/case[1]"
        self.fixture.write_bytes(b"B")
        self.assertEqual(self.changes(name), [name])
        self.git("add", ".")
        self.fixture.write_bytes(b"A")
        self.assertEqual(self.changes(name), [name])
        self.git("commit", "-m", "changed fixture")
        self.git("add", ".")
        changed = self.changes(name, "fixtures")
        self.assertEqual(changed, [name])
        with self.assertRaises(ValueError):
            baseline.verify(changed, ["A"], ["A"])

    def test_directory_includes_deletions_and_untracked_descendants(self):
        self.fixture.unlink()
        nested = self.fixture.parent / "nested"
        nested.mkdir()
        (nested / "new\ncase").write_bytes(b"B")
        self.assertEqual(self.changes("fixtures"), ["fixtures/case[1]", "fixtures/nested/new\ncase"])

    def test_empty_invalid_or_missing_protected_paths_fail(self):
        for paths in ([], [""], ["../outside"], ["fixtures", "missing"]):
            with self.subTest(paths=paths), self.assertRaises(ValueError):
                baseline.changed_paths(self.root, self.base, paths)

    def test_base_requires_full_commit_id(self):
        for base in ("", "HEAD", self.base[:8], "0" * 40, self.git("rev-parse", "HEAD^{tree}")):
            with self.subTest(base=base), self.assertRaises(ValueError):
                baseline.changed_paths(self.root, base, ["fixtures"])

    def test_shallow_checkout_requires_the_exact_base_to_be_available(self):
        self.fixture.write_bytes(b"B")
        self.git("commit", "-am", "changed fixture")
        with tempfile.TemporaryDirectory() as clone:
            self.git("clone", "--depth=1", self.root.as_uri(), clone)
            with self.assertRaisesRegex(ValueError, self.base):
                baseline.changed_paths(Path(clone), self.base, ["fixtures"])
            self.git("-C", clone, "fetch", "--depth=1", "origin", self.base)
            self.assertEqual(
                baseline.changed_paths(Path(clone), self.base, ["fixtures"]),
                ["fixtures/case[1]"],
            )
