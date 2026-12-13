package com.hippo.ehviewer.ui.reader

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import android.webkit.MimeTypeMap
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.SnackbarHostState
import androidx.core.content.FileProvider
import com.ehviewer.core.files.toOkioPath
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.GalleryInfo
import com.ehviewer.core.util.isAtLeastQ
import com.ehviewer.core.util.isAtLeastT
import com.ehviewer.core.util.logcat
import com.hippo.ehviewer.BuildConfig.APPLICATION_ID
import com.hippo.ehviewer.client.EhUrl
import com.hippo.ehviewer.gallery.Page
import com.hippo.ehviewer.gallery.PageLoader
import com.hippo.ehviewer.util.AppConfig
import com.hippo.ehviewer.util.FileUtils
import com.hippo.ehviewer.util.awaitActivityResult
import com.hippo.ehviewer.util.displayPath
import com.hippo.ehviewer.util.requestPermission
import java.io.File
import kotlin.time.Clock
import moe.tarsin.snackbar
import moe.tarsin.string
import splitties.systemservices.clipboardManager

context(loader: PageLoader, ctx: Context)
private fun provideImage(index: Int): Uri? {
  val dir = AppConfig.externalTempDir ?: return null
  val name = loader.getImageFilename(index) ?: return null
  val file = (dir / name).takeIf { loader.save(index, it) } ?: return null
  return FileProvider.getUriForFile(ctx, "$APPLICATION_ID.fileprovider", file.toFile())
}

private fun mimeTypeOf(filename: String?) =
  MimeTypeMap.getSingleton().getMimeTypeFromExtension(FileUtils.getExtensionFromFilename(filename))
    ?: "image/jpeg"

/** The pictures directory before Android 10. */
private val legacyPicturesDirectory
  get() =
    File(
      Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES),
      AppConfig.APP_DIRNAME,
    )

/** A page's actions on Android, moved unchanged from the original's functions. */
private class AppPageActionSources(
  private val ctx: Context,
  private val loader: PageLoader,
  private val page: Page,
  private val info: GalleryInfo?,
) : PageActionSources<Uri> {
  override fun provideImage() = with(loader) { with(ctx) { provideImage(page.index) } }

  override fun share(image: Uri, galleryUrl: Boolean): Boolean {
    val intent =
      Intent(Intent.ACTION_SEND).apply {
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        putExtra(Intent.EXTRA_STREAM, image)
        if (galleryUrl) {
          info?.apply { putExtra(Intent.EXTRA_TEXT, EhUrl.getGalleryDetailUrl(gid, token)) }
        }
        setDataAndType(image, mimeTypeOf(image.path))
      }
    return try {
      ctx.startActivity(Intent.createChooser(intent, ctx.getString(R.string.share_image)))
      true
    } catch (_: ActivityNotFoundException) {
      false
    }
  }

  override fun copy(image: Uri) {
    clipboardManager.setPrimaryClip(ClipData.newUri(ctx.contentResolver, "ehviewer", image))
  }

  override suspend fun requestStoragePermission() =
    with(ctx) { requestPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) }

  override fun filename() = loader.getImageFilename(page.index)

  override fun preparePicturesDirectory() = FileUtils.ensureDirectory(legacyPicturesDirectory)

  override fun insert(filename: String, pending: Boolean): Uri? {
    val values = ContentValues()
    values.put(MediaStore.MediaColumns.DISPLAY_NAME, filename)
    values.put(MediaStore.MediaColumns.DATE_ADDED, Clock.System.now().epochSeconds)
    values.put(MediaStore.MediaColumns.MIME_TYPE, mimeTypeOf(filename))
    if (pending) {
      values.put(MediaStore.MediaColumns.RELATIVE_PATH, SCOPED_PICTURES)
      values.put(MediaStore.MediaColumns.IS_PENDING, 1)
    } else {
      values.put(MediaStore.MediaColumns.DATA, picturesPath(filename, scoped = false))
    }
    return ctx.contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
  }

  override fun write(target: Uri) = loader.save(page.index, target.toOkioPath())

  override fun delete(image: Uri) {
    try {
      ctx.contentResolver.delete(image, null, null)
    } catch (e: Exception) {
      logcat("SavePage", e)
    }
  }

  override fun publish(image: Uri) {
    val contentValues = ContentValues()
    contentValues.put(MediaStore.MediaColumns.IS_PENDING, 0)
    ctx.contentResolver.update(image, contentValues, null, null)
  }

  override suspend fun pickDocument(filename: String) =
    with(ctx) {
      awaitActivityResult(ActivityResultContracts.CreateDocument(mimeTypeOf(filename)), filename)
    }

  override fun picturesPath(filename: String, scoped: Boolean): String {
    val directory = if (scoped) SCOPED_PICTURES else legacyPicturesDirectory.toString()
    return directory + File.separator + filename
  }

  override fun documentPath(document: Uri) = document.displayPath

  private companion object {
    val SCOPED_PICTURES = Environment.DIRECTORY_PICTURES + File.separator + AppConfig.APP_DIRNAME
  }
}

context(_: SnackbarHostState, ctx: Context, loader: PageLoader)
private fun pageActions(page: Page, info: GalleryInfo? = null) =
  PageActionsController(
    sources = AppPageActionSources(ctx, loader, page, info),
    show = { message ->
      snackbar(
        when (message) {
          PageMessage.CannotSave -> string(R.string.error_cant_save_image)
          PageMessage.NoActivity -> string(R.string.error_cant_find_activity)
          PageMessage.Copied -> string(R.string.copied_to_clipboard)
          PageMessage.PermissionDenied -> string(R.string.permission_denied)
          is PageMessage.Saved -> string(R.string.image_saved, message.path)
        }
      )
    },
    scoped = isAtLeastQ,
    announceCopy = !isAtLeastT,
    logFailure = { it.logcat(it) },
  )

context(_: SnackbarHostState, ctx: Context, _: PageLoader)
suspend fun shareImage(page: Page, info: GalleryInfo? = null) =
  pageActions(page, info).share(gallery = info != null)

context(_: SnackbarHostState, ctx: Context, _: PageLoader)
suspend fun copy(page: Page) = pageActions(page).copy()

context(_: SnackbarHostState, ctx: Context, loader: PageLoader)
suspend fun save(page: Page) = pageActions(page).save()

context(_: SnackbarHostState, _: Context, loader: PageLoader)
suspend fun saveTo(page: Page) = pageActions(page).saveTo()
