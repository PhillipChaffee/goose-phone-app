"""Ensure a mechanical test move accounts for every discovered case."""

from pathlib import Path
import importlib.util
import subprocess
import sys
import tempfile
import unittest


SCRIPT = Path(__file__).parents[1] / "check-test-moves.py"
spec = importlib.util.spec_from_file_location("moves", SCRIPT)
moves = importlib.util.module_from_spec(spec)
spec.loader.exec_module(moves)
check_moves = moves.check_moves
A = ("p", "test", "routes", "a::same")
B = ("p", "test", "other", "a::same")
C = ("p", "test", "routes", "child::same")
SPLIT = (*A, *C, "split")


class TestMoves(unittest.TestCase):
    def test_equal_counts_can_hide_missing_cases(self):
        self.assertIsNone(check_moves([A, B], [B, C], [SPLIT]))
        for rows in ([A, A], [B], [A, B, C], [A, C], [A, A, B]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                check_moves([A, B], rows, [])

    def test_full_identity_requires_an_explicit_move(self):
        for changed in (B, ("q", *A[1:]), ("p", "doctest", *A[2:])):
            with self.subTest(changed=changed):
                with self.assertRaises(ValueError):
                    check_moves([A], [changed], [])
                check_moves([A], [changed], [(*A, *changed, "rename")])

    def test_extra_helper_binary_fails_even_with_valid_split(self):
        helper = ("p", "test", "helper", "setup")
        with self.assertRaisesRegex(ValueError, "helper"):
            check_moves([A], [C, helper], [SPLIT])

    def test_unchanged_duplicates_retain_their_multiplicity(self):
        check_moves([A, B, A], [A, A, B], [])
        with self.assertRaises(ValueError):
            check_moves([A, B, A], [A, B, B], [])

    def test_only_unambiguous_current_moves_are_allowed(self):
        for before, after, moves in (
            ([A], [A], [(*A, *A, "identity")]),
            ([B], [B], [SPLIT]),
            ([A], [C], [SPLIT, SPLIT]),
            ([A], [C], [(*A, *B, "other"), SPLIT]),
            ([A, B], [C, C], [SPLIT, (*B, *C, "merge")]),
            ([A, C], [C, C], [SPLIT]),
            ([A, A], [C, C], [SPLIT]),
            ([A], [C], [(*A, *C, " ")]),
            ([A], [C], [SPLIT[:-1]]),
            ([A], [A, C], [("", "", "", "", *C, "add")]),
            ([A, C], [C], [(*A, "", "", "", "", "retire")]),
            ([], [], []),
        ):
            with self.subTest(moves=moves), self.assertRaises(ValueError):
                check_moves(before, after, moves)

    def run_checker(self, before, after, moves):
        with tempfile.TemporaryDirectory() as directory:
            paths = []
            for name, data in zip(("before", "after", "moves"), (before, after, moves)):
                path = Path(directory) / f"{name}.tsv"
                path.write_text(data, encoding="utf-8")
                paths.append(path)
            return subprocess.run(
                [sys.executable, SCRIPT, *paths], capture_output=True, text=True
            )

    def test_tsv_headers_are_optional_and_first_data_row_counts(self):
        header = "package\tkind\ttarget\tname\n"
        move_header = (
            "old_package\told_kind\told_target\told_name\t"
            "new_package\tnew_kind\tnew_target\tnew_name\treason\n"
        )
        before, after, move = ("\t".join(row) for row in (A, C, SPLIT))
        full_header = "package\ttarget-kind\ttarget\tfull-name\n"
        for inventory, moves in ((header, ""), ("", move_header), (full_header, move_header)):
            result = self.run_checker(inventory + before, after, moves + move)
            self.assertEqual(result.returncode, 0, result.stderr)
        for rows in (before + "\n" + after, header, "bad\n" + after, header + header + after):
            with self.subTest(rows=rows):
                result = self.run_checker(rows, after, "")
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn("Traceback", result.stderr)
