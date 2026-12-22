package moe.tarsin.ehviewer.build

import java.io.File
import java.security.MessageDigest
import javax.inject.Inject
import moe.tarsin.ehviewer.build.apk.ApkVerifier
import org.gradle.api.DefaultTask
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.Directory
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.Property
import org.gradle.api.provider.Provider
import org.gradle.api.tasks.CacheableTask
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputDirectory
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.OutputFile
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.CommandLineArgumentProvider
import org.gradle.process.ExecOperations

/**
 * Records the origin of every JVM class the APK may hold: the resolved runtime artifacts, by
 * coordinate, path and SHA-256, for [VerifyApkTask].
 */
abstract class RecordFrameworkOriginsTask : DefaultTask() {
  @get:InputFiles
  @get:PathSensitive(PathSensitivity.ABSOLUTE)
  abstract val artifactFiles: ConfigurableFileCollection

  @get:Input abstract val artifactEntries: ListProperty<String>

  @get:OutputFile abstract val outputFile: RegularFileProperty

  @TaskAction
  fun record() {
    val rows =
      artifactEntries
        .get()
        .map { entry ->
          val (coords, path) = entry.split('\t', limit = 2)
          val file = File(path).canonicalFile
          require(!file.path.contains('\t') && !file.path.contains('\n'))
          val hash =
            MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") {
              "%02x".format(it)
            }
          "$coords\t${file.path}\t$hash"
        }
        .sorted()
    outputFile.get().asFile.writeText(rows.joinToString("\n", postfix = "\n"))
  }
}

/**
 * Extracts the original application's screenshot baselines at [commit] from Git for the Robolectric
 * baseline comparison tests.
 */
@CacheableTask
abstract class ExtractOriginalBaselinesTask
@Inject
constructor(private val execOperations: ExecOperations) : DefaultTask() {
  @get:Input abstract val commit: Property<String>

  @get:Internal abstract val repositoryRoot: DirectoryProperty

  @get:OutputDirectory abstract val outputDirectory: DirectoryProperty

  @TaskAction
  fun extract() {
    val target = outputDirectory.get().asFile
    target.deleteRecursively()
    target.mkdirs()
    val archiveFile = temporaryDir.resolve("original-baselines.tar")
    archiveFile.delete()
    try {
      execOperations.exec {
        workingDir = repositoryRoot.get().asFile
        commandLine(
          "git",
          "archive",
          "--output=${archiveFile.absolutePath}",
          commit.get(),
          "app/src/test/screenshots",
        )
      }
      execOperations.exec {
        commandLine("tar", "-xf", archiveFile.absolutePath, "-C", target.absolutePath)
      }
    } finally {
      archiveFile.delete()
    }
  }
}

/**
 * Verifies the assembled debug APK against the repository contract in pure Kotlin via [ApkVerifier]
 * and publishes `build/android/ehviewer-rust.apk`.
 */
abstract class VerifyApkTask : DefaultTask() {
  @get:InputDirectory
  @get:PathSensitive(PathSensitivity.RELATIVE)
  abstract val apkDirectory: DirectoryProperty

  @get:InputFile
  @get:PathSensitive(PathSensitivity.RELATIVE)
  abstract val frameworkOrigins: RegularFileProperty

  @get:InputFile
  @get:PathSensitive(PathSensitivity.RELATIVE)
  abstract val cargoLock: RegularFileProperty

  @get:InputDirectory
  @get:PathSensitive(PathSensitivity.RELATIVE)
  abstract val mavenDirectory: DirectoryProperty

  @get:Input abstract val requestedAbis: ListProperty<String>

  @get:Internal abstract val sdkDirectory: DirectoryProperty

  @get:Internal abstract val ndkDirectory: DirectoryProperty

  @get:Internal abstract val workspaceDirectory: DirectoryProperty

  @get:OutputFile abstract val outputApk: RegularFileProperty

  @TaskAction
  fun verify() {
    val apkFile =
      apkDirectory.get().asFile.walkTopDown().filter { it.isFile && it.extension == "apk" }.single()
    ApkVerifier.verify(
      workspaceRoot = workspaceDirectory.get().asFile.toPath(),
      apk = apkFile.toPath(),
      sdk = sdkDirectory.get().asFile.toPath(),
      ndk = ndkDirectory.get().asFile.toPath(),
      frameworkOrigins = frameworkOrigins.get().asFile.toPath(),
      abis = requestedAbis.get(),
      output = outputApk.get().asFile.toPath(),
    )
  }
}

/** Verifies the shrunk release APK via [ApkVerifier.verifyRelease]. */
abstract class VerifyReleaseApkTask : DefaultTask() {
  @get:InputDirectory
  @get:PathSensitive(PathSensitivity.RELATIVE)
  abstract val apkDirectory: DirectoryProperty

  /** The Rust sources that name the classes the APK must keep. */
  @get:InputFiles
  @get:PathSensitive(PathSensitivity.RELATIVE)
  abstract val rustSources: ConfigurableFileCollection

  @get:Input abstract val requestedAbis: ListProperty<String>

  @get:Internal abstract val sdkDirectory: DirectoryProperty

  @get:Internal abstract val ndkDirectory: DirectoryProperty

  @TaskAction
  fun verify() {
    val apkFile =
      apkDirectory.get().asFile.walkTopDown().filter { it.isFile && it.extension == "apk" }.single()
    ApkVerifier.verifyRelease(
      apk = apkFile.toPath(),
      sdk = sdkDirectory.get().asFile.toPath(),
      ndk = ndkDirectory.get().asFile.toPath(),
      abis = requestedAbis.get(),
      rustSources =
        rustSources.files
          .filter {
            val path = it.invariantSeparatorsPath
            it.extension == "rs" &&
              !it.name.endsWith("tests.rs") &&
              "/tests/" !in path &&
              "/test_data/" !in path
          }
          .map { it.readText() },
    )
  }
}

/** Supplies `-Doriginal.baselines=...` lazily so unit tests remain configuration-cache safe. */
internal class OriginalBaselinesArgumentProvider(
  @get:Internal val baselinesDirectory: Provider<Directory>
) : CommandLineArgumentProvider {
  override fun asArguments(): Iterable<String> =
    listOf("-Doriginal.baselines=${baselinesDirectory.get().asFile.absolutePath}")
}
