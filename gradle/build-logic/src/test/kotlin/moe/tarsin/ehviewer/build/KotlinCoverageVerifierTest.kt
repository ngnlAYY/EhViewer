package moe.tarsin.ehviewer.build

import java.io.ByteArrayOutputStream
import java.io.PrintStream
import java.nio.file.Files
import java.nio.file.Path
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class KotlinCoverageVerifierTest {
  @get:Rule val temp = TemporaryFolder()

  private val repoRoot: Path by lazy {
    var dir = Path.of("").toAbsolutePath().normalize()
    while (!Files.isRegularFile(dir.resolve("Cargo.lock"))) {
      dir = dir.parent ?: error("Could not locate repository root")
    }
    dir
  }

  private fun writeReport(path: Path, vararg files: Triple<String, String, Pair<Int, Int>>): Path {
    val body = buildString {
      append("<report>")
      for ((pkg, name, counts) in files) {
        val (missed, covered) = counts
        append("<package name=\"$pkg\">")
        append("<sourcefile name=\"$name\">")
        append("<counter type=\"LINE\" missed=\"$missed\" covered=\"$covered\"/>")
        append("</sourcefile>")
        append("</package>")
      }
      append("</report>")
    }
    Files.writeString(path, body)
    return path
  }

  @Test
  fun a_file_needs_ninety_five_percent_of_its_lines() {
    val report =
      writeReport(
        temp.newFile("r1.xml").toPath(),
        Triple("a", "One.kt", 5 to 95),
        Triple("a", "Two.kt", 6 to 94),
      )
    val measured = KotlinCoverageVerifier.parseLines(report)
    assertEquals(95.0, KotlinCoverageVerifier.checkFile("a/One.kt", measured), 0.001)
    val err =
      assertThrows(IllegalStateException::class.java) {
        KotlinCoverageVerifier.checkFile("a/Two.kt", measured)
      }
    assertTrue(err.message?.contains("94.00% < 95%") == true)
  }

  @Test
  fun a_file_without_a_record_or_lines_fails() {
    val report = writeReport(temp.newFile("r2.xml").toPath(), Triple("a", "Empty.kt", 0 to 0))
    val measured = KotlinCoverageVerifier.parseLines(report)
    val missing =
      assertThrows(IllegalStateException::class.java) {
        KotlinCoverageVerifier.checkFile("a/Missing.kt", measured)
      }
    assertTrue(missing.message?.contains("no coverage record") == true)
    val empty =
      assertThrows(IllegalStateException::class.java) {
        KotlinCoverageVerifier.checkFile("a/Empty.kt", measured)
      }
    assertTrue(empty.message?.contains("empty line coverage") == true)
  }

  @Test
  fun only_declarations_with_bodies_are_code() {
    assertFalse(
      KotlinCoverageVerifier.hasCode(
        "@Composable internal expect fun progress(on: Boolean): Float\n"
      )
    )
    assertFalse(
      KotlinCoverageVerifier.hasCode(
        "/** A session. */\ninterface Session {\n  fun back(): Boolean\n  val name: String\n}\n"
      )
    )
    assertFalse(KotlinCoverageVerifier.hasCode("// fun f() = 1\n/* class A\n object B */\n"))
    assertTrue(KotlinCoverageVerifier.hasCode("fun f() = 1\n"))
    assertTrue(KotlinCoverageVerifier.hasCode("fun f() {\n}\n"))
    assertTrue(KotlinCoverageVerifier.hasCode("data class A(val b: Int)\n"))
    assertTrue(KotlinCoverageVerifier.hasCode("object Holder\n"))
    assertTrue(KotlinCoverageVerifier.hasCode("private val x = 1\n"))
    assertTrue(KotlinCoverageVerifier.hasCode("interface A {\n  fun b() = 1\n}\n"))
  }

  @Test
  fun a_file_without_code_needs_no_record() {
    val root = temp.newFolder("nocode").toPath()
    val source = root.resolve("client/shared/src/commonMain/kotlin/p")
    Files.createDirectories(source)
    Files.writeString(source.resolve("Seam.kt"), "expect fun seam(): Int\n")
    Files.writeString(source.resolve("Body.kt"), "fun body() = 1\n")
    val report = writeReport(root.resolve("report.xml"))
    val buffer = ByteArrayOutputStream()
    val failures = KotlinCoverageVerifier.verify(root, report, emptyMap(), PrintStream(buffer))
    val out = buffer.toString(Charsets.UTF_8)
    assertEquals(1, failures)
    assertTrue("p/Seam.kt: no code" in out)
    assertTrue("FAIL p/Body.kt: no coverage record" in out)
    assertTrue("0/1 files at 95% or more" in out)
  }

  @Test
  fun files_without_a_line_counter_are_not_records() {
    val report = temp.newFile("nocounter.xml").toPath()
    Files.writeString(
      report,
      "<report><package name=\"a\"><sourcefile name=\"X.kt\"/></package></report>",
    )
    assertEquals(emptyMap<String, Pair<Int, Int>>(), KotlinCoverageVerifier.parseLines(report))
  }

  @Test
  fun java_classes_and_listed_files_are_exempt() {
    assertTrue(KotlinCoverageVerifier.isExempt("moe/tarsin/ehviewer/rust/NativeHost.java"))
    for (source in KotlinCoverageVerifier.EXEMPT.keys) {
      assertTrue(KotlinCoverageVerifier.isExempt(source))
    }
    assertFalse(KotlinCoverageVerifier.isExempt("moe/tarsin/ehviewer/rust/ui/EhNavHost.kt"))
  }

  @Test
  fun the_repository_exemptions_name_existing_files() {
    val found = KotlinCoverageVerifier.sources(repoRoot).toSet()
    assertTrue(found.containsAll(KotlinCoverageVerifier.EXEMPT.keys))
    assertTrue("moe/tarsin/ehviewer/rust/ui/EhNavHost.kt" in found)
  }

  @Test
  fun the_gate_reports_every_failing_file() {
    val root = temp.newFolder("gate").toPath()
    val source = root.resolve("client/shared/src/commonMain/kotlin/p")
    Files.createDirectories(source)
    Files.writeString(source.resolve("Good.kt"), "")
    Files.writeString(source.resolve("Bad.kt"), "")
    val report =
      writeReport(
        root.resolve("report.xml"),
        Triple("p", "Good.kt", 0 to 10),
        Triple("p", "Bad.kt", 5 to 5),
      )
    val buffer = ByteArrayOutputStream()
    val failures = KotlinCoverageVerifier.verify(root, report, emptyMap(), PrintStream(buffer))
    val out = buffer.toString(Charsets.UTF_8)
    assertEquals(1, failures)
    assertTrue("FAIL p/Bad.kt: lines 50.00% < 95%" in out)
    assertTrue("p/Good.kt: lines 100.00%" in out)
    assertTrue("1/2 files at 95% or more" in out)

    writeReport(report, Triple("p", "Good.kt", 0 to 10), Triple("p", "Bad.kt", 0 to 5))
    assertEquals(
      0,
      KotlinCoverageVerifier.verify(root, report, emptyMap(), PrintStream(ByteArrayOutputStream())),
    )
  }

  @Test
  fun stale_exemption_fails() {
    val root = temp.newFolder("stale").toPath()
    val report = writeReport(root.resolve("report.xml"))
    val buffer = ByteArrayOutputStream()
    val failures = KotlinCoverageVerifier.verify(root, report, out = PrintStream(buffer))
    assertTrue(failures > 0)
    assertTrue("exempt file does not exist" in buffer.toString(Charsets.UTF_8))
  }
}
