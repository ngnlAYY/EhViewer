package com.hippo.ehviewer.ui.settings

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.staticCompositionLocalOf
import com.ehviewer.core.files.toOkioPath
import com.hippo.ehviewer.BuildConfig
import com.hippo.ehviewer.EhDB
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.screen.AdvancedScreenAction
import com.hippo.ehviewer.bridge.screen.AdvancedScreenCall
import com.hippo.ehviewer.bridge.screen.AdvancedScreenEffect
import com.hippo.ehviewer.bridge.screen.AdvancedScreenEffectKind
import com.hippo.ehviewer.bridge.screen.AdvancedScreenPlan
import com.hippo.ehviewer.bridge.screen.AdvancedScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeAdvancedScreen
import com.hippo.ehviewer.bridge.screen.planAdvancedScreen
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.data.FavListUrlBuilder
import com.hippo.ehviewer.client.parser.FavParserResult
import com.hippo.ehviewer.util.AppConfig
import com.hippo.ehviewer.util.CrashHandler
import com.hippo.ehviewer.util.ReadableTime
import java.io.File
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay

/** The library call the advanced screen's steps go through; tests provide a wire table. */
internal val LocalAdvancedScreenCall =
  staticCompositionLocalOf<AdvancedScreenCall> { nativeAdvancedScreen }

/** A loaded favourites page: its galleries, the per-slot counts and whether another follows. */
internal data class FavoritesPage(val count: Int, val counts: List<Int>, val hasNext: Boolean)

/** One favourites backup's pages; tests provide fakes. */
internal interface FavoritesBackup {
  /** Loads the first page, or the page after the loaded one when [next]. */
  suspend fun load(next: Boolean): FavoritesPage

  /** Stores the loaded page's galleries as local favourites. */
  suspend fun store()
}

/** What the advanced screen's steps need from Android, for documents of type [D]. */
internal interface AdvancedSources<D : Any> {
  /** Writes the parse errors, crash logs and logcat to [document] as a zip. */
  suspend fun dumpLog(document: D)

  /** Exports the database to [document]. */
  suspend fun exportDatabase(document: D)

  /** Imports the database [document] holds. */
  suspend fun importDatabase(document: D)

  /** A new backup of the cloud favourites. */
  fun favoritesBackup(): FavoritesBackup

  /** Waits the download delay. */
  suspend fun downloadDelay()
}

/** The app's cloud favourites through [EhEngine], stored in `EhDB`. */
private class AppFavoritesBackup : FavoritesBackup {
  private val builder = FavListUrlBuilder()
  private var loaded: FavParserResult? = null

  override suspend fun load(next: Boolean): FavoritesPage {
    if (next) builder.setIndex(checkNotNull(loaded) { "No page loaded" }.next, true)
    val result = EhEngine.getFavorites(builder.build())
    loaded = result
    return FavoritesPage(result.galleryInfoList.size, result.countArray, result.next != null)
  }

  override suspend fun store() =
    EhDB.putLocalFavorites(checkNotNull(loaded) { "No page loaded" }.galleryInfoList)
}

/** The app's steps: [context]'s documents, `EhDB` and the cloud favourites. */
internal class AppAdvancedSources(private val context: Context) : AdvancedSources<Uri> {
  override suspend fun dumpLog(document: Uri): Unit =
    with(context) {
      grantUriPermission(
        BuildConfig.APPLICATION_ID,
        document,
        Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
      )
      contentResolver.openOutputStream(document)?.use { outputStream ->
        val files = ArrayList<File>()
        AppConfig.externalParseErrorDir?.listFiles()?.let { files.addAll(it) }
        AppConfig.externalCrashDir?.listFiles()?.let { files.addAll(it) }
        ZipOutputStream(outputStream).use { zipOs ->
          files.forEach { file ->
            if (!file.isFile) return@forEach
            val entry = ZipEntry(file.name)
            zipOs.putNextEntry(entry)
            file.inputStream().use { it.copyTo(zipOs) }
          }
          val logcatEntry = ZipEntry("logcat-" + ReadableTime.getFilenamableTime() + ".txt")
          zipOs.putNextEntry(logcatEntry)
          CrashHandler.collectInfo(zipOs.writer())
          Runtime.getRuntime().exec("logcat -d").inputStream.use { it.copyTo(zipOs) }
        }
      }
    }

  override suspend fun exportDatabase(document: Uri) {
    context.grantUriPermission(
      BuildConfig.APPLICATION_ID,
      document,
      Intent.FLAG_GRANT_READ_URI_PERMISSION,
    )
    EhDB.exportDB(document.toOkioPath())
  }

  override suspend fun importDatabase(document: Uri) {
    context.grantUriPermission(
      BuildConfig.APPLICATION_ID,
      document,
      Intent.FLAG_GRANT_READ_URI_PERMISSION,
    )
    EhDB.importDB(document.toOkioPath())
  }

  override fun favoritesBackup(): FavoritesBackup = AppFavoritesBackup()

  override suspend fun downloadDelay() = delay(Settings.downloadDelay.value.toLong())
}

/** The advanced screen's steps for a context; tests provide fakes. */
internal val LocalAdvancedSources =
  staticCompositionLocalOf<(Context) -> AdvancedSources<Uri>> { { AppAdvancedSources(it) } }

/**
 * Runs the steps Rust (`eh_domain::screen::advanced`) returns for the advanced screen. It decides
 * nothing: each method reports what happened, and each effect does only the part that needs
 * Android.
 *
 * @param show Shows a message effect; the log dump's and the export's carry their document.
 * @param logFailure Logs a step's failure before its message shows.
 */
internal class AdvancedController<D : Any>(
  private val call: AdvancedScreenCall,
  private val sources: AdvancedSources<D>,
  private val show: (AdvancedScreenEffect, D?) -> Unit,
  private val logFailure: (Throwable) -> Unit,
) {
  /** The log dump's picker returned [document], or null if it was dismissed. */
  suspend fun logPicked(document: D?) =
    run(send(AdvancedScreenAction.LOG_PICKED, picked = document != null), document)

  /** The export's picker returned [document], or null. */
  suspend fun exportPicked(document: D?) =
    run(send(AdvancedScreenAction.EXPORT_PICKED, picked = document != null), document)

  /** The import's picker returned [document], or null. */
  suspend fun importPicked(document: D?) =
    run(send(AdvancedScreenAction.IMPORT_PICKED, picked = document != null), document)

  /**
   * The favourites backup row was clicked. A failed step shows its failure; a cancellation ends the
   * backup quietly.
   */
  suspend fun backupTapped() {
    val backup = sources.favoritesBackup()
    try {
      var plan = send(AdvancedScreenAction.BACKUP_TAPPED)
      while (true) {
        var page: FavoritesPage? = null
        plan.effects.forEach { effect ->
          when (effect.kind) {
            AdvancedScreenEffectKind.LOAD_FAVORITES -> page = backup.load(next = false)
            AdvancedScreenEffectKind.LOAD_NEXT_FAVORITES -> page = backup.load(next = true)
            AdvancedScreenEffectKind.STORE_FAVORITES -> backup.store()
            AdvancedScreenEffectKind.WAIT_DOWNLOAD_DELAY -> sources.downloadDelay()
            else -> show(effect, null)
          }
        }
        val loaded = page ?: return
        plan =
          send(
            AdvancedScreenAction.FAVORITES_LOADED,
            state = plan.state,
            count = loaded.count,
            counts = loaded.counts,
            hasNext = loaded.hasNext,
          )
      }
    } catch (e: CancellationException) {
      throw e
    } catch (e: Throwable) {
      logFailure(e)
      send(AdvancedScreenAction.BACKUP_FAILED).effects.forEach { show(it, null) }
    }
  }

  private fun send(
    action: AdvancedScreenAction,
    state: ByteArray? = null,
    picked: Boolean = false,
    succeeded: Boolean = false,
    count: Int? = null,
    counts: List<Int> = emptyList(),
    hasNext: Boolean = false,
  ): AdvancedScreenPlan =
    planAdvancedScreen(
      AdvancedScreenRequest(
        state = state,
        action = action,
        picked = picked,
        succeeded = succeeded,
        count = count,
        counts = counts,
        hasNext = hasNext,
      ),
      call,
    )

  private suspend fun run(plan: AdvancedScreenPlan, document: D?) {
    plan.effects.forEach { effect ->
      when (effect.kind) {
        AdvancedScreenEffectKind.DUMP_LOG ->
          ended(AdvancedScreenAction.LOG_DUMPED, document, sources::dumpLog)
        AdvancedScreenEffectKind.EXPORT_DATABASE ->
          ended(AdvancedScreenAction.EXPORTED, document, sources::exportDatabase)
        AdvancedScreenEffectKind.IMPORT_DATABASE ->
          ended(AdvancedScreenAction.IMPORTED, document, sources::importDatabase)
        else -> show(effect, document)
      }
    }
  }

  /** Runs [step] on [document] and reports whether it worked, as the original's `runCatching`. */
  private suspend fun ended(
    action: AdvancedScreenAction,
    document: D?,
    step: suspend (D) -> Unit,
  ) {
    val picked = checkNotNull(document) { "No document" }
    val failure = runCatching { step(picked) }.exceptionOrNull()
    failure?.let(logFailure)
    run(send(action, succeeded = failure == null), document)
  }
}
