package com.hippo.ehviewer.ui.reader

import com.hippo.ehviewer.bridge.screen.PageActionsWire
import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking

/**
 * A page's actions without Android: every Rust answer comes from `page_actions_wire.tsv`, and the
 * sources are fakes that record each step. Images go to named strings.
 */
class PageActionsControllerTest {
  private val steps = mutableListOf<String>()
  private var provided = true
  private var shares = true
  private var granted = true
  private var filename: String? = "Reader - 1.png"
  private var ready = true
  private var inserted = true
  private var written = true
  private var picked: String? = "content://document"
  private var picking: Throwable? = null

  private val sources =
    object : PageActionSources<String> {
      override fun provideImage() = "temp".takeIf { provided }.also { steps += "provide" }

      override fun share(image: String, galleryUrl: Boolean): Boolean {
        steps += "share $image $galleryUrl"
        return shares
      }

      override fun copy(image: String) {
        steps += "copy $image"
      }

      override suspend fun requestStoragePermission(): Boolean {
        steps += "permission"
        return granted
      }

      override fun filename() = filename.also { steps += "name" }

      override fun preparePicturesDirectory(): Boolean {
        steps += "prepare"
        return ready
      }

      override fun insert(filename: String, pending: Boolean): String? {
        steps += "insert $filename $pending"
        return "media".takeIf { inserted }
      }

      override fun write(target: String): Boolean {
        steps += "write $target"
        return written
      }

      override fun delete(image: String) {
        steps += "delete $image"
      }

      override fun publish(image: String) {
        steps += "publish $image"
      }

      override suspend fun pickDocument(filename: String): String? {
        steps += "pick $filename"
        picking?.let { throw it }
        return picked
      }

      override fun picturesPath(filename: String, scoped: Boolean) =
        (if (scoped) "Pictures/EhViewer/" else "/sdcard/Pictures/EhViewer/") + filename

      override fun documentPath(document: String) = "path of $document"
    }

  private fun controller(scoped: Boolean = true, announceCopy: Boolean = false) =
    PageActionsController(
      call = PageActionsWire::nativeCall,
      sources = sources,
      show = { steps += "show $it" },
      scoped = scoped,
      announceCopy = announceCopy,
      logFailure = { steps += "log ${it.message}" },
    )

  @Test
  fun aShareOpensTheChooserWithTheGallerysAddress() {
    runBlocking {
      controller().share(gallery = true)
      controller().share(gallery = false)
    }
    assertEquals(listOf("provide", "share temp true", "provide", "share temp false"), steps)
  }

  @Test
  fun aShareWithoutACopyOrAnAppSaysWhy() {
    runBlocking {
      provided = false
      controller().share(gallery = false)
      provided = true
      shares = false
      controller().share(gallery = false)
    }
    assertEquals(
      listOf(
        "provide",
        "show CannotSave",
        "provide",
        "share temp false",
        "show NoActivity",
      ),
      steps,
    )
  }

  @Test
  fun aCopySaysSoOnlyBeforeAndroid13() {
    runBlocking {
      controller().copy()
      controller(announceCopy = true).copy()
      provided = false
      controller().copy()
    }
    assertEquals(
      listOf(
        "provide",
        "copy temp",
        "provide",
        "copy temp",
        "show Copied",
        "provide",
        "show CannotSave",
      ),
      steps,
    )
  }

  @Test
  fun aSaveOnAndroid10AddsAPendingImageAndPublishesIt() {
    runBlocking { controller().save() }
    assertEquals(
      listOf(
        "name",
        "insert Reader - 1.png true",
        "write media",
        "publish media",
        "show Saved(path=Pictures/EhViewer/Reader - 1.png)",
      ),
      steps,
    )
  }

  @Test
  fun aSaveBeforeAndroid10AsksForAccessAndPreparesTheDirectory() {
    runBlocking { controller(scoped = false).save() }
    assertEquals(
      listOf(
        "permission",
        "name",
        "prepare",
        "insert Reader - 1.png false",
        "write media",
        "show Saved(path=/sdcard/Pictures/EhViewer/Reader - 1.png)",
      ),
      steps,
    )
  }

  @Test
  fun aSaveStopsWhereItCannotGoOn() {
    runBlocking {
      granted = false
      controller(scoped = false).save()
      granted = true
      ready = false
      controller(scoped = false).save()
      ready = true
      filename = null
      controller().save()
      filename = "Reader - 1.png"
      inserted = false
      controller().save()
    }
    assertEquals(
      listOf(
        "permission",
        "show PermissionDenied",
        "permission",
        "name",
        "prepare",
        "show CannotSave",
        "name",
        "show CannotSave",
        "name",
        "insert Reader - 1.png true",
        "show CannotSave",
      ),
      steps,
    )
  }

  @Test
  fun anUnwrittenImageIsRemovedAndSaysBothAsTheOriginal() {
    written = false
    runBlocking { controller().save() }
    assertEquals(
      listOf(
        "name",
        "insert Reader - 1.png true",
        "write media",
        "delete media",
        "show CannotSave",
        "show Saved(path=Pictures/EhViewer/Reader - 1.png)",
      ),
      steps,
    )
  }

  @Test
  fun aSaveToWritesThePickedDocumentWithoutCheckingTheWrite() {
    written = false
    runBlocking { controller().saveTo() }
    assertEquals(
      listOf(
        "name",
        "pick Reader - 1.png",
        "write content://document",
        "show Saved(path=path of content://document)",
      ),
      steps,
    )
  }

  @Test
  fun aSaveToStopsWhenUnnamedDismissedOrFailed() {
    runBlocking {
      filename = null
      controller().saveTo()
      filename = "Reader - 1.png"
      picked = null
      controller().saveTo()
      picking = IOException("no picker")
      controller().saveTo()
    }
    assertEquals(
      listOf(
        "name",
        "show CannotSave",
        "name",
        "pick Reader - 1.png",
        "name",
        "pick Reader - 1.png",
        "log no picker",
        "show NoActivity",
      ),
      steps,
    )
  }

  @Test
  fun aCancelledPickerEndsQuietly() {
    picking = CancellationException("left")
    assertFailsWith<CancellationException> { runBlocking { controller().saveTo() } }
    assertEquals(listOf("name", "pick Reader - 1.png"), steps)
  }
}
