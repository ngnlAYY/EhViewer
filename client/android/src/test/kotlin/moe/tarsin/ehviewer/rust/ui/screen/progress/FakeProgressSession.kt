package moe.tarsin.ehviewer.rust.ui.screen.progress

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import uniffi.ehviewer.ProgressSnapshot

/** The error text Rust gives a broken link in en-US. */
internal const val WRONG = "Something wrong happened"

/** A progress session whose snapshot a test sets; a retry moves it to [afterRetry]. */
internal class FakeProgressSession(
  initial: ProgressSnapshot? = ProgressSnapshot(null),
  var afterRetry: ProgressSnapshot? = null,
) : ProgressSession {
  val state = MutableStateFlow(initial)
  var retries = 0

  override val snapshots: Flow<ProgressSnapshot?>
    get() = state

  override fun read(): ProgressSnapshot? = state.value

  override fun retry() {
    retries++
    afterRetry?.let { state.value = it }
  }
}
