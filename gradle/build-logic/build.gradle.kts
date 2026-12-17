plugins {
  `kotlin-dsl`
}

kotlin {
  jvmToolchain(25)
}

dependencies {
  compileOnly(libs.android.gradle.plugin)
  compileOnly(libs.kotlin.gradle.plugin)
  implementation(libs.spotless.gradle.plugin)
  implementation(libs.kover.gradle.plugin)
  testImplementation(libs.junit)
}

gradlePlugin {
  plugins {
    register("androidApp") {
      id = "ehviewer.android-app"
      implementationClass = "moe.tarsin.ehviewer.build.AndroidAppPlugin"
    }
    register("rustJniLibs") {
      id = "ehviewer.rust-jni-libs"
      implementationClass = "moe.tarsin.ehviewer.build.RustJniLibsPlugin"
    }
    register("uniffiBindings") {
      id = "ehviewer.uniffi-bindings"
      implementationClass = "moe.tarsin.ehviewer.build.UniffiBindingsPlugin"
    }
    register("kotlinQuality") {
      id = "ehviewer.kotlin-quality"
      implementationClass = "moe.tarsin.ehviewer.build.KotlinQualityPlugin"
    }
  }
}
