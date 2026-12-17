"""Offline contracts for the license list export."""

import unittest
from pathlib import Path

from tools.scripts import export_licenses

WORKSPACE = Path("/work")


def package(name, version, manifest, license_text=None, homepage=None, repository=None):
    return {
        "id": f"{name} {version}",
        "name": name,
        "version": version,
        "manifest_path": f"{manifest}/Cargo.toml",
        "license": license_text,
        "homepage": homepage,
        "repository": repository,
    }


def dependency(name, version, *kinds):
    return {"pkg": f"{name} {version}", "dep_kinds": [{"kind": kind} for kind in kinds]}


METADATA = {
    "packages": [
        package("ehviewer", "0.1.0", "/work/rust/apps/ehviewer"),
        package("ehviewer-net", "0.1.0", "/work/rust/crates/ehviewer-net"),
        package("Zeta", "2.0.0", "/reg/zeta", "MIT", repository="https://z.test"),
        package("alpha", "1.0.0", "/reg/alpha", "MIT OR Apache-2.0", "https://a.test", "https://r.test"),
        package("alpha", "0.9.0", "/reg/alpha09", None),
        package("vendored", "1.0.0", "/work/rust/vendor/vendored", "Zlib"),
        package("build-only", "1.0.0", "/reg/build", "MIT"),
        package("test-only", "1.0.0", "/reg/test", "MIT"),
    ],
    "resolve": {
        "nodes": [
            {
                "id": "ehviewer 0.1.0",
                "deps": [
                    dependency("ehviewer-net", "0.1.0", None),
                    dependency("Zeta", "2.0.0", None, "build"),
                    dependency("alpha", "1.0.0", None),
                    dependency("build-only", "1.0.0", "build"),
                    dependency("test-only", "1.0.0", "dev"),
                ],
            },
            {
                "id": "ehviewer-net 0.1.0",
                "deps": [dependency("alpha", "0.9.0", None), dependency("vendored", "1.0.0", None)],
            },
            {"id": "Zeta 2.0.0", "deps": [dependency("alpha", "1.0.0", None)]},
            {"id": "alpha 1.0.0", "deps": []},
            {"id": "alpha 0.9.0", "deps": []},
            {"id": "vendored 1.0.0", "deps": []},
            {"id": "build-only 1.0.0", "deps": []},
            {"id": "test-only 1.0.0", "deps": []},
        ]
    },
}


class LicenseListTest(unittest.TestCase):
    def test_lists_the_normal_dependencies_outside_the_workspace_crates(self):
        rows = export_licenses.libraries(METADATA, "ehviewer", WORKSPACE)
        self.assertEqual(
            rows,
            [
                ("alpha", "0.9.0", "", ""),
                ("alpha", "1.0.0", "MIT OR Apache-2.0", "https://a.test"),
                ("vendored", "1.0.0", "Zlib", ""),
                ("Zeta", "2.0.0", "MIT", "https://z.test"),
            ],
        )

    def test_renders_one_tab_separated_line_per_library(self):
        self.assertEqual(
            export_licenses.render([("a", "1", "MIT", "https://a.test"), ("b", "2", "", "")]),
            "a\t1\tMIT\thttps://a.test\nb\t2\t\t\n",
        )


if __name__ == "__main__":
    unittest.main()
