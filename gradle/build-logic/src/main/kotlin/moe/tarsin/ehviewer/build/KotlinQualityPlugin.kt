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

    val rootDirectory = project.layout.projectDirectory
    val koverReport = project.layout.buildDirectory.file("reports/kover/report.xml")
    val sourceFiles =
      project.fileTree(rootDirectory) {
        include(
          "client/shared/src/commonMain/kotlin/**/*.kt",
          "client/shared/src/androidMain/kotlin/**/*.kt",
          "client/android/src/main/kotlin/**/*.kt",
          "client/android/src/main/java/**/*.java",
        )
      }
    project.tasks.register("checkKotlinCoverage", CheckKotlinCoverageTask::class.java) {
      description = "Checks Kotlin and Java line coverage against the 95% gate."
      group = "verification"
      dependsOn("koverXmlReport")
      reportFile.set(koverReport)
      this.sourceFiles.from(sourceFiles)
      repositoryRoot.set(rootDirectory)
    }
  }
}
