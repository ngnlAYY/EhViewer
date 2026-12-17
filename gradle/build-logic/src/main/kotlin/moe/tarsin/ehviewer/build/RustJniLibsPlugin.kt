package moe.tarsin.ehviewer.build

import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import org.gradle.api.Plugin
import org.gradle.api.Project

/**
 * Builds the application library for the Android ABIs the -PnativeAbis property names and adds it
 * to every variant as a generated jniLibs source directory.
 */
class RustJniLibsPlugin : Plugin<Project> {
  override fun apply(project: Project) {
    val abis = AndroidAbi.requested(project.providers.gradleProperty("nativeAbis").orNull)
    val components = project.extensions.getByType(ApplicationAndroidComponentsExtension::class.java)
    val workspaceDirectory = project.rootProject.layout.projectDirectory
    val ndk = project.ndkDirectory(components, workspaceDirectory)
    val cargoService = CargoBuildService.register(project)
    components.onVariants { variant ->
      for (abi in abis) {
        val task =
          project.tasks.register(
            "cargoBuild${variant.name.replaceFirstChar(Char::uppercase)}${abi.name}",
            CargoBuildTask::class.java,
          ) {
            description = "Builds libehviewer.so for ${abi.abi} (${variant.name})."
            group = "rust"
            packageName.set("ehviewer")
            target.set(abi.triple)
            profile.set(if (variant.buildType == "release") "release" else "android-debug")
            crateType.set("cdylib")
            libraryFileName.set("libehviewer.so")
            outputPath.set("${abi.abi}/libehviewer.so")
            apiLevel.set(MIN_SDK)
            ndkDirectory.set(ndk)
            sources.from(project.rustSources())
            workspace.set(workspaceDirectory)
            outputDirectory.set(
              project.layout.buildDirectory.dir("rust/${variant.name}/${abi.abi}/jniLibs")
            )
            cargoBuildService.set(cargoService)
            usesService(cargoService)
          }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(task, CargoBuildTask::outputDirectory)
      }
    }
  }

  private companion object {
    /** The minSdk of the application: the API level of the NDK compilers. */
    const val MIN_SDK = 23
  }
}
