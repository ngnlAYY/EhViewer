package com.hippo.ehviewer

import android.app.Application
import android.os.Build
import androidx.test.core.app.ApplicationProvider
import org.junit.rules.TestWatcher
import org.junit.runner.Description
import org.robolectric.annotation.GraphicsMode
import org.robolectric.config.ConfigurationRegistry
import splitties.init.injectAsAppCtx

/** The SDK every Robolectric test that reaches Rust runs on. */
internal const val HOST_RUST_SDK = 36

/**
 * Gives a Robolectric test the application context the app's objects read (`appCtx`), which App
 * Startup sets on a device, and loads the host build of the library that `linkHostRustLibrary` puts
 * on `java.library.path`, as `EhApplication` loads it on a device. With both, `Settings`, the
 * cookie store and the session reach Rust.
 *
 * The JVM lets only one class loader load the library, and Robolectric gives each configuration a
 * sandbox with its own class loader. So every test that reaches Rust runs on SDK [HOST_RUST_SDK]
 * with native graphics, in one shared sandbox, and the rule fails a test that does not.
 */
internal class HostAppContext : TestWatcher() {
  override fun starting(description: Description) {
    checkHostRustSandbox(description.displayName)
    System.loadLibrary("ehviewer")
    ApplicationProvider.getApplicationContext<Application>().injectAsAppCtx()
  }
}

/** Fails unless the running sandbox is the one tests that reach Rust share. */
internal fun checkHostRustSandbox(test: String) {
  val graphics = ConfigurationRegistry.get(GraphicsMode.Mode::class.java)
  check(Build.VERSION.SDK_INT == HOST_RUST_SDK && graphics == GraphicsMode.Mode.NATIVE) {
    "$test reaches Rust on SDK ${Build.VERSION.SDK_INT} with $graphics graphics; such tests share " +
      "one sandbox (SDK $HOST_RUST_SDK, native graphics), as one class loader loads the library"
  }
}
