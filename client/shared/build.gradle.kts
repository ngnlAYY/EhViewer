import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
  alias(libs.plugins.kotlin.multiplatform)
  alias(libs.plugins.android.kmp.library)
  alias(libs.plugins.kotlin.compose)
  alias(libs.plugins.compose.multiplatform)
  alias(libs.plugins.kotlin.atomicfu)
  id("ehviewer.uniffi-bindings")
}

compose.resources {
  packageOfResClass = "moe.tarsin.ehviewer.rust.ui.resources"
  generateResClass = always
}

composeCompiler {
  stabilityConfigurationFiles.add(layout.projectDirectory.file("compose_compiler_config.conf"))
}

kotlin {
  compilerOptions {
    freeCompilerArgs.add("-Xexpect-actual-classes")
  }
  androidLibrary {
    namespace = "moe.tarsin.ehviewer.rust.shared"
    compileSdk = libs.versions.compile.sdk.get().toInt()
    buildToolsVersion = libs.versions.build.tools.get()
    minSdk = libs.versions.min.sdk.get().toInt()
    compilerOptions.jvmTarget.set(JvmTarget.JVM_25)
    // The Compose resources travel as the library's Android assets.
    androidResources.enable = true
  }
  iosArm64()
  iosSimulatorArm64()

  sourceSets {
    commonMain.dependencies {
      implementation(compose.runtime)
      implementation(compose.foundation)
      implementation(compose.components.resources)
      api(libs.compose.material3)
      api(libs.compose.material.icons.core)
      implementation(libs.material.kolor)
      implementation(libs.kotlinx.coroutines.core)
      // The generated bindings count calls and guard objects with atomics and locks.
      implementation(libs.kotlinx.atomicfu)
    }
    androidMain.dependencies {
      // The Android build resolves the Material 3 and Compose libraries the BOM names.
      api(project.dependencies.platform(libs.compose.bom))
      api(libs.compose.foundation)
      // The generated bindings load the library through JNA; the AAR carries libjnidispatch.so.
      implementation("${libs.jna.get()}@aar")
      implementation(libs.androidx.navigationevent.compose)
      implementation(libs.androidx.core)
    }
  }
}
