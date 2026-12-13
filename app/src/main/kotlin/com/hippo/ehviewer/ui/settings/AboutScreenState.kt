package com.hippo.ehviewer.ui.settings

import android.content.Context
import androidx.compose.runtime.staticCompositionLocalOf
import com.ehviewer.core.files.delete
import com.ehviewer.core.util.withUIContext
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.bridge.screen.AboutScreenAction
import com.hippo.ehviewer.bridge.screen.AboutScreenCall
import com.hippo.ehviewer.bridge.screen.AboutScreenEffect
import com.hippo.ehviewer.bridge.screen.AboutScreenEffectKind
import com.hippo.ehviewer.bridge.screen.AboutScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeAboutScreen
import com.hippo.ehviewer.bridge.screen.planAboutScreen
import com.hippo.ehviewer.download.downloadLocation
import com.hippo.ehviewer.updater.AppUpdater
import com.hippo.ehviewer.updater.Release
import com.hippo.ehviewer.util.AppConfig
import com.hippo.ehviewer.util.ReadableTime
import com.hippo.ehviewer.util.installPackage
import kotlinx.coroutines.CancellationException

/** The library call the about screen's update steps go through; tests provide a wire table. */
internal val LocalAboutScreenCall = staticCompositionLocalOf<AboutScreenCall> { nativeAboutScreen }

/** What the update steps need from Android; tests provide fakes. */
internal interface UpdateSources {
  /** Checks for a release, whatever the interval when [force]; null when the app is up to date. */
  suspend fun check(force: Boolean): Release?

  /** Exports the database next to the downloads. */
  suspend fun backup()

  /** Downloads [release]'s package. */
  suspend fun download(release: Release)

  /** Installs the downloaded package. */
  suspend fun install()
}

/** The app's update steps: GitHub through [AppUpdater], `EhDB`, and [context]'s installer. */
internal class AppUpdateSources(private val context: Context) : UpdateSources {
  private val apk
    get() = AppConfig.tempDir / "update.apk"

  override suspend fun check(force: Boolean) = AppUpdater.checkForUpdate(force)

  override suspend fun backup() {
    val time = ReadableTime.getFilenamableTime()
    EhDB.exportDB(downloadLocation / "$time.db")
  }

  // TODO: Download in the background and show progress in notification
  override suspend fun download(release: Release) =
    AppUpdater.downloadUpdate(release.downloadLink, apk.apply { delete() })

  override suspend fun install() = withUIContext { with(context) { installPackage(apk.toFile()) } }
}

/** The update steps for a context; tests provide fakes. */
internal val LocalUpdateSources =
  staticCompositionLocalOf<(Context) -> UpdateSources> { { AppUpdateSources(it) } }

/**
 * Runs the update steps Rust (`eh_domain::screen::about`) returns for the about screen and the
 * startup check. It decides nothing: each method reports what happened, and each effect does only
 * the part that needs Android.
 *
 * @param confirmUpdate Shows the release and asks whether to download it; throws a cancellation if
 *   not.
 * @param backupEnabled Reads the backup preference once the release is accepted.
 * @param showLatest Shows that the app is up to date.
 * @param showFailed Shows a step's failure.
 */
internal class UpdateController(
  private val call: AboutScreenCall,
  private val sources: UpdateSources,
  private val confirmUpdate: suspend (Release) -> Unit,
  private val backupEnabled: () -> Boolean,
  private val showLatest: () -> Unit,
  private val showFailed: (Throwable) -> Unit,
) {
  /**
   * The check for updates row was clicked. Runs in the row's job, which shows the progress dialog
   * until the steps end; a failed step shows its failure and a dismissed dialog ends them quietly.
   */
  suspend fun checkTapped() {
    try {
      run(send(AboutScreenAction.CHECK_TAPPED))
    } catch (e: CancellationException) {
      throw e
    } catch (e: Throwable) {
      run(send(AboutScreenAction.FAILED), failure = e)
    }
  }

  /** A check found [release]: offers it. Failures reach the caller, which shows them itself. */
  suspend fun offer(release: Release) =
    run(send(AboutScreenAction.CHECK_FINISHED, found = true), release)

  private fun send(action: AboutScreenAction, found: Boolean = false, backup: Boolean = false) =
    planAboutScreen(AboutScreenRequest(action = action, found = found, backup = backup), call)
      .effects

  private suspend fun run(
    effects: List<AboutScreenEffect>,
    release: Release? = null,
    failure: Throwable? = null,
  ) {
    effects.forEach { effect ->
      when (effect.kind) {
        AboutScreenEffectKind.CHECK_FOR_UPDATE -> {
          val found = sources.check(effect.force)
          run(send(AboutScreenAction.CHECK_FINISHED, found = found != null), found)
        }
        AboutScreenEffectKind.CONFIRM_UPDATE -> {
          val offered = checkNotNull(release) { "No release to offer" }
          confirmUpdate(offered)
          run(send(AboutScreenAction.UPDATE_CONFIRMED, backup = backupEnabled()), offered)
        }
        AboutScreenEffectKind.SHOW_LATEST -> showLatest()
        AboutScreenEffectKind.SHOW_FAILED -> showFailed(checkNotNull(failure) { "No failure" })
        AboutScreenEffectKind.BACKUP_DATABASE -> sources.backup()
        AboutScreenEffectKind.DOWNLOAD_UPDATE ->
          sources.download(checkNotNull(release) { "No release to download" })
        AboutScreenEffectKind.INSTALL_UPDATE -> sources.install()
      }
    }
  }
}
