package moe.tarsin.ehviewer.rust.ui.screen.comments

import kotlinx.coroutines.flow.MutableStateFlow
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.viewOf
import uniffi.ehviewer.CommentAction
import uniffi.ehviewer.CommentsScreenInterface
import uniffi.ehviewer.CommentsSnapshot
import uniffi.ehviewer.DraftFormat
import uniffi.ehviewer.DraftSpan
import uniffi.ehviewer.DraftStyle

/** A comments screen whose snapshot a test sets; every input is recorded by name in [calls]. */
internal class FakeCommentsScreen(initial: CommentsSnapshot? = null) : CommentsScreenInterface {
  val state = MutableStateFlow(initial)
  val calls = mutableListOf<String>()
  var scroll: UInt? = null

  /** Whether the snapshot shows a draft as soon as it is set; a test sets it late otherwise. */
  var echoes = true

  /** The screen's view of this entry, which reads where its notices are collected. */
  val view: EntryView<CommentsScreenInterface, CommentsSnapshot> = viewOf(this, state)

  override fun snapshot(held: ULong): CommentsSnapshot? = state.value

  private fun call(name: String) {
    calls += name
  }

  override fun takeScroll(): UInt? = scroll.also { scroll = null }

  override fun setDraft(text: String): List<DraftSpan> {
    call("setDraft:$text")
    if (echoes) state.value = state.value?.copy(draft = text)
    return state.value?.draftSpans.orEmpty()
  }

  override fun formatDraft(start: UInt, end: UInt, format: DraftFormat): List<DraftSpan> {
    call("formatDraft:$start:$end:${format.name}")
    val style = DraftStyle.entries.firstOrNull { it.name == format.name }
    val spans = listOfNotNull(style?.let { DraftSpan(it, start, end) })
    state.value = state.value?.copy(draftSpans = spans)
    return spans
  }

  override fun reply() = call("reply")

  override fun dismissComposer() = call("dismissComposer")

  override fun send() = call("send")

  override fun commentTapped(index: UInt) = call("commentTapped:$index")

  override fun authorTapped(index: UInt) = call("authorTapped:$index")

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
