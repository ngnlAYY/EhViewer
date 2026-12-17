package moe.tarsin.ehviewer.rust.ui.screen.comments

import kotlinx.coroutines.flow.Flow
import uniffi.ehviewer.CommentAction
import uniffi.ehviewer.CommentsSnapshot
import uniffi.ehviewer.DraftFormat
import uniffi.ehviewer.DraftSpan

/** What the comments screen reads of its entry and the inputs it sends. */
interface CommentsSession {
  /** The snapshot now, then after every change of the entry; null once the entry left the stack. */
  val snapshots: Flow<CommentsSnapshot?>

  /** The snapshot now. */
  fun current(): CommentsSnapshot?

  /** The index of the comment the list scrolls to, once. */
  fun takeScroll(): Int?

  /** The draft's text changed to [text]; answers the draft's styles. */
  fun setDraft(text: String): List<DraftSpan>

  /**
   * The text menu's [format] was picked for the draft's UTF-16 units [start] until [end]; answers
   * the draft's styles.
   */
  fun formatDraft(start: Int, end: Int, format: DraftFormat): List<DraftSpan>

  /** The reply button. */
  fun reply()

  /** The composer was closed. */
  fun dismissComposer()

  /** The send button. */
  fun send()

  /** The comment at [index] was tapped. */
  fun commentTapped(index: Int)

  /** The commenter of the comment at [index] was tapped. */
  fun authorTapped(index: Int)

  /** The action [action] of the comment menu was picked. */
  fun pickAction(action: CommentAction)

  /** The shown question was confirmed. */
  fun confirm()

  /** The shown dialog was dismissed. */
  fun dismissDialog()

  /** The shown notice was seen. */
  fun dismissNotice()

  /** The button that loads more comments. */
  fun more()

  /** The list was pulled down. */
  fun pull()

  /** The link [url] of a comment was tapped. */
  fun linkTapped(url: String)
}
