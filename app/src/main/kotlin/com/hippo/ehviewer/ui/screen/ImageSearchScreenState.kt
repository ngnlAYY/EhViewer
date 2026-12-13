package com.hippo.ehviewer.ui.screen

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import com.hippo.ehviewer.bridge.screen.ImageSearchScreenAction
import com.hippo.ehviewer.bridge.screen.ImageSearchScreenCall
import com.hippo.ehviewer.bridge.screen.ImageSearchScreenEffect
import com.hippo.ehviewer.bridge.screen.ImageSearchScreenEffectKind
import com.hippo.ehviewer.bridge.screen.ImageSearchScreenPlan
import com.hippo.ehviewer.bridge.screen.ImageSearchScreenRequest
import com.hippo.ehviewer.bridge.screen.nativeImageSearchScreen
import com.hippo.ehviewer.bridge.screen.planImageSearchScreen
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job

/** The library call the image search screen's state goes through; tests provide a wire table. */
internal val LocalImageSearchScreenCall =
  staticCompositionLocalOf<ImageSearchScreenCall> { nativeImageSearchScreen }

/**
 * The image search screen's state, owned by Rust (`eh_domain::screen::image_search`): the opaque
 * bytes it returned last and the view they render. Android saves the bytes with the screen's
 * instance state.
 */
@Stable
internal class ImageSearchScreenModel
private constructor(
  private val call: ImageSearchScreenCall,
  plan: ImageSearchScreenPlan,
) {
  private var state = plan.state

  var view by mutableStateOf(plan.view)
    private set

  /** Sends [action] and returns the effects to run, in order. */
  fun send(action: ImageSearchScreenAction, image: String? = null): List<ImageSearchScreenEffect> {
    val plan =
      planImageSearchScreen(
        ImageSearchScreenRequest(state = state, action = action, image = image),
        call,
      )
    state = plan.state
    view = plan.view
    return plan.effects
  }

  companion object {
    fun start(call: ImageSearchScreenCall) =
      ImageSearchScreenModel(
        call,
        planImageSearchScreen(
          ImageSearchScreenRequest(action = ImageSearchScreenAction.START),
          call,
        ),
      )

    /** The screen Android recreated: Rust keeps the picked image. */
    fun restore(call: ImageSearchScreenCall, saved: ByteArray) =
      ImageSearchScreenModel(
        call,
        planImageSearchScreen(
          ImageSearchScreenRequest(state = saved, action = ImageSearchScreenAction.RESTORE),
          call,
        ),
      )

    fun saver(call: ImageSearchScreenCall) =
      Saver<ImageSearchScreenModel, ByteArray>(save = { it.state }, restore = { restore(call, it) })
  }
}

/** The image search screen's state, saved with the screen's instance state. */
@Composable
internal fun rememberImageSearchScreenModel(): ImageSearchScreenModel {
  val call = LocalImageSearchScreenCall.current
  return rememberSaveable(saver = ImageSearchScreenModel.saver(call)) {
    ImageSearchScreenModel.start(call)
  }
}

/**
 * Runs the effects Rust returns for the image search screen. It decides nothing: each method
 * reports what happened, and each effect does only the part that needs Android.
 *
 * @param launch Starts a job in the screen's scope, as the original's `launch` did.
 * @param pickImage Opens the photo picker and returns the picked image's `Uri` text, if any.
 * @param showSelectImageFirst Shows the "select an image first" snackbar.
 * @param searchImage Searches with the hash of the image whose `Uri` text it gets.
 */
internal class ImageSearchController(
  private val model: ImageSearchScreenModel,
  private val launch: (suspend CoroutineScope.() -> Unit) -> Job,
  private val pickImage: suspend () -> String?,
  private val showSelectImageFirst: () -> Unit,
  private val searchImage: (String) -> Unit,
) {
  fun selectImage() = run(model.send(ImageSearchScreenAction.SELECT_IMAGE))

  fun search() = run(model.send(ImageSearchScreenAction.SEARCH))

  private fun run(effects: List<ImageSearchScreenEffect>): Unit = effects.forEach { effect ->
    when (effect.kind) {
      ImageSearchScreenEffectKind.PICK_IMAGE ->
        launch {
          run(model.send(ImageSearchScreenAction.IMAGE_PICKED, pickImage()))
        }
      ImageSearchScreenEffectKind.SHOW_SELECT_IMAGE_FIRST -> showSelectImageFirst()
      ImageSearchScreenEffectKind.SEARCH_IMAGE -> searchImage(effect.image!!)
    }
  }
}
