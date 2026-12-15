// The Gradle build of the application: the shared Compose UI (shared) over the Rust
// core, and the Android application (android). Plugins are applied by the modules; the
// repository's own build plugins come from build-logic.
plugins {
  alias(libs.plugins.android.application) apply false
  alias(libs.plugins.android.kmp.library) apply false
  alias(libs.plugins.kotlin.multiplatform) apply false
  alias(libs.plugins.kotlin.compose) apply false
  alias(libs.plugins.kotlin.atomicfu) apply false
  alias(libs.plugins.compose.multiplatform) apply false
  id("ehviewer.rust-jni-libs") apply false
  id("ehviewer.uniffi-bindings") apply false
  id("ehviewer.kotlin-quality")
  alias(libs.plugins.roborazzi) apply false
}
