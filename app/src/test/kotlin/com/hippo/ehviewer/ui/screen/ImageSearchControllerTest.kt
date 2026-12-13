package com.hippo.ehviewer.ui.screen

import androidx.compose.runtime.saveable.SaverScope
import com.hippo.ehviewer.bridge.screen.ImageSearchScreenWire
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

/**
 * The interactions the screenshots cannot show: picking an image, searching with it and recreation.
 * Every Rust answer comes from `image_search_screen_wire.tsv`; the jobs run unconfined, so each
 * step finishes before the next line unless a fake suspends it.
 */
class ImageSearchControllerTest {
  private val scope = CoroutineScope(SupervisorJob())
  private val log = mutableListOf<String>()
  private var picked = CompletableDeferred<String?>()

  private val model = ImageSearchScreenModel.start(ImageSearchScreenWire::nativeCall)

  private fun controller(model: ImageSearchScreenModel) =
    ImageSearchController(
      model = model,
      launch = { scope.launch(Dispatchers.Unconfined, block = it) },
      pickImage = {
        log += "pick"
        picked.await()
      },
      showSelectImageFirst = { log += "selectFirst" },
      searchImage = { log += "search $it" },
    )

  @Test
  fun aSearchWithoutAnImageAsksForOneAndAClosedPickerKeepsNone() {
    val controller = controller(model)
    controller.search()
    controller.selectImage()
    picked.complete(null)
    assertNull(model.view.image)
    assertEquals(listOf("selectFirst", "pick"), log)
  }

  @Test
  fun aPickedImageIsShownAndSearched() {
    val controller = controller(model)
    controller.selectImage()
    picked.complete(IMAGE)
    assertEquals(IMAGE, model.view.image)
    controller.search()
    assertEquals(listOf("pick", "search $IMAGE"), log)
  }

  @Test
  fun aRecreatedScreenKeepsItsImageUntilThePickerReturnsNone() {
    val controller = controller(model)
    controller.selectImage()
    picked.complete(IMAGE)
    controller.search()
    val saver = ImageSearchScreenModel.saver(ImageSearchScreenWire::nativeCall)
    val restored = saver.restore(with(saver) { SaverScope { true }.save(model) }!!)!!
    assertEquals(IMAGE, restored.view.image)
    picked = CompletableDeferred<String?>().apply { complete(null) }
    controller(restored).selectImage()
    assertNull(restored.view.image)
  }

  private companion object {
    const val IMAGE = "content://media/picker/0/com.android.providers.media.photopicker/media/42"
  }
}
