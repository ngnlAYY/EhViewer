package moe.tarsin.ehviewer.build

import org.gradle.api.Project
import org.gradle.api.provider.Provider
import org.gradle.api.services.BuildService
import org.gradle.api.services.BuildServiceParameters

/** Serializes Cargo builds so parallel Gradle tasks do not contend on `target/.cargo-lock`. */
abstract class CargoBuildService : BuildService<BuildServiceParameters.None> {
  companion object {
    fun register(project: Project): Provider<CargoBuildService> =
      project.gradle.sharedServices.registerIfAbsent("cargoBuild", CargoBuildService::class.java) {
        maxParallelUsages.set(1)
      }
  }
}
