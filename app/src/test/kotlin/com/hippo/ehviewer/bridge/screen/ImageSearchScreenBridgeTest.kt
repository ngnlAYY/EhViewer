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

class ImageSearchScreenBridgeTest {
  private val wire = ImageSearchScreenWire

  private fun decodeHex(hex: String) = hex.chunked(2).map { it.toInt(16).toByte() }.toByteArray()

  private fun decoded(name: String) =
    rustCbor.decodeFromByteArray<ImageSearchScreenRequest>(decodeHex(wire.request(name)))

  private val start = ImageSearchScreenRequest(action = ImageSearchScreenAction.START)

  @Test
  fun kotlinEncodesEveryTableRequestAsRustDoes() {
    assertEquals(11, wire.names.size)
    for (name in wire.names) {
      assertEquals(wire.request(name), rustCbor.encodeToByteArray(decoded(name)).hex(), name)
    }
  }

  @Test
  fun aSearchWithoutAnImageAsksForOne() {
    val plan = planImageSearchScreen(start, wire::nativeCall)
    assertEquals(ImageSearchScreenView(), plan.view)
    val search =
      planImageSearchScreen(
        ImageSearchScreenRequest(state = plan.state, action = ImageSearchScreenAction.SEARCH),
        wire::nativeCall,
      )
    assertEquals(
      listOf(ImageSearchScreenEffect(ImageSearchScreenEffectKind.SHOW_SELECT_IMAGE_FIRST)),
      search.effects,
    )
  }

  @Test
  fun rustRejectionsBecomeFailures() {
    for (name in listOf("badVersion", "badState")) {
      assertFailsWith<RustFailureException>(name) {
        planImageSearchScreen(decoded(name), wire::nativeCall)
      }
    }
  }

  @Test
  fun answersWithTheWrongContractOrEffectShapesAreRejected() {
    val plan = planImageSearchScreen(start, wire::nativeCall)
    fun answer(module: String, vararg effects: ImageSearchScreenEffect): ImageSearchScreenCall =
      { _, _ ->
        rustCbor.encodeToByteArray(
          ApiEnvelope(1, module, ImageSearchScreenPlan(plan.state, plan.view, effects.toList()))
        )
      }
    assertFailsWith<IllegalArgumentException> {
      planImageSearchScreen(start, answer("progressScreen"))
    }
    for (effect in
      listOf(
        ImageSearchScreenEffect(ImageSearchScreenEffectKind.SEARCH_IMAGE),
        ImageSearchScreenEffect(ImageSearchScreenEffectKind.PICK_IMAGE, "content://x"),
      )) {
      assertFailsWith<IllegalArgumentException>(effect.toString()) {
        planImageSearchScreen(start, answer("imageSearchScreen", effect))
      }
    }
    val search = ImageSearchScreenEffect(ImageSearchScreenEffectKind.SEARCH_IMAGE, "content://x")
    assertEquals(
      listOf(search),
      planImageSearchScreen(start, answer("imageSearchScreen", search)).effects,
    )
  }
}
