package moe.tarsin.ehviewer.build.apk

import java.io.ByteArrayInputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipInputStream
import javax.xml.XMLConstants
import javax.xml.parsers.DocumentBuilderFactory
import moe.tarsin.ehviewer.build.lockedVersion

/** Verifies the APK ZIP payload, ELF ABI/alignment/exports, and DEX/framework class inventory. */
internal object ApkPayloadVerifier {
  private val DEX_NAME_REGEX = Regex("""classes(?:[2-9]|[1-9][0-9]+)?\.dex""")
  private val DEX_MAGIC_REGEX = Regex("""dex\n0(?:35|37|38|39|40|41)\u0000""")
  private val VERIFIER_SEMVER_REGEX = Regex("""[0-9]+\.[0-9]+\.[0-9]+""")
  private val R_TYPE_REGEX = Regex("""[a-z_]+""")
  private val CLASS_DESCRIPTOR_REGEX = Regex("""Class descriptor\s*:\s*'([^']+)'""")
  private val SYNTHETIC_SUFFIX_REGEX = Regex("""(?:[$]{2}ExternalSynthetic.*|-IA);$""")
  private val WHITESPACE_REGEX = Regex("""\s+""")

  private const val MAX_DEX_COUNT = 128
  private const val MAX_MEMBER_BYTES = 32L * 1024 * 1024
  private const val MAX_MANIFEST_BYTES = 2 * 1024 * 1024

  fun validateAbis(abis: List<String>) {
    if (
      abis.isEmpty() || abis.toSet().size != abis.size || abis.any { it !in ApkContract.ELF_ABIS }
    ) {
      throw IllegalArgumentException("Expected distinct, supported requested ABIs")
    }
  }

  fun verifyVerifierComponent(root: Path): Path {
    val version =
      lockedVersion(
        Files.readAllLines(root.resolve("Cargo.lock")),
        "rustls-platform-verifier-android",
      )
        ?: throw IllegalArgumentException(
          "rustls-platform-verifier-android is missing from Cargo.lock"
        )
    if (!VERIFIER_SEMVER_REGEX.matches(version)) {
      throw IllegalArgumentException("Unsupported rustls-platform-verifier-android version")
    }
    val artifact =
      root.resolve(
        "client/android/maven/org/rustls/rustls-platform-verifier/$version/rustls-platform-verifier-$version.aar"
      )
    if (!Files.isRegularFile(artifact)) {
      throw IllegalArgumentException("Missing verifier component for Cargo.lock version $version")
    }
    if (sha256Hex(Files.readAllBytes(artifact)) != ApkContract.VERIFIER_AAR_SHA256) {
      throw IllegalArgumentException("Verifier component differs from its reviewed hash")
    }
    return artifact
  }

  fun verifyExports(symbols: Set<String>) {
    val missing = ApkContract.NATIVE_EXPORTS - symbols
    if (missing.isNotEmpty()) {
      throw IllegalArgumentException("Native library exports are missing: ${missing.sorted()}")
    }
  }

  fun verifyPageAlignment(library: ByteArray) {
    if (library.size < 64) {
      throw IllegalArgumentException("Native library program headers are truncated")
    }
    val buffer = ByteBuffer.wrap(library).order(ByteOrder.LITTLE_ENDIAN)
    val elfClass = library[4].toInt() and 0xFF
    val offset: Int
    val size: Int
    val count: Int
    val alignAt: Int
    if (elfClass == 2) {
      offset = buffer.getLong(32).toInt()
      size = 56
      count = buffer.getShort(56).toInt() and 0xFFFF
      alignAt = 48
    } else {
      offset = buffer.getInt(28)
      size = 32
      count = buffer.getShort(44).toInt() and 0xFFFF
      alignAt = 28
    }
    var loads = 0
    for (index in 0 until count) {
      val start = offset + index * size
      if (start < 0 || start + size > library.size) {
        throw IllegalArgumentException("Native library program headers are truncated")
      }
      if (buffer.getInt(start) != 1) continue
      loads++
      val alignment =
        if (elfClass == 2) {
          buffer.getLong(start + alignAt)
        } else {
          buffer.getInt(start + alignAt).toLong() and 0xFFFFFFFFL
        }
      if (alignment <= 0L || alignment % ApkContract.PAGE_ALIGNMENT != 0L) {
        throw IllegalArgumentException("Native library segment is not aligned to 16 KiB")
      }
    }
    if (loads == 0) {
      throw IllegalArgumentException("Native library has no loadable segment")
    }
  }

  fun verifyPayload(apk: Path, abis: List<String>) {
    validateAbis(abis)
    val expected =
      abis.flatMapTo(linkedSetOf()) { abi -> ApkContract.NATIVE_LIBRARIES.map { "lib/$abi/$it" } }
    ZipFile(apk.toFile()).use { archive ->
      val entries = archive.entries().asSequence().toList()
      val names = entries.map(ZipEntry::getName)
      if (names.size != names.toSet().size) {
        throw IllegalArgumentException("APK contains duplicate ZIP members")
      }
      val dexEntries = entries.filter { it.name.endsWith(".dex") }
      val dexNames = dexEntries.map(ZipEntry::getName)
      if ("classes.dex" !in dexNames || dexNames.any { !DEX_NAME_REGEX.matches(it) }) {
        throw IllegalArgumentException("APK requires regular DEX payloads")
      }
      if (dexEntries.size !in 1..MAX_DEX_COUNT) {
        throw IllegalArgumentException("APK DEX count exceeds the inspection budget")
      }
      for (entry in dexEntries) {
        if (entry.size > MAX_MEMBER_BYTES) {
          throw IllegalArgumentException("APK DEX exceeds the inspection budget")
        }
        archive.getInputStream(entry).use { stream ->
          val header = stream.readNBytes(8)
          if (header.size != 8 || !DEX_MAGIC_REGEX.matches(String(header, Charsets.ISO_8859_1))) {
            throw IllegalArgumentException("APK DEX header is invalid")
          }
        }
      }
      val libraryEntries = entries.filter { it.name.endsWith(".so") }
      if (libraryEntries.mapTo(linkedSetOf(), ZipEntry::getName) != expected) {
        throw IllegalArgumentException("APK native payload does not match requested ABIs")
      }
      val byName = libraryEntries.associateBy(ZipEntry::getName)
      for (abi in abis) {
        for (name in ApkContract.NATIVE_LIBRARIES.sorted()) {
          val entry = byName.getValue("lib/$abi/$name")
          val payload = archive.getInputStream(entry).use { it.readAllBytes() }
          if (
            payload.size < 20 ||
              payload[0] != 0x7F.toByte() ||
              payload[1] != 'E'.code.toByte() ||
              payload[2] != 'L'.code.toByte() ||
              payload[3] != 'F'.code.toByte()
          ) {
            throw IllegalArgumentException("APK contains a non-ELF native payload")
          }
          val (elfClass, machine) = ApkContract.ELF_ABIS.getValue(abi)
          val minHeaderSize = if (elfClass == 2) 64 else 52
          val headerBuf = ByteBuffer.wrap(payload).order(ByteOrder.LITTLE_ENDIAN)
          if (
            payload.size < minHeaderSize ||
              (payload[4].toInt() and 0xFF) != elfClass ||
              payload[5].toInt() != 1 ||
              payload[6].toInt() != 1 ||
              (headerBuf.getShort(16).toInt() and 0xFFFF) != 3 ||
              (headerBuf.getShort(18).toInt() and 0xFFFF) != machine
          ) {
            throw IllegalArgumentException("ELF header does not match the requested ABI")
          }
          verifyPageAlignment(payload)
        }
      }
    }
  }

  fun frameworkClassDescriptors(origins: Path, platform: Path? = null): Set<String> {
    val result = linkedSetOf<String>()
    val rows = Files.readAllLines(origins).filter(String::isNotEmpty)
    for (row in rows) {
      val fields = row.split('\t')
      if (fields.size != 3) {
        throw IllegalArgumentException("Invalid framework artifact origin record")
      }
      val (coordinate, filename, expectedHash) = fields
      val group = coordinate.substringBefore(':')
      val reviewed =
        ApkContract.REVIEWED_GROUP_PREFIXES.any { group.startsWith(it) } ||
          group in ApkContract.REVIEWED_GROUPS
      if (!reviewed) {
        throw IllegalArgumentException("Unreviewed framework artifact coordinate")
      }
      val path = Path.of(filename)
      val name = path.fileName?.toString().orEmpty()
      val isJar = name.endsWith(".jar")
      val isAar = name.endsWith(".aar")
      if ((!isJar && !isAar) || Files.size(path) > MAX_MEMBER_BYTES) {
        throw IllegalArgumentException("Unsupported or oversized framework artifact")
      }
      val payload = Files.readAllBytes(path)
      if (sha256Hex(payload) != expectedHash) {
        throw IllegalArgumentException("Framework artifact changed after Gradle resolution")
      }
      if (isJar) {
        collectJarClasses(payload, result)
      } else {
        val jars = mutableListOf<ByteArray>()
        var manifestBytes: ByteArray? = null
        var rTxtBytes: ByteArray? = null
        ZipInputStream(ByteArrayInputStream(payload)).use { zip ->
          while (true) {
            val entry = zip.nextEntry ?: break
            when {
              entry.name == "classes.jar" ||
                (entry.name.startsWith("libs/") && entry.name.endsWith(".jar")) ->
                jars += zip.readAllBytes()
              entry.name == "AndroidManifest.xml" -> manifestBytes = zip.readAllBytes()
              entry.name == "R.txt" -> rTxtBytes = zip.readAllBytes()
            }
          }
        }
        manifestBytes?.let { manifest ->
          val manifestText = String(manifest, Charsets.UTF_8)
          if (
            manifest.size > MAX_MANIFEST_BYTES ||
              "<!DOCTYPE" in manifestText ||
              "<!ENTITY" in manifestText
          ) {
            throw IllegalArgumentException("Unsupported framework resource manifest")
          }
          val pkg = parseManifestPackage(manifest)
          if (!pkg.isNullOrEmpty()) {
            val stem = "L" + pkg.replace('.', '/') + "/R"
            result += "$stem;"
            rTxtBytes?.let { rTxt ->
              for (declaration in String(rTxt, Charsets.UTF_8).lines()) {
                val parts = declaration.trim().split(WHITESPACE_REGEX)
                if (parts.size >= 2 && R_TYPE_REGEX.matches(parts[1])) {
                  result += "$stem$${parts[1]};"
                }
              }
            }
          }
        }
        for (jar in jars) {
          collectJarClasses(jar, result)
        }
      }
    }
    if (platform != null) {
      ZipFile(platform.toFile()).use { archive ->
        for (entry in archive.entries().asSequence()) {
          val name = entry.name
          if (name.endsWith(".class") && !name.startsWith("META-INF/")) {
            result += "L${name.removeSuffix(".class")};"
          }
        }
      }
    }
    if (result.isEmpty()) {
      throw IllegalArgumentException("Framework class origin inventory is empty")
    }
    return result
  }

  fun verifyClassDescriptors(descriptors: Set<String>, framework: Set<String>) {
    val required =
      setOf("MainActivity", "NativeHost", "DownloadService", "DailyCheckWorker").mapTo(
        linkedSetOf()
      ) {
        "${ApkContract.NAMESPACE}$it;"
      } + "Luniffi/ehviewer/Shell;"
    if (!descriptors.containsAll(required)) {
      throw IllegalArgumentException(
        "APK is missing the activity, its loading bridge or the generated bindings"
      )
    }
    if (descriptors.none { it.startsWith("${ApkContract.NAMESPACE}ui/") }) {
      throw IllegalArgumentException("APK is missing the shared Compose UI")
    }
    if (!descriptors.containsAll(ApkContract.VERIFIER_CLASSES)) {
      throw IllegalArgumentException("APK is missing the TLS verifier component")
    }
    for (descriptor in descriptors) {
      if (
        descriptor.startsWith(ApkContract.NAMESPACE) &&
          !ApkContract.APPLICATION_CLASS.matches(descriptor)
      ) {
        throw IllegalArgumentException(
          "APK has an application class outside the reviewed inventory: '${descriptor.take(240)}'"
        )
      }
      if (
        descriptor.startsWith(ApkContract.NAMESPACE) ||
          ApkContract.GENERATED_BINDINGS.matches(descriptor)
      ) {
        continue
      }
      if (descriptor in ApkContract.D8_SUPPORT_CLASSES) {
        continue
      }
      val origin = syntheticOwner(descriptor) ?: descriptor
      if (descriptor !in framework && origin !in framework) {
        throw IllegalArgumentException(
          "APK has a JVM class with no framework artifact origin: '${descriptor.take(240)}'"
        )
      }
    }
  }

  /**
   * The class D8 derived [descriptor] from: a desugared lambda or backport, or the marker argument
   * of a private constructor that a nested class calls.
   */
  private fun syntheticOwner(descriptor: String): String? =
    SYNTHETIC_SUFFIX_REGEX.find(descriptor)?.let { descriptor.take(it.range.first) + ";" }

  fun verifyAndroidClasses(
    apk: Path,
    tools: Path,
    framework: Set<String>,
    runDexdump: (Path) -> ByteArray = { dex ->
      ProcessRunner.checkOutput(listOf(tools.resolve("dexdump").toString(), dex.toString()))
    },
  ) {
    verifyClassDescriptors(dexDescriptors(apk, runDexdump), framework)
  }

  /**
   * Fails when the release APK's DEX lacks a class of [required]: one that Rust or JNA reaches by
   * name and R8 removed or renamed.
   */
  fun verifyKeptClasses(
    apk: Path,
    tools: Path,
    required: Set<String>,
    runDexdump: (Path) -> ByteArray = { dex ->
      ProcessRunner.checkOutput(listOf(tools.resolve("dexdump").toString(), dex.toString()))
    },
  ) {
    val missing = required - dexDescriptors(apk, runDexdump)
    if (missing.isNotEmpty()) {
      throw IllegalArgumentException("Release APK lacks classes used by name: ${missing.sorted()}")
    }
  }

  private fun dexDescriptors(apk: Path, runDexdump: (Path) -> ByteArray): Set<String> {
    val descriptors = linkedSetOf<String>()
    val temporary = Files.createTempDirectory("eh-rust-dex-")
    try {
      ZipFile(apk.toFile()).use { archive ->
        for (entry in archive.entries().asSequence()) {
          val name = entry.name
          if (!name.endsWith(".dex")) continue
          if (!DEX_NAME_REGEX.matches(name)) {
            throw IllegalArgumentException("Unexpected DEX member path")
          }
          if (entry.size > MAX_MEMBER_BYTES) {
            throw IllegalArgumentException("APK DEX exceeds the inspection budget")
          }
          val destination = temporary.resolve(Path.of(name).fileName.toString())
          archive.getInputStream(entry).use { Files.copy(it, destination) }
          val output = runDexdump(destination)
          // Match on raw ISO-8859-1 bytes so unrelated modified-UTF-8 literals never fail decoding.
          val latin1 = String(output, Charsets.ISO_8859_1)
          for (match in CLASS_DESCRIPTOR_REGEX.findAll(latin1)) {
            val rawBytes = match.groupValues[1].toByteArray(Charsets.ISO_8859_1)
            descriptors += String(rawBytes, Charsets.UTF_8)
          }
        }
      }
    } finally {
      temporary.toFile().deleteRecursively()
    }
    return descriptors
  }

  fun verifyNativeExports(
    tools: Path,
    apk: Path,
    runLlvmNm: (Path) -> String = { lib ->
      ProcessRunner.checkText(
        listOf(tools.resolve("llvm-nm").toString(), "-D", "--defined-only", lib.toString())
      )
    },
  ) {
    val temporary = Files.createTempDirectory("eh-rust-so-")
    try {
      ZipFile(apk.toFile()).use { archive ->
        for (entry in archive.entries().asSequence()) {
          if (!entry.name.endsWith("/libehviewer.so")) continue
          val abi = entry.name.split('/')[1]
          val library = temporary.resolve("$abi.so")
          archive.getInputStream(entry).use { Files.copy(it, library) }
          val exports = runLlvmNm(library)
          val symbols =
            exports
              .lineSequence()
              .map(String::trim)
              .filter(String::isNotEmpty)
              .map { it.split(WHITESPACE_REGEX).last() }
              .toSet()
          verifyExports(symbols)
        }
      }
    } finally {
      temporary.toFile().deleteRecursively()
    }
  }

  private fun collectJarClasses(jarBytes: ByteArray, destination: MutableSet<String>) {
    ZipInputStream(ByteArrayInputStream(jarBytes)).use { zip ->
      while (true) {
        val entry = zip.nextEntry ?: break
        val name = entry.name
        if (name.endsWith(".class") && !name.startsWith("META-INF/")) {
          destination += "L${name.removeSuffix(".class")};"
        }
      }
    }
  }

  private fun parseManifestPackage(manifestBytes: ByteArray): String? {
    val factory =
      DocumentBuilderFactory.newInstance().apply {
        setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true)
        setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
        setFeature("http://xml.org/sax/features/external-general-entities", false)
        setFeature("http://xml.org/sax/features/external-parameter-entities", false)
        isXIncludeAware = false
        isExpandEntityReferences = false
      }
    val document = factory.newDocumentBuilder().parse(ByteArrayInputStream(manifestBytes))
    return document.documentElement?.getAttribute("package")
  }

  private fun sha256Hex(bytes: ByteArray): String =
    MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
}
