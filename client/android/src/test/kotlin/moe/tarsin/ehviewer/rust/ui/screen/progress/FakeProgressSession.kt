package moe.tarsin.ehviewer.rust.ui.screen.progress

import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.viewOf
import uniffi.ehviewer.ProgressScreenInterface
import uniffi.ehviewer.ProgressSnapshot

/** The error text Rust gives a broken link in en-US. */
internal const val WRONG = "Something wrong happened"

/** A progress screen whose snapshot a test sets; a retry moves it to [afterRetry]. */
internal class FakeProgressSession(
  initial: ProgressSnapshot? = ProgressSnapshot(null),
  var afterRetry: ProgressSnapshot? = null,
) : ProgressScreenInterface {
  val state = MutableStateFlow(initial)
  var retries = 0
  val view = viewOf<ProgressScreenInterface, ProgressSnapshot>(this, state)

  override fun snapshot() = state.value

  override fun retry() {
    retries++
    afterRetry?.let { state.value = it }
  }
}
