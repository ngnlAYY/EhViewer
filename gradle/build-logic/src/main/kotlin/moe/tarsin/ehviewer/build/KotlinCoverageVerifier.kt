package moe.tarsin.ehviewer.build

import java.io.PrintStream
import java.nio.file.Files
import java.nio.file.Path
import java.util.Locale
import javax.xml.XMLConstants
import javax.xml.parsers.DocumentBuilderFactory
import org.w3c.dom.Element

/**
 * Requires [MINIMUM] percent line coverage, as Kover reports it, of every production Kotlin file
 * that has code and is not in [EXEMPT]; Java files are exempt.
 */
internal object KotlinCoverageVerifier {
  const val MINIMUM = 95.0

  val SOURCE_DIRECTORIES =
    listOf(
      "client/shared/src/commonMain/kotlin",
      "client/shared/src/androidMain/kotlin",
      "client/android/src/main/kotlin",
      "client/android/src/main/java",
    )

  val EXEMPT =
    mapOf(
      "moe/tarsin/ehviewer/rust/MainActivity.kt" to
        "the activity's Android calls and the Rust intent hand-over, device only",
      "moe/tarsin/ehviewer/rust/ShellHolder.kt" to "holds the process's Rust session, device only",
      "moe/tarsin/ehviewer/rust/ui/RustShellSession.kt" to
        "starts the Rust shell through the UniFFI library, which loads on a device only",
      "moe/tarsin/ehviewer/rust/ui/image/RustImageSource.kt" to
        "asks the Rust image loader, whose tickets need the UniFFI library, device only",
    )

  private val CODE_REGEX =
    Regex("""\bfun\b[^\n]*[{=]|\b(?:class|object)\b|\b(?:val|var)\b[^\n]*=|\binit\s*\{""")
  private val COMMENT_REGEX = Regex("""/\*.*?\*/|//[^\n]*""", RegexOption.DOT_MATCHES_ALL)
  private val EXPECT_WORD_REGEX = Regex("""\bexpect\b""")

  fun sourceFiles(root: Path): Map<String, Path> {
    val found = sortedMapOf<String, Path>()
    for (directory in SOURCE_DIRECTORIES) {
      val base = root.resolve(directory)
      if (!Files.isDirectory(base)) continue
      Files.walk(base).use { stream ->
        stream
          .filter {
            Files.isRegularFile(it) &&
              (it.toString().endsWith(".kt") || it.toString().endsWith(".java"))
          }
          .sorted()
          .forEach { path ->
            val relative = base.relativize(path).toString().replace('\\', '/')
            found[relative] = path
          }
      }
    }
    return found
  }

  fun sources(root: Path): List<String> = sourceFiles(root).keys.sorted()

  fun hasCode(text: String): Boolean =
    COMMENT_REGEX.replace(text, "").lineSequence().any { line ->
      CODE_REGEX.containsMatchIn(line) && !EXPECT_WORD_REGEX.containsMatchIn(line)
    }

  fun isExempt(source: String, exemptMap: Map<String, String> = EXEMPT): Boolean =
    source in exemptMap || source.endsWith(".java")

  fun parseLines(reportPath: Path): Map<String, Pair<Int, Int>> {
    val factory =
      DocumentBuilderFactory.newInstance().apply {
        setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true)
        setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
        setFeature("http://xml.org/sax/features/external-general-entities", false)
        setFeature("http://xml.org/sax/features/external-parameter-entities", false)
        isXIncludeAware = false
        isExpandEntityReferences = false
      }
    val document = Files.newInputStream(reportPath).use { factory.newDocumentBuilder().parse(it) }
    val found = linkedMapOf<String, Pair<Int, Int>>()
    val packages = document.getElementsByTagName("package")
    for (pkgIdx in 0 until packages.length) {
      val pkgElement = packages.item(pkgIdx) as Element
      val pkgName = pkgElement.getAttribute("name")
      val children = pkgElement.childNodes
      for (srcIdx in 0 until children.length) {
        val child = children.item(srcIdx)
        if (child !is Element || child.tagName != "sourcefile") continue
        val srcName = child.getAttribute("name")
        var lineCounter: Element? = null
        val srcChildren = child.childNodes
        for (cIdx in 0 until srcChildren.length) {
          val counter = srcChildren.item(cIdx)
          if (
            counter is Element &&
              counter.tagName == "counter" &&
              counter.getAttribute("type") == "LINE"
          ) {
            lineCounter = counter
            break
          }
        }
        if (lineCounter == null) continue
        val missed = lineCounter.getAttribute("missed").ifEmpty { "0" }.toInt()
        val covered = lineCounter.getAttribute("covered").ifEmpty { "0" }.toInt()
        found["$pkgName/$srcName"] = missed to covered
      }
    }
    return found
  }

  fun checkFile(source: String, measured: Map<String, Pair<Int, Int>>): Double {
    val counts = measured[source] ?: throw IllegalStateException("$source: no coverage record")
    val (missed, covered) = counts
    val total = missed + covered
    if (total == 0) {
      throw IllegalStateException("$source: empty line coverage")
    }
    val percentage = covered * 100.0 / total
    if (percentage < MINIMUM) {
      throw IllegalStateException(
        String.format(Locale.US, "%s: lines %.2f%% < %d%%", source, percentage, MINIMUM.toInt())
      )
    }
    return percentage
  }

  fun verify(
    root: Path,
    reportPath: Path,
    exemptMap: Map<String, String> = EXEMPT,
    out: PrintStream = System.out,
  ): Int {
    val measured = parseLines(reportPath)
    val files = sourceFiles(root)
    val present = files.keys
    var failures = 0
    for (stale in (exemptMap.keys - present).sorted()) {
      out.println("FAIL $stale: exempt file does not exist")
      failures++
    }
    val checked = mutableListOf<String>()
    for (source in present.sorted()) {
      if (isExempt(source, exemptMap)) continue
      if (source !in measured && !hasCode(Files.readString(files.getValue(source)))) {
        out.println("$source: no code")
        continue
      }
      checked += source
    }
    for (source in checked) {
      try {
        val percentage = checkFile(source, measured)
        out.println(String.format(Locale.US, "%s: lines %.2f%%", source, percentage))
      } catch (error: IllegalStateException) {
        out.println("FAIL ${error.message}")
        failures++
      }
    }
    out.println("${checked.size - failures}/${checked.size} files at ${MINIMUM.toInt()}% or more")
    return failures
  }
}
