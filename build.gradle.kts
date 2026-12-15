// The Gradle build of the application: the shared Compose UI (shared) over the Rust
// core, and the Android application (android). Plugins are applied by the modules.
plugins {
  id("org.jetbrains.kotlin.plugin.atomicfu") version "2.4.0" apply false
  id("com.android.library") version "9.2.1" apply false
  alias(libs.plugins.android.application) apply false
  alias(libs.plugins.android.kmp.library) apply false
  alias(libs.plugins.kotlin.multiplatform) apply false
  alias(libs.plugins.kotlin.android) apply false
  alias(libs.plugins.kotlin.compose) apply false
  alias(libs.plugins.compose.multiplatform) apply false
  alias(libs.plugins.gobley.cargo) apply false
  alias(libs.plugins.gobley.uniffi) apply false
  alias(libs.plugins.gobley.rust) apply false
}
