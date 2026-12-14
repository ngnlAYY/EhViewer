pluginManagement {
  repositories {
    google()
    mavenCentral()
    gradlePluginPortal()
  }
}

dependencyResolutionManagement {
  repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
  repositories {
    // The rustls-platform-verifier component: a hash-pinned artifact in this repository.
    exclusiveContent {
      forRepository { maven { url = uri(settingsDir.resolve("maven")) } }
      filter { includeGroup("org.rustls") }
    }
    google()
    mavenCentral()
  }
}

rootProject.name = "EhViewerRustBootstrap"
