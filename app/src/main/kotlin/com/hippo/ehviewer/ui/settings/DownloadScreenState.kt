package com.hippo.ehviewer.ui.settings

import android.Manifest
import android.content.Context
import android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION
import android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION
import android.net.Uri
import android.os.Environment
import android.provider.DocumentsContract
import androidx.compose.runtime.staticCompositionLocalOf
import com.ehviewer.core.files.isDirectory
import com.ehviewer.core.files.mkdirs
import com.ehviewer.core.files.toOkioPath
import com.ehviewer.core.util.isAtLeastQ
import com.hippo.ehviewer.bridge.screen.DownloadScreenAction
import com.hippo.ehviewer.bridge.screen.DownloadScreenCall
import com.hippo.ehviewer.bridge.screen.DownloadScreenEffect
import com.hippo.ehviewer.bridge.screen.DownloadScreenEffectKind
import com.hippo.ehviewer.bridge.screen.DownloadScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeDownloadScreen
import com.hippo.ehviewer.bridge.screen.planDownloadScreen
import com.hippo.ehviewer.ui.keepNoMediaFileStatus
import com.hippo.ehviewer.util.AppConfig
import com.hippo.ehviewer.util.requestPermission
import okio.Path
import okio.Path.Companion.toOkioPath

private const val URI_FLAGS = FLAG_GRANT_READ_URI_PERMISSION or FLAG_GRANT_WRITE_URI_PERMISSION

/** The library call the download location's steps go through; tests provide a wire table. */
internal val LocalDownloadScreenCall =
  staticCompositionLocalOf<DownloadScreenCall> { nativeDownloadScreen }

/** What the download location's steps need from Android, for picked trees of type [T]. */
internal interface DownloadLocationSources<T : Any> {
  /** Whether Android is older than 10, where the app may ask for storage access instead. */
  val legacyStorage: Boolean

  /** The default download directory, or null without external storage. */
  fun defaultDirectory(): Path?

  /** Removes [directory] if it is empty; whether it was removed. */
  fun removeIfEmpty(directory: Path): Boolean

  /** Releases the persisted document permissions. */
  fun releasePermissions()

  /** Asks for storage access; whether it was granted. */
  suspend fun requestStoragePermission(): Boolean

  /** Takes [tree]'s permission and returns its directory once it proves writable. */
  suspend fun treeDirectory(tree: T): Path

  /** Returns the app directory on external storage, created and proved writable. */
  suspend fun appDirectory(): Path
}

/** The app's steps: [context]'s documents and permissions, and external storage. */
internal class AppDownloadLocationSources(private val context: Context) :
  DownloadLocationSources<Uri> {
  override val legacyStorage
    get() = !isAtLeastQ

  override fun defaultDirectory() = AppConfig.defaultDownloadDir?.toOkioPath()

  override fun removeIfEmpty(directory: Path) = directory.toFile().delete()

  override fun releasePermissions() =
    context.contentResolver.run {
      persistedUriPermissions.forEach { releasePersistableUriPermission(it.uri, URI_FLAGS) }
    }

  override suspend fun requestStoragePermission() =
    with(context) { requestPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) }

  override suspend fun treeDirectory(tree: Uri): Path {
    releasePermissions()
    context.contentResolver.takePersistableUriPermission(tree, URI_FLAGS)
    val path =
      DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
        .toOkioPath()
    check(path.isDirectory) { "$path is not a directory" }
    keepNoMediaFileStatus(path) // Check if the directory is writable
    return path
  }

  override suspend fun appDirectory(): Path {
    val path = Environment.getExternalStorageDirectory().toOkioPath() / AppConfig.APP_DIRNAME
    path.mkdirs()
    check(path.isDirectory) { "$path is not a directory" }
    keepNoMediaFileStatus(path) // Check if the directory is writable
    return path
  }
}

/** The download location's steps for a context; tests provide fakes. */
internal val LocalDownloadLocationSources =
  staticCompositionLocalOf<(Context) -> DownloadLocationSources<Uri>> {
    { AppDownloadLocationSources(it) }
  }

/**
 * Runs the steps Rust (`eh_domain::screen::download`) returns for the download location row. It
 * decides nothing: each method reports what happened, and each effect does only the part that needs
 * Android.
 *
 * @param location Reads the download location.
 * @param setLocation Changes the download location.
 * @param warn Warns that the default directory is not empty, offering a reset when asked. Returns
 *   when a new location is chosen; runs its argument when the other button is clicked, then throws
 *   a cancellation, as a dismissed warning does.
 * @param showCannotGetLocation Says the download location is unavailable.
 * @param logFailure Logs why a directory could not become the location.
 */
internal class DownloadLocationController<T : Any>(
  private val call: DownloadScreenCall,
  private val sources: DownloadLocationSources<T>,
  private val location: () -> Path,
  private val setLocation: (Path) -> Unit,
  private val warn: suspend (reset: Boolean, cancelled: () -> Unit) -> Unit,
  private val showCannotGetLocation: () -> Unit,
  private val logFailure: (Throwable) -> Unit,
) {
  /**
   * The location row was clicked; [pick] opens the system picker and says whether one exists, and
   * [treePicked] gets its answer.
   */
  suspend fun locationTapped(pick: () -> Boolean) {
    // The default directory as the tap found it, which the reset goes back to.
    var default: Path? = null
    suspend fun run(effects: List<DownloadScreenEffect>) {
      effects.forEach { effect ->
        when (effect.kind) {
          DownloadScreenEffectKind.CLEAR_DEFAULT_DIRECTORY -> {
            val found = sources.defaultDirectory()
            default = found
            val kept = found != null && !sources.removeIfEmpty(found)
            run(send(DownloadScreenAction.DEFAULT_DIRECTORY_CLEARED, kept, location() == found))
          }
          DownloadScreenEffectKind.WARN_NOT_EMPTY -> {
            val found = checkNotNull(default) { "No default directory" }
            warn(effect.reset) { cancelled(found) }
            run(send(DownloadScreenAction.NEW_LOCATION_CHOSEN))
          }
          DownloadScreenEffectKind.PICK_DIRECTORY ->
            if (!pick()) {
              run(send(DownloadScreenAction.PICKER_MISSING, legacy = sources.legacyStorage))
            }
          DownloadScreenEffectKind.REQUEST_STORAGE_PERMISSION ->
            run(
              send(
                DownloadScreenAction.PERMISSION_ANSWERED,
                granted = sources.requestStoragePermission(),
              )
            )
          DownloadScreenEffectKind.USE_APP_DIRECTORY ->
            run(send(DownloadScreenAction.APP_DIRECTORY_USED, succeeded = use { appDirectory() }))
          else -> show(effect)
        }
      }
    }
    run(send(DownloadScreenAction.LOCATION_TAPPED))
  }

  /** The picker returned [tree], or null if it was dismissed. */
  suspend fun treePicked(tree: T?) {
    send(DownloadScreenAction.TREE_PICKED, picked = tree != null).forEach { effect ->
      if (effect.kind == DownloadScreenEffectKind.USE_TREE) {
        val picked = checkNotNull(tree) { "No tree" }
        send(DownloadScreenAction.TREE_USED, succeeded = use { treeDirectory(picked) })
          .forEach(::show)
      } else {
        show(effect)
      }
    }
  }

  /**
   * Makes [directory]'s answer the location; whether it worked, as the original's `runCatching`.
   */
  private suspend fun use(directory: suspend DownloadLocationSources<T>.() -> Path): Boolean {
    val failure = runCatching { setLocation(sources.directory()) }.exceptionOrNull()
    failure?.let(logFailure)
    return failure == null
  }

  /** The warning's other button, which runs before the warning closes. */
  private fun cancelled(default: Path) =
    send(DownloadScreenAction.WARNING_CANCELLED, atDefault = location() == default).forEach {
      when (it.kind) {
        DownloadScreenEffectKind.RELEASE_PERMISSIONS -> sources.releasePermissions()
        DownloadScreenEffectKind.USE_DEFAULT_DIRECTORY -> setLocation(default)
        else -> error("Unexpected effect ${it.kind}")
      }
    }

  /** The only effect left outside its step: the location is unavailable. */
  private fun show(effect: DownloadScreenEffect) {
    check(effect.kind == DownloadScreenEffectKind.SHOW_CANNOT_GET_LOCATION) {
      "Unexpected effect ${effect.kind}"
    }
    showCannotGetLocation()
  }

  private fun send(
    action: DownloadScreenAction,
    kept: Boolean = false,
    atDefault: Boolean = false,
    legacy: Boolean = false,
    granted: Boolean = false,
    picked: Boolean = false,
    succeeded: Boolean = false,
  ) =
    planDownloadScreen(
      DownloadScreenRequest(
        action = action,
        kept = kept,
        atDefault = atDefault,
        legacy = legacy,
        granted = granted,
        picked = picked,
        succeeded = succeeded,
      ),
      call,
    )
}
