package moe.tarsin.ehviewer.build.apk

import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors

/** Helper for running external SDK/NDK verification tools without a shell. */
internal object ProcessRunner {
  fun checkOutput(command: List<String>): ByteArray {
    val process = ProcessBuilder(command).start()
    val stdout = process.inputStream.readAllBytes()
    val stderr = process.errorStream.readAllBytes()
    val exitCode = process.waitFor()
    if (exitCode != 0) {
      val message = String(stderr, Charsets.UTF_8).trim()
      throw IllegalStateException(
        "Command ${command.joinToString(" ")} failed ($exitCode): $message"
      )
    }
    return stdout
  }

  fun checkText(command: List<String>): String = String(checkOutput(command), Charsets.UTF_8)
}

/**
 * Verifies the built APKs. The debug APK's checks run concurrently on JDK 25 virtual threads before
 * it is published.
 */
internal object ApkVerifier {
  fun verify(
    workspaceRoot: Path,
    apk: Path,
    sdk: Path,
    ndk: Path,
    frameworkOrigins: Path,
    abis: List<String>,
    output: Path? = null,
  ): Path {
    ApkPayloadVerifier.validateAbis(abis)
    val osName = System.getProperty("os.name").lowercase()
    if (!osName.contains("linux")) {
      throw IllegalArgumentException("Linux host is required")
    }
    val resolvedApk = apk.toAbsolutePath().normalize()
    if (!Files.isRegularFile(resolvedApk)) {
      throw IllegalArgumentException("Missing APK to verify: $resolvedApk")
    }
    val resolvedOrigins = frameworkOrigins.toAbsolutePath().normalize()
    if (!Files.isRegularFile(resolvedOrigins)) {
      throw IllegalArgumentException("Missing framework origins inventory: $resolvedOrigins")
    }
    ApkPayloadVerifier.verifyVerifierComponent(workspaceRoot)

    val tools = sdk.resolve("build-tools").resolve(ApkContract.BUILD_TOOLS_VERSION)
    for (tool in listOf("aapt2", "zipalign", "apksigner", "dexdump")) {
      val toolPath = tools.resolve(tool)
      if (!Files.isRegularFile(toolPath)) {
        throw IllegalArgumentException("Missing Android build tool: $toolPath")
      }
    }
    val ndkTools = ndk.resolve("toolchains/llvm/prebuilt/linux-x86_64/bin")
    val llvmNm = ndkTools.resolve("llvm-nm")
    if (!Files.isRegularFile(llvmNm)) {
      throw IllegalArgumentException("Missing NDK tool: $llvmNm")
    }
    val platform =
      listOf("android-${ApkContract.TARGET_SDK}", "android-${ApkContract.TARGET_SDK}.0")
        .map { sdk.resolve("platforms").resolve(it).resolve("android.jar") }
        .firstOrNull(Files::isRegularFile)
        ?: throw IllegalArgumentException("Compile SDK boot classpath is missing")

    ApkPayloadVerifier.verifyPayload(resolvedApk, abis)

    val aapt2 = tools.resolve("aapt2").toString()
    val tasks: List<() -> Unit> =
      listOf(
        {
          val framework = ApkPayloadVerifier.frameworkClassDescriptors(resolvedOrigins, platform)
          ApkPayloadVerifier.verifyAndroidClasses(resolvedApk, tools, framework)
        },
        { ApkPayloadVerifier.verifyNativeExports(ndkTools, resolvedApk) },
        {
          ProcessRunner.checkOutput(
            listOf(
              tools.resolve("zipalign").toString(),
              "-c",
              "-P",
              "16",
              "4",
              resolvedApk.toString(),
            )
          )
        },
        {
          ProcessRunner.checkOutput(
            listOf(
              tools.resolve("apksigner").toString(),
              "verify",
              "--verbose",
              resolvedApk.toString(),
            )
          )
        },
        {
          val metadata =
            ProcessRunner.checkText(listOf(aapt2, "dump", "badging", resolvedApk.toString()))
          ApkManifestVerifier.verifyApkMetadata(metadata)
        },
        {
          val manifest = dumpXmltree(aapt2, resolvedApk, "AndroidManifest.xml")
          ApkManifestVerifier.verifyApkManifest(manifest)
          ApkManifestVerifier.verifyExportedComponents(manifest)
          ApkManifestVerifier.verifyEntryPoints(manifest)
          ApkManifestVerifier.verifyFileProvider(manifest)
        },
        {
          ApkManifestVerifier.verifyFilePaths(
            dumpXmltree(aapt2, resolvedApk, ApkContract.FILE_PATHS_MEMBER)
          )
        },
        {
          ApkManifestVerifier.verifyShortcuts(
            dumpXmltree(aapt2, resolvedApk, "res/xml-v25/shortcuts.xml")
          )
        },
        {
          ApkManifestVerifier.verifyLocaleConfig(
            dumpXmltree(aapt2, resolvedApk, "res/xml/_generated_res_locale_config.xml")
          )
        },
      )

    Executors.newVirtualThreadPerTaskExecutor().use { executor ->
      val futures = tasks.map { task -> executor.submit(task) }
      for (future in futures) {
        try {
          future.get()
        } catch (error: ExecutionException) {
          throw (error.cause ?: error)
        }
      }
    }

    if (output == null) {
      return resolvedApk
    }
    val destination = output.toAbsolutePath().normalize()
    Files.createDirectories(destination.parent)
    val unpublished = destination.resolveSibling(destination.fileName.toString() + ".candidate.apk")
    Files.copy(resolvedApk, unpublished, StandardCopyOption.REPLACE_EXISTING)
    Files.move(unpublished, destination, StandardCopyOption.REPLACE_EXISTING)
    return destination
  }

  /**
   * Verifies what shrinking can break in the release APK: the native payload and its exports, and
   * that every class [rustSources] or the TLS verifier reaches by name survived.
   */
  fun verifyRelease(
    apk: Path,
    sdk: Path,
    ndk: Path,
    abis: List<String>,
    rustSources: Iterable<String>,
  ) {
    ApkPayloadVerifier.verifyPayload(apk, abis)
    ApkPayloadVerifier.verifyNativeExports(
      ndk.resolve("toolchains/llvm/prebuilt/linux-x86_64/bin"),
      apk,
    )
    val named = RustClassNames.extract(rustSources)
    if (named.isEmpty()) {
      throw IllegalArgumentException("The Rust sources name no class to verify")
    }
    ApkPayloadVerifier.verifyKeptClasses(
      apk,
      sdk.resolve("build-tools").resolve(ApkContract.BUILD_TOOLS_VERSION),
      named + ApkContract.VERIFIER_CLASSES + "Luniffi/ehviewer/Shell;",
    )
  }

  private fun dumpXmltree(aapt2: String, apk: Path, member: String): String =
    ProcessRunner.checkText(listOf(aapt2, "dump", "xmltree", "--file", member, apk.toString()))
}
