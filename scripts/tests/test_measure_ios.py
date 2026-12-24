"""Exercise capture identity and completeness without Xcode or a connected phone."""

import hashlib
import importlib.util
import json
import plistlib
import runpy
import subprocess
import tempfile
import time
import unittest
from contextlib import contextmanager
from pathlib import Path
from unittest.mock import patch
from uuid import uuid4

SCRIPT = Path(__file__).resolve().parents[1] / "measure-ios.py"
SPEC = importlib.util.spec_from_file_location("measure_ios", SCRIPT)
measure_ios = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(measure_ios)

platform_cases = runpy.run_path(str(SCRIPT.with_name("check-baseline.py")))["platform_cases"]
DEVICE = "synthetic-phone"
FUNCTIONAL = "GooseUITests"
PERFORMANCE = "GoosePerformance"
EXPECTED = {
    FUNCTIONAL: ["ChatTests/testSend", "ChatTests/testSwitch"],
    PERFORMANCE: ["CoreMeasurements/testSwitch", "WorkloadTests/testCode"],
}
METRICS = [
    dict(case=case, scenario=scenario, metric=metric, unit="ms", direction="lower", resolution=1)
    for case, scenario, metric in (
        (EXPECTED[PERFORMANCE][0], "seeded", "first-text"),
        (EXPECTED[PERFORMANCE][0], "seeded", "ready"),
        (EXPECTED[PERFORMANCE][1], "cached", "ready"),
        (EXPECTED[PERFORMANCE][1], "fresh", "ready"),
    )
]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class CalibratedManifestTests(unittest.TestCase):
    def setUp(self):
        path = SCRIPT.parents[1] / "tests/fixtures/performance/v1.json"
        self.fixture = json.loads(path.read_bytes())
        self.cases = list(self.fixture["simulator_intervals"])
        self.metrics = [
            dict(case=case, scenario=scenario, metric=name, unit=unit,
                 direction="lower", resolution=1)
            for inventory in ("simulator_intervals", "phone_observations")
            for case, scenarios in self.fixture[inventory].items()
            for scenario, fields in scenarios.items()
            for name, unit in fields.items()
        ]

    def test_uncalibrated_fixture_only_supports_mock_and_simulator(self):
        measure_ios.FIXTURES["validate"](self.fixture)
        with self.assertRaisesRegex(ValueError, "metrics"):
            measure_ios.required_intervals(self.fixture, self.cases)

    def test_controller_and_collector_accept_complete_retained_launch_modes(self):
        for omit in (None, "first-install", "process-relaunch"):
            with self.subTest(omit=omit):
                metrics = [m for m in self.metrics if m["scenario"] != omit]
                fixture = self.fixture | dict(metrics=metrics)
                measure_ios.FIXTURES["validate"](fixture)
                required = measure_ios.required_intervals(fixture, self.cases)
                self.assertEqual(sum(map(len, required.values())), 111 if omit else 115)

    def test_both_paths_reject_partial_or_changed_calibrations(self):
        first, *rest = self.metrics
        for name, metrics in {
            "scenario": [m for m in self.metrics if m["scenario"] != "silent"],
            "launch": [m for m in self.metrics if m["case"] != "CoreMeasurements/testLaunchAndConnect"],
            "partial-launch": rest,
            "phone": self.metrics[:-1],
            "unit": [first | dict(unit="ms"), *rest],
            "unknown": [first | dict(metric="unexpected"), *rest],
            "duplicate": [first, *self.metrics],
            "direction": [first | dict(direction="other"), *rest],
            "resolution": [first | dict(resolution=True), *rest],
        }.items():
            fixture = self.fixture | dict(metrics=metrics)
            with self.subTest(name=name, source="collector"), self.assertRaises(ValueError):
                measure_ios.required_intervals(fixture, self.cases)
            with self.subTest(name=name, source="controller"), self.assertRaises(ValueError):
                measure_ios.FIXTURES["validate"](fixture)

    def test_complete_scheme_cannot_replace_v1_with_a_standalone_metric_list(self):
        with self.assertRaises(ValueError):
            measure_ios.required_intervals({"metrics": self.metrics}, self.cases)

    def test_collector_rechecks_underlying_workload(self):
        self.fixture["scenarios"]["seeded"]["bytes"] += 1
        with self.assertRaises(ValueError):
            measure_ios.required_intervals(self.fixture | dict(metrics=self.metrics), self.cases)


class FakeRunner:
    def __init__(self):
        self.install_exit = 0
        self.scheme_exits = {}
        self.installs = []
        self.checks = []
        self.runs = []
        self.mutate = lambda result: None

    def mock_revision(self):
        return "c" * 40

    def install(self, app, device):
        self.installs.append((app, device))
        self.binary_hash = digest(app / "goose-mobile")
        return self.install_exit

    def installed_hash(self, device):
        self.checks.append((device, len(self.runs)))
        return self.binary_hash

    def run(self, scheme, device, bundle, run_id, iterations):
        self.runs.append((scheme, device, bundle, run_id, iterations))
        result = dict(run=run_id, scheme=scheme, device=device, started_ns=time.time_ns())
        result["cases"] = [
            dict(case=case, iteration=index, status="passed",
                 invocation=str(uuid4()), warmup=index == 0)
            for case in EXPECTED[scheme]
            for index in range(0 if scheme == PERFORMANCE else 1, iterations + 1)
        ]
        if scheme == PERFORMANCE:
            result["cases"] = [
                dict(row, invocation=str(uuid4()), scenario=scenario, intervals=[
                    dict(metric=m["metric"], unit=m["unit"], value=0)
                    for m in METRICS if (m["case"], m["scenario"]) == (row["case"], scenario)
                ])
                for row in result["cases"]
                for scenario in sorted({m["scenario"] for m in METRICS if m["case"] == row["case"]})
            ]
        count = len(EXPECTED[scheme])
        result["xctest_summary"] = dict(
            startTime=result["started_ns"] / 1e9, finishTime=time.time_ns() / 1e9,
            result="Passed", totalTestCount=count, passedTests=count, failedTests=0,
            skippedTests=0, expectedFailures=0, devicesAndConfigurations=[dict(device=dict(deviceId=device))],
        )
        methods = [dict(nodeType="Test Case", nodeIdentifier=f"{case}()", result="Passed")
                   for case in reversed(EXPECTED[scheme])]
        result["xctest_tests"] = dict(testNodes=[
            dict(nodeType="UI test bundle", name="GooseUITests", children=methods)
        ])
        self.mutate(result)
        bundle.mkdir()
        (bundle / "summary.json").write_text(json.dumps(result))
        return self.scheme_exits.get(bundle.stem, 0)

    def read_summary(self, bundle):
        return json.loads((bundle / "summary.json").read_text())


class CaptureTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        base = Path(temporary.name).resolve()
        self.root = base / "checkout"
        self.fixture = self.root / "tests/fixtures/performance/v1.json"
        self.fixture.parent.mkdir(parents=True)
        self.fixture.write_text(json.dumps({"metrics": METRICS}))
        self.git("init", "-q")
        self.git("add", ".")
        self.git("-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                 "commit", "--no-gpg-sign", "-qm", "fixture")
        self.revision = self.git("rev-parse", "HEAD")
        self.app = base / "Goose.app"
        self.app.mkdir()
        self.binary = self.app / "goose-mobile"
        self.binary.write_bytes(b"synthetic executable")
        self.plist = self.app / "Info.plist"
        self.plist.write_bytes(plistlib.dumps(dict(
            CFBundleIdentifier="com.goosemobile.app", CFBundleExecutable=self.binary.name,
            CFBundleSupportedPlatforms=["iPhoneOS"],
        )))
        codesign = patch.object(measure_ios.subprocess, "call", return_value=0)
        self.codesign = codesign.start()
        self.addCleanup(codesign.stop)
        self.runner = FakeRunner()
        self.build = dict(
            source_sha=self.revision, bundle_id="com.goosemobile.app",
            app_hash=digest(self.binary), build_mode="release", signing_mode="development",
            xcode="16.3", rust="1.90", fixture_digest=digest(self.fixture),
            mock_revision=self.runner.mock_revision(),
        )
        self.out = base / "capture"

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, text=True).strip()

    def collect(self):
        Path(f"{self.app}.build.json").write_text(json.dumps(self.build))
        return measure_ios.collect(
            self.revision, self.app, DEVICE, self.out,
            runner=self.runner, root=self.root, expected=EXPECTED,
        )

    def verify_capture(self):
        measure_ios.verify_capture(self.out, self.build, DEVICE, self.fixture, EXPECTED,
                                   self.runner.read_summary)

    def observations(self):
        self.collect()
        observations = {}
        for label in ("performance-1", "performance-2"):
            summary = self.runner.read_summary(self.out / f"{label}.xcresult")
            for row in summary["cases"]:
                observations[row["invocation"]] = dict(
                    cadence="steady", route="loopback", cache="cold", power="battery",
                    thermal="nominal", methods={i["metric"]: "XCTest" for i in row["intervals"]},
                )
        return observations

    def export(self, observations, *, symbols="release-symbols"):
        return measure_ios.export_samples(
            self.out, self.build, DEVICE, self.fixture, EXPECTED, self.runner.read_summary,
            observations, device_model="iPhone16,1", os_version="18.4", symbols=symbols,
        )

    def calibrated_fixture(self):
        fixture = measure_ios.FIXTURES["scenarios"]()
        metrics = [
            dict(case=case, scenario=mode, metric=name, unit=unit, direction="lower", resolution=1)
            for key in ("simulator_intervals", "phone_observations")
            for case, modes in fixture[key].items() for mode, fields in modes.items()
            for name, unit in fields.items() if mode != "first-install"
        ]
        self.fixture.write_text(json.dumps(fixture | {"metrics": metrics}))
        self.git("add", ".")
        self.git("-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                 "commit", "--no-gpg-sign", "-qm", "synthetic calibrated fixture")
        self.revision = self.git("rev-parse", "HEAD")
        self.build.update(source_sha=self.revision, fixture_digest=digest(self.fixture))
        return fixture, metrics

    def test_reduced_or_substituted_functional_inventory_cannot_authorize_device_capture(self):
        _, metrics = self.calibrated_fixture()
        inventory = platform_cases(SCRIPT.parents[1])
        names = inventory[FUNCTIONAL]
        for cases in (names[:-1], names[:-1] + ["Other/testWrong"], names + ["Other/testExtra"]):
            with self.subTest(cases=cases), patch.dict(EXPECTED, inventory | {FUNCTIONAL: cases}), \
                    patch(__name__ + ".METRICS", metrics):
                with self.assertRaisesRegex(ValueError, "functional"):
                    self.collect()
                self.assertFalse(self.runner.installs)
                with self.assertRaisesRegex(ValueError, "functional"):
                    self.verify_capture()

    def test_complete_device_sets_replay_separate_xctest_and_phone_readings(self):
        fixture, metrics = self.calibrated_fixture()
        observations = {}

        def split(summary):
            if summary["scheme"] == FUNCTIONAL:
                return
            readings = []
            for row in summary["cases"]:
                fields = fixture["phone_observations"].get(row["case"], {}).get(row["scenario"], {})
                methods = {}
                phone = []
                for interval in row["intervals"]:
                    name = interval["metric"]
                    methods[name] = "Instruments" if name in fields else "XCTest"
                    if name in fields:
                        if name in ("duration", "scroll.duration"):
                            interval["value"] = 10
                        phone.append(interval)
                observations[row["invocation"]] = dict(
                    cadence="steady", route="private", cache="cold", power="battery",
                    thermal="nominal", brightness=0.5, methods=methods)
                if fields:
                    row["intervals"] = [i for i in row["intervals"] if i["metric"] not in fields]
                    identity = {k: row[k] for k in ("case", "scenario", "iteration", "warmup", "invocation")}
                    readings.append(dict(identity, run=summary["run"], intervals=phone))
            summary["phone_observations"] = readings[::-1]

        self.runner.mutate = split
        with patch.dict(EXPECTED, platform_cases(SCRIPT.parents[1])), \
                patch(__name__ + ".METRICS", metrics):
            self.collect()
            self.verify_capture()
            rows = measure_ios.COMPARATOR["read_samples"](self.export(observations))
            self.assertEqual(len(rows), 111 * 22)
            self.assertEqual(sum(row["method"] == "Instruments" for row in rows), 33 * 22)

    def test_verify_retained_samples_against_digest_and_capture(self):
        observations = self.observations()
        path = self.export(observations)
        original = path.read_bytes()
        checksum = digest(path)

        def verify(expected_digest=checksum):
            return measure_ios.verify_samples(
                self.out, self.build, DEVICE, self.fixture, EXPECTED, self.runner.read_summary,
                observations, device_model="iPhone16,1", os_version="18.4", symbols="release-symbols",
                expected_digest=expected_digest,
            )

        self.assertEqual(verify(), path)
        for invalid in (None, "bad", "0" * 64):
            with self.assertRaises(ValueError):
                verify(invalid)
        lines = original.splitlines(keepends=True)
        row = json.loads(lines[0])
        row["value"] += 1
        for altered in (lines[1:], lines[::-1], [json.dumps(row).encode() + b"\n"] + lines[1:],
                        [b'{"pass":true,' + lines[0][1:]] + lines[1:]):
            path.write_bytes(b"".join(altered))
            with self.assertRaises(ValueError):
                verify(digest(path))
            self.assertEqual(path.read_bytes(), b"".join(altered))
        path.write_bytes(original)
        observation = next(iter(observations.values()))
        observation["thermal"] = "serious"
        with self.assertRaises(ValueError):
            verify()
        observation["thermal"] = "nominal"
        backup = path.rename(self.out / "backup")
        path.symlink_to(backup)
        with self.assertRaises(ValueError):
            verify()
        path.unlink()
        backup.rename(path)
        (self.out / "functional.xcresult" / "extra").write_text("changed")
        with self.assertRaises(ValueError):
            verify()

    def test_export_keeps_sets_warmups_and_invocation_identity(self):
        def set_values(summary):
            if summary["scheme"] == PERFORMANCE:
                for case in summary["cases"]:
                    for interval in case["intervals"]:
                        interval["value"] = case["iteration"] or 999

        self.runner.mutate = set_values
        observations = self.observations()
        path = self.export(observations)
        self.assertEqual(path, self.out / "samples.jsonl")
        self.verify_capture()
        self.assertNotIn(DEVICE, path.read_text())
        self.assertNotIn(str(self.root.parent), path.read_text())
        rows = measure_ios.COMPARATOR["read_samples"](path)
        self.assertEqual(len(rows), 88)
        self.assertEqual({r["fixture_bytes"] for r in rows}, {self.fixture.stat().st_size})
        self.assertEqual({r["fixture_digest"] for r in rows}, {digest(self.fixture)})
        self.assertEqual({r["device_key"] for r in rows}, {hashlib.sha256(DEVICE.encode()).hexdigest()})
        self.assertEqual(sum(r["warmup"] for r in rows), 8)
        self.assertEqual({r["invocation"] for r in rows}, set(observations))
        for n in (1, 2):
            record = json.loads((self.out / f"performance-{n}.json").read_text())
            group = [r for r in rows if r["set"] == n]
            self.assertEqual(len(group), 44)
            self.assertEqual({r["run"] for r in group}, {record["run"]})
            self.assertEqual({r["trace"] for r in group}, {record["bundle_digest"]})
        report = measure_ios.COMPARATOR["compare"](rows, rows, control=True, metrics=METRICS)
        self.assertEqual([g["reference_count"] for g in report["groups"]], [20] * 4)
        self.assertEqual([g["reference_median"] for g in report["groups"]], [5.5] * 4)
        with self.assertRaises(FileExistsError):
            self.export(observations)
        self.assertEqual(measure_ios.COMPARATOR["read_samples"](path), rows)

    def test_export_rejects_missing_extra_or_mislabelled_observations(self):
        observations = self.observations()
        key = next(iter(observations))
        bad = observations[key] | {"methods": {"unrelated": "XCTest"}}
        for change in (None, {}, observations | {str(uuid4()): bad}, observations | {key: bad},
                       observations | {key: observations[key] | {"thermal": ""}}):
            with self.assertRaises(ValueError):
                self.export(change)
            self.assertFalse((self.out / "samples.jsonl").exists())

    def test_export_rejects_device_and_endpoint_labels_before_writing(self):
        observations = self.observations()
        for field, label in (("cache", f"cold-{DEVICE.upper()}"), ("route", "https://example.test:443"),
                             ("route", "192.0.2.1"), ("route", "2001:db8::1"), ("route", "example.test")):
            with self.subTest(field=field, label=label):
                changed = {uid: row | {field: label} for uid, row in observations.items()}
                with self.assertRaises(ValueError) as caught:
                    self.export(changed)
                self.assertNotIn(label, str(caught.exception))
                self.assertFalse((self.out / "samples.jsonl").exists())

    def test_export_rejects_endpoint_in_observation_method(self):
        observations = self.observations()
        for row in observations.values():
            row["methods"] = dict.fromkeys(row["methods"], "example.test:4385")
        with self.assertRaises(ValueError):
            self.export(observations)
        self.assertFalse((self.out / "samples.jsonl").exists())

    def test_export_rejects_local_symbols_path(self):
        observations = self.observations()
        with self.assertRaises(ValueError):
            self.export(observations, symbols="/Users/test/private.dSYM")
        self.assertFalse((self.out / "samples.jsonl").exists())

    def test_export_requires_zero_control_delta_for_every_metric(self):
        observations = self.observations()
        last = list(observations.values())[-1]
        last["thermal"] = "serious"
        with self.assertRaisesRegex(ValueError, "control"):
            self.export(observations)
        self.assertFalse((self.out / "samples.jsonl").exists())
        self.verify_capture()
        last["thermal"] = "nominal"
        self.assertTrue(self.export(observations).is_file())

    def test_export_rejects_different_energy_durations_across_sets(self):
        with self.energy_observations(vary_measured=True) as observations:
            with self.assertRaisesRegex(ValueError, "energy window durations"):
                self.export(observations)
            self.assertFalse((self.out / "samples.jsonl").exists())

    def test_export_allows_different_energy_warmup_durations(self):
        with self.energy_observations() as observations:
            self.assertTrue(self.export(observations).is_file())

    def test_energy_export_requires_brightness_and_retains_it_for_replay(self):
        with self.energy_observations() as observations:
            last = list(observations.values())[-1]
            for value in (None, 0.75):
                if value is None:
                    del last["brightness"]
                else:
                    last["brightness"] = value
                with self.subTest(brightness=value), self.assertRaises(ValueError):
                    self.export(observations)
                self.assertFalse((self.out / "samples.jsonl").exists())
            last["brightness"] = 0.5
            path = self.export(observations)
            self.assertEqual({json.loads(line)["brightness"] for line in path.read_bytes().splitlines()}, {0.5})
            for observed in observations.values():
                observed["brightness"] = 0.6
            with self.assertRaises(ValueError):
                measure_ios.verify_samples(
                    self.out, self.build, DEVICE, self.fixture, EXPECTED, self.runner.read_summary,
                    observations, device_model="iPhone16,1", os_version="18.4", symbols="release-symbols",
                    expected_digest=digest(path),
                )

    @contextmanager
    def energy_observations(self, *, vary_measured=False):
        from unittest.mock import patch

        case = "WorkloadTests/testRecovery"
        fields = measure_ios.FIXTURES["phone_observations"]()[case]
        metrics = [
            dict(case=case, scenario=mode, metric=name, unit=unit, direction="lower", resolution=1)
            for mode in ("idle-window", "stream-window") for name, unit in fields[mode].items()
        ]
        self.fixture.write_text(json.dumps({"metrics": metrics}))
        self.git("add", ".")
        self.git("-c", "user.name=Test", "-c", "user.email=test@example.invalid",
                 "commit", "--no-gpg-sign", "-qm", "energy fixture")
        self.revision = self.git("rev-parse", "HEAD")
        self.build.update(source_sha=self.revision, fixture_digest=digest(self.fixture))

        def set_duration(summary):
            for row in summary["cases"]:
                for field in row.get("intervals", []):
                    if field["metric"] == "duration":
                        vary = vary_measured or row["warmup"]
                        field["value"] = 40 if vary and len(self.runner.runs) == 3 else 30

        self.runner.mutate = set_duration
        with patch.dict(EXPECTED, {PERFORMANCE: [case]}), patch(__name__ + ".METRICS", metrics):
            observations = self.observations()
            self.verify_capture()
            for observed in observations.values():
                observed["brightness"] = 0.5
            yield observations

    def test_export_checks_last_bundle_before_writing(self):
        observations = self.observations()
        (self.out / "performance-2.xcresult/changed").touch()
        with self.assertRaisesRegex(ValueError, "does not match"):
            self.export(observations)
        self.assertFalse((self.out / "samples.jsonl").exists())

    def test_duplicate_build_identity_is_rejected_before_installation(self):
        record = Path(f"{self.app}.build.json")
        record.write_text('{"source_sha":"stale",' + json.dumps(self.build)[1:])
        with self.assertRaisesRegex(ValueError, "duplicate"):
            measure_ios.collect(self.revision, self.app, DEVICE, self.out,
                                runner=self.runner, root=self.root, expected=EXPECTED)
        self.assertFalse(self.runner.installs)

    def test_duplicate_retained_destination_cannot_hide_a_mismatch(self):
        self.collect()
        record = self.out / "performance-2.json"
        record.write_text('{"device":"other",' + record.read_text()[1:])
        with self.assertRaisesRegex(ValueError, "duplicate"):
            self.verify_capture()

    def test_retained_capture_requires_the_same_release_build_and_toolchain(self):
        self.collect()
        for field, value in dict(build_mode="debug", bundle_id="other", signing_mode="other",
                                 xcode="different", rust="different").items():
            with self.subTest(field=field), self.assertRaises(ValueError):
                measure_ios.verify_capture(self.out, self.build | {field: value}, DEVICE,
                                           self.fixture, EXPECTED, self.runner.read_summary)

    def test_retained_capture_rejects_malformed_identity_even_when_all_records_agree(self):
        self.collect()
        self.verify_capture()
        paths = [self.out / f"{label}.json" for label in ("functional", "performance-1", "performance-2")]
        records = {path: json.loads(path.read_text()) for path in paths}
        for field, length in (("source_sha", 40), ("mock_revision", 40), ("app_hash", 64)):
            for value in ("a" * (length - 1), "a" * (length + 1), "g" * length, "A" * length):
                with self.subTest(field=field, value=value):
                    change = {field: value}
                    for path, record in records.items():
                        path.write_text(json.dumps(record | change))
                    with self.assertRaises(ValueError):
                        measure_ios.verify_capture(self.out, self.build | change, DEVICE,
                                                   self.fixture, EXPECTED, self.runner.read_summary)

    def test_retained_capture_requires_all_three_matching_bundles(self):
        self.collect()
        self.verify_capture()
        path = self.out / "performance-2.json"
        original = json.loads(path.read_text())
        first = json.loads((self.out / "performance-1.json").read_text())
        for key, value in dict(source_sha="0" * 40, app_hash="0" * 64, device="other",
                               mock_revision="d" * 40, fixture_digest="f" * 64,
                               scheme=FUNCTIONAL, expected=[], iterations=1, installed_ns=1,
                               started_ns=first["started_ns"], completed_ns=0,
                               run=first["run"], bundle_digest=first["bundle_digest"]).items():
            with self.subTest(key=key), self.assertRaises(ValueError):
                path.write_text(json.dumps(original | {key: value}))
                self.verify_capture()
        path.unlink()
        with self.assertRaises(ValueError):
            self.verify_capture()

    def test_capture_rejects_substituted_xctest_method(self):
        def substitute(result):
            methods = result["xctest_tests"]["testNodes"][0]["children"]
            methods[0]["nodeIdentifier"] = "OtherTests/testOther()"

        self.runner.mutate = substitute
        with self.assertRaisesRegex(ValueError, "XCTest"):
            self.collect()
        self.assertFalse((self.out / "functional.json").exists())

    def test_capture_rejects_stale_xctest_start(self):
        self.runner.mutate = lambda result: result["xctest_summary"].update(startTime=1)
        with self.assertRaisesRegex(ValueError, "XCTest times"):
            self.collect()

    def test_retained_capture_rejects_previous_set_xctest_summary(self):
        self.collect()
        bundle = self.out / "performance-2.xcresult"
        changed = self.runner.read_summary(bundle)
        previous = self.runner.read_summary(self.out / "performance-1.xcresult")
        changed["xctest_summary"] = previous["xctest_summary"]
        (bundle / "summary.json").write_text(json.dumps(changed))
        sidecar = self.out / "performance-2.json"
        record = json.loads(sidecar.read_text())
        sidecar.write_text(json.dumps(record | {"bundle_digest": measure_ios.bundle_hash(bundle)}))
        with self.assertRaisesRegex(ValueError, "XCTest times"):
            self.verify_capture()

    def test_retained_capture_requires_both_xctest_views(self):
        self.collect()
        bundle = self.out / "performance-2.xcresult"
        original = self.runner.read_summary(bundle)
        sidecar = self.out / "performance-2.json"
        record = json.loads(sidecar.read_text())
        for key in ("xctest_summary", "xctest_tests"):
            with self.subTest(key=key):
                changed = original.copy()
                del changed[key]
                (bundle / "summary.json").write_text(json.dumps(changed))
                sidecar.write_text(json.dumps(record | {"bundle_digest": measure_ios.bundle_hash(bundle)}))
                with self.assertRaisesRegex(ValueError, "XCTest"):
                    self.verify_capture()

    def test_retained_capture_rechecks_each_bundle_without_pooling_sets(self):
        self.collect()
        bundle = self.out / "performance-2.xcresult"
        path = bundle / "summary.json"
        original = self.runner.read_summary(bundle)
        sidecar = self.out / "performance-2.json"
        record = json.loads(sidecar.read_text())
        earlier = self.runner.read_summary(self.out / "performance-1.xcresult")
        for change in (dict(status="skipped"), dict(intervals=[]), dict(unavailable={"ready": "unsupported"}),
                       dict(invocation=earlier["cases"][0]["invocation"])):
            with self.subTest(change=change), self.assertRaises(ValueError):
                rows = original["cases"]
                path.write_text(json.dumps(original | {"cases": [rows[0] | change, *rows[1:]]}))
                sidecar.write_text(json.dumps(record | {"bundle_digest": measure_ios.bundle_hash(bundle)}))
                self.verify_capture()

    def test_retained_capture_rejects_duplicate_expectations_even_if_recorded(self):
        self.collect()
        for scheme, labels in ((FUNCTIONAL, ["functional"]), (PERFORMANCE, ["performance-1", "performance-2"])):
            expected = EXPECTED | {scheme: EXPECTED[scheme] + EXPECTED[scheme][:1]}
            originals = {}
            for label in labels:
                path = self.out / f"{label}.json"
                originals[path] = path.read_text()
                path.write_text(json.dumps(json.loads(originals[path]) | {"expected": expected[scheme]}))
            with self.subTest(scheme=scheme), self.assertRaises(ValueError):
                measure_ios.verify_capture(self.out, self.build, DEVICE, self.fixture, expected,
                                           self.runner.read_summary)
            for path, original in originals.items():
                path.write_text(original)

    def test_repeated_run_fails_even_with_matching_summary_and_digest(self):
        self.collect()
        first = json.loads((self.out / "performance-1.json").read_text())
        bundle = self.out / "performance-2.xcresult"
        summary = self.runner.read_summary(bundle) | {"run": first["run"]}
        (bundle / "summary.json").write_text(json.dumps(summary))
        path = self.out / "performance-2.json"
        record = json.loads(path.read_text())
        record.update(run=first["run"], bundle_digest=measure_ios.bundle_hash(bundle))
        path.write_text(json.dumps(record))
        with self.assertRaisesRegex(ValueError, "repeated run"):
            self.verify_capture()

    def test_retained_capture_rejects_unrecorded_bundle_changes(self):
        self.collect()
        (self.out / "functional.xcresult/extra").write_text("changed")
        with self.assertRaises(ValueError):
            self.verify_capture()

    def test_capture_checks_install_before_each_fresh_bundle(self):
        self.runner.mock_revision = lambda: self.revision
        self.build["mock_revision"] = self.revision
        self.collect()
        self.assertEqual(self.runner.installs, [(self.app, DEVICE)])
        for index in range(3):
            self.assertIn((DEVICE, index), self.runner.checks)
        self.assertEqual(
            [(scheme, device, path, count)
             for scheme, device, path, _, count in self.runner.runs],
            [(FUNCTIONAL, DEVICE, self.out / "functional.xcresult", 1),
             (PERFORMANCE, DEVICE, self.out / "performance-1.xcresult", 10),
             (PERFORMANCE, DEVICE, self.out / "performance-2.xcresult", 10)],
        )
        self.assertEqual(len({run[3] for run in self.runner.runs}), 3)

    def test_pinned_mocks_are_independent_of_the_measured_app(self):
        self.assertNotEqual(self.revision, self.build["mock_revision"])
        self.collect()
        for _, _, bundle, _, _ in self.runner.runs:
            record = json.loads(bundle.with_suffix(".json").read_text())
            self.assertEqual(record["mock_revision"], self.runner.mock_revision())
            self.assertEqual(record["source_sha"], self.revision)

    def test_wrong_mock_revision_blocks_install_even_when_it_matches_app(self):
        self.build["mock_revision"] = self.revision
        with self.assertRaises(ValueError):
            self.collect()
        self.assertFalse(self.runner.installs)

    def test_mock_replacement_during_install_blocks_the_first_run(self):
        self.runner.mock_revision = lambda: "e" * 40 if self.runner.installs else "c" * 40
        with self.assertRaises(ValueError):
            self.collect()
        self.assertEqual(len(self.runner.installs), 1)
        self.assertFalse(self.runner.runs)

    def test_mock_replacement_during_capture_invalidates_the_bundle(self):
        self.runner.mock_revision = lambda: "e" * 40 if len(self.runner.runs) == 2 else "c" * 40
        with self.assertRaises(ValueError):
            self.collect()
        self.assertEqual(len(self.runner.runs), 2)
        self.assertFalse((self.out / "performance-1.json").exists())

    def test_capture_rejects_dirty_checkout_before_install(self):
        (self.root / "untracked").touch()
        with self.assertRaises(ValueError):
            self.collect()
        self.assertFalse(self.runner.installs)

    def test_capture_requires_current_head_even_when_build_matches_request(self):
        self.revision = self.build["source_sha"] = self.build["mock_revision"] = "e" * 40
        with self.assertRaises(ValueError):
            self.collect()
        self.assertFalse(self.runner.installs)

    def test_capture_rejects_mismatched_build_before_install(self):
        for key, value in dict(source_sha="f" * 40, app_hash="c" * 64,
                               bundle_id="other.app", build_mode="debug",
                               fixture_digest="d" * 64).items():
            with self.subTest(key=key):
                original = self.build[key]
                self.build[key] = value
                self.out = self.out.parent / key
                with self.assertRaises(ValueError):
                    self.collect()
                self.assertFalse(self.runner.installs)
                self.build[key] = original

    def test_preflight_validates_device_build_without_installing(self):
        Path(f"{self.app}.build.json").write_text(json.dumps(self.build))
        args = ["--check-app", "--revision", self.revision, "--app", str(self.app)]
        measure_ios.main(args, root=self.root)
        self.codesign.assert_called_once()
        self.binary.write_bytes(b"replacement")
        with self.assertRaisesRegex(ValueError, "build record"):
            measure_ios.main(args, root=self.root)
        (self.root / "dirty").touch()
        with self.assertRaisesRegex(ValueError, "clean checkout"):
            measure_ios.main(args, root=self.root)

    def test_matching_hash_cannot_replace_a_valid_device_signature(self):
        self.codesign.return_value = 1
        with self.assertRaisesRegex(ValueError, "signature"):
            self.collect()
        self.assertFalse(self.runner.installs)
        self.assertFalse(self.out.exists())

    def test_signed_simulator_bundle_cannot_be_installed_for_measurement(self):
        info = plistlib.loads(self.plist.read_bytes())
        info["CFBundleSupportedPlatforms"] = ["iPhoneSimulator"]
        self.plist.write_bytes(plistlib.dumps(info))
        with self.assertRaisesRegex(ValueError, "iPhoneOS"):
            self.collect()
        self.assertFalse(self.runner.installs)

    def test_device_signature_requires_apple_anchor_and_app_identifier(self):
        self.collect()
        self.codesign.assert_called_once_with([
            "/usr/bin/codesign", "--verify", "--strict", "--deep", "-R",
            'anchor apple generic and identifier "com.goosemobile.app"', str(self.app),
        ])

    def test_capture_checks_app_identifier_in_plist(self):
        info = plistlib.loads(self.plist.read_bytes())
        info["CFBundleIdentifier"] = "other.app"
        self.plist.write_bytes(plistlib.dumps(info))
        with self.assertRaises(ValueError):
            self.collect()
        self.assertFalse(self.runner.installs)

    def test_capture_rejects_stale_results(self):
        bundle = self.out / "functional.xcresult"
        bundle.mkdir(parents=True)
        previous = bundle / "summary.json"
        previous.write_text("previous run")
        with self.assertRaises(ValueError):
            self.collect()
        self.assertEqual(previous.read_text(), "previous run")
        self.assertFalse(self.runner.installs)

    def test_capture_rejects_wrong_installed_hash_before_running(self):
        self.runner.installed_hash = lambda device: "b" * 64
        with self.assertRaises(ValueError):
            self.collect()
        self.assertFalse(self.runner.runs)

    def test_capture_rejects_unrelated_or_failed_summary(self):
        for change in (dict(started_ns=1), dict(run=str(uuid4())),
                       dict(scheme=PERFORMANCE), dict(device="other-phone"),
                       dict(cases=[])):
            with self.subTest(change=change):
                self.out = self.out.parent / next(iter(change))
                self.runner = FakeRunner()
                self.runner.mutate = lambda result: result.update(change)
                with self.assertRaises(ValueError):
                    self.collect()
                self.assertEqual(len(self.runner.runs), 1)

    def test_failed_install_cannot_reuse_an_identical_installed_binary(self):
        self.runner.install_exit = 1
        with self.assertRaisesRegex(ValueError, "install"):
            self.collect()
        self.assertEqual(self.runner.binary_hash, self.build["app_hash"])
        self.assertFalse(self.runner.runs)

    def test_runner_failure_overrides_passing_bundle(self):
        for index, (_, label, _) in enumerate(measure_ios.RUNS):
            with self.subTest(label=label):
                self.out = self.root.parent / label
                self.runner = FakeRunner()
                self.runner.scheme_exits[label] = 65
                with self.assertRaisesRegex(ValueError, "exit"):
                    self.collect()
                self.assertEqual(len(self.runner.runs), index + 1)
                self.assertTrue((self.out / f"{label}.xcresult").is_dir())
                self.assertFalse((self.out / f"{label}.json").exists())

    def test_retained_success_requires_explicit_zero_exit_codes(self):
        self.collect()
        path = self.out / "performance-2.json"
        original = json.loads(path.read_text())
        for field in ("install_exit_code", "exit_code"):
            for value in (65, False, 0.0, None):
                with self.subTest(field=field, value=value):
                    path.write_text(json.dumps(original | {field: value}))
                    with self.assertRaises(ValueError):
                        self.verify_capture()

    def test_failed_functional_case_blocks_performance(self):
        self.runner.mutate = lambda result: result["cases"][0].update(status="failed")
        with self.assertRaises(ValueError):
            self.collect()
        self.assertEqual(len(self.runner.runs), 1)

    def test_failed_cases_keep_local_diagnostics_without_passing_sidecar(self):
        def fail(summary):
            if summary["scheme"] == PERFORMANCE:
                warmup, measured = summary["cases"][:2]
                warmup.update(status="failed", failure="/private/detail")
                measured.update(status="timeout")
                measured.pop("intervals")

        self.runner.mutate = fail
        self.runner.scheme_exits["performance-1"] = 65
        with self.assertRaises(ValueError):
            self.collect()
        self.assertEqual(len(self.runner.runs), 2)
        self.assertFalse((self.out / "performance-1.json").exists())
        self.assertFalse((self.out / "samples.jsonl").exists())
        path = self.out / "performance-1.failures.jsonl"
        self.assertTrue(path.is_file())
        data = path.read_text()
        self.assertNotIn(DEVICE, data)
        self.assertNotIn("/private/detail", data)
        rows = [json.loads(line) for line in data.splitlines()]
        self.assertEqual([(r["status"], r["iteration"], r["warmup"]) for r in rows],
                         [("failed", 0, True), ("timeout", 1, False)])
        bundle = self.out / "performance-1.xcresult"
        original = self.runner.read_summary(bundle)
        for row, case in zip(rows, original["cases"]):
            self.assertEqual(row["invocation"], case["invocation"])
            self.assertEqual(row["run"], original["run"])
            self.assertEqual(row["bundle_digest"], measure_ios.bundle_hash(bundle))
            self.assertEqual(row["source_sha"], self.revision)
            self.assertEqual(row["scenario"], case["scenario"])
            self.assertEqual(row["case"], case["case"])
            self.assertEqual(row["scheme"], PERFORMANCE)
            self.assertEqual(row["metrics"], {"first-text": "ms", "ready": "ms"})

    def test_unavailable_readings_keep_individual_reasons_without_values(self):
        missing = {"first-text": "missing-trace", "ready": "unsupported"}

        def interrupt(summary):
            if summary["scheme"] == PERFORMANCE:
                first = summary["cases"][0]
                first.update(status="failed", unavailable=missing, failure="/private/detail")
                del first["intervals"]
                second = summary["cases"][1]
                second["unavailable"] = {"ready": "unsupported"}
                second["intervals"] = [item for item in second["intervals"] if item["metric"] != "ready"]

        self.runner.mutate = interrupt
        with self.assertRaises(measure_ios.FailedCases):
            self.collect()
        diagnostic = (self.out / "performance-1.failures.jsonl").read_text()
        self.assertNotIn("/private/detail", diagnostic)
        first, second = map(json.loads, diagnostic.splitlines())
        self.assertEqual(first["unavailable"], missing)
        self.assertEqual(second["unavailable"], {"ready": "unsupported"})
        self.assertEqual(second["status"], "failed")
        self.assertNotIn("intervals", diagnostic)
        self.assertFalse((self.out / "performance-1.json").exists())
        self.assertFalse((self.out / "samples.jsonl").exists())

    def test_unavailable_readings_cannot_masquerade_as_zero(self):
        def contradict(summary):
            if summary["scheme"] == PERFORMANCE:
                summary["cases"][0]["unavailable"] = {"ready": "missing-trace"}

        self.runner.mutate = contradict
        with self.assertRaisesRegex(ValueError, "unavailable"):
            self.collect()
        self.assertFalse((self.out / "performance-1.json").exists())

    def test_unavailable_readings_reject_ambiguous_or_private_details(self):
        case = EXPECTED[PERFORMANCE][0]
        required = {(case, "seeded"): {"ready": "ms"}}
        row = dict(case=case, scenario="seeded", iteration=0, warmup=True,
                   invocation=str(uuid4()), status="timeout")
        for missing in (None, [], {}, {"unknown": "unsupported"}, {"ready": "/private/path"},
                        {"ready": ["unsupported"]}):
            with self.subTest(missing=missing), self.assertRaisesRegex(ValueError, "unavailable"):
                measure_ios.check_cases([row | {"unavailable": missing}], [case], 1, set(), required)
        conflict = row | dict(unavailable={"ready": "unsupported"},
                              intervals=[dict(metric="ready", unit="ms", value=0)])
        with self.assertRaisesRegex(ValueError, "unavailable"):
            measure_ios.check_cases([conflict], [case], 1, set(), required)

    def test_interrupted_second_set_retains_timeout_and_skip_but_blocks_export(self):
        def interrupt(summary):
            if len(self.runner.runs) == 3:
                summary["cases"] = summary["cases"][:2]
                first, second = summary["cases"]
                first.update(status="failed", failure="timeout", intervals=[])
                second.update(status="skipped", intervals=[])

        self.runner.mutate = interrupt
        with self.assertRaises(measure_ios.FailedCases):
            self.collect()
        self.assertTrue((self.out / "performance-1.json").is_file())
        self.assertFalse((self.out / "performance-2.json").exists())
        diagnostic = self.out / "performance-2.failures.jsonl"
        rows = [json.loads(line) for line in diagnostic.read_text().splitlines()]
        self.assertEqual([row["status"] for row in rows], ["timeout", "skipped"])
        with self.assertRaisesRegex(ValueError, "missing capture record"):
            self.export({})
        self.assertFalse((self.out / "samples.jsonl").exists())

    def test_pass_with_failure_cannot_become_a_reference(self):
        self.runner.mutate = lambda result: result["cases"][0].update(failure="timeout")
        with self.assertRaises(ValueError):
            self.collect()
        self.assertEqual(len(self.runner.runs), 1)

    def test_failed_case_with_reused_id_has_no_diagnostic_record(self):
        def duplicate(summary):
            rows = summary["cases"]
            rows[0].update(status="failed", invocation=rows[1]["invocation"])

        self.runner.mutate = duplicate
        with self.assertRaisesRegex(ValueError, "repeated invocation"):
            self.collect()
        self.assertFalse((self.out / "functional.failures.jsonl").exists())

    def test_capture_requires_every_iteration_and_warmup_exactly_once(self):
        for name, mutate in {
            "partial": lambda rows: rows.pop(),
            "missing-warmup": lambda rows: rows.pop(0),
            "wrong-warmup": lambda rows: rows[0].update(warmup=False),
            "duplicate-iteration": lambda rows: rows[-1].update(iteration=9),
            "unexpected-case": lambda rows: rows[-1].update(case="other"),
            "duplicate-invocation": lambda rows: rows[-1].update(invocation=rows[1]["invocation"]),
            "numeric-id": lambda rows: rows[0].update(invocation=10 ** 31),
        }.items():
            with self.subTest(name=name):
                self.out = self.out.parent / name
                self.runner = FakeRunner()
                self.runner.mutate = lambda result: (
                    mutate(result["cases"]) if result["scheme"] == PERFORMANCE else None
                )
                with self.assertRaises(ValueError):
                    self.collect()
                self.assertEqual(len(self.runner.runs), 2)

    def test_capture_requires_manifest_coverage(self):
        for metrics in (None, [], METRICS[:2], METRICS + METRICS[:1]):
            with self.subTest(metrics=metrics), self.assertRaises(ValueError):
                measure_ios.required_intervals({"metrics": metrics}, EXPECTED[PERFORMANCE])

    def test_capture_requires_exact_intervals_for_every_invocation(self):
        for name, mutate in {
            "missing-warmup-interval": lambda rows: rows[0]["intervals"].pop(),
            "missing-intervals": lambda rows: rows[-1].pop("intervals"),
            "duplicate": lambda rows: rows[1]["intervals"].append(rows[1]["intervals"][0]),
            "wrong-unit": lambda rows: rows[1]["intervals"][0].update(unit="s"),
            "wrong-metric": lambda rows: rows[1]["intervals"][0].update(metric="other"),
            "wrong-scenario": lambda rows: rows[1].update(scenario="other"),
            "boolean": lambda rows: rows[1]["intervals"][0].update(value=True),
            "infinite": lambda rows: rows[1]["intervals"][0].update(value=float("inf")),
            "negative": lambda rows: rows[1]["intervals"][0].update(value=-1),
        }.items():
            with self.subTest(name=name):
                self.out = self.out.parent / name
                self.runner = FakeRunner()
                self.runner.mutate = lambda result: (
                    mutate(result["cases"]) if len(self.runner.runs) == 3 else None
                )
                with self.assertRaises(ValueError):
                    self.collect()
                self.assertEqual(len(self.runner.runs), 3)
                self.assertFalse((self.out / "performance-2.json").exists())

    def test_capture_rejects_invocation_reused_between_sets(self):
        repeated = str(uuid4())

        def reuse_invocation(result):
            if result["scheme"] == PERFORMANCE:
                result["cases"][1]["invocation"] = repeated

        self.runner.mutate = reuse_invocation
        with self.assertRaises(ValueError):
            self.collect()
        self.assertEqual(len(self.runner.runs), 3)

    def test_replaced_result_does_not_get_a_valid_sidecar(self):
        run = self.runner.run

        def replace(scheme, device, bundle, run_id, iterations):
            result = run(scheme, device, bundle, run_id, iterations)
            (bundle / "summary.json").write_text(json.dumps({"run": "stale"}))
            return result

        self.runner.run = replace
        with self.assertRaises(ValueError):
            self.collect()
        self.assertFalse((self.out / "functional.json").exists())

    def test_preserves_local_sidecars_for_each_valid_bundle(self):
        self.collect()
        for scheme, _, bundle, run_id, count in self.runner.runs:
            record = json.loads(bundle.with_suffix(".json").read_text())
            self.assertEqual(record["run"], run_id)
            self.assertEqual(record["device"], DEVICE)
            self.assertEqual(record["source_sha"], self.revision)
            self.assertEqual(record["app_hash"], self.build["app_hash"])
            self.assertEqual(record["scheme"], scheme)
            self.assertEqual(record["iterations"], count)
            self.assertEqual(record["bundle_digest"], measure_ios.bundle_hash(bundle))

    def test_capture_and_verification_allow_first_read_index_without_changing_results(self):
        read = self.runner.read_summary
        reads = []

        def index(bundle):
            reads.append(bundle)
            with (bundle / "database.sqlite3").open("xb") as database:
                database.write(b"generated index")
            return read(bundle)

        self.runner.read_summary = index
        self.collect()
        self.verify_capture()
        self.assertEqual(len(reads), 6)
        for _, _, bundle, _, _ in self.runner.runs:
            self.assertEqual(list(bundle.iterdir()), [bundle / "summary.json"])
            record = json.loads(bundle.with_suffix(".json").read_text())
            self.assertEqual(record["bundle_digest"], measure_ios.bundle_hash(bundle))

    def test_capture_rejects_replacing_an_existing_index_during_extraction(self):
        run = self.runner.run
        read = self.runner.read_summary

        def indexed_run(scheme, device, bundle, run_id, iterations):
            result = run(scheme, device, bundle, run_id, iterations)
            (bundle / "database.sqlite3").write_bytes(b"original index")
            return result

        def replace_index(bundle):
            (bundle / "database.sqlite3").write_bytes(b"replacement")
            return read(bundle)

        self.runner.run = indexed_run
        self.runner.read_summary = replace_index
        with self.assertRaises(ValueError):
            self.collect()
        self.assertFalse((self.out / "functional.json").exists())

    def test_verification_rejects_original_bundle_modified_during_extraction(self):
        self.collect()
        read = self.runner.read_summary

        def change_original(bundle):
            summary = read(bundle)
            (self.out / "functional.xcresult/summary.json").write_text("{}")
            return summary

        self.runner.read_summary = change_original
        with self.assertRaises(ValueError):
            self.verify_capture()

    def test_capture_rejects_result_modified_during_extraction(self):
        read = self.runner.read_summary

        def change(bundle):
            summary = read(bundle)
            (bundle / "summary.json").write_text("{}")
            return summary

        self.runner.read_summary = change
        with self.assertRaises(ValueError):
            self.collect()
        self.assertFalse((self.out / "functional.json").exists())


class CompanionReadings(unittest.TestCase):
    def setUp(self):
        self.fixture = measure_ios.FIXTURES["scenarios"]()
        self.case = "CoreMeasurements/testLaunchAndConnect"
        mode = "process-relaunch"
        identity = dict(case=self.case, scenario=mode, warmup=False, iteration=1, invocation=str(uuid4()))
        seconds = self.fixture["simulator_intervals"][self.case][mode]
        self.row = dict(identity, status="passed", intervals=[
            dict(metric=name, value=1, unit=unit) for name, unit in seconds.items()
        ])
        self.reading = dict(identity, run=str(uuid4()), intervals=[dict(metric="os.launch", unit="s", value=2)])
        self.summary = dict(run=self.reading["run"], scheme=PERFORMANCE, cases=[self.row],
                            phone_observations=[self.reading])

    def test_wrong_run_or_invocation_cannot_supply_device_fields(self):
        for change in (dict(run=str(uuid4())), dict(invocation=str(uuid4())),
                       dict(case="Other"), dict(scenario="first-install"), dict(iteration=True),
                       dict(warmup=0), dict(iteration=2), dict(warmup=True),
                       dict(intervals=[dict(metric="os.launch", unit="ms", value=2)])):
            with self.subTest(change=change), self.assertRaises(ValueError):
                measure_ios.capture_cases(self.summary | dict(phone_observations=[self.reading | change]),
                                          self.fixture)

    def test_device_fields_must_come_from_one_independent_record(self):
        for changes in (dict(phone_observations=[]), dict(phone_observations=[self.reading] * 2),
                        dict(cases=[]), dict(scheme=FUNCTIONAL), dict(phone_observations=None)):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                measure_ios.capture_cases(self.summary | changes, self.fixture)
        self.row["intervals"].extend(self.reading["intervals"])
        with self.assertRaises(ValueError):
            measure_ios.capture_cases(self.summary, self.fixture)

    def test_missing_trace_preserves_failure_without_inventing_a_zero(self):
        self.reading.update(intervals=[], unavailable={"os.launch": "missing-trace"})
        row, = measure_ios.capture_cases(self.summary, self.fixture)
        self.assertEqual(row["intervals"], self.row["intervals"])
        self.assertEqual(row["unavailable"], self.reading["unavailable"])
        self.assertNotIn("unavailable", self.row)
        self.reading["intervals"].append(dict(metric="os.launch", unit="s", value=0))
        with self.assertRaises(ValueError):
            measure_ios.capture_cases(self.summary, self.fixture)
