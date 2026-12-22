package moe.tarsin.ehviewer.build

import org.gradle.api.Project
import org.gradle.api.file.ConfigurableFileTree
import org.gradle.api.provider.Provider

/** The files a Cargo build of the application library reads. */
internal fun Project.rustSources(): ConfigurableFileTree =
  rootProject.fileTree(rootProject.layout.projectDirectory) {
    include(
      "Cargo.toml",
      "Cargo.lock",
      "rust-toolchain.toml",
      ".cargo/**",
      "rust/apps/**",
      "rust/crates/**",
      "rust/vendor/**",
    )
    exclude(
      "**/target/**",
      "**/tests.rs",
      "**/tests/**",
      "**/test_data/**",
      "**/README.md",
    )
  }

/**
 * What the library embeds besides its sources: the `EHVIEWER_*` variables that are set and, when
 * they leave the commit or its time to the checkout, `HEAD`. None of it is a file, so a build task
 * takes it as an input of its own.
 */
internal fun Project.buildIdentity(): Provider<Map<String, String>> = provider {
  val set =
    listOf("EHVIEWER_COMMIT_SHA", "EHVIEWER_COMMIT_TIME", "EHVIEWER_RELEASE")
      .mapNotNull { name ->
        providers.environmentVariable(name).orNull?.let { value -> name to value }
      }
      .toMap()
  if ("EHVIEWER_COMMIT_SHA" in set && "EHVIEWER_COMMIT_TIME" in set) {
    set
  } else {
    val head = providers.exec {
      workingDir = rootProject.layout.projectDirectory.asFile
      commandLine("git", "rev-parse", "HEAD")
      // A build outside a checkout embeds no commit.
      isIgnoreExitValue = true
    }
    set + ("HEAD" to head.standardOutput.asText.get().trim())
  }
}

/** The version a version catalog entry of the build names. */
internal fun Project.catalogVersion(name: String): String =
  extensions
    .getByType(org.gradle.api.artifacts.VersionCatalogsExtension::class.java)
    .named("libs")
    .findVersion(name)
    .get()
    .requiredVersion
