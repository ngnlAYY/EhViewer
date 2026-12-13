package com.hippo.ehviewer.ui.reader

import com.hippo.ehviewer.bridge.screen.PageActionsAction
import com.hippo.ehviewer.bridge.screen.PageActionsCall
import com.hippo.ehviewer.bridge.screen.PageActionsEffect
import com.hippo.ehviewer.bridge.screen.PageActionsEffectKind
import com.hippo.ehviewer.bridge.screen.PageActionsRequest
import com.hippo.ehviewer.bridge.screen.nativePageActions
import com.hippo.ehviewer.bridge.screen.planPageActions
import moe.tarsin.coroutines.runSuspendCatching

/** What a page's actions say. */
internal sealed interface PageMessage {
  /** The image cannot be saved. */
  data object CannotSave : PageMessage

  /** No app can take the image. */
  data object NoActivity : PageMessage

  /** The image was copied. */
  data object Copied : PageMessage

  /** Storage access was denied. */
  data object PermissionDenied : PageMessage

  /** The image was saved at [path]. */
  data class Saved(val path: String?) : PageMessage
}

/**
 * What a page's actions need from Android, for one page; [U] is where an image goes. Tests provide
 * fakes.
 */
internal interface PageActionSources<U> {
  /** Copies the page to the shared temporary directory; null when it could not. */
  fun provideImage(): U?

  /** Opens the chooser for [image]; false when no app can take it. */
  fun share(image: U, galleryUrl: Boolean): Boolean

  /** Puts [image] on the clipboard. */
  fun copy(image: U)

  /** Asks for storage access. */
  suspend fun requestStoragePermission(): Boolean

  /** The page's file name, or null. */
  fun filename(): String?

  /** Prepares the pictures directory before Android 10. */
  fun preparePicturesDirectory(): Boolean

  /** Adds [filename] to the pictures directory, [pending] until written; null when it could not. */
  fun insert(filename: String, pending: Boolean): U?

  /** Writes the page to [target]. */
  fun write(target: U): Boolean

  /** Removes the added [image]. */
  fun delete(image: U)

  /** Publishes the written [image]. */
  fun publish(image: U)

  /** Opens the document picker for [filename]; null when dismissed. */
  suspend fun pickDocument(filename: String): U?

  /** Where [filename] is in the pictures directory. */
  fun picturesPath(filename: String, scoped: Boolean): String

  /** Where [document] is. */
  fun documentPath(document: U): String?
}

/**
 * Runs the steps Rust (`eh_domain::screen::page_actions`) returns for one page's action. It decides
 * nothing: each step reports what happened, and each effect does only the part that needs Android.
 *
 * @param scoped Whether Android is 10 or later.
 * @param announceCopy Whether Android is older than 13, which says itself that it copied.
 * @param logFailure Logs why saving to a document failed.
 */
internal class PageActionsController<U>(
  private val call: PageActionsCall = nativePageActions,
  private val sources: PageActionSources<U>,
  private val show: suspend (PageMessage) -> Unit,
  private val scoped: Boolean,
  private val announceCopy: Boolean,
  private val logFailure: (Throwable) -> Unit,
) {
  /** The share item; [gallery] says whether the page belongs to a gallery. */
  suspend fun share(gallery: Boolean) {
    var image: U? = null
    run(PageActionsRequest(action = PageActionsAction.SHARE_TAPPED)) { effect ->
      when (effect.kind) {
        PageActionsEffectKind.PROVIDE_IMAGE -> {
          image = sources.provideImage()
          PageActionsRequest(
            action = PageActionsAction.SHARE_IMAGE_PROVIDED,
            provided = image != null,
            gallery = gallery,
          )
        }
        PageActionsEffectKind.SHARE ->
          PageActionsRequest(action = PageActionsAction.CHOOSER_MISSING).takeUnless {
            sources.share(checkNotNull(image), effect.galleryUrl)
          }
        else -> shown(effect)
      }
    }
  }

  /** The copy item. */
  suspend fun copy() {
    var image: U? = null
    run(PageActionsRequest(action = PageActionsAction.COPY_TAPPED)) { effect ->
      when (effect.kind) {
        PageActionsEffectKind.PROVIDE_IMAGE -> {
          image = sources.provideImage()
          PageActionsRequest(
            action = PageActionsAction.COPY_IMAGE_PROVIDED,
            provided = image != null,
            announce = announceCopy,
          )
        }
        PageActionsEffectKind.COPY_TO_CLIPBOARD -> {
          sources.copy(checkNotNull(image))
          null
        }
        else -> shown(effect)
      }
    }
  }

  /** The save item. */
  suspend fun save() {
    var filename: String? = null
    var image: U? = null
    run(PageActionsRequest(action = PageActionsAction.SAVE_TAPPED, scoped = scoped)) { effect ->
      when (effect.kind) {
        PageActionsEffectKind.REQUEST_STORAGE_PERMISSION ->
          PageActionsRequest(
            action = PageActionsAction.PERMISSION_ANSWERED,
            granted = sources.requestStoragePermission(),
          )
        PageActionsEffectKind.NAME_IMAGE -> {
          filename = sources.filename()
          PageActionsRequest(
            action = PageActionsAction.IMAGE_NAMED,
            named = filename != null,
            scoped = scoped,
          )
        }
        PageActionsEffectKind.PREPARE_PICTURES_DIRECTORY ->
          PageActionsRequest(
            action = PageActionsAction.PICTURES_DIRECTORY_PREPARED,
            ready = sources.preparePicturesDirectory(),
          )
        PageActionsEffectKind.INSERT_IMAGE -> {
          image = sources.insert(checkNotNull(filename), effect.pending)
          PageActionsRequest(
            action = PageActionsAction.IMAGE_INSERTED,
            inserted = image != null,
            scoped = scoped,
          )
        }
        PageActionsEffectKind.WRITE_IMAGE ->
          PageActionsRequest(
            action = PageActionsAction.IMAGE_WRITTEN,
            written = sources.write(checkNotNull(image)),
            scoped = scoped,
          )
        PageActionsEffectKind.DELETE_IMAGE -> {
          sources.delete(checkNotNull(image))
          null
        }
        PageActionsEffectKind.PUBLISH_IMAGE -> {
          sources.publish(checkNotNull(image))
          null
        }
        PageActionsEffectKind.SHOW_SAVED -> {
          show(PageMessage.Saved(sources.picturesPath(checkNotNull(filename), scoped)))
          null
        }
        else -> shown(effect)
      }
    }
  }

  /** The save-to item. */
  suspend fun saveTo() {
    var filename: String? = null
    var document: U? = null
    run(PageActionsRequest(action = PageActionsAction.SAVE_TO_TAPPED)) { effect ->
      when (effect.kind) {
        PageActionsEffectKind.NAME_IMAGE -> {
          filename = sources.filename()
          PageActionsRequest(action = PageActionsAction.DOCUMENT_NAMED, named = filename != null)
        }
        PageActionsEffectKind.PICK_DOCUMENT ->
          failing { sources.pickDocument(checkNotNull(filename)) }
            .fold(
              { picked ->
                document = picked
                PageActionsRequest(
                  action = PageActionsAction.DOCUMENT_PICKED,
                  picked = picked != null,
                )
              },
              { PageActionsRequest(action = PageActionsAction.SAVE_TO_FAILED) },
            )
        PageActionsEffectKind.WRITE_DOCUMENT ->
          failing { sources.write(checkNotNull(document)) }
            .fold({ null }, { PageActionsRequest(action = PageActionsAction.SAVE_TO_FAILED) })
        PageActionsEffectKind.SHOW_SAVED -> {
          show(PageMessage.Saved(sources.documentPath(checkNotNull(document))))
          null
        }
        else -> shown(effect)
      }
    }
  }

  /** Runs [block], logging a failure other than a cancellation. */
  private suspend inline fun <T> failing(block: () -> T) =
    runSuspendCatching(block).onFailure(logFailure)

  /** Shows a message effect; any other effect is not this action's. */
  private suspend fun shown(effect: PageActionsEffect): PageActionsRequest? {
    show(
      when (effect.kind) {
        PageActionsEffectKind.SHOW_CANNOT_SAVE -> PageMessage.CannotSave
        PageActionsEffectKind.SHOW_NO_ACTIVITY -> PageMessage.NoActivity
        PageActionsEffectKind.SHOW_COPIED -> PageMessage.Copied
        PageActionsEffectKind.SHOW_PERMISSION_DENIED -> PageMessage.PermissionDenied
        else -> error("Unexpected effect ${effect.kind}")
      }
    )
    return null
  }

  /**
   * Plans [first] and runs its effects in order, until one reports what happened; that report is
   * planned next, and the rest of its plan is dropped, as a failed step ended the original's.
   */
  private suspend fun run(
    first: PageActionsRequest,
    step: suspend (PageActionsEffect) -> PageActionsRequest?,
  ) {
    var request: PageActionsRequest? = first
    while (request != null) {
      val current = request
      request = null
      for (effect in planPageActions(current, call)) {
        request = step(effect)
        if (request != null) break
      }
    }
  }
}
