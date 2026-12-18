#!/usr/bin/env python3
"""Focused tests for run_godot_tests.py."""

from __future__ import annotations

import importlib.util
import sys
import tempfile
import unittest
from unittest.mock import patch
from pathlib import Path


SCRIPT = Path(__file__).with_name("run_godot_tests.py")
SPEC = importlib.util.spec_from_file_location("run_godot_tests", SCRIPT)
assert SPEC is not None and SPEC.loader is not None
RUNNER = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = RUNNER
SPEC.loader.exec_module(RUNNER)


class StandaloneClassificationTests(unittest.TestCase):
    def test_accepts_scene_tree_and_main_loop_declarations(self) -> None:
        self.assertTrue(RUNNER.is_standalone_script("extends SceneTree\n"))
        self.assertTrue(
            RUNNER.is_standalone_script("  extends MainLoop # standalone\n")
        )

    def test_rejects_comments_placeholders_and_non_standalone_scripts(self) -> None:
        self.assertFalse(RUNNER.is_standalone_script("# extends SceneTree\n"))
        self.assertFalse(RUNNER.is_standalone_script(""))
        self.assertFalse(RUNNER.is_standalone_script("extends RefCounted\n"))

    def test_discovery_is_sorted_and_keeps_helpers_compile_only(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            repository = Path(temporary)
            tests = repository / "tests"
            tests.mkdir()
            (tests / "test_zeta.gd").write_text("extends MainLoop\n", encoding="utf-8")
            (tests / "test_helper.gd").write_text("", encoding="utf-8")
            (tests / "test_alpha.gd").write_text("extends SceneTree\n", encoding="utf-8")
            (tests / "other.gd").write_text("extends SceneTree\n", encoding="utf-8")

            runnable, compile_only = RUNNER.discover_standalone_scripts(repository)

            self.assertEqual([path.name for path in runnable], ["test_alpha.gd", "test_zeta.gd"])
            self.assertEqual([path.name for path in compile_only], ["test_helper.gd"])


class MarkerDetectionTests(unittest.TestCase):
    def test_detects_parser_compiler_and_script_errors(self) -> None:
        cases = (
            "SCRIPT ERROR: Parse Error: Could not find type X",
            "Compiler Error: Identifier not found",
            "SCRIPT ERROR: Invalid call. Nonexistent function.",
            'ERROR: Failed to load script "res://tests/test_x.gd" with error "Parse error".',
        )
        for output in cases:
            with self.subTest(output=output):
                self.assertTrue(RUNNER.find_error_markers("", output))

    def test_detects_explicit_failures_without_matching_benign_words(self) -> None:
        self.assertIn(
            "explicit test failure",
            RUNNER.find_error_markers("  FAIL  expected 2, got 3", ""),
        )
        self.assertIn(
            "explicit test failure",
            RUNNER.find_error_markers("2 FAILURES", ""),
        )
        self.assertEqual(RUNNER.find_error_markers("placing here fails cleanly", ""), [])
        self.assertEqual(RUNNER.find_error_markers("0 FAILURES", ""), [])

    def test_recognizes_only_the_existing_requires_pack_clean_skip(self) -> None:
        output = (
            "SKIP requires-pack: packs/genesis/data is absent; "
            "generate it with the extraction tools\n"
        )
        expected = Path("tests/test_scenario_requires_pack.gd")
        other = Path("tests/test_scenario.gd")

        self.assertTrue(RUNNER.is_requires_pack_skip(expected, output, ""))
        self.assertFalse(RUNNER.is_requires_pack_skip(other, output, ""))
        self.assertFalse(RUNNER.is_requires_pack_skip(expected, "SKIP for another reason", ""))


class CleanImportTests(unittest.TestCase):
    def run_case(self, cache_content, output="", expected=0, script_output=""):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            cache = root / ".godot"
            cache.mkdir()
            (cache / "stale").write_text("old")
            (cache / "global_script_class_cache.cfg").write_text("old")
            tests = root / "tests"
            tests.mkdir()
            (tests / "test_example.gd").write_text("extends SceneTree\n")
            calls = []

            def fake_run(command, timeout):
                if command == ["godot", "--version"]:
                    return RUNNER.ProcessResult(0, RUNNER.GODOT_VERSION, "")
                calls.append(command)
                if len(calls) == 1:
                    self.assertFalse(cache.exists())
                    self.assertEqual(command, ["godot", "--headless", "--path", str(root), "--import"])
                    self.assertEqual(timeout, RUNNER.COMPILE_TIMEOUT_SECONDS)
                    if cache_content is not None:
                        cache.mkdir()
                        (cache / "global_script_class_cache.cfg").write_text(cache_content)
                    return RUNNER.ProcessResult(0, "", output)
                self.assertEqual(timeout, RUNNER.TEST_TIMEOUT_SECONDS)
                self.assertEqual(command[-2:], ["--script", "tests/test_example.gd"])
                return RUNNER.ProcessResult(0, script_output, "")

            with patch.object(RUNNER, "REPOSITORY_ROOT", root), patch.object(
                RUNNER, "locate_godot", return_value="godot"
            ), patch.object(RUNNER, "run_process", side_effect=fake_run):
                self.assertEqual(RUNNER.main(), expected)
            self.assertEqual(len(calls), 2 if expected == 0 or script_output else 1)

    def test_wrong_version_stops_before_import(self):
        with patch.object(RUNNER, "locate_godot", return_value="godot"), patch.object(
            RUNNER, "run_process", return_value=RUNNER.ProcessResult(0, "4.3", "")
        ) as process:
            self.assertEqual(RUNNER.main(), 2)
            process.assert_called_once()

    def test_explicit_import_error(self):
        self.run_case("class cache", "ERROR: import failed", expected=1)

    def test_unexpected_skip(self):
        self.run_case("class cache", script_output="SKIP unavailable", expected=1)

    def test_completed_import(self):
        self.run_case("class cache")

    def test_aborted_scan_even_with_cache(self):
        self.run_case("class cache", "WARNING: Scan thread aborted...", expected=1)

    def test_missing_cache(self):
        self.run_case(None, expected=1)

    def test_empty_cache(self):
        self.run_case("", expected=1)


if __name__ == "__main__":
    unittest.main(verbosity=2)
