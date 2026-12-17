package moe.tarsin.ehviewer.build

import java.io.File
import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.Property
import org.gradle.api.tasks.CacheableTask
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations

/**
 * Installs gobley-uniffi-bindgen at the exact [version] with `cargo install --locked`: the crate's
 * published lockfile fixes every dependency, so the generator is the same everywhere.
 */
@CacheableTask
abstract class InstallUniffiBindgenTask
@Inject
constructor(private val execOperations: ExecOperations) : DefaultTask() {
  /** The exact version of gobley-uniffi-bindgen. */
  @get:Input abstract val version: Property<String>

  /** The Cargo workspace root, whose toolchain pin selects the compiler. */
  @get:Internal abstract val workspace: DirectoryProperty

  /** The installation root; the executable is bin/gobley-uniffi-bindgen below it. */
  @get:OutputDirectory abstract val installDirectory: DirectoryProperty

  @TaskAction
  fun install() {
    execOperations.exec {
      workingDir = workspace.get().asFile
      commandLine(
        "cargo",
        "install",
        "--locked",
        "--root",
        installDirectory.get().asFile.path,
        "gobley-uniffi-bindgen",
        "--version",
        "=${version.get()}",
      )
    }
  }
}

/**
 * Generates the Kotlin Multiplatform bindings of the UniFFI library in library mode: commonMain,
 * androidMain and nativeMain sources and the C header of the Kotlin/Native interop, below
 * [outputDirectory].
 */
@CacheableTask
abstract class GenerateUniffiBindingsTask
@Inject
constructor(private val execOperations: ExecOperations) : DefaultTask() {
  /** The gobley-uniffi-bindgen executable. */
  @get:InputFile @get:PathSensitive(PathSensitivity.NONE) abstract val bindgen: RegularFileProperty

  /** A build of the library whose metadata the generator reads. */
  @get:InputFile @get:PathSensitive(PathSensitivity.NONE) abstract val library: RegularFileProperty

  /** The crate's uniffi settings (uniffi.toml). */
  @get:InputFile @get:PathSensitive(PathSensitivity.NONE) abstract val settings: RegularFileProperty

  /** The Kotlin version the generated code targets. */
  @get:Input abstract val kotlinVersion: Property<String>

  /** The name of the Rust crate of the library. */
  @get:Input abstract val crateName: Property<String>

  /** The generated source sets and header. */
  @get:OutputDirectory abstract val outputDirectory: DirectoryProperty

  @TaskAction
  fun generate() {
    val merged = temporaryDir.resolve("uniffi.toml")
    merged.writeText(
      settings.get().asFile.readText() + "\nkotlin_target_version = \"${kotlinVersion.get()}\"\n"
    )
    val staging = temporaryDir.resolve("generated")
    staging.deleteRecursively()
    staging.mkdirs()
    execOperations.exec {
      commandLine(
        bindgen.get().asFile.path,
        "--library",
        "--crate",
        crateName.get(),
        "--config",
        merged.path,
        "--out-dir",
        staging.path,
        library.get().asFile.path,
      )
    }
    syncDirectory(staging, outputDirectory.get().asFile)
  }

  private fun syncDirectory(sourceDir: File, targetDir: File) {
    targetDir.mkdirs()
    val expectedFiles = mutableSetOf<String>()
    sourceDir
      .walkTopDown()
      .filter { it.isFile }
      .forEach { sourceFile ->
        val relative = sourceFile.relativeTo(sourceDir).path
        expectedFiles += relative
        val targetFile = targetDir.resolve(relative)
        val needsWrite =
          !targetFile.isFile || !targetFile.readBytes().contentEquals(sourceFile.readBytes())
        if (needsWrite) {
          targetFile.parentFile.mkdirs()
          sourceFile.copyTo(targetFile, overwrite = true)
        }
      }
    targetDir
      .walkTopDown()
      .filter { it.isFile }
      .forEach { targetFile ->
        if (targetFile.relativeTo(targetDir).path !in expectedFiles) {
          targetFile.delete()
        }
      }
    targetDir
      .walkBottomUp()
      .filter { it.isDirectory && it != targetDir }
      .forEach { dir ->
        if (dir.listFiles()?.isEmpty() == true) {
          dir.delete()
        }
      }
  }
}
