"""Regression tests for the Kotlin coverage gate."""

import contextlib
import io
import tempfile
import unittest
from unittest import mock
import xml.etree.ElementTree as ET
from pathlib import Path

from tools.scripts import check_kotlin_coverage as gate

ROOT = Path(__file__).resolve().parents[3]


def report(*files):
    """A Kover report with (package, file, missed, covered) source files."""
    root = ET.Element("report")
    for package, name, missed, covered in files:
        element = ET.SubElement(root, "package", name=package)
        source = ET.SubElement(element, "sourcefile", name=name)
        ET.SubElement(source, "counter", type="LINE", missed=str(missed), covered=str(covered))
    return root


class KotlinCoverageTest(unittest.TestCase):
    def test_a_file_needs_ninety_five_percent_of_its_lines(self):
        measured = gate.lines(report(("a", "One.kt", 5, 95), ("a", "Two.kt", 6, 94)))
        self.assertEqual(gate.check("a/One.kt", measured), 95)
        with self.assertRaisesRegex(ValueError, "94.00% < 95%"):
            gate.check("a/Two.kt", measured)

    def test_a_file_without_a_record_or_lines_fails(self):
        measured = gate.lines(report(("a", "Empty.kt", 0, 0)))
        with self.assertRaisesRegex(ValueError, "no coverage record"):
            gate.check("a/Missing.kt", measured)
        with self.assertRaisesRegex(ValueError, "empty line coverage"):
            gate.check("a/Empty.kt", measured)

    def test_only_declarations_with_bodies_are_code(self):
        self.assertFalse(gate.has_code("@Composable internal expect fun progress(on: Boolean): Float\n"))
        self.assertFalse(
            gate.has_code("/** A session. */\ninterface Session {\n  fun back(): Boolean\n  val name: String\n}\n")
        )
        self.assertFalse(gate.has_code("// fun f() = 1\n/* class A\n object B */\n"))
        self.assertTrue(gate.has_code("fun f() = 1\n"))
        self.assertTrue(gate.has_code("fun f() {\n}\n"))
        self.assertTrue(gate.has_code("data class A(val b: Int)\n"))
        self.assertTrue(gate.has_code("object Holder\n"))
        self.assertTrue(gate.has_code("private val x = 1\n"))
        self.assertTrue(gate.has_code("interface A {\n  fun b() = 1\n}\n"))

    def test_a_file_without_code_needs_no_record(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "client/shared/src/commonMain/kotlin/p"
            source.mkdir(parents=True)
            (source / "Seam.kt").write_text("expect fun seam(): Int\n")
            (source / "Body.kt").write_text("fun body() = 1\n")
            path = root / "report.xml"
            ET.ElementTree(report()).write(path)
            output = io.StringIO()
            with mock.patch.object(gate, "EXEMPT", {}), contextlib.redirect_stdout(output):
                self.assertEqual(gate.main([str(path)], root), 1)
            self.assertIn("p/Seam.kt: no code", output.getvalue())
            self.assertIn("FAIL p/Body.kt: no coverage record", output.getvalue())
            self.assertIn("0/1 files at 95% or more", output.getvalue())

    def test_files_without_a_line_counter_are_not_records(self):
        root = ET.Element("report")
        ET.SubElement(ET.SubElement(root, "package", name="a"), "sourcefile", name="X.kt")
        self.assertEqual(gate.lines(root), {})

    def test_java_classes_and_listed_files_are_exempt(self):
        self.assertTrue(gate.exempt("moe/tarsin/ehviewer/rust/NativeHost.java"))
        for source in gate.EXEMPT:
            self.assertTrue(gate.exempt(source))
        self.assertFalse(gate.exempt("moe/tarsin/ehviewer/rust/ui/EhNavHost.kt"))

    def test_the_repository_exemptions_name_existing_files(self):
        found = set(gate.sources(ROOT))
        self.assertLessEqual(set(gate.EXEMPT), found)
        self.assertIn("moe/tarsin/ehviewer/rust/ui/EhNavHost.kt", found)

    def test_the_gate_reports_every_failing_file(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "client/shared/src/commonMain/kotlin/p"
            source.mkdir(parents=True)
            (source / "Good.kt").write_text("")
            (source / "Bad.kt").write_text("")
            path = root / "report.xml"
            ET.ElementTree(report(("p", "Good.kt", 0, 10), ("p", "Bad.kt", 5, 5))).write(path)
            output = io.StringIO()
            with mock.patch.object(gate, "EXEMPT", {}), contextlib.redirect_stdout(output):
                status = gate.main([str(path)], root)
            self.assertEqual(status, 1)
            self.assertIn("FAIL p/Bad.kt: lines 50.00% < 95%", output.getvalue())
            self.assertIn("p/Good.kt: lines 100.00%", output.getvalue())
            self.assertIn("1/2 files at 95% or more", output.getvalue())
            ET.ElementTree(report(("p", "Good.kt", 0, 10), ("p", "Bad.kt", 0, 5))).write(path)
            with (
                mock.patch.object(gate, "EXEMPT", {}),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                self.assertEqual(gate.main([str(path)], root), 0)

    def test_a_missing_report_or_stale_exemption_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            error = io.StringIO()
            with contextlib.redirect_stderr(error):
                self.assertEqual(gate.main([str(root / "none.xml")], root), 1)
            self.assertIn("unreadable", error.getvalue())
            path = root / "report.xml"
            ET.ElementTree(report()).write(path)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                self.assertEqual(gate.main([str(path)], root), 1)
            self.assertIn("exempt file does not exist", output.getvalue())


if __name__ == "__main__":
    unittest.main()
