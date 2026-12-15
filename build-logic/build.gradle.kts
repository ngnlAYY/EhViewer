plugins {
  `kotlin-dsl`
}

dependencies {
  compileOnly(libs.android.gradle.plugin)
  compileOnly(libs.kotlin.gradle.plugin)
  implementation(libs.spotless.gradle.plugin)
  implementation("org.jetbrains.kotlinx:kover-gradle-plugin:${libs.versions.kover.get()}")
}

gradlePlugin {
  plugins {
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
