package moe.tarsin.ehviewer.build

import java.io.File
import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.provider.MapProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.CacheableTask
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.Optional
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations

/**
 * Builds one library of a Cargo package, `cargo build --locked -p <package> --lib` (`cargo rustc`
 * when a [crateType] is set), and copies the artifact to [outputDirectory]/[outputPath].
 *
 * With an [ndkDirectory] the build uses the NDK's compilers and linker for [target], which then is
 * an Android triple. The Cargo target directory is the workspace's own, so the build reuses what
 * the Cargo checks compiled.
 */
@CacheableTask
abstract class CargoBuildTask @Inject constructor(private val execOperations: ExecOperations) :
  DefaultTask() {
  @get:Input abstract val packageName: Property<String>

  /** The Rust target triple; the host when absent. */
  @get:Input @get:Optional abstract val target: Property<String>

  @get:Input abstract val profile: Property<String>

  @get:Input @get:Optional abstract val crateType: Property<String>

  @get:Input abstract val libraryFileName: Property<String>

  @get:Input abstract val outputPath: Property<String>

  @get:Input @get:Optional abstract val apiLevel: Property<Int>

  /** The NDK; its version is part of the build's identity. */
  @get:Internal abstract val ndkDirectory: DirectoryProperty

  /** The NDK's version, the name of its directory. */
  @get:Input
  @get:Optional
  val ndkVersion: String?
    get() = ndkDirectory.asFile.orNull?.name

  /** The commit and channel a shipped library embeds; absent for the host library. */
  @get:Input @get:Optional abstract val buildIdentity: MapProperty<String, String>

  @get:InputFiles
  @get:PathSensitive(PathSensitivity.RELATIVE)
  abstract val sources: ConfigurableFileCollection

  @get:Internal abstract val workspace: DirectoryProperty

  @get:OutputDirectory abstract val outputDirectory: DirectoryProperty

  @get:Internal abstract val cargoBuildService: Property<CargoBuildService>

  @TaskAction
  fun build() {
    val root = workspace.get().asFile
    val triple = target.orNull
    val requestedCrateType = crateType.orNull
    val subcommand = if (requestedCrateType != null) "rustc" else "build"
    val output = root.resolve("target")
    val arguments = mutableListOf(subcommand, "--locked", "-p", packageName.get(), "--lib")
    // The environment or the user's Cargo configuration may name another directory.
    arguments += listOf("--target-dir", output.path)
    if (triple != null) arguments += listOf("--target", triple)
    arguments += listOf("--profile", profile.get())
    if (requestedCrateType != null) arguments += listOf("--crate-type", requestedCrateType)
    val environment =
      if (ndkDirectory.isPresent) {
        ndkEnvironment(
          ndkDirectory.get().asFile,
          AndroidAbi.byTriple(requireNotNull(triple)),
          apiLevel.get(),
          packRelocations = profile.get() == "release",
          // Not inputs: the library does not depend on where these directories are.
          remaps = pathRemaps(root, System.getenv(), File(System.getProperty("user.home"))),
        )
      } else {
        emptyMap()
      }
    execOperations.exec {
      workingDir = root
      commandLine(listOf("cargo") + arguments)
      environment(environment)
    }
    var built = output
    if (triple != null) built = built.resolve(triple)
    val profileDirectory = if (profile.get() == "dev") "debug" else profile.get()
    built = built.resolve(profileDirectory).resolve(libraryFileName.get())
    val destination = outputDirectory.get().asFile.resolve(outputPath.get())
    destination.parentFile.mkdirs()
    built.copyTo(destination, overwrite = true)
  }
}
