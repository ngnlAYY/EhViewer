package com.hippo.ehviewer

import android.app.Application
import androidx.test.core.app.ApplicationProvider
import org.junit.rules.TestWatcher
import org.junit.runner.Description
import splitties.init.injectAsAppCtx

/**
 * Gives a Robolectric test the application context the app's objects read (`appCtx`), which App
 * Startup sets on a device. With it, `Settings` reaches Rust through the host build of the library
 * that `linkHostRustLibrary` puts on `java.library.path`.
 */
internal class HostAppContext : TestWatcher() {
  override fun starting(description: Description) {
    ApplicationProvider.getApplicationContext<Application>().injectAsAppCtx()
  }
}
