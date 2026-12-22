plugins {
  `kotlin-dsl`
}

// The SDK and NDK versions of the version catalog as constants of the plugins and the APK checks.
val generateBuildVersions =
  tasks.register("generateBuildVersions") {
    val constants =
      listOf(
        "const val MIN_SDK = ${libs.versions.min.sdk.get()}",
        "const val TARGET_SDK = ${libs.versions.target.sdk.get()}",
        "const val BUILD_TOOLS = \"${libs.versions.build.tools.get()}\"",
        "const val NDK = \"${libs.versions.ndk.get()}\"",
      )
    val output = layout.buildDirectory.dir("generated/buildVersions")
    inputs.property("constants", constants)
    outputs.dir(output)
    doLast {
      output
        .get()
        .file("BuildVersions.kt")
        .asFile
        .writeText(
          constants.joinToString(
            separator = "\n  ",
            prefix = "package moe.tarsin.ehviewer.build\n\ninternal object BuildVersions {\n  ",
            postfix = "\n}\n",
          )
        )
    }
  }

kotlin {
  jvmToolchain(25)
  sourceSets.named("main") { kotlin.srcDir(generateBuildVersions) }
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
