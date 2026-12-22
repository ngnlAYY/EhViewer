package moe.tarsin.ehviewer.build

import com.android.build.api.artifact.SingleArtifact
import com.android.build.api.dsl.ApplicationExtension
import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import org.gradle.api.GradleException
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.artifacts.component.ModuleComponentIdentifier
import org.gradle.api.file.Directory
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.testing.Test

/**
 * Configures the Android application's verification gates: framework artifact origin recording,
 * original screenshot baseline extraction for unit tests, debug APK verification/publication and
 * release APK verification.
 */
class AndroidAppPlugin : Plugin<Project> {
  override fun apply(project: Project) {
    val workspaceDirectory = project.rootProject.layout.projectDirectory
    val abis = AndroidAbi.requested(project.providers.gradleProperty("nativeAbis").orNull)
    val components = project.extensions.getByType(ApplicationAndroidComponentsExtension::class.java)
    configureReleaseSigning(project, workspaceDirectory)

    val frameworkOrigins = project.layout.buildDirectory.file("framework-artifacts.tsv")
    val recordFrameworkOrigins =
      project.tasks.register("recordFrameworkOrigins", RecordFrameworkOriginsTask::class.java) {
        description = "Records runtime artifact coordinates, canonical paths and SHA-256 hashes."
        group = "verification"
        val external =
          project.configurations.named("debugRuntimeClasspath").map { configuration ->
            configuration.incoming.artifactView {
              componentFilter { it is ModuleComponentIdentifier }
            }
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
    project.tasks
      .matching { it.name == "preBuild" }
      .configureEach {
        dependsOn(recordFrameworkOrigins)
      }

    val extractOriginalBaselines =
      project.tasks.register(
        "extractOriginalBaselines",
        ExtractOriginalBaselinesTask::class.java,
      ) {
        description = "Extracts the original application's screenshot baselines from Git."
        group = "verification"
        commit.set(ORIGINAL_COMMIT)
        repositoryRoot.set(workspaceDirectory)
        outputDirectory.set(project.layout.buildDirectory.dir("original-baselines"))
      }

    project.tasks.withType(Test::class.java).configureEach {
      maxParallelForks = (Runtime.getRuntime().availableProcessors() / 2).coerceIn(1, 4)
      val baselinesDir = extractOriginalBaselines.flatMap { it.outputDirectory }
      inputs
        .dir(baselinesDir)
        .withPathSensitivity(PathSensitivity.RELATIVE)
        .withPropertyName("originalBaselines")
      jvmArgumentProviders.add(OriginalBaselinesArgumentProvider(baselinesDir))
    }

    val ndk = project.ndkDirectory(components, workspaceDirectory)
    components.onVariants { variant ->
      if (variant.buildType == "debug") {
        val verifyDebugApk =
          project.tasks.register("verifyDebugApk", VerifyApkTask::class.java) {
            description =
              "Verifies the debug APK contract and publishes build/android/ehviewer-rust.apk."
            group = "verification"
            apkDirectory.set(variant.artifacts.get(SingleArtifact.APK))
            this.frameworkOrigins.set(recordFrameworkOrigins.flatMap { it.outputFile })
            requestedAbis.set(abis.map { it.abi })
            cargoLock.set(workspaceDirectory.file("Cargo.lock"))
            mavenDirectory.set(workspaceDirectory.dir("client/android/maven"))
            sdkDirectory.set(components.sdkComponents.sdkDirectory)
            ndkDirectory.set(ndk)
            this.workspaceDirectory.set(workspaceDirectory)
            outputApk.set(workspaceDirectory.file("build/android/ehviewer-rust.apk"))
          }
        project.tasks
          .matching { it.name == "assembleDebug" }
          .configureEach {
            finalizedBy(verifyDebugApk)
          }
      }
      if (variant.buildType == "release") {
        val verifyReleaseApk =
          project.tasks.register("verifyReleaseApk", VerifyReleaseApkTask::class.java) {
            description = "Verifies that shrinking kept what the release APK reaches by name."
            group = "verification"
            apkDirectory.set(variant.artifacts.get(SingleArtifact.APK))
            // The application crate and the libraries; the vendored crates name no class.
            rustSources.from(
              project.rustSources().matching { include("rust/apps/**", "rust/crates/**") }
            )
            requestedAbis.set(abis.map { it.abi })
            sdkDirectory.set(components.sdkComponents.sdkDirectory)
            ndkDirectory.set(ndk)
          }
        project.tasks
          .matching { it.name == "assembleRelease" }
          .configureEach {
            finalizedBy(verifyReleaseApk)
          }
      }
    }
  }

  private companion object {
    const val ORIGINAL_COMMIT = "11c2e80c35a805be571d7fa0cdc7080082be9ae3"
  }

  private fun configureReleaseSigning(project: Project, workspaceDirectory: Directory) {
    val providers = project.providers
    val environment =
      ReleaseSigning.ENVIRONMENT_NAMES.values
        .mapNotNull { key -> providers.environmentVariable(key).orNull?.let { key to it } }
        .toMap()
    val gradleProperties =
      ReleaseSigning.PROPERTY_NAMES.mapNotNull { key ->
          providers.gradleProperty(key).orNull?.let { key to it }
        }
        .toMap()
    val localProperties =
      ReleaseSigning.parseProperties(
        providers.fileContents(workspaceDirectory.file("local.properties")).asText.orElse("").get()
      )
    val signing =
      ReleaseSigning.resolve(
        root = workspaceDirectory.asFile.toPath(),
        environment = environment,
        gradleProperties = gradleProperties,
        localProperties = localProperties,
      )
    if (!signing.autoGenerated && !signing.storeFile.isFile) {
      throw GradleException(
        "Release signing keystore does not exist: ${signing.storeFile.absolutePath}"
      )
    }
    val android = project.extensions.getByType(ApplicationExtension::class.java)
    val signingConfig =
      android.signingConfigs.create("release") {
        storeFile = signing.storeFile
        storePassword = signing.storePassword
        keyAlias = signing.keyAlias
        keyPassword = signing.keyPassword
        signing.storeType?.let { storeType = it }
      }
    android.buildTypes.maybeCreate("release").signingConfig = signingConfig
    if (signing.autoGenerated) {
      val ensureKeystore =
        project.tasks.register("ensureReleaseKeystore", EnsureReleaseKeystoreTask::class.java) {
          description =
            "Creates the local release signing keystore when no release credentials are configured."
          group = "build setup"
          keystoreFile.set(signing.storeFile)
          keyAlias.set(signing.keyAlias)
          keyPassword.set(signing.keyPassword)
          storeType.set(signing.storeType ?: ReleaseSigning.LOCAL_STORE_TYPE)
          keyAlgorithm.set(ReleaseSigning.LOCAL_KEY_ALGORITHM)
          keySize.set(ReleaseSigning.LOCAL_KEY_SIZE)
          validityDays.set(ReleaseSigning.LOCAL_VALIDITY_DAYS)
          distinguishedName.set(ReleaseSigning.LOCAL_DISTINGUISHED_NAME)
        }
      project.tasks.configureEach {
        if (
          name in
            setOf(
              "validateSigningRelease",
              "signingReport",
              "packageRelease",
              "packageReleaseBundle",
              "signReleaseBundle",
              "bundleRelease",
              "assembleRelease",
            )
        ) {
          dependsOn(ensureKeystore)
        }
      }
    }
  }
}
