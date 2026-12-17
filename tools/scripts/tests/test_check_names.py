"""Regression tests for the naming gate."""

from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase

from tools.scripts.check_names import check_repository


class NameCheckTest(TestCase):
    """Exercise accepted and rejected repository shapes."""

    def _write(self, root: Path, relative_path: str, content: str) -> None:
        path = root / relative_path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")

    def _valid_root(self, root: Path) -> None:
        self._write(root, "rust/crates/ehviewer-domain/Cargo.toml", '[package]\nname = "ehviewer-domain"\n')
        self._write(root, "rust/crates/ehviewer-domain/src/lib.rs", "pub mod session;\n")
        self._write(
            root,
            "rust/crates/ehviewer-domain/src/session/mod.rs",
            'const EXAMPLE: &str = r#"\nmod helpers;\n"#;\n'
            "/* mod manager; */\n"
            "pub struct SessionState;\n",
        )
        self._write(
            root,
            "rust/crates/ehviewer-ui/Cargo.toml",
            '[package]\nname = "ehviewer-ui"\n',
        )
        self._write(root, "rust/crates/ehviewer-ui/src/lib.rs", "pub mod signin;\n")
        self._write(root, "rust/apps/ehviewer/Cargo.toml", '[package]\nname = "ehviewer"\n')
        self._write(root, "rust/apps/ehviewer/src/main.rs", "fn main() {}\n")

    def test_accepts_application_packages(self) -> None:
        with TemporaryDirectory() as directory:
            root = Path(directory)
            self._valid_root(root)
            self.assertEqual(check_repository(root), [])

    def test_rejects_missing_package_groups(self) -> None:
        with TemporaryDirectory() as directory:
            errors = check_repository(Path(directory))
            self.assertEqual(
                errors,
                ["rust/crates: package directory is missing", "rust/apps: package directory is missing"],
            )

    def test_rejects_catch_all_rust_modules_and_wrong_package_name(self) -> None:
        with TemporaryDirectory() as directory:
            root = Path(directory)
            self._valid_root(root)
            self._write(root, "rust/crates/ehviewer-domain/Cargo.toml", '[package]\nname = "wrong_name"\n')
            self._write(root, "rust/crates/ehviewer-domain/src/helpers.rs", "pub fn helper() {}\n")
            self._write(root, "rust/crates/ehviewer-domain/src/lib.rs", "#[cfg(test)] pub mod utils;\n")
            self._write(root, "rust/crates/ehviewer-empty/Cargo.toml", '[package]\nname = "ehviewer-empty"\n')
            self._write(root, "rust/crates/ehviewer-broken/Cargo.toml", "not valid toml = [\n")
            self._write(root, "rust/crates/ehviewer-scalar/Cargo.toml", 'package = "ehviewer-scalar"\n')
            invalid_encoding = root / "rust/crates/ehviewer-encoded/Cargo.toml"
            invalid_encoding.parent.mkdir(parents=True, exist_ok=True)
            invalid_encoding.write_bytes(b"\xff")
            errors = check_repository(root)
            self.assertTrue(any("'ehviewer-domain'" in error for error in errors))
            self.assertTrue(any("forbidden catch-all" in error for error in errors))
            self.assertTrue(any("module name 'utils'" in error for error in errors))
            self.assertTrue(any("src directory is missing" in error for error in errors))
            self.assertTrue(any("cannot read package metadata" in error for error in errors))
            self.assertTrue(
                any("ehviewer-encoded/Cargo.toml: cannot read package metadata" in error for error in errors)
            )
            self.assertTrue(any("package metadata must be" in error for error in errors))

    def test_rejects_bad_package_directory_and_source_names(self) -> None:
        with TemporaryDirectory() as directory:
            root = Path(directory)
            self._valid_root(root)
            self._write(root, "rust/crates/Other/Cargo.toml", '[package]\nname = "Other"\n')
            self._write(root, "rust/crates/ehviewer-utils/Cargo.toml", '[package]\nname = "ehviewer-utils"\n')
            self._write(root, "rust/crates/ehviewer-utils/src/lib.rs", "")
            self._write(root, "rust/crates/ehviewer-domain/src/BadName.rs", "")
            errors = check_repository(root)
            self.assertTrue(any("package directory must be" in error for error in errors))
            self.assertTrue(any("rust/crates/ehviewer-utils: forbidden" in error for error in errors))
            self.assertTrue(any("BadName.rs: expected snake_case" in error for error in errors))
