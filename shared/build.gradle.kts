import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
  alias(libs.plugins.kotlin.multiplatform)
  alias(libs.plugins.android.kmp.library)
  alias(libs.plugins.kotlin.compose)
  alias(libs.plugins.compose.multiplatform)
  alias(libs.plugins.kotlin.atomicfu)
  id("ehviewer.uniffi-bindings")
}

kotlin {
  androidLibrary {
    namespace = "moe.tarsin.ehviewer.rust.shared"
    compileSdk = 37
    buildToolsVersion = "37.0.0"
    minSdk = 23
    compilerOptions.jvmTarget.set(JvmTarget.JVM_17)
  }
  iosArm64()
  iosSimulatorArm64()

  sourceSets {
    commonMain.dependencies {
      implementation(compose.runtime)
      implementation(compose.foundation)
      implementation(compose.material3)
      implementation(libs.compose.material.icons.core)
      implementation(libs.kotlinx.coroutines.core)
      // The generated bindings count calls and guard objects with atomics and locks.
      implementation(libs.kotlinx.atomicfu)
    }
    androidMain.dependencies {
      // The generated bindings load the library through JNA; the AAR carries libjnidispatch.so.
      implementation("${libs.jna.get()}@aar")
      implementation(libs.androidx.navigationevent.compose)
    }
  }
}
