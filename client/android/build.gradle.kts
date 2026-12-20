import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
  alias(libs.plugins.android.application)
  alias(libs.plugins.kotlin.compose)
  alias(libs.plugins.compose.multiplatform)
  id("ehviewer.android-app")
  id("ehviewer.rust-jni-libs")
  alias(libs.plugins.roborazzi)
}

val requestedAbis =
  providers.gradleProperty("nativeAbis").orElse("arm64-v8a").get().split(",").map(String::trim)

android {
  namespace = "moe.tarsin.ehviewer.rust"
  compileSdk = 37
  buildToolsVersion = "37.0.0"
  ndkVersion = "30.0.16248370"

  defaultConfig {
    applicationId = "moe.tarsin.ehviewer.rust"
    minSdk = 23
    targetSdk = 37
    versionCode = 2
    versionName = "0.2.0-compose"
    ndk.abiFilters.addAll(requestedAbis)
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
    buildConfig = false
  }

  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_25
    targetCompatibility = JavaVersion.VERSION_25
  }

  buildTypes {
    debug {
      isDebuggable = true
    }
    // Signing is configured by ehviewer.android-app; production identity and cutover remain manual.
    release {
      isMinifyEnabled = false
    }
  }

  testOptions {
    unitTests.isIncludeAndroidResources = true
  }

  lint {
    abortOnError = true
  }
}

kotlin {
  compilerOptions.jvmTarget.set(JvmTarget.JVM_25)
}

composeCompiler {
  stabilityConfigurationFiles.add(
    project(":shared").layout.projectDirectory.file("compose_compiler_config.conf")
  )
}

// The rustls-platform-verifier component must match the Rust crate's version in Cargo.lock.
val verifierVersion =
  providers
    .fileContents(rootProject.layout.projectDirectory.file("Cargo.lock"))
    .asText
    .map { text ->
      val lines = text.lines()
      val index = lines.indexOf("name = \"rustls-platform-verifier-android\"")
      require(index >= 0) { "rustls-platform-verifier-android is missing from Cargo.lock" }
      lines.drop(index + 1).first { it.startsWith("version = ") }.split('"')[1]
    }
    .get()

dependencies {
  implementation(project(":shared"))
  implementation(libs.compose.material3)
  implementation(libs.androidx.activity.compose)
  implementation(libs.androidx.appcompat)
  implementation(libs.androidx.core)
  // The daily check runs as a periodic job; the version is the application's.
  implementation(libs.androidx.work)
  // The platform effects: custom tabs, activity results and the biometric prompt.
  implementation(libs.androidx.activity)
  implementation(libs.androidx.browser)
  implementation(libs.androidx.biometric)
  // The version name of the current WebView package, read through WebViewCompat (API 23 and later).
  implementation(libs.androidx.webkit)
  // Android's trust manager for TLS, called from Rust through JNI.
  implementation("org.rustls:rustls-platform-verifier:$verifierVersion")

  testImplementation(libs.junit)
  testImplementation(kotlin("test"))
  testImplementation(libs.androidx.test.core)
  testImplementation(libs.robolectric)
  testImplementation(libs.roborazzi)
  testImplementation(libs.material.kolor)
  // The extended icons the components redraw, to compare them with.
  testImplementation(libs.compose.material.icons.extended)
  testImplementation(platform(libs.compose.bom))
  testImplementation(libs.compose.ui.test.junit4)
  // The host's JNA library, for the tests that hand native memory to the page renderer.
  testImplementation(libs.jna)
}
