"""Exercise the same path and event selection as the UI audit job."""

from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "mobile-layout-mode.sh"


class MobileLayoutMode(unittest.TestCase):
    def setUp(self):
        self.repo = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.git("init", "-q")
        self.git("config", "user.name", "Layout test")
        self.git("config", "user.email", "layout@example.invalid")
        self.base = self.commit("README.md")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.repo, text=True).strip()

    def commit(self, path):
        file = self.repo / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(path)
        self.git("add", "-A")
        self.git("commit", "-qm", "update")
        return self.git("rev-parse", "HEAD")

    def mode(self, event, ref, base, head):
        return subprocess.check_output(
            ["bash", SCRIPT, event, ref, base, head], cwd=self.repo, text=True,
            stderr=subprocess.DEVNULL,
        ).strip()

    def test_release_dispatch_and_unknown_base_use_full(self):
        for event, ref in [("release", "refs/tags/1.0"), ("push", "refs/tags/1.0"),
                           ("workflow_dispatch", "refs/heads/main")]:
            self.assertEqual(self.mode(event, ref, self.base, self.base), "full")
        for base in ["", "0" * 40]:
            self.assertEqual(self.mode("push", "refs/heads/main", base, self.base), "full")

    def test_paths_and_renames_on_push_and_pull_request(self):
        for name, expected in [("docs/run notes.md", "routine"),
                               ("scripts/tests/test_performance_fixtures.py", "routine"),
                               ("src/views/shared/sheet with spaces.rs", "full"),
                               ("assets/styles/large text.css", "full"),
                               ("scripts/tests/mobile-actions.js", "full")]:
            head = self.commit(name)
            for event, ref in [("pull_request", "refs/pull/1/merge"), ("push", "refs/heads/main")]:
                self.assertEqual(self.mode(event, ref, self.base, head), expected, name)
            self.base = head
        self.git("mv", "assets/styles/large text.css", "docs/old style.txt")
        self.git("commit", "-qm", "move out of assets")
        self.assertEqual(self.mode("push", "refs/heads/main", self.base, "HEAD"), "full")
