package moe.tarsin.ehviewer.build

import java.io.File
import java.nio.file.Path
import moe.tarsin.ehviewer.build.apk.RustClassNames
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class RustClassNamesTest {
  private val repoRoot = Path.of("../..").toAbsolutePath().normalize()

  @Test
  fun class_names_are_read_from_every_spelling_the_rust_sources_use() {
    val source =
      """
      //! `androidx.core.app.NotificationManager` in a comment names nothing.
      java_type = "moe.tarsin.ehviewer.rust.EffectResult",
      jni_str!("androidx.work.Constraints${'$'}Builder")
      jni_sig!((kind: androidx.work.NetworkType) -> androidx.work.WorkRequest::Builder)
      jni_sig!("(ILandroidx/core/os/LocaleListCompat;)Ljava/util/Locale;")
      const ACTION: &str = "moe.tarsin.ehviewer.rust.OPEN_DOWNLOADS";
      const RUN: &str = "moe.tarsin.ehviewer.rust.download.RUN";
      """
    assertEquals(
      setOf(
        "Lmoe/tarsin/ehviewer/rust/EffectResult;",
        "Landroidx/work/Constraints\$Builder;",
        "Landroidx/work/NetworkType;",
        "Landroidx/work/WorkRequest\$Builder;",
        "Landroidx/core/os/LocaleListCompat;",
      ),
      RustClassNames.extract(listOf(source)),
    )
  }

  @Test
  fun every_class_the_rust_sources_name_has_a_keep_rule() {
    val sources =
      listOf("rust/apps", "rust/crates").flatMap { root ->
        repoRoot
          .resolve(root)
          .toFile()
          .walkTopDown()
          .onEnter { it.name != "tests" && it.name != "test_data" }
          .filter { it.extension == "rs" && !it.name.endsWith("tests.rs") }
          .map(File::readText)
          .toList()
      }
    val rules = repoRoot.resolve("client/android/proguard-rules.pro").toFile().readText()
    val named = RustClassNames.extract(sources)
    assertTrue(named.isNotEmpty())
    val unkept =
      named
        .map { it.removePrefix("L").removeSuffix(";").replace('/', '.') }
        .filterNot { name ->
          // The wildcard rule of the application's platform classes.
          name.substringBeforeLast('.') == "moe.tarsin.ehviewer.rust" ||
            "-keep class $name { *; }" in rules
        }
    assertEquals(emptyList<String>(), unkept)
  }
}
