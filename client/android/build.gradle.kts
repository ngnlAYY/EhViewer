import java.io.File
import java.security.MessageDigest
import org.gradle.api.DefaultTask
import org.gradle.api.artifacts.component.ModuleComponentIdentifier
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.OutputFile
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction

plugins {
  alias(libs.plugins.android.application)
  alias(libs.plugins.kotlin.compose)
  alias(libs.plugins.compose.multiplatform)
  id("ehviewer.rust-jni-libs")
  alias(libs.plugins.roborazzi)
}

val repositoryRoot = rootDir
val requestedAbis =
  providers.gradleProperty("nativeAbis").orElse("arm64-v8a").get().split(",").map(String::trim)

android {
  namespace = "moe.tarsin.ehviewer.rust"
  compileSdk = 37
  buildToolsVersion = "37.0.0"
  ndkVersion = "29.0.14206865"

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
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }

  buildTypes {
    debug {
      isDebuggable = true
    }
    // Production identity, signing and cutover are not implemented by this target.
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
  compilerOptions.jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
}

composeCompiler {
  stabilityConfigurationFiles.add(
    project(":shared").layout.projectDirectory.file("compose_compiler_config.conf")
  )
}

// The rustls-platform-verifier component must match the Rust crate's version in Cargo.lock.
val verifierVersion =
  repositoryRoot.resolve("Cargo.lock").readLines().let { lines ->
    val index = lines.indexOf("name = \"rustls-platform-verifier-android\"")
    require(index >= 0) { "rustls-platform-verifier-android is missing from Cargo.lock" }
    lines.drop(index + 1).first { it.startsWith("version = ") }.split('"')[1]
  }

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
}

// The origin of every JVM class the APK may hold: the resolved runtime artifacts, by coordinate,
// path and SHA-256, for tools/scripts/build_apk.py.
abstract class RecordFrameworkOriginsTask : DefaultTask() {
  @get:InputFiles
  @get:PathSensitive(PathSensitivity.ABSOLUTE)
  abstract val artifactFiles: ConfigurableFileCollection

  @get:Input abstract val artifactEntries: ListProperty<String>

  @get:OutputFile abstract val outputFile: RegularFileProperty

  @TaskAction
  fun record() {
    val rows =
      artifactEntries
        .get()
        .map { entry ->
          val (coords, path) = entry.split('\t', limit = 2)
          val file = File(path).canonicalFile
          require(!file.path.contains('\t') && !file.path.contains('\n'))
          val hash =
            MessageDigest.getInstance("SHA-256").digest(file.readBytes()).joinToString("") {
              "%02x".format(it)
            }
          "$coords\t${file.path}\t$hash"
        }
        .sorted()
    outputFile.get().asFile.writeText(rows.joinToString("\n", postfix = "\n"))
  }
}

val frameworkOrigins = layout.buildDirectory.file("framework-artifacts.tsv")
val recordFrameworkOrigins by
  tasks.registering(RecordFrameworkOriginsTask::class) {
    val external =
      configurations.named("debugRuntimeClasspath").map { configuration ->
        configuration.incoming.artifactView { componentFilter { it is ModuleComponentIdentifier } }
      }
    artifactFiles.from(external.map { it.files })
    artifactEntries.set(
      external.flatMap { view ->
        view.artifacts.resolvedArtifacts.map { artifacts ->
          artifacts.map { artifact ->
            val id = artifact.id.componentIdentifier as ModuleComponentIdentifier
            val file = artifact.file.canonicalFile
            require(!file.path.contains('\t') && !file.path.contains('\n'))
            "${id.group}:${id.module}:${id.version}\t${file.path}"
          }
        }
      }
    )
    outputFile.set(frameworkOrigins)
  }

tasks.named("preBuild") {
  dependsOn(recordFrameworkOrigins)
}

// The original application's screenshot baselines at the commit tools/parity/tools/original.py
// names, extracted for the tests that compare the components with them.
val originalCommit =
  Regex("""ORIGINAL_COMMIT = "([0-9a-f]{40})"""")
    .find(rootDir.resolve("tools/parity/tools/original.py").readText())!!
    .groupValues[1]
val originalBaselines = layout.buildDirectory.dir("original-baselines")
val extractOriginalBaselines by
  tasks.registering(Exec::class) {
    description = "Extracts the original application's screenshot baselines from Git."
    val target = originalBaselines.get().asFile
    outputs.dir(target)
    commandLine(
      "sh",
      "-c",
      "rm -rf \"$1\" && mkdir -p \"$1\" && git -C \"$2\" archive $3 app/src/test/screenshots | tar x -C \"$1\"",
      "extract-original-baselines",
      target.absolutePath,
      rootDir.absolutePath,
      originalCommit,
    )
  }

tasks.withType<Test>().configureEach {
  maxParallelForks = (Runtime.getRuntime().availableProcessors() / 2).coerceIn(1, 4)
  inputs.files(extractOriginalBaselines).withPropertyName("originalBaselines")
  systemProperty("original.baselines", originalBaselines.get().asFile.absolutePath)
}
