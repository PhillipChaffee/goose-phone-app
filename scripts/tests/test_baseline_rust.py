"""Synthetic output from one Cargo invocation per protected target."""

from pathlib import Path
import runpy
import subprocess
import unittest
from unittest.mock import patch


rust = runpy.run_path(str(Path(__file__).parents[1] / "baseline-rust.py"))
parse_results = rust["parse_results"]
run_cases = rust["run_cases"]

BIN = "Running unittests src/main.rs (/checkout/target/debug/deps/goose_mobile-15da8225313fc963)"
TEST = "Running tests/workload.rs (target/debug/deps/workload-ecf8431a33f2be5b)"
NAME = "behavior::chat::opens"


def log(*rows, heading=BIN, ignored=0, failed=0):
    count = len(rows)
    status = "FAILED" if failed else "ok"
    return "\n".join([
        "    Finished `test` profile [unoptimized] target(s) in 0.31s",
        f"     {heading}", "",
        f"running {count} {'test' if count == 1 else 'tests'}",
        *(f"test {row}" for row in rows), "",
        f"test result: {status}. {count - ignored - failed} passed; {failed} failed; "
        f"{ignored} ignored; 0 measured; 12 filtered out; finished in 0.03s", "",
    ])


def behavior(output):
    return parse_results(output, "bin", "goose-mobile", [NAME], "behavior::")


class RustResultsTests(unittest.TestCase):
    def test_only_the_protected_namespace_counts(self):
        output = log("private::behavior::chat::opens ... ok", NAME + " - should panic ... ok",
                     "private::slow ... ignored, needs a device", ignored=1)
        self.assertEqual(behavior(output), [NAME])

    def test_protected_names_cannot_change_or_retry(self):
        passed = NAME + " ... ok"
        for output in (
            log(), log("private::opens ... ok"), log(passed, passed),
            log(passed, "behavior::new ... ok"), log(NAME + " ... ignored", ignored=1),
            log(NAME + " ... FAILED", failed=1), log(passed) + log(passed),
        ):
            with self.subTest(output=output), self.assertRaises(ValueError):
                behavior(output)

    def test_incomplete_or_inconsistent_results_fail(self):
        output = log(NAME + " ... ok")
        for invalid in (
            output.replace(BIN, ""), output.replace("running 1 test", ""),
            output.split("test result:")[0], output.replace("1 passed", "2 passed"),
            output.replace("running 1 test", "running 2 tests"),
            output.replace(" ... ok", " ... ignored"), output.replace("ok.", "FAILED."),
        ):
            with self.subTest(output=invalid), self.assertRaises(ValueError):
                behavior(invalid)

    def test_same_name_in_another_target_cannot_pass(self):
        for heading in (TEST, BIN.replace("goose_mobile", "mock_goose_server"),
                        BIN.replace("main.rs", "lib.rs")):
            with self.subTest(heading=heading), self.assertRaises(ValueError):
                behavior(log(NAME + " ... ok", heading=heading))

    def test_exact_selection_excludes_unrelated_names_and_requires_every_case(self):
        output = log("opens ... ok", "opens_another ... ok", heading=TEST)
        self.assertEqual(parse_results(output, "test", "workload", ["opens"]), ["opens"])
        for names in ([], ["opens", "missing"], ["opens", "opens"], ["open"]):
            with self.subTest(names=names), self.assertRaises(ValueError):
                parse_results(output, "test", "workload", names)

    @patch("subprocess.run")
    def test_locked_invocations_select_one_package_and_target(self, cargo):
        cargo.return_value = subprocess.CompletedProcess([], 0, log(NAME + " ... ok"))
        self.assertEqual(run_cases("goose-mobile", "bin", "goose-mobile",
                                   [NAME], "behavior::"), [NAME])
        command = cargo.call_args.args[0]
        self.assertEqual(command[:7], ["cargo", "test", "--locked", "-p", "goose-mobile",
                                       "--bin", "goose-mobile"])
        self.assertIn("behavior::", command)
        self.assertNotIn("--exact", command)
        cargo.return_value.stdout = log("opens ... ok", "closes ... ok", heading=TEST)
        run_cases("mock-goose-server", "test", "workload", ["opens", "closes"])
        command = cargo.call_args.args[0]
        self.assertEqual(command[:7], ["cargo", "test", "--locked", "-p", "mock-goose-server",
                                       "--test", "workload"])
        self.assertEqual(command[-3:], ["--exact", "opens", "closes"])

    @patch("subprocess.run")
    def test_unsuccessful_cargo_exit_invalidates_a_passing_log(self, cargo):
        cargo.return_value = subprocess.CompletedProcess([], 101, log(NAME + " ... ok"))
        with self.assertRaises(ValueError):
            run_cases("goose-mobile", "bin", "goose-mobile", [NAME])

    @patch("subprocess.run")
    def test_invalid_selection_does_not_start_cargo(self, cargo):
        for names, prefix in (([], None), ([""], None), ([NAME, NAME], None),
                              (["--ignored"], None), ([NAME], ""), ([NAME], "private::")):
            with self.subTest(names=names, prefix=prefix), self.assertRaises(ValueError):
                run_cases("goose-mobile", "bin", "goose-mobile", names, prefix)
        cargo.assert_not_called()
