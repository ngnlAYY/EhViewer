package moe.tarsin.ehviewer.rust.ui.screen.comments

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import uniffi.ehviewer.CommentAction
import uniffi.ehviewer.CommentsSnapshot
import uniffi.ehviewer.DraftFormat
import uniffi.ehviewer.DraftSpan
import uniffi.ehviewer.DraftStyle

/** A comments session whose snapshot a test sets; every input is recorded by name in [calls]. */
internal class FakeCommentsSession(initial: CommentsSnapshot? = null) : CommentsSession {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  var scroll: Int? = null

  override val snapshots: Flow<CommentsSnapshot?>
    get() = state

  override fun current(): CommentsSnapshot? = state.value

  private fun call(name: String) {
    calls += name
  }

  override fun takeScroll(): Int? = scroll.also { scroll = null }

  override fun setDraft(text: String): List<DraftSpan> {
    call("setDraft:$text")
    state.value = state.value?.copy(draft = text)
    return state.value?.draftSpans.orEmpty()
  }

  override fun formatDraft(start: Int, end: Int, format: DraftFormat): List<DraftSpan> {
    call("formatDraft:$start:$end:${format.name}")
    val style = DraftStyle.entries.firstOrNull { it.name == format.name }
    val spans = listOfNotNull(style?.let { DraftSpan(it, start.toUInt(), end.toUInt()) })
    state.value = state.value?.copy(draftSpans = spans)
    return spans
  }

  override fun reply() = call("reply")

  override fun dismissComposer() = call("dismissComposer")

  override fun send() = call("send")

  override fun commentTapped(index: Int) = call("commentTapped:$index")

  override fun authorTapped(index: Int) = call("authorTapped:$index")

  override fun pickAction(action: CommentAction) = call("pickAction:${action.name}")

  override fun confirm() = call("confirm")

  override fun dismissDialog() = call("dismissDialog")

  override fun dismissNotice() {
    call("dismissNotice")
    state.value = state.value?.copy(notice = null)
  }

  override fun more() = call("more")

  override fun pull() = call("pull")

  override fun linkTapped(url: String) = call("linkTapped:$url")
}
