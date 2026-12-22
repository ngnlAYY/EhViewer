package moe.tarsin.ehviewer.build

import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import java.io.File
import org.gradle.api.Project
import org.gradle.api.file.Directory
import org.gradle.api.provider.Provider

/**
 * An Android ABI and the Rust target that builds it. [clang] is the NDK compiler prefix, which
 * differs from the Rust triple for 32-bit Arm.
 */
internal enum class AndroidAbi(val abi: String, val triple: String, val clang: String) {
  ARM64("arm64-v8a", "aarch64-linux-android", "aarch64-linux-android"),
  ARMV7("armeabi-v7a", "armv7-linux-androideabi", "armv7a-linux-androideabi"),
  X86_64("x86_64", "x86_64-linux-android", "x86_64-linux-android");

  companion object {
    fun named(abi: String): AndroidAbi =
      entries.firstOrNull { it.abi == abi }
        ?: error("nativeAbis must name arm64-v8a, armeabi-v7a or x86_64, not '$abi'")

    fun byTriple(triple: String): AndroidAbi = entries.first { it.triple == triple }

    /** The ABIs the -PnativeAbis property names, arm64-v8a by default. */
    fun requested(property: String?): List<AndroidAbi> {
      val names = (property ?: "arm64-v8a").split(",").map { it.trim() }
      require(names.isNotEmpty() && names.toSet().size == names.size) {
        "nativeAbis must name distinct ABIs"
      }
      return names.map(::named)
    }
  }
}

/** A directory of the building machine, and the [name] the built library has for it. */
internal data class PathRemap(val directory: File, val name: String)

/**
 * The directories whose paths the sources and panic locations of a library would otherwise carry:
 * Cargo's home with the registry, rustup's home with the standard library, and the [workspace]. A
 * home is where [environment] puts it, else below [userHome].
 */
internal fun pathRemaps(
  workspace: File,
  environment: Map<String, String>,
  userHome: File,
): List<PathRemap> {
  fun home(variable: String, default: String): File =
    environment[variable]?.takeIf { it.isNotEmpty() }?.let { workspace.resolve(it) }
      ?: userHome.resolve(default)
  return listOf(
    PathRemap(home("CARGO_HOME", ".cargo"), "/cargo"),
    PathRemap(home("RUSTUP_HOME", ".rustup"), "/rustup"),
    PathRemap(workspace, "/workspace"),
  )
}

/**
 * The environment that points Cargo and the C and C++ build scripts of its dependencies at the
 * NDK's compilers and linker for [abi]. [packRelocations] stores the library's dynamic relocations
 * in Android's packed format, which the loader reads from API 23 on. The compilers write the name
 * of each of [remaps] in place of its directory.
 */
internal fun ndkEnvironment(
  ndk: File,
  abi: AndroidAbi,
  apiLevel: Int,
  packRelocations: Boolean,
  remaps: List<PathRemap>,
): Map<String, String> {
  val host =
    when {
      System.getProperty("os.name").startsWith("Mac") -> "darwin-x86_64"
      System.getProperty("os.name").startsWith("Windows") -> "windows-x86_64"
      else -> "linux-x86_64"
    }
  val bin = ndk.resolve("toolchains/llvm/prebuilt/$host/bin")
  val key = abi.triple.replace('-', '_')
  val clang = bin.resolve("${abi.clang}$apiLevel-clang").path
  val rustFlags = buildList {
    // Every segment of the library aligns to the 16-KiB page size; the NDK's default is 4 KiB for
    // 32-bit Arm.
    addAll(listOf("-C", "link-arg=-Wl,-z,max-page-size=16384"))
    if (packRelocations) addAll(listOf("-C", "link-arg=-Wl,--pack-dyn-relocs=android"))
    remaps.forEach { add("--remap-path-prefix=${it.directory.path}=${it.name}") }
  }
  // The C compilers' flags are split at whitespace, so a directory with a space in it keeps its
  // path in C sources.
  val cFlags =
    remaps
      .filter { remap -> remap.directory.path.none(Char::isWhitespace) }
      .joinToString(" ") { "-ffile-prefix-map=${it.directory.path}=${it.name}" }
  return mapOf(
    "CC_$key" to clang,
    "CXX_$key" to bin.resolve("${abi.clang}$apiLevel-clang++").path,
    "AR_$key" to bin.resolve("llvm-ar").path,
    "CARGO_TARGET_${key.uppercase()}_LINKER" to clang,
    "CFLAGS_$key" to cFlags,
    "CXXFLAGS_$key" to cFlags,
    // Separated by the unit separator, so an argument may hold a space. Cargo gives these to the
    // target's compilations only, as the build names a target.
    "CARGO_ENCODED_RUSTFLAGS" to rustFlags.joinToString("\u001f"),
  )
}

/** Resolves `ANDROID_NDK_HOME` relative to [workspaceDirectory], or falls back to AGP's NDK. */
internal fun Project.ndkDirectory(
  components: ApplicationAndroidComponentsExtension,
  workspaceDirectory: org.gradle.api.file.Directory,
): Provider<org.gradle.api.file.Directory> =
  providers
    .environmentVariable("ANDROID_NDK_HOME")
    .map { workspaceDirectory.dir(it) }
    .orElse(components.sdkComponents.ndkDirectory)
