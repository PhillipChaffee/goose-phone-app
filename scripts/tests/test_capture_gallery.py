"""Check capture and rendering without touching the repository gallery."""

from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


class PhoneCaptureTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        (root / "scripts").mkdir()
        (root / "docs").mkdir()
        features = root / "assets/features"
        features.mkdir(parents=True)
        for filename in ["skills.css", "recipes.css"]:
            (features / filename).touch()
        self.generator = root / "scripts/capture-gallery.py"
        shutil.copyfile(Path(__file__).parents[1] / self.generator.name, self.generator)
        self.store = root / "docs/gallery-states.json"
        self.gallery = root / "docs/style-gallery.html"
        self.log = root / "phone.log"

    def capture(self, *args):
        return subprocess.run(
            [sys.executable, "-B", self.generator, *args], capture_output=True, text=True
        )

    def test_render_preserves_capture_bytes_and_matches_log_generation(self):
        self.log.write_text('@@DOM@@chat@@<div class="app">Bash &amp; text</div>@@ENDDOM@@')
        self.assertEqual(self.capture(self.log).returncode, 0)
        expected = self.gallery.read_bytes()
        self.gallery.unlink()
        evidence = self.store.read_bytes() + b"\n"
        self.store.write_bytes(evidence)
        self.assertEqual(self.capture("--render").returncode, 0)
        self.assertEqual(self.store.read_bytes(), evidence)
        self.assertEqual(self.gallery.read_bytes(), expected)
        self.assertEqual(expected.count(b"<iframe class="), 1)
        self.assertLess(expected.index(b"shared.css"), expected.index(b"recipes.css"))
        self.assertLess(expected.index(b"recipes.css"), expected.index(b"skills.css"))
        self.assertNotIn(b"macos.css", expected)

    def test_rejects_window_or_empty_input_before_writing(self):
        for store in ['{}', '{"desktop-chat":"<div></div>"}']:
            with self.subTest(store=store):
                self.store.write_text(store)
                self.assertNotEqual(self.capture("--render").returncode, 0)
                self.assertEqual(self.store.read_text(), store)
                self.assertFalse(self.gallery.exists())
