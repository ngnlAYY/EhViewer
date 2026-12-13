package com.hippo.ehviewer.ui.settings

import com.hippo.ehviewer.bridge.screen.DownloadScreenWire
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking
import okio.Path
import okio.Path.Companion.toPath

/**
 * The download location's steps without storage, pickers or dialogs: every Rust answer comes from
 * `download_screen_wire.tsv`, and the sources and dialogs are fakes that record each step.
 */
class DownloadLocationControllerTest {
  private val steps = mutableListOf<String>()
  private var location = ELSEWHERE
  private var default: Path? = DEFAULT
  private var empty = false
  private var legacy = false
  private var granted = true
  private var failing: String? = null
  private var hasPicker = true
  private var answer: (cancelled: () -> Unit) -> Unit = {}

  private fun step(name: String) {
    steps += name
    if (name.substringBefore(' ') == failing) throw IOException(name)
  }

  private val sources =
    object : DownloadLocationSources<String> {
      override val legacyStorage
        get() = legacy

      override fun defaultDirectory() = default

      override fun removeIfEmpty(directory: Path): Boolean {
        steps += "remove $directory"
        return empty
      }

      override fun releasePermissions() {
        steps += "release"
      }

      override suspend fun requestStoragePermission(): Boolean {
        steps += "ask"
        return granted
      }

      override suspend fun treeDirectory(tree: String): Path {
        step("tree $tree")
        return "/storage/$tree".toPath()
      }

      override suspend fun appDirectory(): Path {
        step("app")
        return APP
      }
    }

  private val controller =
    DownloadLocationController(
      call = DownloadScreenWire::nativeCall,
      sources = sources,
      location = { location },
      setLocation = {
        steps += "location $it"
        location = it
      },
      warn = { reset, cancelled ->
        steps += "warn $reset"
        answer(cancelled)
      },
      showCannotGetLocation = { steps += "unavailable" },
      logFailure = { steps += "log ${it.message}" },
    )

  private fun tap() = runBlocking {
    controller.locationTapped {
      steps += "pick"
      hasPicker
    }
  }

  @Test
  fun anEmptyDefaultDirectoryIsRemovedAndThePickerOpens() {
    empty = true
    tap()
    assertEquals(listOf("remove $DEFAULT", "pick"), steps)
  }

  @Test
  fun withoutExternalStorageThePickerOpens() {
    default = null
    tap()
    assertEquals(listOf("pick"), steps)
  }

  @Test
  fun aKeptDefaultDirectoryWarnsAndANewLocationOpensThePicker() {
    tap()
    assertEquals(listOf("remove $DEFAULT", "warn true", "pick"), steps)
  }

  @Test
  fun theResetReleasesThePermissionsAndGoesBackToTheDefault() {
    answer = { cancelled ->
      cancelled()
      throw CancellationException("cancelled")
    }
    assertFailsWith<CancellationException> { tap() }
    assertEquals(listOf("remove $DEFAULT", "warn true", "release", "location $DEFAULT"), steps)
  }

  @Test
  fun atTheDefaultTheWarningOnlyCancels() {
    location = DEFAULT
    answer = { cancelled ->
      cancelled()
      throw CancellationException("cancelled")
    }
    assertFailsWith<CancellationException> { tap() }
    assertEquals(listOf("remove $DEFAULT", "warn false"), steps)
  }

  @Test
  fun withoutAPickerTheLocationIsUnavailable() {
    empty = true
    hasPicker = false
    tap()
    assertEquals(listOf("remove $DEFAULT", "pick", "unavailable"), steps)
  }

  @Test
  fun oldAndroidWithoutAPickerUsesTheAppDirectoryOnceAllowed() {
    empty = true
    hasPicker = false
    legacy = true
    tap()
    assertEquals(listOf("remove $DEFAULT", "pick", "ask", "app", "location $APP"), steps)
  }

  @Test
  fun oldAndroidWithoutStorageAccessOrAWritableAppDirectoryIsUnavailable() {
    empty = true
    hasPicker = false
    legacy = true
    granted = false
    tap()
    failing = "app"
    granted = true
    tap()
    assertEquals(
      listOf(
        "remove $DEFAULT",
        "pick",
        "ask",
        "unavailable",
        "remove $DEFAULT",
        "pick",
        "ask",
        "app",
        "log app",
        "unavailable",
      ),
      steps,
    )
  }

  @Test
  fun aPickedTreeBecomesTheLocationOrIsLoggedAndUnavailable() {
    runBlocking {
      controller.treePicked("Comics")
      controller.treePicked(null)
      failing = "tree"
      controller.treePicked("Broken")
    }
    assertEquals(
      listOf(
        "tree Comics",
        "location /storage/Comics",
        "tree Broken",
        "log tree Broken",
        "unavailable",
      ),
      steps,
    )
  }

  private companion object {
    val DEFAULT = "/sdcard/Android/data/app/files/download".toPath()
    val ELSEWHERE = "/storage/emulated/0/EhViewer".toPath()
    val APP = "/storage/emulated/0/EhViewer".toPath()
  }
}
