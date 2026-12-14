import java.security.MessageDigest
import org.gradle.api.artifacts.component.ModuleComponentIdentifier
import org.gradle.api.tasks.Exec

plugins {
  id("com.android.application") version "9.2.1"
}

val repositoryRoot = projectDir.resolve("..").canonicalFile
val requestedAbis =
  providers
    .gradleProperty("nativeAbis")
    .orElse("arm64-v8a")
    .get()
    .split(",")
    .map(String::trim)
    .distinct()
val rustJobs =
  providers
    .gradleProperty("nativeJobs")
    .orElse("2")
    .get()
    .toInt()
require(
  requestedAbis.isNotEmpty() &&
    requestedAbis.all {
      it in setOf("arm64-v8a", "x86_64", "armeabi-v7a")
    },
) { "nativeAbis must contain supported Android ABIs" }
require(rustJobs > 0) { "nativeJobs must be positive" }

android {
  namespace = "moe.tarsin.ehviewer.rust.prototype"
  compileSdk = 37
  buildToolsVersion = "37.0.0"
  ndkVersion = "29.0.14206865"

  defaultConfig {
    applicationId = "moe.tarsin.ehviewer.rust.prototype"
    minSdk = 23
    targetSdk = 37
    versionCode = 2
    versionName = "0.2.0-bootstrap"
    ndk.abiFilters.addAll(requestedAbis)
  }

  sourceSets.named("main") {
    jniLibs.directories.add(repositoryRoot.resolve("build/game-activity/jni").path)
  }

  androidResources {
    // The per-app language list: the unqualified resources are en-US (resources.properties) and
    // each translated values directory below adds its language.
    generateLocaleConfig = true
    localeFilters +=
      listOf(
        "zh",
        "zh-rCN",
        "zh-rHK",
        "zh-rTW",
        "es",
        "ja",
        "ko",
        "fr",
        "de",
        "th",
        "tr",
        "nb-rNO",
      )
  }

  buildFeatures {
    compose = false
    buildConfig = false
    // android-activity builds its own patched GameActivity glue.
    prefab = false
  }

  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }

  buildTypes {
    debug {
      isDebuggable = true
    }
    // Production identity/signing/cutover are not implemented by this target.
    release {
      isMinifyEnabled = false
    }
  }

  lint {
    abortOnError = true
  }
}

// The rustls-platform-verifier component must match the Rust crate's version in Cargo.lock.
val verifierVersion =
  repositoryRoot
    .resolve("Cargo.lock")
    .readLines()
    .let { lines ->
      val index = lines.indexOf("name = \"rustls-platform-verifier-android\"")
      require(index >= 0) { "rustls-platform-verifier-android is missing from Cargo.lock" }
      lines.drop(index + 1).first { it.startsWith("version = ") }.split('"')[1]
    }

dependencies {
  // Exact version supported by pinned android-activity 0.6.1. Do not add prefab glue.
  implementation("androidx.games:games-activity:4.4.0")
  // GameActivity declares these as runtime dependencies; its Java superclass/interfaces
  // must also be on our loader compile classpath.
  implementation("androidx.appcompat:appcompat:1.7.1")
  implementation("androidx.core:core:1.18.0")
  // The daily check runs as a periodic job; the version is the application's.
  implementation("androidx.work:work-runtime:2.11.2")
  // The platform effects: custom tabs, activity results and the biometric prompt, at the versions
  // the application uses.
  implementation("androidx.activity:activity:1.13.0")
  implementation("androidx.browser:browser:1.10.0")
  implementation("androidx.biometric:biometric:1.4.0-alpha07")
  // The version name of the current WebView package, read through WebViewCompat (API 23 and later).
  implementation("androidx.webkit:webkit:1.15.0")
  // Android's trust manager for TLS, called from Rust through JNI.
  implementation("org.rustls:rustls-platform-verifier:$verifierVersion")
}

val compileRust by tasks.registering(Exec::class) {
  group = "build"
  description = "Build Rust GameActivity UI with AccessKit; stage exactly requested ABIs."
  workingDir(repositoryRoot)
  commandLine(
    listOf(
      "python3",
      "-B",
      "scripts/build_native.py",
      "--compile-only",
      "--jobs",
      rustJobs.toString(),
    ) + requestedAbis.flatMap { listOf("--abi", it) },
  )
  inputs.files(
    repositoryRoot.resolve("rust-toolchain.toml"),
    repositoryRoot.resolve("scripts/build_native.py"),
    repositoryRoot.resolve("Cargo.toml"),
    repositoryRoot.resolve("Cargo.lock"),
  )
  inputs.dir(repositoryRoot.resolve("apps"))
  inputs.dir(repositoryRoot.resolve("crates"))
  inputs.dir(repositoryRoot.resolve("vendor"))
  inputs.property("abis", requestedAbis)
  inputs.property("jobs", rustJobs)
  outputs.dir(repositoryRoot.resolve("build/game-activity/jni"))
  // Cargo tracks target flags, environment and dependencies more completely than Gradle.
  // Always validate exports and restage; Cargo itself skips unchanged compilations.
  outputs.upToDateWhen { false }
}

val frameworkOrigins = layout.buildDirectory.file("framework-artifacts.tsv")
val recordFrameworkOrigins by tasks.registering {
  val runtimeClasspath = configurations.named("debugRuntimeClasspath")
  inputs.files(runtimeClasspath)
  outputs.file(frameworkOrigins)
  doLast {
    val rows =
      runtimeClasspath
        .get()
        .incoming.artifacts.artifacts
        .map { artifact ->
          val id =
            artifact.id.componentIdentifier as? ModuleComponentIdentifier
              ?: error("Bootstrap JVM runtime must contain only external framework modules")
          require(
            id.group.startsWith("androidx.") ||
              id.group in
              setOf(
                "org.jetbrains",
                "org.jetbrains.kotlin",
                "org.jetbrains.kotlinx",
                "org.jspecify",
                "com.google.guava",
                "org.rustls",
              ),
          ) { "Unreviewed framework dependency: $id" }
          val file = artifact.file.canonicalFile
          require(!file.path.contains('\t') && !file.path.contains('\n'))
          val hash =
            MessageDigest
              .getInstance("SHA-256")
              .digest(file.readBytes())
              .joinToString("") { "%02x".format(it) }
          "${id.group}:${id.module}:${id.version}\t${file.path}\t$hash"
        }.sorted()
    frameworkOrigins.get().asFile.writeText(rows.joinToString("\n", postfix = "\n"))
  }
}

tasks.named("preBuild") {
  dependsOn(compileRust, recordFrameworkOrigins)
}
