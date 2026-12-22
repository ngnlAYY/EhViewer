package moe.tarsin.ehviewer.build

import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.provider.Provider
import org.gradle.api.tasks.TaskProvider
import org.jetbrains.kotlin.gradle.dsl.KotlinMultiplatformExtension
import org.jetbrains.kotlin.gradle.plugin.getKotlinPluginVersion
import org.jetbrains.kotlin.gradle.plugin.mpp.KotlinNativeTarget

/**
 * Generates the Kotlin bindings of the application library and wires them into the source sets of
 * the Kotlin Multiplatform module, and builds the iOS static libraries the Kotlin/Native interop
 * links.
 *
 * The bindings come from the library's metadata, so a host build of the library feeds the
 * generator; no NDK and no iOS toolchain is needed for them.
 */
class UniffiBindingsPlugin : Plugin<Project> {
  override fun apply(project: Project) {
    val workspace = project.rootProject.layout.projectDirectory
    val bindgenVersion = project.catalogVersion("gobley-uniffi-bindgen")
    val cargoService = CargoBuildService.register(project)
    val install =
      project.tasks.register("installUniffiBindgen", InstallUniffiBindgenTask::class.java) {
        description = "Installs the pinned gobley-uniffi-bindgen with Cargo."
        group = "rust"
        version.set(bindgenVersion)
        this.workspace.set(workspace)
        installDirectory.set(workspace.dir(".gradle/uniffi-bindgen/$bindgenVersion"))
      }
    val hostLibrary =
      project.tasks.register("cargoBuildHostLibrary", CargoBuildTask::class.java) {
        description = "Builds libehviewer for the host: the generator reads its metadata."
        group = "rust"
        packageName.set("ehviewer")
        profile.set("dev")
        crateType.set("cdylib")
        libraryFileName.set(hostLibraryName())
        outputPath.set(hostLibraryName())
        sources.from(project.rustSources())
        this.workspace.set(workspace)
        outputDirectory.set(project.layout.buildDirectory.dir("rust/host"))
        cargoBuildService.set(cargoService)
        usesService(cargoService)
      }
    val generate =
      project.tasks.register("generateUniffiBindings", GenerateUniffiBindingsTask::class.java) {
        description = "Generates the Kotlin Multiplatform bindings of the ehviewer library."
        group = "rust"
        bindgen.set(install.flatMap { it.installDirectory.file("bin/gobley-uniffi-bindgen") })
        library.set(hostLibrary.flatMap { it.outputDirectory.file(hostLibraryName()) })
        settings.set(workspace.file("rust/apps/ehviewer/uniffi.toml"))
        kotlinVersion.set(project.getKotlinPluginVersion())
        crateName.set("ehviewer")
        outputDirectory.set(project.layout.buildDirectory.dir("generated/uniffi"))
      }
    // The Android KMP library derives sibling baselineProfiles directories from every Kotlin source
    // directory, including the generated UniFFI bindings under this task's output directory.
    project.tasks
      .matching { it.name.startsWith("prepare") && it.name.endsWith("ArtProfile") }
      .configureEach { dependsOn(generate) }
    project.pluginManager.withPlugin("org.jetbrains.kotlin.multiplatform") {
      val kotlin = project.extensions.getByType(KotlinMultiplatformExtension::class.java)
      kotlin.sourceSets.configureEach {
        if (name in GENERATED_SOURCE_SETS) {
          this.kotlin.srcDir(generate.flatMap { it.outputDirectory.dir("$name/kotlin") })
        }
      }
      kotlin.targets.withType(KotlinNativeTarget::class.java).configureEach {
        val triple = iosTriple(konanTarget.name) ?: return@configureEach
        val staticLibrary = registerIosLibrary(project, workspace, name, triple, cargoService)
        compilations.getByName("main").cinterops.create("ehviewer") {
          packageName("uniffi.ehviewer")
          includeDirs(generate.flatMap { it.outputDirectory.dir("nativeInterop/cinterop/headers") })
          extraOpts(
            "-libraryPath",
            project.layout.buildDirectory.dir("rust/$name").get().asFile.path,
          )
        }
        project.tasks
          .matching { it.name == interopTaskName(name) }
          .configureEach {
            dependsOn(generate, staticLibrary)
          }
      }
    }
  }

  private companion object {
    /** The source sets the generator writes. */
    val GENERATED_SOURCE_SETS = setOf("commonMain", "androidMain", "nativeMain")
  }

  private fun registerIosLibrary(
    project: Project,
    workspace: org.gradle.api.file.Directory,
    targetName: String,
    triple: String,
    cargoService: Provider<CargoBuildService>,
  ): TaskProvider<CargoBuildTask> =
    project.tasks.register(
      "cargoBuild${targetName.replaceFirstChar(Char::uppercase)}",
      CargoBuildTask::class.java,
    ) {
      description = "Builds the static library of ehviewer for $triple (macOS only)."
      group = "rust"
      packageName.set("ehviewer")
      target.set(triple)
      profile.set("dev")
      crateType.set("staticlib")
      libraryFileName.set("libehviewer.a")
      outputPath.set("libehviewer.a")
      sources.from(project.rustSources())
      buildIdentity.set(project.buildIdentity())
      this.workspace.set(workspace)
      outputDirectory.set(project.layout.buildDirectory.dir("rust/$targetName"))
      cargoBuildService.set(cargoService)
      usesService(cargoService)
      onlyIf { System.getProperty("os.name").startsWith("Mac") }
    }

  private fun iosTriple(konanTarget: String): String? =
    when (konanTarget) {
      "ios_arm64" -> "aarch64-apple-ios"
      "ios_simulator_arm64" -> "aarch64-apple-ios-sim"
      else -> null
    }

  private fun interopTaskName(targetName: String) =
    "cinteropEhviewer${targetName.replaceFirstChar(Char::uppercase)}"

  private fun hostLibraryName(): String {
    val os = System.getProperty("os.name")
    return when {
      os.startsWith("Mac") -> "libehviewer.dylib"
      os.startsWith("Windows") -> "ehviewer.dll"
      else -> "libehviewer.so"
    }
  }
}
