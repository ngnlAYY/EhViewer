package moe.tarsin.ehviewer.build.apk

/** Parsed node of `aapt2 dump xmltree` output. */
internal data class XmlTreeNode(
  val tag: String,
  val attributes: MutableMap<String, String> = linkedMapOf(),
  val children: MutableList<XmlTreeNode> = mutableListOf(),
)

/** Shape of a main activity intent filter for order-independent comparison. */
internal data class IntentFilterShape(
  val actions: Set<String>,
  val categories: Set<String>,
  val data: Set<Pair<String, String>>,
  val verified: Boolean = false,
  val labeled: Boolean = false,
) : Comparable<IntentFilterShape> {
  override fun compareTo(other: IntentFilterShape): Int =
    compareValuesBy(
      this,
      other,
      { it.actions.sorted().joinToString("\u0000") },
      { it.categories.sorted().joinToString("\u0000") },
      { it.data.sortedWith(compareBy({ p -> p.first }, { p -> p.second })).joinToString("\u0000") },
      { it.verified },
      { it.labeled },
    )
}

/** Verifies `aapt2 dump badging` and `aapt2 dump xmltree` outputs against the APK contract. */
internal object ApkManifestVerifier {
  private val PACKAGE_REGEX = Regex("""^package: name='([^']+)'""", RegexOption.MULTILINE)
  private val MIN_SDK_REGEX =
    Regex("""^(?:minSdkVersion|sdkVersion):'(\d+)'$""", RegexOption.MULTILINE)
  private val TARGET_SDK_REGEX = Regex("""^targetSdkVersion:'(\d+)'$""", RegexOption.MULTILINE)
  private val LAUNCHER_REGEX =
    Regex("""^launchable-activity: name='([^']+)'""", RegexOption.MULTILINE)
  private val USES_PERMISSION_REGEX =
    Regex("""^uses-permission(?:-sdk-\d+)?: name='([^']+)'""", RegexOption.MULTILINE)
  private val STORAGE_WITHOUT_MAX_REGEX =
    Regex(
      "^uses-permission: name='${Regex.escape(ApkContract.STORAGE_PERMISSION)}'(?! maxSdkVersion='${ApkContract.STORAGE_MAX_SDK}')",
      RegexOption.MULTILINE,
    )

  private val SERVICE_BLOCK_REGEX =
    Regex(
      """^([ \t]*)E: service \(line=\d+\)\r?\n((?:\1[ \t]+A: .*\r?\n?)*)""",
      RegexOption.MULTILINE,
    )
  private val SERVICE_ATTR_REGEX = Regex("""A: \S*:(\w+)\(0x[0-9a-f]+\)=("[^"]*"|\S+)""")
  private val ELEMENT_LINE_REGEX = Regex("""^(\s*)E: (\S+) \(line=\d+\)$""")
  private val ATTR_LINE_REGEX =
    Regex(
      """^\s*A: (?:http://schemas\.android\.com/apk/res/android:)?([\w.]+)(?:\(0x[0-9a-f]+\))?=("[^"]*"|\S+)"""
    )
  private val RESOURCE_REF_REGEX = Regex("""@0x7f[0-9a-f]{6}""")

  fun verifyApkMetadata(metadata: String) {
    val packages = PACKAGE_REGEX.findAll(metadata).map { it.groupValues[1] }.toList()
    val minimum = MIN_SDK_REGEX.findAll(metadata).map { it.groupValues[1] }.toList()
    val target = TARGET_SDK_REGEX.findAll(metadata).map { it.groupValues[1] }.toList()
    val launcher = LAUNCHER_REGEX.findAll(metadata).map { it.groupValues[1] }.toList()
    if (
      packages != listOf(ApkContract.APPLICATION_ID) ||
        minimum != listOf(ApkContract.MIN_SDK.toString()) ||
        target != listOf(ApkContract.TARGET_SDK.toString()) ||
        launcher != listOf("${ApkContract.APPLICATION_ID}.MainActivity")
    ) {
      throw IllegalArgumentException("APK identity, SDK level or Activity contract drifted")
    }
    val impliedRead =
      "uses-permission: name='${ApkContract.STORAGE_READ_PERMISSION}' maxSdkVersion='${ApkContract.STORAGE_MAX_SDK}'\n"
    val permissions =
      USES_PERMISSION_REGEX.findAll(metadata.replace(impliedRead, ""))
        .map { it.groupValues[1] }
        .toSet()
    if (STORAGE_WITHOUT_MAX_REGEX.containsMatchIn(metadata)) {
      throw IllegalArgumentException("APK storage permission must end at API 28")
    }
    val required =
      ApkContract.NETWORK_PERMISSIONS +
        ApkContract.DOWNLOAD_PERMISSIONS +
        setOf(ApkContract.STORAGE_PERMISSION, ApkContract.INSTALL_PERMISSION)
    val allowed =
      required +
        ApkContract.JOB_PERMISSIONS +
        ApkContract.BIOMETRIC_PERMISSIONS +
        "${ApkContract.APPLICATION_ID}.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION"
    if ((permissions - allowed).isNotEmpty()) {
      throw IllegalArgumentException(
        "APK has permissions outside the network, download, install, biometric and job boundary"
      )
    }
    if (!permissions.containsAll(ApkContract.DOWNLOAD_PERMISSIONS)) {
      throw IllegalArgumentException("APK lacks a permission of the download service")
    }
    if (ApkContract.INSTALL_PERMISSION !in permissions) {
      throw IllegalArgumentException("APK lacks the permission to install the update package")
    }
    if (ApkContract.BIOMETRIC_PERMISSION !in permissions) {
      throw IllegalArgumentException("APK lacks the permission of the biometric prompt")
    }
  }

  fun verifyApkManifest(xmltree: String) {
    val attributes =
      SERVICE_BLOCK_REGEX.findAll(xmltree)
        .map { match ->
          SERVICE_ATTR_REGEX.findAll(match.groupValues[2]).associate { attr ->
            attr.groupValues[1] to attr.groupValues[2]
          }
        }
        .toList()
    for (name in listOf(ApkContract.DOWNLOAD_SERVICE, ApkContract.WORK_SERVICE)) {
      val matching = attributes.filter { it["name"] == "\"$name\"" }
      if (matching.size != 1) {
        throw IllegalArgumentException("APK manifest must declare $name once")
      }
      if (matching[0]["foregroundServiceType"] != ApkContract.DOWNLOAD_SERVICE_TYPE) {
        throw IllegalArgumentException(
          "APK service $name lacks the data-sync foreground service type"
        )
      }
      if (name == ApkContract.DOWNLOAD_SERVICE && matching[0]["exported"] != "false") {
        throw IllegalArgumentException("APK download service must not be exported")
      }
    }
  }

  fun manifestNodes(xmltree: String): XmlTreeNode {
    val root = XmlTreeNode(tag = "")
    val stack = ArrayDeque<Pair<Int, XmlTreeNode>>()
    stack.addLast(-1 to root)
    for (line in xmltree.lines()) {
      val element = ELEMENT_LINE_REGEX.matchEntire(line)
      if (element != null) {
        val node = XmlTreeNode(tag = element.groupValues[2])
        val depth = element.groupValues[1].length
        while (stack.last().first >= depth) {
          stack.removeLast()
        }
        stack.last().second.children += node
        stack.addLast(depth to node)
        continue
      }
      val attribute = ATTR_LINE_REGEX.find(line)
      if (attribute != null) {
        stack.last().second.attributes[attribute.groupValues[1]] =
          attribute.groupValues[2].trim('"')
      }
    }
    return root
  }

  fun elements(node: XmlTreeNode, tag: String): List<XmlTreeNode> =
    node.children.filter { it.tag == tag }

  fun onlyElement(node: XmlTreeNode, tag: String, what: String): XmlTreeNode {
    val found = elements(node, tag)
    if (found.size != 1) {
      throw IllegalArgumentException("APK manifest must declare $what once")
    }
    return found[0]
  }

  fun named(node: XmlTreeNode, tag: String, name: String, what: String): XmlTreeNode {
    val found = elements(node, tag).filter { it.attributes["name"] == name }
    if (found.size != 1) {
      throw IllegalArgumentException("APK manifest must declare $what once")
    }
    return found[0]
  }

  fun isResource(value: String?): Boolean = value != null && RESOURCE_REF_REGEX.matches(value)

  fun intentFilterShape(node: XmlTreeNode): IntentFilterShape {
    val data = linkedSetOf<Pair<String, String>>()
    for (item in elements(node, "data")) {
      for ((key, value) in item.attributes) {
        data += key to value
      }
    }
    return IntentFilterShape(
      actions = elements(node, "action").mapTo(linkedSetOf()) { it.attributes.getValue("name") },
      categories =
        elements(node, "category").mapTo(linkedSetOf()) { it.attributes.getValue("name") },
      data = data,
      verified = node.attributes["autoVerify"] == "true",
      labeled = isResource(node.attributes["label"]),
    )
  }

  fun expectedFilters(): List<IntentFilterShape> {
    val view = "android.intent.action.VIEW"
    val send = "android.intent.action.SEND"
    val default = "android.intent.category.DEFAULT"
    val browsable = "android.intent.category.BROWSABLE"
    val main = "android.intent.action.MAIN"
    return listOf(
      IntentFilterShape(setOf(main), setOf("android.intent.category.LAUNCHER"), emptySet()),
      IntentFilterShape(
        setOf(main),
        setOf("android.intent.category.LEANBACK_LAUNCHER"),
        emptySet(),
      ),
      IntentFilterShape(
        setOf(view),
        setOf(default, browsable),
        setOf(
          "scheme" to "http",
          "scheme" to "https",
          "host" to "exhentai.org",
          "host" to "e-hentai.org",
        ),
        verified = true,
      ),
      IntentFilterShape(
        setOf(view),
        setOf(default, browsable),
        setOf("scheme" to "file", "scheme" to "content", "host" to "*") +
          ApkContract.ARCHIVE_MIME_TYPES.map { "mimeType" to it },
      ),
      IntentFilterShape(
        setOf(send),
        setOf(default),
        setOf("mimeType" to "text/plain"),
        labeled = true,
      ),
      IntentFilterShape(
        setOf(send),
        setOf(default),
        setOf("mimeType" to "image/*"),
        labeled = true,
      ),
    )
  }

  fun verifyEntryPoints(xmltree: String) {
    val manifest = onlyElement(manifestNodes(xmltree), "manifest", "the manifest")
    for (feature in listOf("android.software.leanback", "android.hardware.touchscreen")) {
      if (named(manifest, "uses-feature", feature, feature).attributes["required"] != "false") {
        throw IllegalArgumentException("APK feature $feature must not be required")
      }
    }
    val storage =
      named(manifest, "uses-permission", ApkContract.STORAGE_PERMISSION, "the storage permission")
    if (storage.attributes["maxSdkVersion"] != ApkContract.STORAGE_MAX_SDK) {
      throw IllegalArgumentException("APK storage permission must end at API 28")
    }
    named(
      manifest,
      "uses-permission",
      "android.permission.ACCESS_NETWORK_STATE",
      "the network state permission",
    )
    val application = onlyElement(manifest, "application", "the application")
    val attributes = application.attributes
    for ((name, value) in ApkContract.APPLICATION_VALUES) {
      if (attributes[name] != value) {
        throw IllegalArgumentException("APK application attribute $name drifted")
      }
    }
    for (name in ApkContract.APPLICATION_RESOURCES) {
      if (!isResource(attributes[name])) {
        throw IllegalArgumentException("APK application attribute $name must reference a resource")
      }
    }
    val main = named(application, "activity", ApkContract.MAIN_ACTIVITY, "the main activity")
    val expectedMain =
      mapOf(
        "exported" to "true",
        "launchMode" to ApkContract.SINGLE_TASK,
        "configChanges" to ApkContract.CONFIG_CHANGES,
        "windowSoftInputMode" to ApkContract.SOFT_INPUT_MODE,
      )
    if (expectedMain.any { (k, v) -> main.attributes[k] != v }) {
      throw IllegalArgumentException("APK main activity launch attributes drifted")
    }
    if (!isResource(main.attributes["banner"])) {
      throw IllegalArgumentException("APK main activity lacks its leanback banner")
    }
    val shortcuts = named(main, "meta-data", "android.app.shortcuts", "the shortcuts resource")
    if (!isResource(shortcuts.attributes["resource"])) {
      throw IllegalArgumentException("APK shortcuts meta-data must reference a resource")
    }
    val filters = elements(main, "intent-filter").map(::intentFilterShape).sorted()
    if (filters != expectedFilters().sorted()) {
      throw IllegalArgumentException("APK main activity intent filters drifted")
    }
    val entry =
      named(application, "activity", ApkContract.SHORTCUTS_ACTIVITY, "the shortcuts activity")
    val expectedEntry =
      mapOf(
        "exported" to "false",
        "launchMode" to ApkContract.SINGLE_TASK,
        "excludeFromRecents" to "true",
        "taskAffinity" to "",
      )
    if (expectedEntry.any { (k, v) -> entry.attributes[k] != v }) {
      throw IllegalArgumentException("APK shortcuts activity attributes drifted")
    }
    val locales = named(application, "service", ApkContract.LOCALES_SERVICE, "the language store")
    val store = named(locales, "meta-data", "autoStoreLocales", "autoStoreLocales")
    if (
      locales.attributes["enabled"] != "false" ||
        locales.attributes["exported"] != "false" ||
        store.attributes["value"] != "true"
    ) {
      throw IllegalArgumentException("APK language store attributes drifted")
    }
  }

  fun verifyFileProvider(xmltree: String) {
    val manifest = onlyElement(manifestNodes(xmltree), "manifest", "the manifest")
    named(manifest, "uses-permission", ApkContract.INSTALL_PERMISSION, "the install permission")
    val application = onlyElement(manifest, "application", "the application")
    val provider = named(application, "provider", ApkContract.FILE_PROVIDER, "the file provider")
    val expected =
      mapOf(
        "authorities" to ApkContract.FILE_PROVIDER_AUTHORITY,
        "exported" to "false",
        "grantUriPermissions" to "true",
      )
    if (expected.any { (k, v) -> provider.attributes[k] != v }) {
      throw IllegalArgumentException("APK file provider attributes drifted")
    }
    val paths =
      named(provider, "meta-data", ApkContract.FILE_PROVIDER_PATHS, "the file provider paths")
    if (!isResource(paths.attributes["resource"])) {
      throw IllegalArgumentException("APK file provider paths must reference a resource")
    }
  }

  fun verifyFilePaths(xmltree: String) {
    val root = onlyElement(manifestNodes(xmltree), "paths", "the file provider paths")
    val found =
      root.children.mapTo(linkedSetOf()) { child ->
        Triple(child.tag, child.attributes["name"], child.attributes["path"])
      }
    if (found != ApkContract.FILE_PATHS || root.children.size != ApkContract.FILE_PATHS.size) {
      throw IllegalArgumentException("APK file provider paths drifted")
    }
  }

  fun verifyShortcuts(xmltree: String) {
    val root = onlyElement(manifestNodes(xmltree), "shortcuts", "the shortcuts")
    val actions = linkedSetOf<String>()
    for (shortcut in elements(root, "shortcut")) {
      val intent = onlyElement(shortcut, "intent", "a shortcut intent")
      val action = intent.attributes["action"]
      val hasLabels =
        listOf("icon", "shortcutShortLabel", "shortcutLongLabel").all {
          isResource(shortcut.attributes[it])
        }
      if (
        action == null ||
          shortcut.attributes["shortcutId"] != action ||
          intent.attributes["targetPackage"] != ApkContract.APPLICATION_ID ||
          intent.attributes["targetClass"] != ApkContract.SHORTCUTS_ACTIVITY ||
          !hasLabels
      ) {
        throw IllegalArgumentException("APK shortcut must start the shortcuts activity")
      }
      actions += action
    }
    if (actions != ApkContract.SHORTCUT_ACTIONS) {
      throw IllegalArgumentException("APK shortcuts must be start_all and stop_all")
    }
  }

  fun verifyLocaleConfig(xmltree: String) {
    val root = onlyElement(manifestNodes(xmltree), "locale-config", "the locale list")
    val found = elements(root, "locale").mapTo(linkedSetOf()) { it.attributes["name"] }
    if (found != ApkContract.LOCALES) {
      throw IllegalArgumentException("APK locale list drifted")
    }
  }

  fun exportedComponents(xmltree: String): Set<String> {
    val application =
      onlyElement(
        onlyElement(manifestNodes(xmltree), "manifest", "the manifest"),
        "application",
        "the application",
      )
    return listOf("activity", "activity-alias", "service", "receiver", "provider")
      .flatMap { tag -> elements(application, tag) }
      .filter { it.attributes["exported"] == "true" }
      .mapTo(linkedSetOf()) { it.attributes.getValue("name") }
  }

  fun verifyExportedComponents(xmltree: String) {
    val found = exportedComponents(xmltree)
    if (found != ApkContract.EXPORTED_COMPONENTS) {
      val diff =
        (found - ApkContract.EXPORTED_COMPONENTS) + (ApkContract.EXPORTED_COMPONENTS - found)
      throw IllegalArgumentException("APK exported components drifted: ${diff.sorted()}")
    }
  }
}
