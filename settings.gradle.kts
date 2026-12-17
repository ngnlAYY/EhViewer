pluginManagement {
  includeBuild("gradle/build-logic")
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
      forRepository { maven { url = uri(settingsDir.resolve("client/android/maven")) } }
      filter { includeGroup("org.rustls") }
    }
    google()
    mavenCentral()
  }
}

rootProject.name = "EhViewer"

include(":shared", ":android")

project(":shared").projectDir = file("client/shared")

project(":android").projectDir = file("client/android")
