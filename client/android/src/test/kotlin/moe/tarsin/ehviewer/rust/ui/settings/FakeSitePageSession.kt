package moe.tarsin.ehviewer.rust.ui.settings

import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.viewOf
import uniffi.ehviewer.PageArea
import uniffi.ehviewer.PageLoading
import uniffi.ehviewer.SitePageScreenInterface
import uniffi.ehviewer.SitePageSnapshot

/** The titles Rust gives the two entries, in en-US. */
internal const val MY_TAGS = "My tags"
internal const val USER_CONFIG = "EHentai settings"

/** The snapshot of a site page as Rust shows it; the defaults are my tags before its area. */
internal fun sitePageSnapshot(
  available: Boolean = true,
  shown: Boolean = false,
  loading: PageLoading = PageLoading.Initializing,
  canApply: Boolean = false,
  notice: String? = null,
) =
  SitePageSnapshot(
    available = available,
    shown = shown,
    loading = loading,
    canGoBack = false,
    failureCode = null,
    canApply = canApply,
    notice = notice,
  )

/** The configuration page's snapshot with its tip. */
internal fun configSnapshot(notice: String? = null, shown: Boolean = true) =
  sitePageSnapshot(shown = shown, canApply = true, notice = notice)

/** A site page whose snapshot a test sets and whose inputs it records in order. */
internal class FakeSitePageSession(initial: SitePageSnapshot? = sitePageSnapshot()) :
  SitePageScreenInterface {
  val state = MutableStateFlow(initial)
  val areas = mutableListOf<PageArea>()
  val calls = mutableListOf<String>()

  val view = viewOf<SitePageScreenInterface, SitePageSnapshot>(this, state)

  override fun snapshot() = state.value

  override fun place(area: PageArea) {
    areas += area
  }

  override fun apply() {
    calls += "apply"
  }

  /** Reads the message like Rust: it is gone from the next snapshot. */
  override fun dismissNotice() {
    calls += "dismiss"
    state.value = state.value?.copy(notice = null)
  }

  fun back() {
    calls += "back"
  }
}
