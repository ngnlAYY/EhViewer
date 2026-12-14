"""Keep per-owner coverage gates bound to existing Rust sources in the root workspace."""

import importlib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GATES = (
    "check_p1_coverage",
    "check_p2_coverage",
    "check_p3_coverage",
    "check_p4_coverage",
    "check_p5_coverage",
    "check_cookie_coverage",
    "check_followup_coverage",
    "check_http_coverage",
    "check_preview_token_coverage",
    "check_screen_coverage",
    "check_updater_coverage",
)


class CoverageOwnerTest(unittest.TestCase):
    def test_every_owner_is_an_existing_file_of_its_own_package(self):
        for gate in GATES:
            owners = importlib.import_module(f"scripts.{gate}").OWNERS
            self.assertTrue(owners, gate)
            for package, module, relative_path in owners:
                with self.subTest(gate=gate, owner=relative_path):
                    self.assertTrue((ROOT / relative_path).is_file())
                    self.assertTrue(relative_path.startswith(f"crates/{package}/src/"))
                    self.assertNotEqual(package, "eh_ffi")
                    # A top-level module file lives at x/mod.rs, never x.rs.
                    parts = relative_path.split("/")
                    if module and "::" not in module:
                        self.assertEqual(parts[-2:], [module, "mod.rs"])

    def test_owners_are_unique_across_gates(self):
        seen = {}
        for gate in GATES:
            for _, _, relative_path in importlib.import_module(f"scripts.{gate}").OWNERS:
                self.assertNotIn(relative_path, seen, f"{gate} repeats {seen.get(relative_path)}")
                seen[relative_path] = gate


if __name__ == "__main__":
    unittest.main()
