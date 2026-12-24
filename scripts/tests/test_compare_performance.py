import importlib.util
import unittest
from pathlib import Path
from uuid import uuid4

SCRIPT = Path(__file__).resolve().parents[1] / "compare-performance.py"
SPEC = importlib.util.spec_from_file_location("performance", SCRIPT)
performance = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(performance)
compare = performance.compare

INTERVAL = dict(case="testSwitch", scenario="seeded", metric="ready", unit="ms")
METRIC = INTERVAL | dict(direction="lower", resolution=1)


def samples(*values, set_number=1, **conditions):
    run = str(uuid4())
    return [
        INTERVAL | dict(
            run=run, invocation=str(uuid4()), set=set_number, iteration=index,
            warmup=False, source_sha="a" * 40, app_hash="b" * 64,
            build_mode="release", scheme="GoosePerformance", symbols="app.dSYM",
            device_model="iPhone16,1", device_key="phone-a", os="18.4",
            xcode="16.3", rust="1.90", mock_revision="c" * 40,
            fixture_digest="d" * 64, fixture_bytes=128, cadence="steady",
            route="direct", cache="cold", power="battery", thermal="nominal",
            method="XCTest", value=value, failure=None, trace="result.xcresult",
        ) | {"pass": True} | conditions
        for index, value in enumerate(values, start=1)
    ]


def failed(row, reason):
    return row | {"pass": False, "failure": reason}


class PhoneComparisonTests(unittest.TestCase):
    def recovery(self, scenario, **fields):
        return [row | dict(metric=metric, unit=unit, value=value)
                for row in samples(0, 0, case="WorkloadTests/testRecovery", scenario=scenario)
                for metric, (unit, value) in fields.items()]

    def windows(self, duration=30, set_number=1, brightness=0.5):
        rows = []
        for scenario in ("idle-window", "stream-window"):
            rows.extend(self.recovery(scenario, duration=("s", duration), energy=("J", 4),
                                      wakeups=("count", 3), requests=("count", 1), reconnects=("count", 0)))
        return [row | {"run": rows[0]["run"], "set": set_number, "brightness": brightness}
                for row in rows]

    def scrolling(self, *windows):
        rows = []
        for sample, (duration, hitch) in zip(
                samples(*([0] * len(windows)), case="CoreMeasurements/testStreamAndStop"), windows):
            for metric, value in (("scroll.duration", duration), ("scroll.hitch-time", hitch),
                                  ("scroll.hitches", int(hitch > 0)), ("scroll.worst-stall", hitch),
                                  ("draft.longest-pause", 0)):
                rows.append(sample | dict(metric=metric, value=value,
                                          unit="count" if metric == "scroll.hitches" else "s"))
        return rows

    def test_hitch_time_per_second_uses_paired_windows_before_the_median(self):
        left = self.scrolling((2, 1), (10, 1))
        right = self.scrolling((4, 0), (8, 2))
        report = compare(left, right[::-1])
        self.assertEqual(len(report["groups"]), 5)
        ratio = report["scroll_hitch_ratio"]
        self.assertEqual(ratio["unit"], "s/s")
        self.assertEqual(ratio["status"], "unclassified")
        self.assertAlmostEqual(ratio["reference_median"], 0.3)
        self.assertEqual(ratio["candidate_median"], 0.125)
        self.assertAlmostEqual(ratio["absolute_change"], -0.175)

    def test_repeated_calibrated_inputs_leave_hitch_ratio_unclassified(self):
        rows = self.scrolling((2, 0))
        metrics = [dict(case=row["case"], scenario=row["scenario"], metric=row["metric"],
                        unit=row["unit"], direction="lower", resolution=0) for row in rows]
        rows.extend(row | {"set": 2} for row in self.scrolling((4, 1)))
        report = compare(rows, rows, control=True, metrics=metrics)
        self.assertTrue(all(group["status"] == "within_variation" for group in report["groups"]))
        ratio = report["scroll_hitch_ratio"]
        self.assertEqual(ratio["status"], "unclassified")
        self.assertEqual(ratio["reference_variation"], 0.25)
        self.assertEqual(ratio["absolute_change"], 0)

    def test_hitch_ratio_checks_the_duration_method_and_serializes_ranges(self):
        import json
        left = self.scrolling((3, 1))
        right = self.scrolling((5, 1))
        right[0]["method"] = "other clock"
        ratio = json.loads(json.dumps(compare(left, right)))["scroll_hitch_ratio"]
        self.assertEqual(ratio["status"], "incomparable")
        self.assertIsNone(ratio["absolute_change"])
        self.assertEqual(ratio["reference_range"], [1 / 3, 1 / 3])

    def test_hitch_ratio_excludes_warmups_and_failed_invocations(self):
        rows = self.scrolling((1, 1), (1, 1), (5, 1))
        for row in rows[:5]:
            row["warmup"] = True
        rows[5] = failed(rows[5], "timeout") | {"value": None}
        ratio = compare(rows, rows, control=True)["scroll_hitch_ratio"]
        self.assertEqual(ratio["reference_count"], 1)
        self.assertEqual(ratio["reference_failures"], 1)
        self.assertEqual(ratio["reference_median"], 0.2)
        self.assertNotIn("scroll_hitch_ratio", compare(samples(1), samples(2)))

    def test_duplicate_action_invalidates_the_whole_recovery(self):
        fields = {"duplicate-actions": ("count", 0), "requests": ("count", 3), "reconnects": ("count", 1)}
        reference = self.recovery("silent", **fields)
        candidate = self.recovery("silent", **fields)
        candidate[0]["value"] = 1
        candidate[1]["value"] = 0
        for group in compare(reference, candidate[::-1])["groups"]:
            self.assertEqual(group["candidate_failures"], 1)
            self.assertEqual(group["candidate_count"], 1)
            if group["metric"] == "requests":
                self.assertEqual(group["candidate_median"], 3)

    def test_energy_windows_match_within_each_set_and_iteration(self):
        rows = self.windows() + self.windows(30, 2)
        compare(rows, rows, control=True)
        for metric, value in (("duration", 31), ("wakeups", 0.5)):
            changed = [row | {"value": value} if row["metric"] == metric and row["set"] == 1
                       and row["iteration"] == 2 and row["scenario"] == "stream-window" else row
                       for row in rows]
            with self.subTest(metric=metric), self.assertRaises(ValueError):
                compare(changed, changed, control=True)

    def test_energy_brightness_requires_a_number_in_the_unit_interval(self):
        for value in (0, 1):
            with self.subTest(brightness=value):
                compare(self.windows(brightness=value), self.windows(brightness=float(value)))
        for value in (None, False, True, "0.5", -0.01, 1.01, float("nan"), float("inf"), -float("inf")):
            rows = self.windows(brightness=value)
            with self.subTest(brightness=value), self.assertRaises(ValueError):
                compare(rows, rows, control=True)
        rows = self.windows()
        del rows[-1]["brightness"]
        with self.assertRaises(ValueError):
            compare(rows, rows, control=True)

    def test_energy_pair_requires_matching_brightness_on_every_row_including_warmups(self):
        for warmup in (False, True):
            rows = self.windows()
            for row in rows:
                if row["iteration"] == 1:
                    row["warmup"] = warmup
                    if row["scenario"] == "stream-window":
                        row["brightness"] = 0.75
            with self.subTest(warmup=warmup), self.assertRaises(ValueError):
                compare(rows, rows, control=True)
        rows = self.windows()
        rows[-1]["brightness"] = 0.75
        with self.assertRaises(ValueError):
            compare(rows, rows, control=True)

    def test_measured_energy_brightness_is_fixed_across_iterations_sets_and_inputs(self):
        rows = self.windows()
        for row in rows:
            if row["iteration"] == 1:
                row["brightness"] = 0.75
        with self.subTest(scope="iterations"), self.assertRaises(ValueError):
            compare(rows, rows, control=True)
        for row in rows:
            row["warmup"] = row["iteration"] == 1
        compare(rows, rows, control=True)
        mixed = self.windows() + self.windows(set_number=2, brightness=0.75)
        with self.subTest(scope="sets"), self.assertRaises(ValueError):
            compare(mixed, mixed, control=True)
        with self.subTest(scope="inputs"), self.assertRaises(ValueError):
            compare(self.windows(), self.windows(brightness=0.75))

    def test_energy_timeout_preserves_other_iterations(self):
        rows = self.windows()
        for row in rows:
            if row["iteration"] == 1:
                del row["brightness"]
        rows[0] = failed(rows[0] | {"value": None}, "timeout")
        report = compare(rows, rows, control=True)
        duration = next(g for g in report["groups"] if g["scenario"] == "idle-window"
                        and g["metric"] == "duration")
        self.assertEqual(duration["reference_count"], 1)
        self.assertEqual(duration["reference_timeouts"], 1)
        self.assertTrue(all(group["reference_count"] == 1 for group in report["groups"]))
        self.assertEqual(sum(g["reference_timeouts"] for g in report["groups"]), 1)

    def test_energy_comparison_requires_equal_measured_durations(self):
        with self.assertRaises(ValueError):
            compare(self.windows(30), self.windows(40))
        mixed = self.windows(30) + self.windows(40, 2)
        with self.assertRaises(ValueError):
            compare(mixed, mixed, control=True)

    def test_energy_pair_requires_one_device(self):
        rows = self.windows()
        for row in rows:
            if row["scenario"] == "stream-window":
                row["device_key"] = "phone-b"
        with self.assertRaises(ValueError):
            compare(rows, rows, control=True)

    def test_windows_cannot_cross_routes_or_power_states(self):
        for field, value in (("route", "alternate"), ("power", "charging")):
            rows = self.windows()
            rows[0][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                compare(rows, rows, control=True)


class ComparisonTests(unittest.TestCase):
    def test_failure_is_never_a_fast_sample(self):
        reference = samples(100, 120)
        candidate = samples(1, 110)
        candidate[0] = failed(candidate[0], "wrong-chat")
        report = compare(reference, candidate)
        self.assertEqual(report["reference_median"], 110)
        self.assertEqual(report["candidate_median"], 110)
        self.assertEqual(report["reference_range"], [100, 120])
        self.assertEqual(report["candidate_range"], [110, 110])
        self.assertEqual(report["reference_count"], 2)
        self.assertEqual(report["candidate_count"], 1)
        self.assertEqual(report["failures"], 1)
        self.assertEqual(report["timeouts"], 0)

    def test_warmups_and_timeouts_do_not_shift_changes(self):
        reference = samples(500, 100, 100, 100)
        candidate = samples(2, 70, 90, 10000, source_sha="e" * 40,
                            app_hash="f" * 64, symbols="candidate.dSYM")
        reference[0]["warmup"] = candidate[0]["warmup"] = True
        candidate[-1] = failed(candidate[-1], "timeout")
        report = compare(reference, candidate)
        self.assertEqual(report["candidate_range"], [70, 90])
        self.assertEqual(report["reference_range"], [100, 100])
        self.assertEqual(report["timeouts"], 1)
        self.assertEqual(report["failures"], 1)
        self.assertEqual(report["absolute_change"], -20)
        self.assertEqual(report["percent_change"], -20)
        self.assertEqual(report["status"], "unclassified")

    def test_different_units_are_reported_separately(self):
        report = compare(samples(100), samples(1, unit="s"))
        self.assertEqual(report["status"], "incomparable")
        self.assertIsNone(report["unit"])
        self.assertEqual(report["reference_unit"], "ms")
        self.assertEqual(report["candidate_unit"], "s")
        self.assertEqual(report["candidate_median"], 1)
        self.assertIsNone(report["absolute_change"])

    def test_mixed_units_within_one_build_have_no_pooled_timings(self):
        candidate = samples(100, 1)
        candidate[1]["unit"] = "s"
        report = compare(samples(100, 100), candidate)
        self.assertEqual(report["status"], "incomparable")
        self.assertIsNone(report["candidate_unit"])
        for field in ("median", "range", "variation"):
            self.assertIsNone(report["candidate_" + field])
        self.assertEqual(report["candidate_count"], 2)
        self.assertEqual(report["reference_median"], 100)

    def test_mixed_conditions_suppress_only_the_affected_side_timings(self):
        reference = samples(100, 120) + samples(130, set_number=2)
        for field, value in (("device_key", "phone-b"), ("cache", "warm")):
            with self.subTest(field=field):
                candidate = samples(90, 1) + samples(80, set_number=2, **{field: value})
                candidate[1] = failed(candidate[1], "timeout")
                report = compare(reference, candidate)
                self.assertEqual(report["status"], "incomparable")
                self.assertEqual(report["mismatches"], [field])
                self.assertEqual(report["unit"], "ms")
                self.assertEqual(report["candidate_count"], 2)
                self.assertEqual(report["candidate_failures"], 1)
                self.assertEqual(report["candidate_timeouts"], 1)
                for stat in ("median", "range", "variation"):
                    self.assertIsNone(report["candidate_" + stat])
                self.assertEqual(report["reference_median"], 120)
                self.assertEqual(report["reference_range"], [100, 130])
                self.assertEqual(report["reference_variation"], 20)

    def test_zero_reference_has_no_percent_change(self):
        report = compare(samples(0), samples(5))
        self.assertIsNone(report["percent_change"])
        self.assertEqual(report["absolute_change"], 5)

    def test_changed_measurement_conditions_are_incomparable(self):
        changes = dict(unit="s", fixture_digest="f" * 64, fixture_bytes=129,
                       device_model="iPhone17,1", device_key="phone-b", os="18.5",
                       route="relay", cache="warm", cadence="burst", method="manual",
                       thermal="serious", power="charging", build_mode="debug",
                       xcode="16.4", rust="1.91", mock_revision="e" * 40)
        for field, value in changes.items():
            with self.subTest(field=field):
                report = compare(samples(100), samples(80, **{field: value}))
                self.assertEqual(report["status"], "incomparable")
                self.assertEqual(report["reference_median"], 100)
                self.assertEqual(report["candidate_median"], 80)

    def test_rejects_missing_invalid_and_reused_samples(self):
        reference = samples(100, 120)
        first, second = samples(90, 95)
        incomplete = first.copy()
        del incomplete["value"]
        invalid = {
            "empty": [],
            "missing interval": [incomplete, second],
            "all failed": [failed(first, "wrong-chat"), failed(second, "timeout")],
            "only warmups": samples(1, 2, warmup=True),
            "duplicate invocation": [first, second | dict(invocation=first["invocation"])],
            "reused run": samples(1, 2, run=reference[0]["run"]),
            "overlapping invocation": [first | dict(invocation=reference[0]["invocation"]), second],
            "overlapping sets": [first, second, first | dict(set=2, run=str(uuid4()))],
            "split run": [first, second | dict(run=str(uuid4()))],
            "short source revision": samples(1, 2, source_sha="a" * 39),
            "long mock revision": samples(1, 2, mock_revision="c" * 41),
            "invalid app hash": samples(1, 2, app_hash="z" * 64),
            "invalid fixture digest": samples(1, 2, fixture_digest="D" * 64),
            "malformed trace": samples(1, 2, trace={}),
            "invalid run": samples(1, 2, run="bad"),
            "invalid invocation": samples(1, 2, invocation="bad"),
            "nonfinite": [first, second | dict(value=float("nan"))],
            "string pass": [first, second | {"pass": "false"}],
        }
        for name, candidate in invalid.items():
            with self.subTest(name=name), self.assertRaises(ValueError):
                compare(reference, candidate)

    def test_control_only_allows_identical_samples_to_overlap(self):
        reference = samples(100, 120)
        with self.assertRaises(ValueError):
            compare(reference, reference)
        report = compare(reference, [row.copy() for row in reference], control=True)
        self.assertEqual(report["absolute_change"], 0)
        with self.assertRaises(ValueError):
            compare(reference, [reference[0], reference[1] | dict(value=1)], control=True)

    def test_control_rejects_equal_numbers_with_different_decimal_readings(self):
        value = 1_000_000_000_000_000_128
        reference = samples(value)
        candidate = [reference[0] | dict(value=float(value))]
        self.assertEqual(reference, candidate)
        with self.assertRaisesRegex(ValueError, "identical inputs"):
            compare(reference, candidate, control=True)

    def test_intervals_in_one_invocation_are_separate_required_groups(self):
        metrics = [METRIC, METRIC | dict(metric="cached")]
        reference = samples(100, 120)
        candidate = samples(80, 100)
        for rows in (reference, candidate):
            rows.extend([row | dict(metric="cached", value=10) for row in rows])
        report = compare(reference, candidate, metrics=metrics)
        self.assertEqual(sorted(group["candidate_median"] for group in report["groups"]), [10, 90])
        with self.assertRaises(ValueError):
            compare(reference[:2], candidate[:2], metrics=metrics)
        with self.assertRaises(ValueError):
            compare(reference, candidate[:2], metrics=metrics)
        with self.assertRaises(ValueError):
            compare(reference, candidate[:2] + [failed(row, "timeout") for row in candidate[2:]],
                    metrics=metrics)

    def test_classification_needs_direction_and_repeated_reference(self):
        reference = samples(100, 100)
        candidate = samples(50, 50)
        self.assertEqual(compare(reference, candidate, metrics=[METRIC])["status"], "unclassified")
        reference += samples(104, 104, set_number=2)
        candidate += samples(50, 50, set_number=2)
        self.assertEqual(compare(reference, candidate)["status"], "unclassified")

    def test_fractional_resolution_includes_exact_boundary_only(self):
        reference = samples(1.0) + samples(1.0, set_number=2)
        for value, status in ((1.1, "within_variation"), (1.1000000000000003, "regressed"),
                              (0.9, "within_variation"), (0.8999999999999999, "improved")):
            with self.subTest(value=value):
                candidate = samples(value) + samples(value, set_number=2)
                result = compare(reference, candidate, metrics=[METRIC | dict(resolution=0.1)])
                self.assertEqual(result["status"], status)

    def test_fractional_reference_spread_and_even_median(self):
        reference = samples(0.7) + samples(0.8, set_number=2)
        candidate = samples(0.9) + samples(1.0, set_number=2)
        result = compare(reference, candidate, metrics=[METRIC | dict(resolution=0.1)])
        self.assertEqual(result["reference_variation"], 0.1)
        self.assertEqual(result["absolute_change"], 0.2)
        self.assertEqual(result["status"], "within_variation")

    def test_direction_applies_beyond_set_variation_plus_resolution(self):
        reference = samples(100, 100) + samples(104, 104, set_number=2)
        for direction, value, status in (
            ("lower", 97, "within_variation"),
            ("higher", 107, "within_variation"),
            ("lower", 96, "improved"),
            ("higher", 96, "regressed"),
            ("lower", 108, "regressed"),
            ("higher", 108, "improved"),
        ):
            with self.subTest(direction=direction, value=value):
                candidate = samples(value, value) + samples(value, value, set_number=2)
                result = compare(reference, candidate, metrics=[METRIC | dict(direction=direction)])
                self.assertEqual(result["status"], status)

    def test_missing_interval_in_both_inputs_is_not_a_complete_pair(self):
        def incomplete():
            rows = samples(100, 120)
            return rows + [rows[0] | dict(metric="cached", value=10)]

        with self.assertRaises(ValueError):
            compare(incomplete(), incomplete(), metrics=[METRIC, METRIC | dict(metric="cached")])

    def test_warmup_flag_cannot_create_a_second_invocation_for_one_iteration(self):
        reference, candidate = samples(100), samples(90)
        for rows in (reference, candidate):
            rows.append(rows[0] | dict(invocation=str(uuid4()), warmup=True, value=999))
        with self.assertRaisesRegex(ValueError, "same measurement slot"):
            compare(reference, candidate)
        for rows in (reference, candidate):
            rows[-1]["iteration"] = 0
        self.assertEqual(compare(reference, candidate)["absolute_change"], -10)

    def test_metrics_in_one_slot_must_match_the_invocation(self):
        def split():
            rows = samples(100)
            return rows + [rows[0] | dict(metric="cached", value=10, invocation=str(uuid4()))]

        with self.assertRaises(ValueError):
            compare(split(), split())

    def test_metrics_in_one_invocation_must_share_build_device_and_fixture(self):
        changes = dict(build_mode="debug", scheme="OtherScheme", device_model="iPhone17,1",
                       device_key="phone-b", os="18.5", xcode="16.4", rust="1.91",
                       mock_revision="e" * 40, fixture_digest="f" * 64, fixture_bytes=129)
        for field, value in changes.items():
            reference, candidate = samples(100), samples(90)
            for rows in (reference, candidate):
                rows.append(rows[0] | {"metric": "cached", field: value})
            with self.subTest(field=field), self.assertRaises(ValueError):
                compare(reference, candidate)

    def test_observations_can_vary_by_metric_and_fixtures_by_scenario(self):
        reference, candidate = samples(100), samples(90)
        for rows in (reference, candidate):
            rows.append(rows[0] | dict(metric="memory", unit="bytes", method="manual",
                                       trace="memory.trace", thermal="serious", power="charging",
                                       cache="warm", cadence="burst", route="relay"))
            rows.append(rows[0] | dict(invocation=str(uuid4()), scenario="history-50",
                                       fixture_digest="f" * 64, fixture_bytes=512))
        report = compare(reference, candidate)
        self.assertEqual([group["absolute_change"] for group in report["groups"]], [-10] * 3)

    def test_failed_invocation_cannot_improve_an_earlier_interval(self):
        reference, candidate = samples(100, 120), samples(1, 110)
        for rows in (reference, candidate):
            rows.extend([row | dict(metric="answer") for row in rows])
        candidate[2] = failed(candidate[2], "wrong-chat")
        report = compare(reference, candidate)
        ready = next(row for row in report["groups"] if row["metric"] == "ready")
        self.assertEqual(ready["candidate_count"], 1)
        self.assertEqual(ready["candidate_median"], 110)

    def test_timeout_counts_stay_with_the_timed_out_interval_in_any_order(self):
        reference, candidate = samples(100, 120), samples(1, 110)
        for rows in (reference, candidate):
            rows.extend([row | dict(metric=metric) for metric in ("answer", "tool")
                         for row in rows[:2]])
        candidate[2] = failed(candidate[2], "timeout")
        candidate[4] = failed(candidate[4], "wrong-chat")
        report = compare(reference, candidate)
        self.assertEqual(report, compare(reference, candidate[::-1]))
        for group in report["groups"]:
            self.assertEqual(group["candidate_failures"], 1)
            self.assertEqual(group["candidate_timeouts"], int(group["metric"] == "answer"))
            self.assertEqual(group["candidate_median"], 110)

    def test_conflicting_outcomes_cannot_be_read_as_a_pass(self):
        import json
        import tempfile
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "sample.jsonl"
            path.write_text('{"pass":false,' + json.dumps(samples(20)[0])[1:])
            with self.assertRaisesRegex(ValueError, "duplicate"):
                performance.read_samples(path)

    def test_cli_rejects_overlap_and_does_not_disclose_trace_or_routes(self):
        import json
        import subprocess
        import sys
        import tempfile
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "sample.jsonl"
            path.write_text(json.dumps(samples(20, trace="local-path", route="fixture-route")[0]) + "\n")
            command = [sys.executable, str(SCRIPT), str(path), str(path)]
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
            output = subprocess.check_output(command + ["--control"], text=True)
            self.assertEqual(json.loads(output)["absolute_change"], 0)
            self.assertNotIn("local-path", output)
            self.assertNotIn("fixture-route", output)

    def test_cli_binds_full_calibration_to_each_input(self):
        import hashlib
        import json
        import subprocess
        import sys
        import tempfile

        fixture = json.loads((SCRIPT.parents[1] / "tests/fixtures/performance/v1.json").read_bytes())
        fixture["metrics"] = [
            dict(case=case, scenario=scenario, metric=name, unit=unit,
                 direction="lower", resolution=1)
            for inventory in ("simulator_intervals", "phone_observations")
            for case, scenarios in fixture[inventory].items()
            for scenario, fields in scenarios.items()
            for name, unit in fields.items()
            if scenario != "first-install"
        ]
        data = json.dumps(fixture).encode()

        def capture():
            base, = samples(1, fixture_digest=hashlib.sha256(data).hexdigest(),
                            fixture_bytes=len(data), brightness=0.5)
            ids = {}
            rows = []
            for metric in fixture["metrics"]:
                identity = metric["case"], metric["scenario"]
                invocation = ids.setdefault(identity, str(uuid4()))
                reading = {k: metric[k] for k in INTERVAL}
                rows.append(base | reading | dict(invocation=invocation, value=int(
                    metric["metric"] != "duplicate-actions")))
            return rows

        with tempfile.TemporaryDirectory() as folder:
            manifest = Path(folder) / "v1.json"
            manifest.write_bytes(data)
            paths = [Path(folder) / name for name in ("reference", "candidate")]
            command = [sys.executable, str(SCRIPT), "--manifest", manifest, *paths]
            for path in paths:
                path.write_text("".join(json.dumps(row) + "\n" for row in capture()))
            self.assertEqual(len(json.loads(subprocess.check_output(command))["groups"]), 120)
            for changed in (data + b" ", data.replace(b'"resolution": 1', b'"resolution": 2')):
                manifest.write_bytes(changed)
                error = subprocess.run(command, capture_output=True, text=True)
                self.assertNotEqual(error.returncode, 0)
                self.assertIn("fixture", error.stderr)

    def test_cli_checks_groups_missing_on_both_sides_against_manifest(self):
        import json
        import subprocess
        import sys
        import tempfile
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "sample.jsonl"
            path.write_text(json.dumps(samples(20)[0]) + "\n")
            manifest = Path(folder) / "metrics.json"
            command = [sys.executable, str(SCRIPT), "--manifest", str(manifest),
                       "--control", str(path), str(path)]
            manifest.write_text(json.dumps({"metrics": [METRIC, METRIC | dict(metric="cached")]}))
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
            manifest.write_text(json.dumps({"metrics": [METRIC]}))
            self.assertEqual(json.loads(subprocess.check_output(command))["absolute_change"], 0)
            fixture = SCRIPT.parents[1] / "tests/fixtures/performance/v1.json"
            manifest.write_text(json.dumps(json.loads(fixture.read_bytes()) | {"metrics": [METRIC]}))
            self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
