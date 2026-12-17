package moe.tarsin.ehviewer.build

import com.diffplug.gradle.spotless.SpotlessExtension
import kotlinx.kover.gradle.plugin.dsl.KoverProjectExtension
import org.gradle.api.Plugin
import org.gradle.api.Project

/** The Kotlin gates of the build: ktfmt formatting by Spotless and coverage by Kover. */
class KotlinQualityPlugin : Plugin<Project> {
  override fun apply(project: Project) {
    project.pluginManager.apply("com.diffplug.spotless")
    val ktfmt = project.catalogVersion("ktfmt")
    project.extensions.configure(SpotlessExtension::class.java) {
      kotlin {
        target(
          "client/shared/src/**/*.kt",
          "client/android/src/**/*.kt",
          "gradle/build-logic/src/**/*.kt",
        )
        ktfmt(ktfmt).googleStyle()
      }
      kotlinGradle {
        target("*.kts", "client/shared/*.kts", "client/android/*.kts", "gradle/build-logic/*.kts")
        ktfmt(ktfmt).googleStyle()
      }
    }
    // Kover measures the Robolectric unit tests of the application over the code of both modules.
    project.pluginManager.apply("org.jetbrains.kotlinx.kover")
    project.subprojects { pluginManager.apply("org.jetbrains.kotlinx.kover") }
    project.dependencies.add("kover", project.project(":shared"))
    project.dependencies.add("kover", project.project(":android"))
    project.extensions.configure(KoverProjectExtension::class.java) {
      reports.filters.excludes.classes(
        // The generated UniFFI bindings are not production source.
        "uniffi.*",
        "*.R",
        "*.R$*",
        "*.BuildConfig",
        "shared.generated.resources.*",
      )
    }
  }
}
