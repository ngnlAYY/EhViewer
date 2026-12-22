package moe.tarsin.ehviewer.build.apk

import moe.tarsin.ehviewer.build.BuildVersions

/** Constants and reviewed inventories for verifying the assembled APKs. */
internal object ApkContract {
  const val MIN_SDK = BuildVersions.MIN_SDK
  const val TARGET_SDK = BuildVersions.TARGET_SDK
  const val NDK_VERSION = BuildVersions.NDK
  const val BUILD_TOOLS_VERSION = BuildVersions.BUILD_TOOLS
  const val APPLICATION_ID = "moe.tarsin.ehviewer.rust"

  // rustls-platform-verifier's Android component, an offline Maven artifact in this repository.
  // Its version matches rustls-platform-verifier-android in Cargo.lock.
  const val VERIFIER_AAR_SHA256 = "aa021794230fbc2f0be355999e2cf67398dd563de066a2e17001ffbd0b69101b"

  val VERIFIER_CLASSES =
    setOf(
      "Lorg/rustls/platformverifier/CertificateVerifier;",
      "Lorg/rustls/platformverifier/StatusCode;",
      "Lorg/rustls/platformverifier/VerificationResult;",
    )

  val NETWORK_PERMISSIONS =
    setOf("android.permission.ACCESS_NETWORK_STATE", "android.permission.INTERNET")
  const val INSTALL_PERMISSION = "android.permission.REQUEST_INSTALL_PACKAGES"
  const val BIOMETRIC_PERMISSION = "android.permission.USE_BIOMETRIC"
  val BIOMETRIC_PERMISSIONS = setOf(BIOMETRIC_PERMISSION, "android.permission.USE_FINGERPRINT")
  const val STORAGE_PERMISSION = "android.permission.WRITE_EXTERNAL_STORAGE"
  const val STORAGE_READ_PERMISSION = "android.permission.READ_EXTERNAL_STORAGE"
  const val STORAGE_MAX_SDK = "28"
  val JOB_PERMISSIONS =
    setOf(
      "android.permission.ACCESS_NETWORK_STATE",
      "android.permission.RECEIVE_BOOT_COMPLETED",
      "android.permission.WAKE_LOCK",
    )
  val DOWNLOAD_PERMISSIONS =
    setOf(
      "android.permission.FOREGROUND_SERVICE",
      "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
      "android.permission.POST_NOTIFICATIONS",
    )

  val REVIEWED_GROUP_PREFIXES = listOf("androidx.", "org.jetbrains.compose.")
  val REVIEWED_GROUPS =
    setOf(
      "org.jetbrains",
      "org.jetbrains.kotlin",
      "org.jetbrains.kotlinx",
      "org.jspecify",
      "com.materialkolor",
      "com.github.ajalt.colormath",
      "dev.drewhamilton.poko",
      "com.google.guava",
      "org.rustls",
      "net.java.dev.jna",
    )

  const val DOWNLOAD_SERVICE = "$APPLICATION_ID.DownloadService"
  const val WORK_SERVICE = "androidx.work.impl.foreground.SystemForegroundService"
  const val DOWNLOAD_SERVICE_TYPE = "0x00000001"

  val NATIVE_EXPORTS =
    setOf(
      "Java_moe_tarsin_ehviewer_rust_DailyCheckWorker_run__Landroid_content_Context_2",
      "Java_moe_tarsin_ehviewer_rust_NativeHost_install__Landroid_app_Activity_2",
      "Java_moe_tarsin_ehviewer_rust_NativeHost_release__Landroid_app_Activity_2",
      "ffi_ehviewer_uniffi_contract_version",
      "uniffi_ehviewer_fn_constructor_shell_start",
      "uniffi_ehviewer_fn_constructor_appearance_open",
      "uniffi_ehviewer_fn_func_category_colors",
    )

  val NATIVE_LIBRARIES =
    setOf("libehviewer.so", "libjnidispatch.so", "libandroidx.graphics.path.so")

  const val PAGE_ALIGNMENT = 0x4000L

  val D8_SUPPORT_CLASSES =
    setOf(
      "Lcom/android/tools/r8/DesugarMethodHandlesLookup;",
      "Lcom/android/tools/r8/DesugarVarHandle;",
      "Lcom/android/tools/r8/DesugarVarHandle$0;",
      "Lcom/android/tools/r8/RecordTag;",
      "Lcom/android/tools/r8/annotations/LambdaMethod;",
    )

  val ELF_ABIS = mapOf("arm64-v8a" to (2 to 183), "x86_64" to (2 to 62), "armeabi-v7a" to (1 to 40))

  const val NAMESPACE = "Lmoe/tarsin/ehviewer/rust/"
  val APPLICATION_CLASSES =
    setOf(
      "AuthenticationResult",
      "CookieCompletion",
      "DailyCheckWorker",
      "DownloadService",
      "EffectResult",
      "ImageTarget",
      "MainActivity",
      "MainThreadJob",
      "NativeHost",
      "ShellHolder",
      "ShortcutsActivity",
      "WebPageClient",
      "WebPageProgress",
    )

  val APPLICATION_CLASS =
    Regex(
      Regex.escape(NAMESPACE) +
        "(?:(?:" +
        APPLICATION_CLASSES.sorted().joinToString("|") +
        ")(?:\\$[A-Za-z0-9_\$-]+)?" +
        "|ui/(?:(?:component/(?:(?:gallery|search)/)?|image/|login/|reader/|resources/|screen/(?:comments|detail|downloads|favorites|history|list|progress|search)/|settings/))?[A-Za-z0-9_\$-]+" +
        "|shared/R(?:\\$[a-z_]+)?" +
        "|R(?:\\$(?:bool|drawable|mipmap|raw|string|style|xml))?);"
    )

  val GENERATED_BINDINGS = Regex("Luniffi/ehviewer/[A-Za-z0-9_\$-]+;")

  const val FILE_PROVIDER = "androidx.core.content.FileProvider"
  const val FILE_PROVIDER_AUTHORITY = "$APPLICATION_ID.fileprovider"
  const val FILE_PROVIDER_PATHS = "android.support.FILE_PROVIDER_PATHS"
  const val FILE_PATHS_MEMBER = "res/xml/filepaths.xml"
  val FILE_PATHS =
    setOf(
      Triple("external-cache-path", "temp", "."),
      Triple("cache-path", "temp", "."),
      Triple("external-cache-path", "copy", "."),
    )

  const val MAIN_ACTIVITY = "$APPLICATION_ID.MainActivity"
  const val SHORTCUTS_ACTIVITY = "$APPLICATION_ID.ShortcutsActivity"
  val EXPORTED_COMPONENTS =
    setOf(
      MAIN_ACTIVITY,
      "androidx.profileinstaller.ProfileInstallReceiver",
      "androidx.work.impl.background.systemjob.SystemJobService",
      "androidx.work.impl.diagnostics.DiagnosticsReceiver",
    )
  const val LOCALES_SERVICE = "androidx.appcompat.app.AppLocalesMetadataHolderService"

  const val SINGLE_TASK = "2"
  const val CATEGORY_IMAGE = "3"
  const val CONFIG_CHANGES = "0x00001fa0"
  const val SOFT_INPUT_MODE = "0x00000013"

  val ARCHIVE_MIME_TYPES =
    setOf(
      "application/octet-stream",
      "application/zip",
      "application/x-7z-compressed",
      "application/x-tar",
      "application/x-xz",
      "application/gzip",
      "application/vnd.rar",
      "application/vnd.comicbook+zip",
      "application/vnd.comicbook-rar",
      "application/7z",
      "application/rar",
      "application/x-cbz",
      "application/x-cbr",
      "application/x-cbt",
      "application/x-cb7",
      "application/x-zip-compressed",
      "application/x-rar-compressed",
      "application/x-compressed-tar",
      "application/x-bzip-compressed-tar",
      "application/x-lzma-compressed-tar",
      "application/x-xz-compressed-tar",
    )

  val SHORTCUT_ACTIONS = setOf("start_all", "stop_all")
  val APPLICATION_VALUES =
    mapOf(
      "allowBackup" to "true",
      "appCategory" to CATEGORY_IMAGE,
      "enableOnBackInvokedCallback" to "true",
      "hasFragileUserData" to "true",
      "supportsRtl" to "true",
    )
  val APPLICATION_RESOURCES =
    listOf(
      "dataExtractionRules",
      "fullBackupContent",
      "icon",
      "largeHeap",
      "localeConfig",
      "networkSecurityConfig",
      "roundIcon",
    )
  val LOCALES =
    setOf("en-US", "de", "es", "fr", "ja", "ko", "nb-NO", "th", "tr", "zh-CN", "zh-HK", "zh-TW")
}
