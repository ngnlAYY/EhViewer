package com.hippo.ehviewer.bridge.screen

import com.hippo.ehviewer.bridge.ApiEnvelope
import com.hippo.ehviewer.bridge.RustFailureException
import com.hippo.ehviewer.bridge.WireTable.Companion.hex
import com.hippo.ehviewer.bridge.rustCbor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlinx.serialization.decodeFromByteArray
import kotlinx.serialization.encodeToByteArray

class PageActionsBridgeTest {
  private val wire = PageActionsWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<PageActionsRequest>(decodeHex(wire.request(name)))

  private fun effects(name: String) = planPageActions(decoded(name), wire::nativeCall)

  private fun kinds(name: String) = effects(name).map { it.kind }

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(35, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
    val written =
      PageActionsRequest(action = PageActionsAction.IMAGE_WRITTEN, scoped = true, written = true)
    assertEquals(wire.request("writtenScoped"), rustCbor.encodeToByteArray(written).hex())
  }

  @Test
  fun aShareOrACopyCopiesThePageFirst() {
    for (name in listOf("shareTapped", "copyTapped")) {
      assertEquals(listOf(PageActionsEffectKind.PROVIDE_IMAGE), kinds(name), name)
    }
    assertEquals(listOf(PageActionsEffect(PageActionsEffectKind.SHARE)), effects("shared"))
    assertEquals(
      listOf(PageActionsEffect(PageActionsEffectKind.SHARE, galleryUrl = true)),
      effects("sharedGallery"),
    )
    assertEquals(listOf(PageActionsEffectKind.COPY_TO_CLIPBOARD), kinds("copied"))
    assertEquals(
      listOf(PageActionsEffectKind.COPY_TO_CLIPBOARD, PageActionsEffectKind.SHOW_COPIED),
      kinds("copiedAnnounced"),
    )
    for (name in listOf("shareNotProvided", "copyNotProvided")) {
      assertEquals(listOf(PageActionsEffectKind.SHOW_CANNOT_SAVE), kinds(name), name)
    }
    assertEquals(listOf(PageActionsEffectKind.SHOW_NO_ACTIVITY), kinds("chooserMissing"))
  }

  @Test
  fun aSaveAddsTheImageAndSaysWhere() {
    assertEquals(listOf(PageActionsEffectKind.NAME_IMAGE), kinds("saveTappedScoped"))
    assertEquals(
      listOf(PageActionsEffect(PageActionsEffectKind.INSERT_IMAGE, pending = true)),
      effects("namedScoped"),
    )
    assertEquals(listOf(PageActionsEffectKind.WRITE_IMAGE), kinds("insertedScoped"))
    assertEquals(
      listOf(PageActionsEffectKind.PUBLISH_IMAGE, PageActionsEffectKind.SHOW_SAVED),
      kinds("writtenScoped"),
    )
    assertEquals(listOf(PageActionsEffectKind.REQUEST_STORAGE_PERMISSION), kinds("saveTapped"))
    assertEquals(listOf(PageActionsEffectKind.NAME_IMAGE), kinds("granted"))
    assertEquals(listOf(PageActionsEffectKind.SHOW_PERMISSION_DENIED), kinds("denied"))
    assertEquals(listOf(PageActionsEffectKind.PREPARE_PICTURES_DIRECTORY), kinds("named"))
    assertEquals(
      listOf(PageActionsEffect(PageActionsEffectKind.INSERT_IMAGE)),
      effects("prepared"),
    )
    assertEquals(listOf(PageActionsEffectKind.SHOW_SAVED), kinds("written"))
    for (name in listOf("notNamed", "notNamedScoped", "notPrepared", "notInserted")) {
      assertEquals(listOf(PageActionsEffectKind.SHOW_CANNOT_SAVE), kinds(name), name)
    }
    for (name in listOf("notWritten", "notWrittenScoped")) {
      assertEquals(
        listOf(
          PageActionsEffectKind.DELETE_IMAGE,
          PageActionsEffectKind.SHOW_CANNOT_SAVE,
          PageActionsEffectKind.SHOW_SAVED,
        ),
        kinds(name),
        name,
      )
    }
  }

  @Test
  fun aSaveToADocumentPicksAndWritesIt() {
    assertEquals(listOf(PageActionsEffectKind.NAME_IMAGE), kinds("saveToTapped"))
    assertEquals(listOf(PageActionsEffectKind.PICK_DOCUMENT), kinds("documentNamed"))
    assertEquals(listOf(PageActionsEffectKind.SHOW_CANNOT_SAVE), kinds("documentNotNamed"))
    assertEquals(
      listOf(PageActionsEffectKind.WRITE_DOCUMENT, PageActionsEffectKind.SHOW_SAVED),
      kinds("picked"),
    )
    assertEquals(emptyList(), kinds("dismissed"))
    assertEquals(listOf(PageActionsEffectKind.SHOW_NO_ACTIVITY), kinds("saveToFailed"))
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badFlag")) {
      assertFailsWith<RustFailureException>(name) { effects(name) }
    }
  }

  @Test
  fun answersWithAnotherContractOrAMisshapenEffectAreRejected() {
    val request = PageActionsRequest(action = PageActionsAction.SHARE_TAPPED)
    val expected = listOf(PageActionsEffect(PageActionsEffectKind.PROVIDE_IMAGE))
    fun answer(
      version: Int,
      module: String,
      effects: List<PageActionsEffect> = expected,
    ): PageActionsCall = { _, _ ->
      rustCbor.encodeToByteArray(ApiEnvelope(version, module, PageActionsPlan(effects)))
    }
    assertFailsWith<IllegalArgumentException> {
      planPageActions(request, answer(1, "readerScreen"))
    }
    assertFailsWith<IllegalArgumentException> {
      planPageActions(request, answer(2, "pageActions"))
    }
    for (misshapen in
      listOf(
        PageActionsEffect(PageActionsEffectKind.COPY_TO_CLIPBOARD, galleryUrl = true),
        PageActionsEffect(PageActionsEffectKind.WRITE_IMAGE, pending = true),
      )) {
      assertFailsWith<IllegalArgumentException>(misshapen.toString()) {
        planPageActions(request, answer(1, "pageActions", listOf(misshapen)))
      }
    }
    assertEquals(expected, planPageActions(request, answer(1, "pageActions")))
  }
}
