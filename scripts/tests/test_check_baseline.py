"""Exercise baseline comparisons without a reviewed app revision or signed samples."""

import hashlib
import importlib.util
import json
import shutil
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
        directory = self.enterContext(tempfile.TemporaryDirectory())
        script = Path(directory) / "scripts/check-baseline.py"
        script.parent.mkdir()
        shutil.copyfile(SCRIPT, script)
        result = subprocess.run(
            [sys.executable, script, "verify"], capture_output=True, text=True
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


class FrozenReference(unittest.TestCase):
    git = ProtectedPaths.git

    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.git("init")
        (self.root / "cases").mkdir()
        (self.root / "cases/test").write_text("original")
        self.git("add", ".")
        self.git("commit", "-m", "source")
        self.base = self.git("rev-parse", "HEAD")
        self.reference = "b" * 64
        self.report = self.root / "docs/refactor/mac-verification-results.md"
        self.report.parent.mkdir(parents=True)
        self.report.write_text(f"Trial {self.base} summary {self.reference}\n")
        self.git("add", ".")
        self.git("commit", "-m", "independent report")
        self.evidence = self.git("rev-parse", "HEAD")
        self.path = self.report.with_name("protected.json")
        self.inventory = dict(files=["cases"], cases=[dict(names=["case"])],
                              platforms=dict(GooseUITests=["pilot"], GoosePerformance=["launch"]))
        self.manifest = dict(self.inventory, base=self.base, simulator_summary_sha256=self.reference,
                             report_commit=self.evidence,
                             report_sha256=hashlib.sha256(self.report.read_bytes()).hexdigest())
        self.commit_manifest(self.manifest)
        self.trusted = self.git("rev-parse", "HEAD")

    def commit_manifest(self, manifest):
        self.path.write_text(json.dumps(manifest))
        self.git("add", ".")
        self.git("commit", "-m", "manifest")

    def check(self, trusted=None):
        result = baseline.read_manifest(self.root, trusted)
        baseline.compare_inventory(result, self.inventory)
        return result

    def test_first_review_and_later_reports_preserve_identity(self):
        self.assertEqual(self.check(self.base), self.manifest)
        self.report.write_text(self.report.read_text() + "additional report\n")
        self.git("commit", "-am", "append")
        self.assertEqual(self.check(self.trusted), self.manifest)
        self.assertEqual(self.check(), self.manifest)

    def test_committed_manifest_replacement_fails_locally_and_in_ci(self):
        self.commit_manifest(self.manifest | dict(files=["cases/test"]))
        for revision in (None, self.trusted):
            with self.subTest(revision=revision), self.assertRaisesRegex(ValueError, "manifest"):
                self.check(revision)

    def test_unavailable_trusted_commit_cannot_bootstrap(self):
        with self.assertRaises(ValueError):
            self.check("c"*40)

    def test_old_report_must_still_match_and_only_allow_appends(self):
        self.report.write_text("altered")
        self.git("commit", "-am", "replacement")
        with self.assertRaisesRegex(ValueError, "report"):
            self.check()

    def test_reference_requires_exact_build_and_summary_in_published_report(self):
        for field, value in dict(report_sha256="f"*64, simulator_summary_sha256="d"*64,
                                 base=self.evidence, report_commit=self.base).items():
            with self.subTest(field=field), self.assertRaises(ValueError):
                baseline.check_reference(self.root, self.manifest | {field: value})

    def test_report_commit_must_publish_both_identities_together(self):
        other_digest = "c" * 64
        other_build = self.trusted
        self.report.write_text(self.report.read_text() + f"Trial {other_build} summary {other_digest}\n")
        self.git("commit", "-am", "second independent report")
        latest = self.manifest | dict(report_commit=self.git("rev-parse", "HEAD"),
                                      report_sha256=hashlib.sha256(self.report.read_bytes()).hexdigest())
        for build, digest in [(self.base, other_digest), (other_build, self.reference),
                              (self.base, self.reference)]:
            with self.subTest(build=build, digest=digest), self.assertRaisesRegex(ValueError, "report"):
                baseline.check_reference(self.root, latest | dict(base=build, simulator_summary_sha256=digest))
        baseline.check_reference(self.root, latest | dict(base=other_build, simulator_summary_sha256=other_digest))

    def test_report_commit_cannot_overwrite_earlier_results(self):
        self.report.write_text(f"Only trial {self.base} summary {self.reference}\n")
        self.git("commit", "-am", "discard earlier results")
        replacement = self.manifest | dict(report_commit=self.git("rev-parse", "HEAD"),
                                           report_sha256=hashlib.sha256(self.report.read_bytes()).hexdigest())
        with self.assertRaisesRegex(ValueError, "report"):
            baseline.check_reference(self.root, replacement)

    def test_disposable_checkout_rejects_fixture_edits_but_accepts_an_adapter(self):
        adapter = self.root / "adapter.py"
        adapter.write_text("# trial adapter")
        self.git("add", ".")
        self.git("commit", "-m", "adapter")
        self.assertEqual(self.check(self.trusted), self.manifest)
        (self.root / "cases/test").write_text("changed")
        with self.assertRaisesRegex(ValueError, "changed protected paths"):
            self.check(self.trusted)

    def test_shallow_history_must_be_fetched_before_verification(self):
        clone = Path(self.enterContext(tempfile.TemporaryDirectory())) / "clone"
        self.git("clone", "--depth=1", self.root.as_uri(), str(clone))
        with self.assertRaisesRegex(ValueError, "full history"):
            baseline.read_manifest(clone, self.trusted)
        self.git("-C", str(clone), "fetch", "--unshallow")
        self.assertEqual(baseline.read_manifest(clone, self.trusted), self.manifest)

    def test_manifest_cannot_narrow_inventory(self):
        for key, change in dict(files=[], cases=[], platforms={"GooseUITests": ["pilot"]}).items():
            with self.subTest(key=key), self.assertRaises(ValueError):
                baseline.compare_inventory(self.manifest | {key: change}, self.inventory)


class CandidateInventory(unittest.TestCase):
    def setUp(self):
        import shutil

        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.ios = self.root / "tests/ios"
        shutil.copytree(SCRIPT.parents[1] / "tests/ios", self.ios)

    def test_platforms_are_separate_and_complete(self):
        platforms = baseline.platform_cases(self.root)
        self.assertEqual(len(platforms["GooseUITests"]), 9)
        self.assertEqual(len(platforms["GoosePerformance"]), 6)
        self.assertIn("MobileTests/testDrawerAndRefresh", platforms["GooseUITests"])
        self.assertIn("WorkloadTests/testRecovery", platforms["GoosePerformance"])

    def test_empty_or_duplicate_method_and_conditional_suite_are_rejected(self):
        source = self.ios / "Cases/GooseTests.swift"
        original = source.read_text()
        for change in ("", original + original, "#if targetEnvironment(simulator)\n" + original + "#endif\n"):
            with self.subTest(length=len(change)), self.assertRaises(ValueError):
                source.write_text(change)
                baseline.platform_cases(self.root)

    def test_omitted_source_is_rejected(self):
        project = self.ios / "GooseUITests.xcodeproj/project.pbxproj"
        project.write_text(project.read_text().replace("Cases/GooseTests.swift", "Driver/Other.swift"))
        with self.assertRaises(ValueError):
            baseline.platform_cases(self.root)

    def test_swapped_repeated_or_disabled_scheme_selection_is_rejected(self):
        schemes = self.ios / "GooseUITests.xcodeproj/xcshareddata/xcschemes"
        for path in schemes.glob("*.xcscheme"):
            original = path.read_text()
            for old, new in [('skipped="NO"', 'skipped="YES"'),
                             ("WorkloadTests", "MobileTests"),
                             ("WorkloadTests", "CoreMeasurements")]:
                with self.subTest(path=path.name, change=new), self.assertRaises(ValueError):
                    path.write_text(original.replace(old, new))
                    baseline.platform_cases(self.root)
            path.write_text(original)

    def test_rust_scope_keeps_same_name_in_distinct_packages(self):
        app = ("goose-mobile", "bin", "goose-mobile", "behavior::send")
        private = (*app[:3], "views::send")
        goose = ("mock-goose-server", "test", "workload", "reset")
        code = ("mock-opencode-server", "test", "workload", "reset")
        cases = baseline.rust_cases([app, private, goose, code])
        self.assertEqual(cases, baseline.rust_cases([code, goose, app]))
        self.assertEqual([entry["names"] for entry in cases], [["behavior::send"], ["reset"], ["reset"]])
        for bad in ([], [private, goose], [app], [app, goose, goose], [app, (*goose[:3], "")]):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                baseline.rust_cases(bad)

    def test_coverage_cannot_move_between_targets_with_the_same_total(self):
        app = ("goose-mobile", "bin", "goose-mobile", "behavior::send")
        original = ("mock-goose-server", "test", "workload", "reset")
        moved = ("mock-opencode-server", "test", "workload", "reset")
        expected = baseline.rust_cases([app, original])
        with self.assertRaises(ValueError):
            baseline.check_rust_cases(expected, [app, moved], self.fail)

    def test_candidates_protect_scenarios_and_data_without_freezing_adapters(self):
        root = SCRIPT.parents[1]
        cases = baseline.rust_cases([
            ("goose-mobile", "bin", "goose-mobile", "behavior::send"),
            ("mock-goose-server", "test", "workload", "reset"),
            ("mock-opencode-server", "test", "workload", "reset"),
            ("goose-acp-client", "test", "integration", "request"),
        ])
        paths = baseline.candidate_files(root, cases)
        for name in ("tests/behavior", "tests/fixtures", "tests/ios/Performance",
                     "crates/goose-acp-client/tests/integration",
                     "crates/goose-acp-client/tests/fixtures",
                     "crates/mock-goose-server/tests/workload.rs",
                     "crates/mock-opencode-server/tests/workload.rs",
                     "crates/mock-goose-server/examples/ios_sessions.rs"):
            self.assertIn(name, paths)
        for adapter in ("tests/support", "tests/ios/Driver", "crates/mock-goose-server/tests/common"):
            self.assertFalse(any(Path(adapter).is_relative_to(path) for path in paths))

    def test_each_target_must_pass_its_own_cases(self):
        rows = [("goose-mobile", "bin", "goose-mobile", "behavior::send"),
                ("mock-goose-server", "test", "workload", "reset")]
        cases = baseline.rust_cases(rows)
        calls = []

        def passing(**kwargs):
            calls.append(kwargs["prefix"])
            return kwargs["names"]

        baseline.check_rust_cases(cases, rows, passing)
        self.assertEqual(calls, ["behavior::", None])
        with self.assertRaises(ValueError):
            baseline.check_rust_cases(cases, rows, lambda **kwargs: [])
