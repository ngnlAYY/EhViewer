package moe.tarsin.ehviewer.build

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import java.util.zip.ZipOutputStream
import javax.xml.parsers.DocumentBuilderFactory
import moe.tarsin.ehviewer.build.apk.ApkContract
import moe.tarsin.ehviewer.build.apk.ApkManifestVerifier
import moe.tarsin.ehviewer.build.apk.ApkPayloadVerifier
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.w3c.dom.Element

class ApkVerifierTest {
  @get:Rule val temp = TemporaryFolder()

  private val repoRoot: Path by lazy {
    var dir = Path.of("").toAbsolutePath().normalize()
    while (!Files.isRegularFile(dir.resolve("Cargo.lock"))) {
      dir = dir.parent ?: error("Could not locate repository root")
    }
    dir
  }

  private val loader = "Lmoe/tarsin/ehviewer/rust/MainActivity;"
  private val bridge = "Lmoe/tarsin/ehviewer/rust/NativeHost;"
  private val bindings = "Luniffi/ehviewer/Shell;"
  private val shared = "Lmoe/tarsin/ehviewer/rust/ui/EhAppKt;"
  private val service = "Lmoe/tarsin/ehviewer/rust/DownloadService;"
  private val worker = "Lmoe/tarsin/ehviewer/rust/DailyCheckWorker;"
  private val activity = "Landroidx/appcompat/app/AppCompatActivity;"
  private val verifier = ApkContract.VERIFIER_CLASSES
  private val framework = setOf(activity) + verifier
  private val required = setOf(loader, bridge, service, worker, bindings, shared) + verifier

  private fun fixture(name: String): String =
    requireNotNull(javaClass.getResourceAsStream("/fixtures/$name")) { "Missing fixture $name" }
      .readAllBytes()
      .toString(Charsets.UTF_8)

  private fun elf(abi: String, alignment: Long = 0x4000L): ByteArray {
    val (elfClass, machine) = ApkContract.ELF_ABIS.getValue(abi)
    val wide = elfClass == 2
    val bytes = ByteArray(if (wide) 64 + 56 else 52 + 32)
    val buf = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    bytes[0] = 0x7F
    bytes[1] = 'E'.code.toByte()
    bytes[2] = 'L'.code.toByte()
    bytes[3] = 'F'.code.toByte()
    bytes[4] = elfClass.toByte()
    bytes[5] = 1
    bytes[6] = 1
    buf.putShort(16, 3)
    buf.putShort(18, machine.toShort())
    if (wide) {
      buf.putLong(32, 64L)
      buf.putShort(54, 56)
      buf.putShort(56, 1)
      buf.putInt(64, 1)
      buf.putLong(64 + 48, alignment)
    } else {
      buf.putInt(28, 52)
      buf.putShort(42, 32)
      buf.putShort(44, 1)
      buf.putInt(52, 1)
      buf.putInt(52 + 28, alignment.toInt())
    }
    return bytes
  }

  private fun libraries(vararg abis: String): List<String> = abis.flatMap { abi ->
    ApkContract.NATIVE_LIBRARIES.sorted().map { "lib/$abi/$it" }
  }

  private fun literal(text: String, attribute: String, value: String, after: String = ""): String {
    val start = text.indexOf(after)
    val regex = Regex(Regex.escape(attribute) + "=@0x7f[0-9a-f]{6}")
    val changed = regex.replaceFirst(text.substring(start), "$attribute=$value")
    return text.substring(0, start) + changed
  }

  private fun archive(names: List<String>, includeDex: Boolean = true): Path {
    val path = temp.newFile("test-${System.nanoTime()}.apk").toPath()
    val members = names.toMutableList()
    if (includeDex && "classes.dex" !in members) {
      members += "classes.dex"
    }
    ZipOutputStream(Files.newOutputStream(path)).use { zip ->
      for (name in members) {
        zip.putNextEntry(ZipEntry(name))
        val bytes =
          when {
            name.endsWith(".dex") ->
              "dex\n035\u0000".toByteArray(Charsets.ISO_8859_1) + ByteArray(104)
            name.startsWith("lib/") -> elf(name.split('/')[1])
            else -> "fixture".toByteArray(Charsets.UTF_8)
          }
        zip.write(bytes)
        zip.closeEntry()
      }
    }
    return path
  }

  private fun assertFailureMessage(expectedFragment: String, block: () -> Unit) {
    val error = assertThrows(IllegalArgumentException::class.java) { block() }
    assertTrue(
      "Expected '$expectedFragment' in '${error.message}'",
      error.message?.contains(expectedFragment) == true,
    )
  }

  @Test
  fun exact_requested_abis_are_required() {
    val path = archive(listOf("AndroidManifest.xml") + libraries("arm64-v8a", "x86_64"))
    ApkPayloadVerifier.verifyPayload(path, listOf("arm64-v8a", "x86_64"))
    for (abis in listOf(listOf("arm64-v8a"), listOf("armeabi-v7a"))) {
      assertFailureMessage("requested ABIs") { ApkPayloadVerifier.verifyPayload(path, abis) }
    }
  }

  @Test
  fun every_native_library_of_an_abi_is_required() {
    val names = libraries("arm64-v8a")
    for (missing in names) {
      assertFailureMessage("requested ABIs") {
        ApkPayloadVerifier.verifyPayload(
          archive(names.filter { it != missing }),
          listOf("arm64-v8a"),
        )
      }
    }
  }

  @Test
  fun dex_required_but_hidden_dex_and_duplicate_members_rejected() {
    val names = libraries("arm64-v8a")
    assertFailureMessage("regular DEX") {
      ApkPayloadVerifier.verifyPayload(archive(names, false), listOf("arm64-v8a"))
    }
    assertFailureMessage("regular DEX") {
      ApkPayloadVerifier.verifyPayload(
        archive(names + "assets/hidden.dex", true),
        listOf("arm64-v8a"),
      )
    }
    assertFailureMessage("regular DEX") {
      ApkPayloadVerifier.verifyPayload(archive(names + "../escape.dex", true), listOf("arm64-v8a"))
    }
    val placeholder = names[0].dropLast(1) + "0"
    val rawZip = Files.readAllBytes(archive(names + placeholder, true))
    val dupZip =
      String(rawZip, Charsets.ISO_8859_1)
        .replace(placeholder, names[0])
        .toByteArray(Charsets.ISO_8859_1)
    val dupApk = temp.newFile("dup.apk").toPath()
    Files.write(dupApk, dupZip)
    assertFailureMessage("duplicate ZIP") {
      ApkPayloadVerifier.verifyPayload(dupApk, listOf("arm64-v8a"))
    }
  }

  @Test
  fun invalid_dex_header_and_non_elf_library_are_rejected() {
    val cases =
      listOf(
        Triple("not-dex".toByteArray(), elf("arm64-v8a"), "DEX header"),
        Triple(
          "dex\n035\u0000".toByteArray(Charsets.ISO_8859_1) + ByteArray(104),
          "not-native".toByteArray(),
          "non-ELF",
        ),
      )
    for ((dex, elfPayload, error) in cases) {
      val path = temp.newFile("bad-${System.nanoTime()}.apk").toPath()
      ZipOutputStream(Files.newOutputStream(path)).use { zip ->
        zip.putNextEntry(ZipEntry("classes.dex"))
        zip.write(dex)
        zip.closeEntry()
        for (name in libraries("arm64-v8a")) {
          zip.putNextEntry(ZipEntry(name))
          zip.write(elfPayload)
          zip.closeEntry()
        }
      }
      assertFailureMessage(error) { ApkPayloadVerifier.verifyPayload(path, listOf("arm64-v8a")) }
    }
  }

  @Test
  fun invalid_abi_lists_and_mislabeled_elf_are_rejected() {
    val path = archive(libraries("arm64-v8a"))
    for (abis in listOf(emptyList(), listOf("unknown"), listOf("arm64-v8a", "arm64-v8a"))) {
      assertFailureMessage("requested ABIs") { ApkPayloadVerifier.verifyPayload(path, abis) }
    }
    val mislabeled = temp.newFile("mislabeled.apk").toPath()
    ZipOutputStream(Files.newOutputStream(mislabeled)).use { zip ->
      for (name in libraries("x86_64")) {
        zip.putNextEntry(ZipEntry(name))
        zip.write(elf("arm64-v8a"))
        zip.closeEntry()
      }
      zip.putNextEntry(ZipEntry("classes.dex"))
      zip.write("dex\n035\u0000".toByteArray(Charsets.ISO_8859_1) + ByteArray(104))
      zip.closeEntry()
    }
    assertFailureMessage("ELF header") {
      ApkPayloadVerifier.verifyPayload(mislabeled, listOf("x86_64"))
    }
  }

  @Test
  fun native_libraries_align_every_segment_to_16_kib() {
    for (abi in ApkContract.ELF_ABIS.keys) {
      ApkPayloadVerifier.verifyPageAlignment(elf(abi))
      ApkPayloadVerifier.verifyPageAlignment(elf(abi, 0x10000L))
      assertFailureMessage("aligned to 16 KiB") {
        ApkPayloadVerifier.verifyPageAlignment(elf(abi, 0x1000L))
      }
    }
    val unaligned = temp.newFile("unaligned.apk").toPath()
    ZipOutputStream(Files.newOutputStream(unaligned)).use { zip ->
      zip.putNextEntry(ZipEntry("classes.dex"))
      zip.write("dex\n035\u0000".toByteArray(Charsets.ISO_8859_1) + ByteArray(104))
      zip.closeEntry()
      for (name in libraries("arm64-v8a")) {
        zip.putNextEntry(ZipEntry(name))
        zip.write(elf("arm64-v8a", 0x1000L))
        zip.closeEntry()
      }
    }
    assertFailureMessage("aligned to 16 KiB") {
      ApkPayloadVerifier.verifyPayload(unaligned, listOf("arm64-v8a"))
    }
    assertFailureMessage("truncated") {
      ApkPayloadVerifier.verifyPageAlignment(elf("arm64-v8a").copyOf(70))
    }
    val noLoad = elf("arm64-v8a")
    ByteBuffer.wrap(noLoad).order(ByteOrder.LITTLE_ENDIAN).putInt(64, 4)
    assertFailureMessage("no loadable segment") { ApkPayloadVerifier.verifyPageAlignment(noLoad) }
  }

  @Test
  fun multidex_double_digit_names_are_valid_but_number_one_and_zero_are_not() {
    val names = libraries("arm64-v8a")
    ApkPayloadVerifier.verifyPayload(
      archive(names + listOf("classes2.dex", "classes10.dex")),
      listOf("arm64-v8a"),
    )
    for (bad in
      listOf("classes0.dex", "classes1.dex", "classes01.dex", "classes2.dex/hidden.dex")) {
      assertFailureMessage("regular DEX") {
        ApkPayloadVerifier.verifyPayload(archive(names + bad), listOf("arm64-v8a"))
      }
    }
  }

  @Test
  fun debug_metadata_accepts_sdk_tool_spelling_and_rejects_identity_permission_drift() {
    val granted =
      (ApkContract.NETWORK_PERMISSIONS +
          ApkContract.DOWNLOAD_PERMISSIONS +
          ApkContract.BIOMETRIC_PERMISSIONS +
          ApkContract.INSTALL_PERMISSION)
        .sorted()
        .joinToString("") { "uses-permission: name='$it'\n" }
    val metadata =
      "package: name='${ApkContract.APPLICATION_ID}' versionCode='2'\n" +
        "minSdkVersion:'23'\n" +
        "targetSdkVersion:'37'\n" +
        "launchable-activity: name='${ApkContract.APPLICATION_ID}.MainActivity' label=''\n" +
        "uses-permission: name='${ApkContract.APPLICATION_ID}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION'\n" +
        granted
    ApkManifestVerifier.verifyApkMetadata(metadata)
    ApkManifestVerifier.verifyApkMetadata(metadata.replace("minSdkVersion:", "sdkVersion:"))
    for (changed in
      listOf(
        metadata.replace(ApkContract.APPLICATION_ID, "wrong.application"),
        metadata.replace("minSdkVersion:'23'", "minSdkVersion:'26'"),
        metadata.replace("targetSdkVersion:'37'", "targetSdkVersion:'34'"),
        metadata.replace("MainActivity", "NativeActivity"),
        metadata + "sdkVersion:'23'\n",
      )) {
      assertFailureMessage("contract drifted") { ApkManifestVerifier.verifyApkMetadata(changed) }
    }
    ApkManifestVerifier.verifyApkMetadata(
      metadata +
        ApkContract.JOB_PERMISSIONS.sorted().joinToString("") { "uses-permission: name='$it'\n" }
    )
    for (permission in
      listOf("android.permission.READ_EXTERNAL_STORAGE", "android.permission.CAMERA")) {
      assertFailureMessage("install, biometric and job boundary") {
        ApkManifestVerifier.verifyApkMetadata(metadata + "uses-permission: name='$permission'\n")
      }
    }
    for (missing in ApkContract.DOWNLOAD_PERMISSIONS.sorted()) {
      assertFailureMessage("lacks a permission") {
        ApkManifestVerifier.verifyApkMetadata(
          metadata.replace("uses-permission: name='$missing'\n", "")
        )
      }
    }
    assertFailureMessage("permission to install") {
      ApkManifestVerifier.verifyApkMetadata(
        metadata.replace("uses-permission: name='${ApkContract.INSTALL_PERMISSION}'\n", "")
      )
    }
    assertFailureMessage("biometric prompt") {
      ApkManifestVerifier.verifyApkMetadata(
        metadata.replace("uses-permission: name='${ApkContract.BIOMETRIC_PERMISSION}'\n", "")
      )
    }
  }

  @Test
  fun manifest_dump_requires_both_data_sync_services_and_an_unexported_download_service() {
    val serviceNode =
      "          E: service (line=52)\n" +
        "            A: http://schemas.android.com/apk/res/android:label(0x01010001)=@0x7f0d0024\n" +
        "            A: http://schemas.android.com/apk/res/android:name(0x01010003)=\"${ApkContract.DOWNLOAD_SERVICE}\" (Raw: \"${ApkContract.DOWNLOAD_SERVICE}\")\n" +
        "            A: http://schemas.android.com/apk/res/android:exported(0x01010010)=false\n" +
        "            A: http://schemas.android.com/apk/res/android:foregroundServiceType(0x01010599)=0x00000001\n"
    val workNode =
      "          E: service (line=56)\n" +
        "            A: http://schemas.android.com/apk/res/android:name(0x01010003)=\"${ApkContract.WORK_SERVICE}\" (Raw: \"${ApkContract.WORK_SERVICE}\")\n" +
        "            A: http://schemas.android.com/apk/res/android:foregroundServiceType(0x01010599)=0x00000001\n"
    val otherNode =
      "          E: service (line=60)\n" +
        "            A: http://schemas.android.com/apk/res/android:name(0x01010003)=\"androidx.Other\" (Raw: \"androidx.Other\")\n"
    val tree =
      "        E: application (line=11)\n$otherNode$serviceNode$workNode          E: provider (line=70)\n"
    ApkManifestVerifier.verifyApkManifest(tree)
    val cases =
      listOf(
        tree.replace(ApkContract.DOWNLOAD_SERVICE, "x.Other") to "once",
        tree + serviceNode to "once",
        tree.replace(ApkContract.WORK_SERVICE, "x.Other") to "once",
        tree + workNode to "once",
        tree.replace(workNode, workNode.replace("0x00000001", "0x00000008")) to "data-sync",
        tree.replace(serviceNode, serviceNode.replace("0x00000001", "0x00000008")) to "data-sync",
        tree.replace("exported(0x01010010)=false", "exported(0x01010010)=true") to "exported",
        tree.replace(
          "            A: http://schemas.android.com/apk/res/android:foregroundServiceType(0x01010599)=0x00000001\n",
          "",
        ) to "data-sync",
      )
    for ((changed, error) in cases) {
      assertFailureMessage(error) { ApkManifestVerifier.verifyApkManifest(changed) }
    }
  }

  @Test
  fun file_paths_match_the_compiled_resource_and_reject_drift() {
    val paths = fixture("apk_file_paths.xmltree")
    ApkManifestVerifier.verifyFilePaths(paths)
    for (changed in
      listOf(
        paths.replace("name=\"copy\"", "name=\"other\""),
        paths.replace("path=\".\"", "path=\"/\""),
        paths.replace("E: cache-path", "E: files-path"),
        paths + "    E: root-path (line=17)\n      A: name=\"temp\" (Raw: \"temp\")\n",
      )) {
      assertFailureMessage("file provider paths") { ApkManifestVerifier.verifyFilePaths(changed) }
    }
  }

  @Test
  fun entry_points_match_the_compiled_manifest_and_reject_drift() {
    val manifest = fixture("apk_manifest.xmltree")
    ApkManifestVerifier.verifyEntryPoints(manifest)
    val cases =
      listOf(
        manifest.replace("android.software.leanback", "android.software.x") to "leanback",
        manifest.replaceFirst("required(0x0101028e)=false", "required(0x0101028e)=true") to
          "required",
        manifest.replace("maxSdkVersion(0x01010271)=28", "maxSdkVersion(0x01010271)=30") to
          "API 28",
        manifest.replace("android.permission.ACCESS_NETWORK_STATE", "x.Other") to "network state",
        manifest.replace(
          "hasFragileUserData(0x0101059a)=true",
          "hasFragileUserData(0x0101059a)=false",
        ) to "hasFragileUserData",
        manifest.replace("appCategory(0x01010545)=3", "appCategory(0x01010545)=1") to "appCategory",
        manifest.replace("supportsRtl(0x010103af)=true", "supportsRtl(0x010103af)=false") to
          "supportsRtl",
        manifest.replace("allowBackup(0x01010280)=true", "allowBackup(0x01010280)=false") to
          "allowBackup",
        manifest.replace(
          "enableOnBackInvokedCallback(0x0101066c)=true",
          "enableOnBackInvokedCallback(0x0101066c)=false",
        ) to "enableOnBackInvokedCallback",
        literal(manifest, "largeHeap(0x0101035a)", "true") to "largeHeap",
        literal(manifest, "localeConfig(0x0101065b)", "\"x\"") to "localeConfig",
        manifest.replaceFirst("launchMode(0x0101001d)=2", "launchMode(0x0101001d)=0") to
          "launch attributes",
        manifest.replace(
          "windowSoftInputMode(0x0101022b)=0x00000013",
          "windowSoftInputMode(0x0101022b)=0x00000010",
        ) to "launch attributes",
        manifest.replace(
          "configChanges(0x0101001f)=0x00001fa0",
          "configChanges(0x0101001f)=0x00000080",
        ) to "launch attributes",
        literal(manifest, "banner(0x010103f2)", "\"x\"") to "banner",
        manifest.replace("android.app.shortcuts", "x.shortcuts") to "shortcuts resource",
        manifest.replace("android.intent.category.LEANBACK_LAUNCHER", "x.Other") to
          "intent filters",
        manifest.replace("\"application/x-cb7\"", "\"application/x-cb8\"") to "intent filters",
        manifest.replace("\"image/*\"", "\"image/png\"") to "intent filters",
        manifest.replace("autoVerify(0x010104ee)=true", "autoVerify(0x010104ee)=false") to
          "intent filters",
        manifest.replace("\"exhentai.org\"", "\"example.org\"") to "intent filters",
        literal(manifest, "label(0x01010001)", "\"x\"", after = "E: intent-filter (line=119)") to
          "intent filters",
        manifest.replace(
          "excludeFromRecents(0x01010017)=true",
          "excludeFromRecents(0x01010017)=false",
        ) to "shortcuts activity",
        manifest.replace("taskAffinity(0x01010012)=\"\"", "taskAffinity(0x01010012)=\"x\"") to
          "shortcuts activity",
        manifest.replace(ApkContract.SHORTCUTS_ACTIVITY, "x.Other") to "shortcuts activity",
        manifest.replace("value(0x01010024)=true", "value(0x01010024)=false") to "language store",
        manifest.replace("autoStoreLocales", "x") to "autoStoreLocales",
        manifest.replaceFirst("enabled(0x0101000e)=false", "enabled(0x0101000e)=true") to
          "language store",
      )
    for ((changed, error) in cases) {
      assertNotEquals(changed, manifest)
      assertFailureMessage(error) { ApkManifestVerifier.verifyEntryPoints(changed) }
    }
    assertEquals(
      ApkContract.APPLICATION_ID,
      ApkManifestVerifier.manifestNodes(manifest).children[0].attributes["package"],
    )
    assertFailureMessage("the manifest") { ApkManifestVerifier.verifyEntryPoints("") }
    assertFailureMessage("the application") {
      ApkManifestVerifier.verifyEntryPoints(
        manifest.replace("E: application (line=38)", "E: other (line=38)")
      )
    }
  }

  @Test
  fun shortcuts_start_the_shortcuts_activity() {
    val shortcuts = fixture("apk_shortcuts.xmltree")
    ApkManifestVerifier.verifyShortcuts(shortcuts)
    val cases =
      listOf(
        shortcuts.replace(ApkContract.SHORTCUTS_ACTIVITY, "x.Other") to "start the shortcuts",
        shortcuts.replace("\"${ApkContract.APPLICATION_ID}\" (Raw", "\"x\" (Raw") to
          "start the shortcuts",
        shortcuts.replace("shortcutId(0x01010528)=\"stop_all\"", "shortcutId(0x01010528)=\"x\"") to
          "start the shortcuts",
        literal(shortcuts, "icon(0x01010002)", "\"x\"") to "start the shortcuts",
        shortcuts.replace("\"stop_all\"", "\"pause_all\"") to "start_all and stop_all",
        shortcuts.substringBefore("      E: shortcut (line=40)") to "start_all and stop_all",
        "" to "the shortcuts",
      )
    for ((changed, error) in cases) {
      assertFailureMessage(error) { ApkManifestVerifier.verifyShortcuts(changed) }
    }
  }

  @Test
  fun locale_config_lists_english_and_the_translated_languages() {
    val locales = fixture("apk_locale_config.xmltree")
    ApkManifestVerifier.verifyLocaleConfig(locales)
    for (changed in
      listOf(locales.replace("\"de\"", "\"it\""), locales.replace("\"tr\"", "\"en-US\""))) {
      assertFailureMessage("locale list") { ApkManifestVerifier.verifyLocaleConfig(changed) }
    }
  }

  @Test
  fun metadata_accepts_the_implied_read_permission_up_to_api_28_only() {
    val granted =
      (ApkContract.NETWORK_PERMISSIONS +
          ApkContract.DOWNLOAD_PERMISSIONS +
          ApkContract.BIOMETRIC_PERMISSIONS +
          ApkContract.INSTALL_PERMISSION)
        .sorted()
        .joinToString("") { "uses-permission: name='$it'\n" }
    val metadata =
      "package: name='${ApkContract.APPLICATION_ID}' versionCode='2'\n" +
        "minSdkVersion:'23'\n" +
        "targetSdkVersion:'37'\n" +
        "launchable-activity: name='${ApkContract.APPLICATION_ID}.MainActivity' label=''\n" +
        granted
    val storage =
      "uses-permission: name='android.permission.WRITE_EXTERNAL_STORAGE' maxSdkVersion='28'\n" +
        "uses-permission: name='android.permission.READ_EXTERNAL_STORAGE' maxSdkVersion='28'\n"
    ApkManifestVerifier.verifyApkMetadata(metadata + storage)
    assertFailureMessage("API 28") {
      ApkManifestVerifier.verifyApkMetadata(
        metadata + "uses-permission: name='android.permission.WRITE_EXTERNAL_STORAGE'\n"
      )
    }
    assertFailureMessage("network, download, install, biometric and job boundary") {
      ApkManifestVerifier.verifyApkMetadata(
        metadata +
          storage.replace(
            "READ_EXTERNAL_STORAGE' maxSdkVersion='28'",
            "READ_EXTERNAL_STORAGE' maxSdkVersion='30'",
          )
      )
    }
  }

  @Test
  fun native_exports_are_required() {
    val symbols = ApkContract.NATIVE_EXPORTS
    ApkPayloadVerifier.verifyExports(symbols)
    assertFailureMessage("exports are missing") {
      ApkPayloadVerifier.verifyExports(symbols - "ffi_ehviewer_uniffi_contract_version")
    }
    assertFailureMessage("exports are missing") {
      ApkPayloadVerifier.verifyExports(symbols - symbols.sorted().first())
    }
  }

  @Test
  fun only_reviewed_application_classes_are_allowed_in_the_dex() {
    ApkPayloadVerifier.verifyClassDescriptors(required + activity, framework)
    val allowed =
      listOf(
        "Lmoe/tarsin/ehviewer/rust/CookieCompletion;",
        "Lmoe/tarsin/ehviewer/rust/MainActivity\$onCreate\$1;",
        "Lmoe/tarsin/ehviewer/rust/MainThreadJob;",
        "Lmoe/tarsin/ehviewer/rust/R\$string;",
        "Lmoe/tarsin/ehviewer/rust/R\$style;",
        "Lmoe/tarsin/ehviewer/rust/ImageTarget;",
        "Lmoe/tarsin/ehviewer/rust/EffectResult;",
        "Lmoe/tarsin/ehviewer/rust/AuthenticationResult;",
        "Lmoe/tarsin/ehviewer/rust/WebPageClient;",
        "Lmoe/tarsin/ehviewer/rust/WebPageProgress;",
        "Lmoe/tarsin/ehviewer/rust/shared/R\$string;",
        "Lmoe/tarsin/ehviewer/rust/ui/ComposableSingletons\$EhNavHostKt;",
        "Lmoe/tarsin/ehviewer/rust/ui/component/gallery/GalleryCardsKt;",
        "Lmoe/tarsin/ehviewer/rust/ui/screen/list/GalleryListScreenKt;",
        "Luniffi/ehviewer/ShellSnapshot;",
      )
    for (descriptor in allowed) {
      ApkPayloadVerifier.verifyClassDescriptors(required + descriptor, framework)
    }
    val rejected =
      listOf(
        (required - loader) to "missing the activity",
        (required - bindings) to "missing the activity",
        (required - shared) to "missing the shared Compose UI",
        (required - verifier.first()) to "missing the TLS verifier",
        (required - verifier) to "missing the TLS verifier",
        (required + "Lmoe/tarsin/ehviewer/rust/LoginLogic;") to "reviewed inventory",
        (required + "Lmoe/tarsin/ehviewer/rust/rust/MainActivity;") to "reviewed inventory",
        (required + "Lmoe/tarsin/ehviewer/rust/ui/screen/unknown/FooKt;") to "reviewed inventory",
      )
    for ((descriptors, error) in rejected) {
      assertFailureMessage(error) {
        ApkPayloadVerifier.verifyClassDescriptors(descriptors, framework)
      }
    }
  }

  @Test
  fun unknown_namespaces_and_unowned_synthetics_are_rejected() {
    val synthetic = activity.removeSuffix(";") + "\$\$ExternalSyntheticLambda0;"
    ApkPayloadVerifier.verifyClassDescriptors(required + synthetic, framework)
    val companion = activity.removeSuffix(";") + "\$-CC;"
    ApkPayloadVerifier.verifyClassDescriptors(required + companion, framework)
    ApkPayloadVerifier.verifyClassDescriptors(required + ApkContract.D8_SUPPORT_CLASSES, framework)
    val unknowns =
      listOf(
        "Lcom/acme/LoginLogic;",
        "Lcom/acme/LoginLogic\$\$ExternalSyntheticLambda0;",
        "Landroidx/appcompat/app/UnexpectedLoginLogic;",
        "Lcom/android/tools/r8/UnexpectedLoginLogic;",
        "Luniffi/other/Shell;",
      )
    for (unknown in unknowns) {
      assertFailureMessage("no framework artifact origin") {
        ApkPayloadVerifier.verifyClassDescriptors(required + unknown, framework)
      }
    }
  }

  @Test
  fun exported_components_are_exactly_the_reviewed_set() {
    val manifest = fixture("apk_manifest.xmltree")
    ApkManifestVerifier.verifyExportedComponents(manifest)
    assertEquals(ApkContract.EXPORTED_COMPONENTS, ApkManifestVerifier.exportedComponents(manifest))
    val index = manifest.indexOf("ShortcutsActivity")
    val drifted =
      manifest.substring(0, index) + manifest.substring(index).replaceFirst("=false", "=true")
    assertFailureMessage("exported components drifted") {
      ApkManifestVerifier.verifyExportedComponents(drifted)
    }
  }

  @Test
  fun native_exports_are_read_from_every_library_in_the_apk() {
    val path = archive(libraries("arm64-v8a", "x86_64"))
    val symbols = ApkContract.NATIVE_EXPORTS.sorted().joinToString("\n") { "0000 T $it" }
    var calls = 0
    ApkPayloadVerifier.verifyNativeExports(temp.root.toPath(), path) {
      calls++
      symbols
    }
    assertEquals(2, calls)
    assertFailureMessage("exports are missing") {
      ApkPayloadVerifier.verifyNativeExports(temp.root.toPath(), path) { "0000 T other" }
    }
  }

  @Test
  fun verifier_component_is_bound_to_cargo_lock_and_its_reviewed_hash() {
    val artifact = ApkPayloadVerifier.verifyVerifierComponent(repoRoot)
    ZipFile(artifact.toFile()).use { archive ->
      val jarBytes = archive.getInputStream(archive.getEntry("classes.jar")).readAllBytes()
      val jarClasses = linkedSetOf<String>()
      java.util.zip.ZipInputStream(jarBytes.inputStream()).use { jar ->
        while (true) {
          val entry = jar.nextEntry ?: break
          if (entry.name.endsWith(".class")) {
            jarClasses += "L${entry.name.removeSuffix(".class")};"
          }
        }
      }
      assertEquals(verifier, jarClasses)
    }
    val fakeRoot = temp.newFolder("fake-root").toPath()
    val mavenDir =
      fakeRoot.resolve("client/android/maven/org/rustls/rustls-platform-verifier/1.2.3")
    Files.createDirectories(mavenDir)
    Files.writeString(
      fakeRoot.resolve("Cargo.lock"),
      "name = \"rustls-platform-verifier-android\"\nversion = \"1.2.3\"\n",
    )
    assertFailureMessage("Missing verifier component") {
      ApkPayloadVerifier.verifyVerifierComponent(fakeRoot)
    }
    Files.writeString(mavenDir.resolve("rustls-platform-verifier-1.2.3.aar"), "changed")
    assertFailureMessage("reviewed hash") { ApkPayloadVerifier.verifyVerifierComponent(fakeRoot) }
    Files.writeString(fakeRoot.resolve("Cargo.lock"), "")
    assertFailureMessage("missing from Cargo.lock") {
      ApkPayloadVerifier.verifyVerifierComponent(fakeRoot)
    }
    Files.writeString(
      fakeRoot.resolve("Cargo.lock"),
      "name = \"rustls-platform-verifier-android\"\nversion = \"1.x\"\n",
    )
    assertFailureMessage("Unsupported") { ApkPayloadVerifier.verifyVerifierComponent(fakeRoot) }
  }

  @Test
  fun gradle_resolves_the_verifier_only_from_the_pinned_repository() {
    val settings = Files.readString(repoRoot.resolve("settings.gradle.kts"))
    assertTrue("includeGroup(\"org.rustls\")" in settings)
    assertTrue("exclusiveContent" in settings)
    assertTrue("uri(settingsDir.resolve(\"client/android/maven\"))" in settings)
    val gradle = Files.readString(repoRoot.resolve("client/android/build.gradle.kts"))
    assertTrue("org.rustls:rustls-platform-verifier:\$verifierVersion" in gradle)
    assertTrue("rustls-platform-verifier-android" in gradle)
  }

  @Test
  fun framework_inventory_binds_checksums_classes_and_generated_resources() {
    val jarBytes = ByteArrayOutputStream()
    ZipOutputStream(jarBytes).use { zip ->
      zip.putNextEntry(ZipEntry("androidx/fixture/Widget.class"))
      zip.write("fixture-only".toByteArray())
      zip.closeEntry()
    }
    val artifact = temp.newFile("framework.aar").toPath()
    ZipOutputStream(Files.newOutputStream(artifact)).use { zip ->
      zip.putNextEntry(ZipEntry("classes.jar"))
      zip.write(jarBytes.toByteArray())
      zip.closeEntry()
      zip.putNextEntry(ZipEntry("AndroidManifest.xml"))
      zip.write("<manifest package=\"androidx.fixture\"/>".toByteArray())
      zip.closeEntry()
      zip.putNextEntry(ZipEntry("R.txt"))
      zip.write("int style Test 0x7f000001\n".toByteArray())
      zip.closeEntry()
    }
    val digest =
      MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(artifact)).joinToString("") {
        "%02x".format(it)
      }
    val origins = temp.newFile("origins.tsv").toPath()
    Files.writeString(origins, "androidx.fixture:framework:1.0\t$artifact\t$digest\n")
    assertEquals(
      setOf("Landroidx/fixture/Widget;", "Landroidx/fixture/R;", "Landroidx/fixture/R\$style;"),
      ApkPayloadVerifier.frameworkClassDescriptors(origins),
    )
    Files.writeString(origins, "androidx.fixture:framework:1.0\t$artifact\t${"0".repeat(64)}\n")
    assertFailureMessage("changed after Gradle") {
      ApkPayloadVerifier.frameworkClassDescriptors(origins)
    }
    Files.writeString(origins, "com.acme:application:1.0\t$artifact\t$digest\n")
    assertFailureMessage("Unreviewed framework") {
      ApkPayloadVerifier.frameworkClassDescriptors(origins)
    }
  }

  @Test
  fun gradle_modules_declare_the_contract_the_apk_check_reads() {
    val android = Files.readString(repoRoot.resolve("client/android/build.gradle.kts"))
    val shared = Files.readString(repoRoot.resolve("client/shared/build.gradle.kts"))
    for (gradle in listOf(android, shared)) {
      assertTrue("minSdk = libs.versions.min.sdk" in gradle)
      assertTrue("buildToolsVersion = libs.versions.build.tools" in gradle)
      assertTrue("compileSdk = libs.versions.compile.sdk" in gradle)
    }
    val catalog = Files.readString(repoRoot.resolve("gradle/libs.versions.toml"))
    assertTrue("compile-sdk = \"${ApkContract.TARGET_SDK}\"" in catalog)
    assertTrue("ndk = \"${ApkContract.NDK_VERSION}\"" in catalog)
    assertTrue("ndkVersion = libs.versions.ndk" in android)
    assertTrue("id(\"ehviewer.android-app\")" in android)
    assertTrue("id(\"ehviewer.rust-jni-libs\")" in android)
    assertTrue("id(\"ehviewer.uniffi-bindings\")" in shared)
    val buildLogicDir =
      repoRoot.resolve("gradle/build-logic/src/main/kotlin/moe/tarsin/ehviewer/build")
    val jniPlugin = Files.readString(buildLogicDir.resolve("RustJniLibsPlugin.kt"))
    assertTrue("apiLevel.set(BuildVersions.MIN_SDK)" in jniPlugin)
    val appPlugin = Files.readString(buildLogicDir.resolve("AndroidAppPlugin.kt"))
    assertTrue("recordFrameworkOrigins" in appPlugin)
    assertTrue("verifyDebugApk" in appPlugin)
    assertTrue("configureReleaseSigning" in appPlugin)
    assertTrue("ReleaseSigning" in appPlugin)
    assertTrue("targetSdk = libs.versions.target.sdk" in android)
    assertTrue("\"proguard-rules.pro\"" in android)
    assertTrue("verifyReleaseApk" in appPlugin)
    assertTrue("applicationId = \"${ApkContract.APPLICATION_ID}\"" in android)
    val uniffiToml = Files.readString(repoRoot.resolve("rust/apps/ehviewer/uniffi.toml"))
    assertTrue("kotlin_multiplatform = true" in uniffiToml)
    assertTrue("kotlin_targets = [\"android\", \"native\"]" in uniffiToml)
    val cargoToml = Files.readString(repoRoot.resolve("rust/apps/ehviewer/Cargo.toml"))
    assertTrue("crate-type = [\"cdylib\", \"rlib\"]" in cargoToml)
  }

  @Test
  fun release_apk_must_keep_every_class_used_by_name() {
    val path = archive(listOf("lib/arm64-v8a/libehviewer.so"))
    val dexdump = { _: Path -> "Class descriptor  : '$loader'".toByteArray() }
    ApkPayloadVerifier.verifyKeptClasses(path, temp.root.toPath(), setOf(loader), dexdump)
    assertFailureMessage("lacks classes used by name") {
      ApkPayloadVerifier.verifyKeptClasses(path, temp.root.toPath(), setOf(worker), dexdump)
    }
  }

  @Test
  fun sdk_dexdump_reads_actual_definitions_and_blocks_member_traversal() {
    val path = archive(listOf("lib/arm64-v8a/libehviewer.so"))
    val output =
      (listOf(loader, service, worker) + required.sorted()).joinToString("\n") {
        "  Class descriptor  : '$it'"
      }
    val rawOutput =
      output.toByteArray(Charsets.UTF_8) +
        "\nString literal: ".toByteArray() +
        byteArrayOf(0xED.toByte(), 0xA0.toByte(), 0xBD.toByte())
    ApkPayloadVerifier.verifyAndroidClasses(path, temp.root.toPath(), framework) { rawOutput }

    val malicious = archive(listOf("../escape.dex"))
    var dexdumpCalled = false
    assertFailureMessage("Unexpected DEX") {
      ApkPayloadVerifier.verifyAndroidClasses(malicious, temp.root.toPath(), framework) {
        dexdumpCalled = true
        ByteArray(0)
      }
    }
    assertTrue(!dexdumpCalled)
  }

  @Test
  fun manifest_declares_the_network_download_service_and_activities() {
    val androidNs = "http://schemas.android.com/apk/res/android"
    val toolsNs = "http://schemas.android.com/tools"
    val doc =
      DocumentBuilderFactory.newInstance()
        .apply { isNamespaceAware = true }
        .newDocumentBuilder()
        .parse(repoRoot.resolve("client/android/src/main/AndroidManifest.xml").toFile())
    val manifest = doc.documentElement
    assertEquals(0, manifest.getElementsByTagName("uses-sdk").length)
    val features = manifest.getElementsByTagName("uses-feature")
    assertEquals(
      "android.software.leanback",
      (features.item(0) as Element).getAttributeNS(androidNs, "name"),
    )

    val permissionNodes = manifest.getElementsByTagName("uses-permission")
    val permissions =
      (0 until permissionNodes.length).mapTo(linkedSetOf()) {
        (permissionNodes.item(it) as Element).getAttributeNS(androidNs, "name")
      }
    assertEquals(
      ApkContract.NETWORK_PERMISSIONS +
        ApkContract.DOWNLOAD_PERMISSIONS +
        setOf(ApkContract.STORAGE_PERMISSION, ApkContract.INSTALL_PERMISSION),
      permissions,
    )

    val application = manifest.getElementsByTagName("application").item(0) as Element
    val serviceNodes = application.getElementsByTagName("service")
    val services =
      (0 until serviceNodes.length).associate {
        val elem = serviceNodes.item(it) as Element
        elem.getAttributeNS(androidNs, "name") to elem
      }
    val downloadService = services.getValue(".DownloadService")
    val workService = services.getValue(ApkContract.WORK_SERVICE)
    assertEquals("false", downloadService.getAttributeNS(androidNs, "exported"))
    assertEquals("dataSync", downloadService.getAttributeNS(androidNs, "foregroundServiceType"))
    assertEquals("dataSync", workService.getAttributeNS(androidNs, "foregroundServiceType"))
    assertEquals("merge", workService.getAttributeNS(toolsNs, "node"))

    val provider = application.getElementsByTagName("provider").item(0) as Element
    assertEquals(ApkContract.FILE_PROVIDER, provider.getAttributeNS(androidNs, "name"))
    assertEquals(
      "\${applicationId}.fileprovider",
      provider.getAttributeNS(androidNs, "authorities"),
    )
    assertEquals("false", provider.getAttributeNS(androidNs, "exported"))
    assertEquals("true", provider.getAttributeNS(androidNs, "grantUriPermissions"))
    val pathsMeta = provider.getElementsByTagName("meta-data").item(0) as Element
    assertEquals(ApkContract.FILE_PROVIDER_PATHS, pathsMeta.getAttributeNS(androidNs, "name"))
    assertEquals("@xml/filepaths", pathsMeta.getAttributeNS(androidNs, "resource"))
    assertEquals("true", application.getAttributeNS(androidNs, "allowBackup"))

    val activityNodes = application.getElementsByTagName("activity")
    val activities =
      (0 until activityNodes.length).associate {
        val elem = activityNodes.item(it) as Element
        elem.getAttributeNS(androidNs, "name") to elem
      }
    assertEquals(setOf(".MainActivity", ".ShortcutsActivity"), activities.keys)
    for (act in activities.values) {
      assertEquals("singleTask", act.getAttributeNS(androidNs, "launchMode"))
    }
  }
}
