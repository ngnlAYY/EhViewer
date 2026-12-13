package com.hippo.ehviewer

import android.app.Application
import kotlin.test.assertFailsWith
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * A test in another sandbox would load the library in a second class loader, which the JVM refuses,
 * so [HostAppContext] fails it first with a message that says why. This one never loads it.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.LEGACY)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class HostRustSandboxTest {
  @Test
  fun anotherSandboxIsRefusedBeforeItLoadsTheLibrary() {
    assertFailsWith<IllegalStateException> { checkHostRustSandbox("legacy graphics") }
  }

  @Test
  @Config(sdk = [35])
  fun anotherSdkIsRefusedBeforeItLoadsTheLibrary() {
    assertFailsWith<IllegalStateException> { checkHostRustSandbox("SDK 35") }
  }
}
