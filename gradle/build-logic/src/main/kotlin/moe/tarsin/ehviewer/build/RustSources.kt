package moe.tarsin.ehviewer.build

import org.gradle.api.Project
import org.gradle.api.file.ConfigurableFileTree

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
      "**/build/**",
      "**/tests.rs",
      "**/tests/**",
      "**/test_data/**",
      "**/README.md",
      "**/fixtures/**",
    )
  }

/** The version a version catalog entry of the build names. */
internal fun Project.catalogVersion(name: String): String =
  extensions
    .getByType(org.gradle.api.artifacts.VersionCatalogsExtension::class.java)
    .named("libs")
    .findVersion(name)
    .get()
    .requiredVersion
