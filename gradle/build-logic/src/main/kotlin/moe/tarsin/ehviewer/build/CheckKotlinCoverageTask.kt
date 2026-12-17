package moe.tarsin.ehviewer.build

import org.gradle.api.DefaultTask
import org.gradle.api.GradleException
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction

/** Checks Kover XML line coverage for every production Kotlin/Java file against the 95% gate. */
abstract class CheckKotlinCoverageTask : DefaultTask() {
  @get:InputFile
  @get:PathSensitive(PathSensitivity.RELATIVE)
  abstract val reportFile: RegularFileProperty

  @get:InputFiles
  @get:PathSensitive(PathSensitivity.RELATIVE)
  abstract val sourceFiles: ConfigurableFileCollection

  @get:Internal abstract val repositoryRoot: DirectoryProperty

  @TaskAction
  fun verify() {
    val failures =
      KotlinCoverageVerifier.verify(
        root = repositoryRoot.get().asFile.toPath(),
        reportPath = reportFile.get().asFile.toPath(),
      )
    if (failures > 0) {
      throw GradleException("Kotlin coverage gate failed with $failures file(s) below 95%")
    }
  }
}
