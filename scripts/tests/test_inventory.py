"""Regression checks for Cargo inventory and single-case execution."""

from contextlib import chdir
import importlib.util
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch


spec = importlib.util.spec_from_file_location(
    "inventory", Path(__file__).parents[1] / "test-inventory.py"
)
inventory = importlib.util.module_from_spec(spec)
spec.loader.exec_module(inventory)

LISTING = [
    "     Running unittests src/main.rs (/checkout/target/debug/deps/a-123abc)",
    "same: test",
    "     Running tests/b.rs (target/debug/deps/b-456def)",
    "same: test",
    "   Doc-tests demo",
    "docs: test",
]


class InventoryTests(unittest.TestCase):
    def test_inventory_retains_targets(self):
        rows = inventory.parse_listing(LISTING, "demo")
        self.assertEqual(rows, [
            ("demo", "bin", "a", "same"),
            ("demo", "doctest", "demo", "docs"),
            ("demo", "test", "b", "same"),
        ])
        self.assertNotEqual(rows, inventory.parse_listing(LISTING[:-2], "demo"))
        self.assertNotEqual(rows, inventory.parse_listing(LISTING[2:], "demo"))
        self.assertEqual(len(inventory.parse_listing(LISTING + ["docs: test"], "demo")), 4)

    def test_inventory_with_ci_color_setting(self):
        with TemporaryDirectory() as root, chdir(root), patch.dict(os.environ, CARGO_TERM_COLOR="always"):
            Path("Cargo.toml").write_text('[package]\nname = "probe"\nversion = "0.1.0"\nedition = "2024"\n')
            Path("src").mkdir()
            Path("src/main.rs").write_text("fn main() {}\n#[test] fn works() {}\n")
            listing = inventory.cargo("test", "--offline", "--", "--list")
            self.assertEqual(inventory.parse_listing(listing.splitlines(), "probe"),
                             [("probe", "bin", "probe", "works")])

    def test_missing_heading(self):
        for lines in ([], ["same: test"], ["Running unknown", "same: test"]):
            with self.assertRaises(ValueError):
                inventory.parse_listing(lines, "demo")

    def test_select_one(self):
        choose = inventory.select_one
        self.assertEqual(choose(["a::x", "b::x"], "a::x"), "a::x")
        self.assertEqual(choose(["m::a::x", "b::x"], "a::x"), "m::a::x")
        self.assertEqual(choose(["x", "b::x"], "x"), "x")
        for names in ([], ["ax"], ["a::x", "b::x"], ["a::x", "a::x"], ["x", "x"]):
            with self.assertRaises(ValueError):
                choose(names, "x")

    def test_check_one(self):
        for rows in ([], [("a::x", "ignored")], [("b::x", "ok")], [("a::x", "ok")] * 2):
            with self.assertRaises(ValueError):
                inventory.check_one("a::x", rows)
        self.assertIsNone(inventory.check_one("a::x", [("a::x", "ok")]))

    def test_missing_empty_binary_is_an_error(self):
        package = {"name": "demo", "targets": [
            {"name": "a", "kind": ["bin"], "test": True, "doctest": False,
             "src_path": "/checkout/src/main.rs"},
            {"name": "b", "kind": ["test"], "test": True, "doctest": False,
             "src_path": "/checkout/tests/b.rs"},
        ]}
        with patch.object(inventory, "cargo", return_value="\n".join(LISTING[:2])):
            with self.assertRaisesRegex(ValueError, "missing.*b"):
                inventory.package_rows(package)

    def test_zero_case_integration_helper_cannot_disappear(self):
        listing = LISTING[:3] + ["0 tests, 0 benchmarks"] + LISTING[4:]
        with self.assertRaisesRegex(ValueError, "empty integration.*b"):
            inventory.parse_listing(listing, "demo")
        empty_units = LISTING[:1] + ["0 tests, 0 benchmarks", "Doc-tests demo",
                                      "0 tests, 0 benchmarks"]
        self.assertEqual(inventory.parse_listing(empty_units, "demo"), [])

    def test_expected_panic_is_part_of_the_result_description(self):
        from argparse import Namespace
        from contextlib import redirect_stdout
        from io import StringIO

        output = StringIO()
        listing = "\n".join(LISTING[2:4])
        result = "test same - should panic ... ok\n"
        with patch.object(inventory, "cargo", side_effect=[listing, result]) as cargo:
            with redirect_stdout(output):
                inventory.run_one(Namespace(package="demo", test="b", name="same"))
        command = ("test", "--locked", "-p", "demo", "--test", "b", "--")
        self.assertEqual(cargo.call_args_list[0].args, (*command, "--list"))
        self.assertEqual(cargo.call_args_list[1].args, (*command, "--exact", "same", "--test-threads=1"))
        self.assertEqual(output.getvalue(), "same\n")
