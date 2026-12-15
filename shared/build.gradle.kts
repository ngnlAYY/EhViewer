import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
  id("org.jetbrains.kotlin.plugin.atomicfu")
  alias(libs.plugins.kotlin.multiplatform)
  id("com.android.library")
  alias(libs.plugins.kotlin.compose)
  alias(libs.plugins.compose.multiplatform)
  alias(libs.plugins.gobley.cargo)
  alias(libs.plugins.gobley.uniffi)
  alias(libs.plugins.gobley.rust)
}

kotlin {
  androidTarget {
    compilerOptions.jvmTarget.set(JvmTarget.JVM_17)
  }
  iosArm64()
  iosSimulatorArm64()

  sourceSets {
    commonMain.dependencies {
      implementation(compose.runtime)
      implementation(compose.foundation)
      implementation(compose.material3)
      implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
    }
    androidMain.dependencies {
      implementation("net.java.dev.jna:jna:5.17.0@aar")
    }
  }
}

cargo {
  packageDirectory = layout.projectDirectory.dir("../apps/ehviewer")
  installTargetBeforeBuild.set(false)
}

uniffi {
  generateFromLibrary()
}

// The ABIs the Rust library is built for: the property names a subset, the default is arm64-v8a.
val nativeAbis =
  providers.gradleProperty("nativeAbis").orElse("arm64-v8a").get().split(",").map(String::trim)
require(nativeAbis.isNotEmpty() && nativeAbis.all { it in setOf("arm64-v8a", "armeabi-v7a", "x86_64") }) {
  "nativeAbis must name arm64-v8a, armeabi-v7a or x86_64"
}

android {
  namespace = "moe.tarsin.ehviewer.rust.shared"
  compileSdk = 37
  buildToolsVersion = "37.0.0"
  ndkVersion = "29.0.14206865"
  defaultConfig {
    minSdk = 23
    ndk.abiFilters.addAll(nativeAbis)
  }
}
