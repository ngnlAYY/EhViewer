package com.hippo.ehviewer.ui.screen

import android.graphics.Typeface
import android.text.Html
import android.text.Spannable
import android.text.SpannableStringBuilder
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.text.style.StyleSpan
import android.text.style.URLSpan
import androidx.annotation.ColorInt
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.Crossfade
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Reply
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.dimensionResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.fromHtml
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import androidx.compose.ui.util.lerp
import androidx.core.text.buildSpannedString
import androidx.core.text.getSpans
import androidx.core.text.inSpans
import androidx.core.text.parseAsHtml
import com.ehviewer.core.database.model.Filter
import com.ehviewer.core.database.model.FilterMode
import com.ehviewer.core.i18n.R
import com.ehviewer.core.model.GalleryComment
import com.ehviewer.core.model.GalleryCommentList
import com.ehviewer.core.ui.util.animateFloatMergePredictiveBackAsState
import com.ehviewer.core.ui.util.snackBarPadding
import com.ehviewer.core.ui.util.thenIf
import com.ehviewer.core.util.isAtLeastP
import com.ehviewer.core.util.withIOContext
import com.ehviewer.core.util.withUIContext
import com.hippo.ehviewer.Settings
import com.hippo.ehviewer.bridge.gallery.CommentAction
import com.hippo.ehviewer.bridge.gallery.CommentVoteMessage
import com.hippo.ehviewer.bridge.gallery.commentLinks
import com.hippo.ehviewer.bridge.gallery.commentVote
import com.hippo.ehviewer.bridge.gallery.commentVoteStatusRows
import com.hippo.ehviewer.client.EhEngine
import com.hippo.ehviewer.client.EhFilter.remember
import com.hippo.ehviewer.client.EhUrl
import com.hippo.ehviewer.client.data.ListUrlBuilder
import com.hippo.ehviewer.collectAsState
import com.hippo.ehviewer.ui.Screen
import com.hippo.ehviewer.ui.jumpToReaderByPage
import com.hippo.ehviewer.ui.main.GalleryCommentCard
import com.hippo.ehviewer.ui.main.NavigationIcon
import com.hippo.ehviewer.ui.openBrowser
import com.hippo.ehviewer.ui.tools.addBBCodeTextContextMenuItems
import com.hippo.ehviewer.ui.tools.awaitConfirmationOrCancel
import com.hippo.ehviewer.ui.tools.awaitSelectItem
import com.hippo.ehviewer.ui.tools.normalizeSpan
import com.hippo.ehviewer.ui.tools.showNoButton
import com.hippo.ehviewer.ui.tools.toBBCode
import com.hippo.ehviewer.ui.tools.updateSpan
import com.hippo.ehviewer.util.ReadableTime
import com.hippo.ehviewer.util.addTextToClipboard
import com.hippo.ehviewer.util.displayString
import com.ramcosta.composedestinations.annotation.Destination
import com.ramcosta.composedestinations.annotation.RootGraph
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import moe.tarsin.navigate
import moe.tarsin.snackbar

private inline fun SpannableStringBuilder.withSpans(
  @ColorInt color: Int,
  builderAction: SpannableStringBuilder.() -> Unit,
) =
  inSpans(
    RelativeSizeSpan(0.8f),
    StyleSpan(Typeface.BOLD),
    ForegroundColorSpan(color),
    builderAction = builderAction,
  )

@Composable
fun processComment(
  comment: GalleryComment,
  imageGetter: Html.ImageGetter,
) =
  comment.comment.parseAsHtml(imageGetter = imageGetter).let { text ->
    buildSpannedString {
      append(text)
      commentLinks(text.toString()).forEach { (start, end) ->
        if (getSpans<URLSpan>(start, end).isEmpty()) {
          setSpan(
            URLSpan(text.subSequence(start, end).toString()),
            start,
            end,
            Spannable.SPAN_EXCLUSIVE_EXCLUSIVE,
          )
        }
      }
      val color = MaterialTheme.colorScheme.onSurfaceVariant.toArgb()
      if (comment.id != 0L && comment.score != 0) {
        val score = comment.score
        val scoreString = if (score > 0) "+$score" else score.toString()
        append("  ")
        withSpans(color) {
          append(scoreString)
        }
      }
      if (comment.lastEdited != 0L) {
        append("\n\n")
        withSpans(color) {
          append(
            stringResource(
              R.string.last_edited,
              ReadableTime.getTimeAgo(comment.lastEdited),
            )
          )
        }
      }
    }
  }

private val MinimumContentPaddingEditText = 88.dp

@Destination<RootGraph>
@Composable
fun AnimatedVisibilityScope.GalleryCommentsScreen(gid: Long, navigator: DestinationsNavigator) =
  Screen(navigator) {
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior()
    var commenting by rememberSaveable { mutableStateOf(false) }
    val animateItems by Settings.animateItems.collectAsState()

    val galleryDetail = remember { detailCache[gid]!! }
    val userCommentBackField = remember { mutableStateOf(TextFieldValue()) }
    var userComment by userCommentBackField
    var commentId by remember { mutableLongStateOf(-1) }
    var comments by remember(galleryDetail) { mutableStateOf(galleryDetail.comments) }
    LaunchedEffect(comments) {
      galleryDetail.comments = comments
    }
    var refreshing by remember { mutableStateOf(false) }
    var isRefreshing by remember { mutableStateOf(false) }
    val lazyListState = rememberLazyListState()
    val density = LocalDensity.current

    suspend fun refreshComment(showAll: Boolean) {
      val url =
        EhUrl.getGalleryDetailUrl(galleryDetail.gid, galleryDetail.token, allComment = showAll)
      val detail = EhEngine.getGalleryDetail(url)
      comments = detail.comments
    }

    val copyComment = stringResource(R.string.copy_comment_text)
    val blockCommenter = stringResource(R.string.block_commenter)
    val editComment = stringResource(R.string.edit_comment)
    val cancelVoteUp = stringResource(R.string.cancel_vote_up)
    val cancelVoteDown = stringResource(R.string.cancel_vote_down)
    val voteUp = stringResource(R.string.vote_up)
    val voteDown = stringResource(R.string.vote_down)
    val checkVoteStatus = stringResource(R.string.check_vote_status)
    val editCommentSuccess = stringResource(R.string.edit_comment_successfully)
    val commentSuccess = stringResource(R.string.comment_successfully)
    val editCommentFail = stringResource(R.string.edit_comment_failed)
    val commentFail = stringResource(R.string.comment_failed)
    val filterAdded = stringResource(R.string.filter_added)
    val voteUpSucceed = stringResource(R.string.vote_up_successfully)
    val cancelVoteUpSucceed = stringResource(R.string.cancel_vote_up_successfully)
    val voteDownSucceed = stringResource(R.string.vote_down_successfully)
    val cancelVoteDownSucceed = stringResource(R.string.cancel_vote_down_successfully)
    val voteFailed = stringResource(R.string.vote_failed)

    val focusManager = LocalFocusManager.current

    suspend fun showCommentVoteStatus(status: String) {
      val data = commentVoteStatusRows(status)
      // Wait cancellation
      showNoButton<Unit> {
        Column {
          data.forEach { (name, vote) ->
            ListItem(
              headlineContent = {
                Text(text = name)
              },
              trailingContent = {
                Text(text = vote)
              },
            )
          }
        }
      }
    }

    // Rust orders each step (`eh_domain::screen::gallery_comments`); these run them.
    val scope = contextOf<CoroutineScope>()
    val controller = remember {
      GalleryCommentsController(
        steps =
          object : GalleryCommentsSteps {
            override fun editing() = commentId != -1L

            override fun clearDraft() {
              userComment = TextFieldValue()
              commentId = -1L
            }

            override fun openComposer() {
              commenting = true
            }

            override fun closeComposer() {
              commenting = false
            }

            override suspend fun clearFocus() = withUIContext { focusManager.clearFocus() }

            override suspend fun postComment() = withIOContext {
              val url = EhUrl.getGalleryDetailUrl(galleryDetail.gid, galleryDetail.token)
              val bbcode = userComment.annotatedString.normalizeSpan().toBBCode()
              EhEngine.commentGallery(url, bbcode, commentId)
            }

            override fun showComments(list: GalleryCommentList) {
              comments = list
            }

            override suspend fun say(message: CommentsMessage, error: Throwable?) {
              val text =
                when (message) {
                  CommentsMessage.POSTED -> commentSuccess
                  CommentsMessage.EDITED -> editCommentSuccess
                  CommentsMessage.POST_FAILED -> commentFail
                  CommentsMessage.EDIT_FAILED -> editCommentFail
                  CommentsMessage.FILTER_ADDED -> filterAdded
                  CommentsMessage.VOTE_FAILED -> voteFailed
                }
              snackbar(if (error == null) text else text + "\n" + error.displayString())
            }

            override suspend fun sayVoted(message: CommentVoteMessage) {
              snackbar(
                when (message) {
                  CommentVoteMessage.VOTED_UP -> voteUpSucceed
                  CommentVoteMessage.CANCELLED_UP -> cancelVoteUpSucceed
                  CommentVoteMessage.VOTED_DOWN -> voteDownSucceed
                  CommentVoteMessage.CANCELLED_DOWN -> cancelVoteDownSucceed
                }
              )
            }

            override suspend fun pickAction(actions: List<CommentAction>): CommentAction {
              val labels = actions.map { action ->
                when (action) {
                  CommentAction.COPY -> copyComment
                  CommentAction.BLOCK -> blockCommenter
                  CommentAction.EDIT -> editComment
                  CommentAction.VOTE_UP -> voteUp
                  CommentAction.CANCEL_VOTE_UP -> cancelVoteUp
                  CommentAction.VOTE_DOWN -> voteDown
                  CommentAction.CANCEL_VOTE_DOWN -> cancelVoteDown
                  CommentAction.VOTE_STATUS -> checkVoteStatus
                }
              }
              return actions[awaitSelectItem(labels)]
            }

            override fun copyText(comment: GalleryComment) =
              addTextToClipboard(comment.comment.parseAsHtml())

            override suspend fun confirmBlock(commenter: String) {
              awaitConfirmationOrCancel {
                Text(text = stringResource(R.string.filter_the_commenter, commenter))
              }
            }

            override fun rememberFilter(commenter: String) {
              Filter(FilterMode.COMMENTER, commenter).remember()
            }

            override fun hideCommenter(commenter: String) {
              comments =
                comments.copy(comments = comments.comments.filterNot { it.user == commenter })
            }

            override fun loadDraft(comment: GalleryComment) {
              userComment = TextFieldValue(AnnotatedString.fromHtml(comment.comment))
              commentId = comment.id
            }

            override suspend fun castVote(comment: GalleryComment, up: Boolean) =
              with(galleryDetail) {
                EhEngine.voteComment(apiUid, apiKey, gid, token, comment.id, commentVote(up)).vote
              }

            override suspend fun reloadAll() = withIOContext { refreshComment(true) }

            override suspend fun showVoteStatus(comment: GalleryComment) =
              showCommentVoteStatus(comment.voteState!!)

            override fun showLoadingMore() {
              refreshing = true
            }

            override fun hideLoadingMore() {
              refreshing = false
            }

            override fun showRefreshing() {
              isRefreshing = true
            }

            override fun hideRefreshing() {
              isRefreshing = false
            }

            override fun listUploads(author: String?) =
              navigate(
                ListUrlBuilder(
                    mode = ListUrlBuilder.MODE_UPLOADER,
                    keyword = author,
                  )
                  .asDst()
              )

            override fun shownIds() =
              LongArray(comments.comments.size) { index -> comments.comments[index].id }

            override suspend fun scrollTo(index: Int) = lazyListState.animateScrollToItem(index)

            override fun openInReader(url: String) = jumpToReaderByPage(url, galleryDetail)

            override fun openInApp(url: String) = navWithUrl(url)

            override fun openInBrowser(url: String) = openBrowser(url)
          },
        scope = scope,
      )
    }
    val animationProgress by
      animateFloatMergePredictiveBackAsState(enable = commenting) {
        controller.composerDismissed()
      }
    val hasSignedIn by Settings.hasSignedIn.collectAsState()
    val look =
      remember(hasSignedIn, commenting, comments.hasMore) {
        planCommentsLook(hasSignedIn, commenting, comments.hasMore)
      }
    Scaffold(
      modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
      topBar = {
        TopAppBar(
          title = { Text(text = stringResource(id = R.string.gallery_comments)) },
          navigationIcon = { NavigationIcon() },
          scrollBehavior = scrollBehavior,
        )
      },
      floatingActionButton = {
        if (look.offerReply) {
          FloatingActionButton(
            onClick = { controller.replyTapped() },
            modifier = Modifier.snackBarPadding(),
          ) {
            Icon(imageVector = Icons.AutoMirrored.Default.Reply, contentDescription = null)
          }
        }
      },
    ) { paddingValues ->
      val keylineMargin = dimensionResource(id = com.hippo.ehviewer.R.dimen.keyline_margin)
      var editTextMeasured by remember { mutableStateOf(MinimumContentPaddingEditText) }
      val refreshState = rememberPullToRefreshState()
      PullToRefreshBox(
        isRefreshing = isRefreshing,
        onRefresh = { controller.pulled() },
        modifier = Modifier.imePadding().padding(top = paddingValues.calculateTopPadding()),
        state = refreshState,
        indicator = {
          PullToRefreshDefaults.LoadingIndicator(
            modifier = Modifier.align(Alignment.TopCenter),
            isRefreshing = isRefreshing,
            state = refreshState,
          )
        },
      ) {
        val additionalPadding =
          when (look.padding) {
            CommentsPadding.COMPOSER -> editTextMeasured
            CommentsPadding.MINIMUM -> MinimumContentPaddingEditText
            CommentsPadding.NONE -> 0.dp
          }
        val layoutDirection = LocalLayoutDirection.current
        LazyColumn(
          modifier = Modifier.fillMaxSize().padding(horizontal = keylineMargin),
          state = lazyListState,
          verticalArrangement = Arrangement.spacedBy(8.dp),
          contentPadding =
            PaddingValues(
              start = paddingValues.calculateStartPadding(layoutDirection),
              end = paddingValues.calculateEndPadding(layoutDirection),
              bottom = paddingValues.calculateBottomPadding() + additionalPadding,
            ),
        ) {
          items(
            items = comments.comments,
            key = { it.id },
          ) { item ->
            GalleryCommentCard(
              modifier = Modifier.thenIf(animateItems) { animateItem() },
              comment = item,
              onUserClick = { controller.authorTapped(item) },
              onCardClick = { controller.commentTapped(item) },
              onUrlClick = { controller.linkTapped(it) },
              processComment = { c, ig -> processComment(c, ig) },
            )
          }
          if (comments.hasMore) {
            item {
              Crossfade(
                targetState = refreshing,
                modifier = Modifier.padding(keylineMargin),
                label = "refreshing",
              ) {
                Box(
                  modifier = Modifier.fillMaxWidth().height(40.dp),
                  contentAlignment = Alignment.Center,
                ) {
                  if (it) {
                    CircularWavyProgressIndicator()
                  } else {
                    TextButton(
                      onClick = { controller.moreTapped() },
                      shapes = ButtonDefaults.shapes(),
                      modifier = Modifier.fillMaxWidth(),
                    ) {
                      Text(text = stringResource(id = R.string.click_more_comments))
                    }
                  }
                }
              }
            }
          }
        }
        if (!isAtLeastP) {
          // Workaround for crash when 0-sized TextField is focused
          // https://issuetracker.google.com/440964236
          Box(Modifier.size(1.dp).focusable())
        }
        Surface(
          modifier =
            Modifier.align(Alignment.BottomCenter)
              .layout { measurable, constraints ->
                val origin = measurable.measure(constraints)
                val width = lerp(origin.width, 0, animationProgress)
                val height = lerp(origin.height, 0, animationProgress)
                val placeable = measurable.measure(Constraints.fixed(width, height))
                layout(width, height) {
                  placeable.placeRelative(0, 0)
                }
              }
              .graphicsLayer {
                shape = RoundedCornerShape((animationProgress * 100).roundToInt())
                clip = true
              }
              .height(IntrinsicSize.Min),
          color = MaterialTheme.colorScheme.primaryContainer,
        ) {
          Row(
            modifier =
              Modifier.fillMaxWidth().navigationBarsPadding().onGloballyPositioned { coordinates ->
                editTextMeasured =
                  max(
                    with(density) { coordinates.size.height.toDp() },
                    MinimumContentPaddingEditText,
                  )
              }
          ) {
            val color = MaterialTheme.colorScheme.onPrimaryContainer
            BasicTextField(
              value = userComment,
              onValueChange = { textFieldValue ->
                userComment = textFieldValue.updateSpan(userComment)
              },
              modifier =
                Modifier.weight(1f)
                  .padding(keylineMargin)
                  .addBBCodeTextContextMenuItems(userCommentBackField),
              textStyle = MaterialTheme.typography.bodyLarge.merge(color = color),
              cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
            )
            IconButton(
              onClick = { controller.sendTapped() },
              shapes = IconButtonDefaults.shapes(),
              modifier = Modifier.align(Alignment.CenterVertically).padding(16.dp),
            ) {
              Icon(
                imageVector = Icons.AutoMirrored.Default.Send,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onPrimaryContainer,
              )
            }
          }
        }
      }
    }
  }
