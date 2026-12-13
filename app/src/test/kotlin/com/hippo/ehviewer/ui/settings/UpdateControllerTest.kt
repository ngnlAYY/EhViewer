package com.hippo.ehviewer.ui.settings

import com.hippo.ehviewer.bridge.screen.AboutScreenWire
import com.hippo.ehviewer.updater.Release
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking

/**
 * The update steps without the dialog or the network: every Rust answer comes from
 * `about_screen_wire.tsv`, and the sources and dialog are fakes that record each step.
 */
class UpdateControllerTest {
  private val steps = mutableListOf<String>()
  private var found: Release? = RELEASE
  private var failing: String? = null
  private var confirm: suspend (Release) -> Unit = {}
  private var backup = false

  private fun step(name: String) {
    steps += name
    if (name.substringBefore(' ') == failing) throw IOException(name)
  }

  private val sources =
    object : UpdateSources {
      override suspend fun check(force: Boolean): Release? {
        step("check $force")
        return found
      }

      override suspend fun backup() = step("backup")

      override suspend fun download(release: Release) = step("download ${release.version}")

      override suspend fun install() = step("install")
    }

  private val controller =
    UpdateController(
      call = AboutScreenWire::nativeCall,
      sources = sources,
      confirmUpdate = {
        steps += "confirm ${it.version}"
        confirm(it)
      },
      backupEnabled = { backup },
      showLatest = { steps += "latest" },
      showFailed = { steps += "failed ${it.message}" },
    )

  private fun checkTapped() = runBlocking { controller.checkTapped() }

  @Test
  fun aFoundReleaseIsOfferedDownloadedAndInstalled() {
    checkTapped()
    assertEquals(listOf("check true", "confirm 1.15.0", "download 1.15.0", "install"), steps)
  }

  @Test
  fun theBackupPreferenceBacksTheDatabaseUpFirst() {
    backup = true
    checkTapped()
    assertEquals(
      listOf("check true", "confirm 1.15.0", "backup", "download 1.15.0", "install"),
      steps,
    )
  }

  @Test
  fun withoutAReleaseTheAppIsUpToDate() {
    found = null
    checkTapped()
    assertEquals(listOf("check true", "latest"), steps)
  }

  @Test
  fun aFailedCheckShowsItsFailure() {
    failing = "check"
    checkTapped()
    assertEquals(listOf("check true", "failed check true"), steps)
  }

  @Test
  fun aFailedDownloadShowsItsFailureAndInstallsNothing() {
    failing = "download"
    checkTapped()
    assertEquals(
      listOf("check true", "confirm 1.15.0", "download 1.15.0", "failed download 1.15.0"),
      steps,
    )
  }

  @Test
  fun aDismissedDialogEndsTheStepsQuietly() {
    confirm = { throw CancellationException("dismissed") }
    assertFailsWith<CancellationException> { checkTapped() }
    assertEquals(listOf("check true", "confirm 1.15.0"), steps)
  }

  @Test
  fun anOfferLeavesItsFailuresToTheCaller() {
    failing = "install"
    assertFailsWith<IOException> { runBlocking { controller.offer(RELEASE) } }
    assertEquals(listOf("confirm 1.15.0", "download 1.15.0", "install"), steps)
  }

  private companion object {
    val RELEASE = Release("1.15.0", "Faster gallery list.", "https://example.invalid/EhViewer.apk")
  }
}
