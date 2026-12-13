package com.hippo.ehviewer.ui.screen

import com.ehviewer.core.model.GalleryComment
import com.ehviewer.core.model.GalleryCommentList
import com.hippo.ehviewer.bridge.gallery.CommentAction
import com.hippo.ehviewer.bridge.gallery.CommentVoteMessage
import com.hippo.ehviewer.bridge.gallery.NOT_COMMENT_ANCHOR
import com.hippo.ehviewer.bridge.gallery.commentActions
import com.hippo.ehviewer.bridge.gallery.commentAnchorIndex
import com.hippo.ehviewer.bridge.gallery.commentVoteMessage
import com.hippo.ehviewer.bridge.screen.CommentsAction
import com.hippo.ehviewer.bridge.screen.CommentsEffect
import com.hippo.ehviewer.bridge.screen.CommentsRequest
import com.hippo.ehviewer.bridge.screen.GalleryCommentsCall
import com.hippo.ehviewer.bridge.screen.nativeGalleryComments
import com.hippo.ehviewer.bridge.screen.planGalleryComments
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch
import moe.tarsin.coroutines.runSuspendCatching

/** The room the list leaves below the comments. */
internal enum class CommentsPadding {
  /** The open composer's height. */
  COMPOSER,

  /** The composer's smallest height. */
  MINIMUM,

  /** None: the more button closes the list. */
  NONE,
}

/** Whether the reply button shows ([offerReply]), and the room below the comments ([padding]). */
internal class CommentsLook(val offerReply: Boolean, val padding: CommentsPadding)

/**
 * How the comments show for a user [signedIn] or not, while a comment is being written
 * ([commenting]) or not and older comments can load ([hasMore]) or not. Rust decides
 * (`eh_domain::screen::gallery_comments`).
 */
internal fun planCommentsLook(
  signedIn: Boolean,
  commenting: Boolean,
  hasMore: Boolean,
  call: GalleryCommentsCall = nativeGalleryComments,
): CommentsLook {
  val request =
    CommentsRequest(
      action = CommentsAction.SCREEN_SHOWN,
      signedIn = signedIn,
      commenting = commenting,
      hasMore = hasMore,
    )
  val effects = planGalleryComments(request, call)
  val paddings = effects.mapNotNull {
    when (it) {
      CommentsEffect.OFFER_REPLY -> null
      CommentsEffect.PAD_FOR_COMPOSER -> CommentsPadding.COMPOSER
      CommentsEffect.PAD_MINIMUM -> CommentsPadding.MINIMUM
      else -> error("Unexpected gallery comments look $it")
    }
  }
  require(paddings.size <= 1) { "Expected one room below the comments" }
  return CommentsLook(
    offerReply = CommentsEffect.OFFER_REPLY in effects,
    padding = paddings.singleOrNull() ?: CommentsPadding.NONE,
  )
}

/** A message the comments show. */
internal enum class CommentsMessage {
  POSTED,
  EDITED,
  POST_FAILED,
  EDIT_FAILED,
  FILTER_ADDED,
  VOTE_FAILED,
}

/**
 * What the gallery comments need Android for. Each method runs one effect Rust returned; none
 * decides anything.
 */
internal interface GalleryCommentsSteps {
  /** Whether the draft edits a comment. */
  fun editing(): Boolean

  /** Empties the draft, which then edits no comment. */
  fun clearDraft()

  /** Opens the composer. */
  fun openComposer()

  /** Closes the composer. */
  fun closeComposer()

  /** Clears the focus. */
  suspend fun clearFocus()

  /** Posts the draft, as an edit when it is one; returns the comments the site sent back. */
  suspend fun postComment(): GalleryCommentList

  /** Shows [list] in place of the comments. */
  fun showComments(list: GalleryCommentList)

  /** Shows [message], with the reason [error] gives when there is one. */
  suspend fun say(message: CommentsMessage, error: Throwable? = null)

  /** Says what a vote did. */
  suspend fun sayVoted(message: CommentVoteMessage)

  /** Offers [actions] on a comment; returns the one picked. */
  suspend fun pickAction(actions: List<CommentAction>): CommentAction

  /** Copies [comment]'s text. */
  fun copyText(comment: GalleryComment)

  /** Asks to block [commenter]; returns once confirmed. */
  suspend fun confirmBlock(commenter: String)

  /** Stores a filter for [commenter]. */
  fun rememberFilter(commenter: String)

  /** Hides [commenter]'s comments. */
  fun hideCommenter(commenter: String)

  /** Loads [comment] into the draft, which then edits it. */
  fun loadDraft(comment: GalleryComment)

  /** Casts the up vote, or the down vote, on [comment]; returns the vote it now has. */
  suspend fun castVote(comment: GalleryComment, up: Boolean): Int

  /** Reloads every comment and shows them. */
  suspend fun reloadAll()

  /** Shows who voted on [comment], and how. */
  suspend fun showVoteStatus(comment: GalleryComment)

  /** Shows the more button's progress indicator. */
  fun showLoadingMore()

  /** Hides the more button's progress indicator. */
  fun hideLoadingMore()

  /** Shows the pull's refresh indicator. */
  fun showRefreshing()

  /** Hides the pull's refresh indicator. */
  fun hideRefreshing()

  /** Lists [author]'s uploads. */
  fun listUploads(author: String?)

  /** The ids of the comments the list shows, in order. */
  fun shownIds(): LongArray

  /** Scrolls to the comment at [index]. */
  suspend fun scrollTo(index: Int)

  /** Opens the reader at [url]'s page when it is one of this gallery's; returns whether it did. */
  fun openInReader(url: String): Boolean

  /** Opens the app's screen for [url]; returns whether one did. */
  fun openInApp(url: String): Boolean

  /** Opens [url] in the browser. */
  fun openInBrowser(url: String)
}

/**
 * Runs the gallery comments' steps, which Rust orders (`eh_domain::screen::gallery_comments`): each
 * action is planned, its effects run in order on [steps], and an effect that reports what happened
 * has that report planned next. Each action starts in [scope], the screen's, and runs at once until
 * it first waits. A comment's actions are listed by [actionsOf], what a vote did is told by
 * [voteMessage] and a link's anchor is found by [anchorOf]; Rust decides each
 * (`eh_domain::gallery_actions`).
 */
internal class GalleryCommentsController(
  private val steps: GalleryCommentsSteps,
  private val scope: CoroutineScope,
  private val call: GalleryCommentsCall = nativeGalleryComments,
  private val actionsOf: (GalleryComment) -> List<CommentAction> = { commentActions(it) },
  private val voteMessage: (up: Boolean, vote: Int) -> CommentVoteMessage = { up, vote ->
    commentVoteMessage(up, vote)
  },
  private val anchorOf: (url: String, ids: LongArray) -> Int = { url, ids ->
    commentAnchorIndex(url, ids)
  },
) {
  /** What an action's effects act on. */
  private class Target(val comment: GalleryComment? = null, val url: String = "") {
    var comments: GalleryCommentList? = null
    var error: Throwable? = null
    var up = false
    var vote = 0
    var index = -1

    fun comment() = checkNotNull(comment) { "No comment" }

    fun author() = checkNotNull(comment().user) { "No commenter" }
  }

  /** The reply button. */
  fun replyTapped() =
    start(CommentsRequest(action = CommentsAction.REPLY_TAPPED, editing = steps.editing()))

  /** Back was pressed while the composer was open. */
  fun composerDismissed() = start(CommentsRequest(action = CommentsAction.COMPOSER_DISMISSED))

  /** The send button. */
  fun sendTapped() = start(CommentsRequest(action = CommentsAction.SEND_TAPPED))

  /** [comment] was tapped. */
  fun commentTapped(comment: GalleryComment) =
    start(CommentsRequest(action = CommentsAction.COMMENT_TAPPED), Target(comment = comment))

  /** The more button. */
  fun moreTapped() = start(CommentsRequest(action = CommentsAction.MORE_TAPPED))

  /** The list was pulled down. */
  fun pulled() = start(CommentsRequest(action = CommentsAction.PULLED))

  /** [comment]'s author was tapped. */
  fun authorTapped(comment: GalleryComment) =
    start(CommentsRequest(action = CommentsAction.AUTHOR_TAPPED), Target(comment = comment))

  /** [url] was tapped in a comment. */
  fun linkTapped(url: String) {
    val target = Target(url = url)
    target.index = anchorOf(url, steps.shownIds())
    val request =
      CommentsRequest(
        action = CommentsAction.LINK_TAPPED,
        anchor = target.index != NOT_COMMENT_ANCHOR,
        found = target.index >= 0,
      )
    start(request, target)
  }

  private fun start(request: CommentsRequest, target: Target = Target()) {
    scope.launch(start = CoroutineStart.UNDISPATCHED) { run(request, target) }
  }

  /** Plans [first] and runs its effects in order; a report is planned next. */
  private suspend fun run(first: CommentsRequest, target: Target) {
    var request: CommentsRequest? = first
    while (request != null) {
      val current = request
      request = null
      for (effect in planGalleryComments(current, call)) {
        request = step(effect, target)
        if (request != null) break
      }
    }
  }

  private suspend fun step(effect: CommentsEffect, target: Target): CommentsRequest? {
    when (effect) {
      CommentsEffect.CLEAR_DRAFT -> steps.clearDraft()
      CommentsEffect.OPEN_COMPOSER -> steps.openComposer()
      CommentsEffect.CLOSE_COMPOSER -> steps.closeComposer()
      CommentsEffect.CLEAR_FOCUS -> steps.clearFocus()
      CommentsEffect.POST_COMMENT -> {
        val result = runSuspendCatching { steps.postComment() }
        target.comments = result.getOrNull()
        target.error = result.exceptionOrNull()
        return CommentsRequest(
          action = CommentsAction.COMMENT_POSTED,
          editing = steps.editing(),
          failed = result.isFailure,
        )
      }
      CommentsEffect.SHOW_COMMENTS -> steps.showComments(checkNotNull(target.comments))
      CommentsEffect.SAY_POSTED -> steps.say(CommentsMessage.POSTED)
      CommentsEffect.SAY_EDITED -> steps.say(CommentsMessage.EDITED)
      CommentsEffect.SAY_POST_FAILED -> steps.say(CommentsMessage.POST_FAILED, target.error)
      CommentsEffect.SAY_EDIT_FAILED -> steps.say(CommentsMessage.EDIT_FAILED, target.error)
      CommentsEffect.PICK_ACTION ->
        return picked(steps.pickAction(actionsOf(target.comment())), target)
      CommentsEffect.COPY_TEXT -> steps.copyText(target.comment())
      CommentsEffect.CONFIRM_BLOCK -> steps.confirmBlock(target.author())
      CommentsEffect.REMEMBER_FILTER -> steps.rememberFilter(target.author())
      CommentsEffect.HIDE_COMMENTER -> steps.hideCommenter(target.author())
      CommentsEffect.SAY_FILTER_ADDED -> steps.say(CommentsMessage.FILTER_ADDED)
      CommentsEffect.LOAD_DRAFT -> steps.loadDraft(target.comment())
      CommentsEffect.CAST_VOTE -> {
        val result = runSuspendCatching { steps.castVote(target.comment(), target.up) }
        result.onSuccess { target.vote = it }
        return CommentsRequest(action = CommentsAction.VOTE_CAST, failed = result.isFailure)
      }
      CommentsEffect.RELOAD_AFTER_VOTE -> {
        val failed = runSuspendCatching { steps.reloadAll() }.isFailure
        return CommentsRequest(action = CommentsAction.VOTE_RELOADED, failed = failed)
      }
      CommentsEffect.SAY_VOTED -> steps.sayVoted(voteMessage(target.up, target.vote))
      CommentsEffect.SAY_VOTE_FAILED -> steps.say(CommentsMessage.VOTE_FAILED)
      CommentsEffect.SHOW_VOTE_STATUS -> steps.showVoteStatus(target.comment())
      CommentsEffect.SHOW_LOADING_MORE -> steps.showLoadingMore()
      CommentsEffect.RELOAD_ALL -> runSuspendCatching { steps.reloadAll() }
      CommentsEffect.HIDE_LOADING_MORE -> steps.hideLoadingMore()
      CommentsEffect.SHOW_REFRESHING -> steps.showRefreshing()
      CommentsEffect.HIDE_REFRESHING -> steps.hideRefreshing()
      CommentsEffect.LIST_UPLOADS -> steps.listUploads(target.comment().user)
      CommentsEffect.SCROLL_TO_COMMENT -> steps.scrollTo(target.index)
      CommentsEffect.OPEN_IN_READER ->
        if (!steps.openInReader(target.url)) {
          return CommentsRequest(action = CommentsAction.READER_DECLINED)
        }
      CommentsEffect.OPEN_IN_APP ->
        if (!steps.openInApp(target.url)) {
          return CommentsRequest(action = CommentsAction.APP_DECLINED)
        }
      CommentsEffect.OPEN_IN_BROWSER -> steps.openInBrowser(target.url)
      else -> error("$effect is not a step")
    }
    return null
  }

  /** The report of [action], picked on the target's comment. */
  private fun picked(action: CommentAction, target: Target) =
    when (action) {
      CommentAction.COPY -> CommentsRequest(action = CommentsAction.COPY_PICKED)
      CommentAction.BLOCK ->
        CommentsRequest(
          action = CommentsAction.BLOCK_PICKED,
          named = target.comment().user != null,
        )
      CommentAction.EDIT -> CommentsRequest(action = CommentsAction.EDIT_PICKED)
      CommentAction.VOTE_UP,
      CommentAction.CANCEL_VOTE_UP -> {
        target.up = true
        CommentsRequest(action = CommentsAction.VOTE_PICKED)
      }
      CommentAction.VOTE_DOWN,
      CommentAction.CANCEL_VOTE_DOWN -> {
        target.up = false
        CommentsRequest(action = CommentsAction.VOTE_PICKED)
      }
      CommentAction.VOTE_STATUS -> CommentsRequest(action = CommentsAction.VOTE_STATUS_PICKED)
    }
}
