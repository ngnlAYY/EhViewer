package com.hippo.ehviewer

import android.app.Application
import kotlin.test.assertEquals
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Robolectric tests reach Rust as the app does: `Settings` reads and writes its DataStore file
 * through the host build of the library. Each test writes what it reads, because `Settings` and
 * Rust's cache outlive a test in the same sandbox, which every test that reaches Rust shares.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class HostRustLibraryTest {
  @get:Rule internal val appContext = HostAppContext()

  private fun write(delay: Int) = runBlocking {
    Settings.withMutableSnapshot { it[Settings.securityDelay] = delay }
  }

  @Test
  fun settingsWriteAndReadThroughRust() {
    write(3)
    assertEquals(3, Settings.securityDelay.value)
    write(0)
    assertEquals(0, Settings.securityDelay.value)
  }

  @Test
  fun aLaterTestStillWritesAndReads() {
    write(7)
    assertEquals(7, Settings.securityDelay.value)
    write(0)
  }
}
