package com.hippo.ehviewer.ui.settings

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import com.ehviewer.core.i18n.R
import com.hippo.ehviewer.HOST_RUST_SDK
import com.hippo.ehviewer.HostAppContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.hippo.ehviewer.ui.tools.LocalGlobalDialogState
import com.hippo.ehviewer.updater.Release
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/about"

/**
 * Screenshot gate for [AboutScreen] and the new version dialog it shares with the startup check
 * ([showNewVersion]) (ADR 0009: render-only refactors keep pixels and interactions), rendered by
 * [ScreenshotHost].
 *
 * The baselines were recorded before the screen's state moved to Rust. The build facts come from a
 * fixed [AboutBuildInfo], as each commit changes the real ones. The original checks for updates on
 * GitHub, which no host test may reach, so the dialog renders from [showNewVersion] with a made-up
 * release and is only dismissed. The update preferences are written before and put back after each
 * test.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [HOST_RUST_SDK], application = Application::class)
class AboutScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule
  internal val rules: RuleChain =
    RuleChain.outerRule(HostAppContext()).around(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  private var saved = Triple(false, false, 0)

  @Before
  fun saveSettings() {
    saved =
      Triple(
        Settings.backupBeforeUpdate.value,
        Settings.useCIUpdateChannel.value,
        Settings.updateIntervalDays.value,
      )
  }

  @After fun restore() = runBlocking { writeSettings(saved.first, saved.second, saved.third) }

  private suspend fun writeSettings(backup: Boolean, ciChannel: Boolean, intervalDays: Int) =
    Settings.withMutableSnapshot {
      it[Settings.backupBeforeUpdate] = backup
      it[Settings.useCIUpdateChannel] = ciChannel
      it[Settings.updateIntervalDays] = intervalDays
    }

  private fun showScreen(
    backup: Boolean = false,
    ciChannel: Boolean = true,
    intervalDays: Int = 7,
  ) {
    runBlocking { writeSettings(backup, ciChannel, intervalDays) }
    host.show(LocalAboutBuildInfo provides BUILD_INFO) { AboutScreen(EmptyDestinationsNavigator) }
  }

  private fun showNewVersionDialog() {
    host.show {
      val context = LocalContext.current
      val dialogState = LocalGlobalDialogState.current
      LaunchedEffect(Unit) { with(context) { with(dialogState) { showNewVersion(RELEASE) } } }
    }
  }

  private fun text(id: Int) = composeRule.activity.getString(id)

  @Test
  @Config(qualifiers = COMPACT)
  fun compactTop() {
    showScreen()
    host.capture("compact_top")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBackupMonthly() {
    showScreen(backup = true, ciChannel = false, intervalDays = 30)
    host.capture("compact_backup_monthly")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expanded() {
    showScreen()
    host.capture("expanded")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedEnd() {
    showScreen()
    composeRule.onNodeWithText(text(R.string.settings_about_check_for_updates)).performScrollTo()
    host.capture("expanded_end")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNewVersion() {
    showNewVersionDialog()
    host.capture("compact_new_version")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun aDismissedNewVersionClosesTheDialog() {
    showNewVersionDialog()
    composeRule.onNodeWithText(text(android.R.string.cancel)).performClick()
    composeRule.waitForIdle()
    composeRule.onNodeWithText(text(R.string.new_version_available)).assertDoesNotExist()
  }

  private companion object {
    val BUILD_INFO =
      AboutBuildInfo(
        repoName = "example/EhViewer",
        versionName = "1.15.0-SNAPSHOT",
        commitSha = "0123abc",
        commitTime = "2026-01-02 03:04",
      )
    val RELEASE =
      Release(
        version = "1.15.0",
        changelog = "Faster gallery list.\nFixed a crash in the reader.",
        downloadLink = "https://example.invalid/EhViewer.apk",
      )
  }
}
