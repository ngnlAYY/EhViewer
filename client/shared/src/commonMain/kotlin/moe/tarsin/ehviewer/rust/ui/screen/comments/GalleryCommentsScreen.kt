package moe.tarsin.ehviewer.rust.ui.screen.comments

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.contextmenu.data.TextContextMenuKeys
import androidx.compose.foundation.text.contextmenu.modifier.appendTextContextMenuComponents
import androidx.compose.foundation.text.contextmenu.modifier.filterTextContextMenuComponents
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Send
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EntryView
import moe.tarsin.ehviewer.rust.ui.NoticeEffect
import moe.tarsin.ehviewer.rust.ui.backProgress
import moe.tarsin.ehviewer.rust.ui.component.BackEasing
import moe.tarsin.ehviewer.rust.ui.component.ConfirmDialog
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import moe.tarsin.ehviewer.rust.ui.component.EhTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.SentTexts
import moe.tarsin.ehviewer.rust.ui.component.gallery.CommentCardView
import moe.tarsin.ehviewer.rust.ui.component.itemAnimation
import moe.tarsin.ehviewer.rust.ui.component.textMenuItem
import moe.tarsin.ehviewer.rust.ui.shown
import moe.tarsin.ehviewer.rust.ui.snackbarPadding
import uniffi.ehviewer.CommentsDialog
import uniffi.ehviewer.CommentsPadding
import uniffi.ehviewer.CommentsScreenInterface
import uniffi.ehviewer.CommentsSnapshot
import uniffi.ehviewer.DraftFormat
import uniffi.ehviewer.DraftSpan
import uniffi.ehviewer.DraftStyle

/** The test tag of the comments screen's list. */
const val COMMENTS_LIST_TAG = "comments-list"

/** The test tag of the comment at an index. */
fun commentTag(index: Int): String = "comment-$index"

/** The test tag of the button that loads more comments. */
const val COMMENTS_MORE_TAG = "comments-more"

/** The test tag of the reply button. */
const val REPLY_TAG = "comments-reply"

/** The test tag of the composer's text field. */
const val COMPOSER_TAG = "comments-composer"

/** The test tag of the composer's send button. */
const val SEND_TAG = "comments-send"

/** The test tag of the row of a comment action in the comment menu. */
fun commentActionTag(name: String): String = "comment-action-$name"

/** The room under the last comment that the reply button needs. */
private val ReplyPadding = 88.dp

/** The height of the composer before it is measured. */
private val ComposerPadding = 88.dp

/**
 * The comments of a gallery: a card per comment, the button for older comments, a reply button that
 * opens the composer, and the menu, the question and the vote details of a comment. A pull
 * refreshes the list.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun GalleryCommentsScreen(
  view: EntryView<CommentsScreenInterface, CommentsSnapshot>,
  title: String,
  labels: DialogLabels,
  onBack: () -> Unit,
  modifier: Modifier = Modifier,
) {
  val screen = view.handle
  val state = view.shown() ?: return
  val scroll = TopAppBarDefaults.pinnedScrollBehavior()
  val listState = rememberLazyListState()
  val current = rememberUpdatedState(state)
  LaunchedEffect(view) {
    snapshotFlow { current.value }
      .collect {
        // A touch cancels the animation, which must not end the collection.
        screen.takeScroll()?.let { launch { listState.animateScrollToItem(it.toInt()) } }
      }
  }
  NoticeEffect(state.notice, screen::dismissNotice)
  var composerHeight by remember { mutableStateOf(ComposerPadding) }
  val density = LocalDensity.current
  val closing = composerClosing(state.commenting, screen::dismissComposer)
  val composerVisible by remember { derivedStateOf { closing.value < 1f } }
  Scaffold(
    modifier = modifier.fillMaxSize().nestedScroll(scroll.nestedScrollConnection),
    topBar = { EhTopAppBar(title = title, onBack = onBack, scrollBehavior = scroll) },
    floatingActionButton = {
      if (state.offerReply) {
        FloatingActionButton(
          onClick = screen::reply,
          modifier = Modifier.snackbarPadding().testTag(REPLY_TAG),
        ) {
          Icon(EhIcons.Reply, contentDescription = null)
        }
      }
    },
  ) { inner ->
    val direction = LocalLayoutDirection.current
    val navigation = WindowInsets.navigationBars.asPaddingValues()
    val bottom =
      when (state.padding) {
        CommentsPadding.COMPOSER -> composerHeight
        CommentsPadding.MINIMUM -> ReplyPadding
        CommentsPadding.NONE -> 0.dp
      }
    // The activity is edge to edge, so the keyboard covers the window unless the content avoids it.
    Box(Modifier.fillMaxSize().imePadding()) {
      PullToRefreshBox(
        isRefreshing = state.refreshing,
        onRefresh = screen::pull,
        modifier = Modifier.fillMaxSize(),
      ) {
        LazyColumn(
          modifier = Modifier.fillMaxSize().testTag(COMMENTS_LIST_TAG),
          state = listState,
          contentPadding =
            PaddingValues(
              start = 16.dp + inner.calculateStartPadding(direction),
              top = inner.calculateTopPadding(),
              end = 16.dp + inner.calculateEndPadding(direction),
              bottom =
                inner.calculateBottomPadding() + navigation.calculateBottomPadding() + bottom,
            ),
          verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
          itemsIndexed(
            state.comments,
            key = { _, card -> card.id },
            contentType = { _, _ -> "comment" },
          ) { index, card ->
            CommentCardView(
              card,
              onClick = { screen.commentTapped(index.toUInt()) },
              onAuthor = { screen.authorTapped(index.toUInt()) },
              onLink = screen::linkTapped,
              modifier = itemAnimation().testTag(commentTag(index)),
            )
          }
          if (state.hasMore || state.loadingMore) {
            item(key = "more", contentType = "more") {
              Box(
                Modifier.fillMaxWidth()
                  .clickable(enabled = !state.loadingMore, onClick = screen::more)
                  .padding(16.dp)
                  .testTag(COMMENTS_MORE_TAG),
                contentAlignment = Alignment.Center,
              ) {
                if (state.loadingMore) CircularWavyProgressIndicator()
                else Text(state.moreText, style = MaterialTheme.typography.bodyLarge)
              }
            }
          }
        }
      }
      if (composerVisible) {
        Composer(
          state = state,
          screen = screen,
          modifier =
            Modifier.align(Alignment.BottomCenter)
              .onSizeChanged { composerHeight = with(density) { it.height.toDp() } }
              .graphicsLayer {
                val c = closing.value
                scaleX = 1f - c
                scaleY = 1f - c
                transformOrigin = TransformOrigin(0.5f, 1f)
                shape = RoundedCornerShape((c * 100).roundToInt())
                clip = true
              },
        )
      }
    }
  }
  CommentsDialogs(state, screen, labels)
}

/**
 * How far the composer is closed: 0 while it is open, 1 once it is gone. It springs open and shut
 * as [commenting] changes and follows a back gesture in progress; Back asks [onDismiss] to close
 * it.
 */
@Composable
private fun composerClosing(commenting: Boolean, onDismiss: () -> Unit): State<Float> {
  var dismissed by remember { mutableStateOf(false) }
  LaunchedEffect(commenting) { dismissed = false }
  val open = commenting && !dismissed
  val gesture =
    backProgress(open) {
      dismissed = true
      onDismiss()
    }
  val closing = remember { Animatable(if (open) 0f else 1f) }
  LaunchedEffect(open) {
    snapshotFlow { gesture.value }
      .collectLatest { progress ->
        if (progress > 0f) closing.snapTo(BackEasing.transform(progress))
        else closing.animateTo(if (open) 0f else 1f, spring())
      }
  }
  return closing.asState()
}

/**
 * The text field of a new or edited comment over the bottom of the screen, and its send button. The
 * draft shows its styles; the text menu of a selection adds the formats Rust names, and Rust keeps
 * the styles through every edit.
 */
@Composable
private fun Composer(
  state: CommentsSnapshot,
  screen: CommentsScreenInterface,
  modifier: Modifier = Modifier,
) {
  val draft = state.draft
  var value by remember {
    mutableStateOf(TextFieldValue(styled(draft, state.draftSpans), TextRange(draft.length)))
  }
  val sent = remember { SentTexts() }
  LaunchedEffect(draft, state.draftSpans) {
    val echo = sent.echoes(draft)
    if (draft == value.text) {
      value = value.copy(annotatedString = styled(draft, state.draftSpans))
    } else if (!echo) {
      value = TextFieldValue(styled(draft, state.draftSpans), TextRange(draft.length))
    }
  }
  Surface(modifier.fillMaxWidth(), color = MaterialTheme.colorScheme.primaryContainer) {
    Row(
      Modifier.padding(start = 16.dp, top = 8.dp, end = 8.dp, bottom = 8.dp)
        .windowInsetsPadding(WindowInsets.navigationBars),
      verticalAlignment = Alignment.Bottom,
    ) {
      BasicTextField(
        value = value,
        onValueChange = { next ->
          value =
            if (next.text == value.text) {
              next.copy(annotatedString = value.annotatedString)
            } else {
              sent.add(next.text)
              next.copy(annotatedString = styled(next.text, screen.setDraft(next.text)))
            }
        },
        modifier =
          Modifier.weight(1f)
            .heightIn(min = 64.dp, max = 200.dp)
            .testTag(COMPOSER_TAG)
            .appendTextContextMenuComponents {
              val selection = value.selection
              if (selection.collapsed) return@appendTextContextMenuComponents
              for (entry in state.formats) {
                textMenuItem(entry.format, entry.label) {
                  val styles =
                    screen.formatDraft(
                      selection.min.toUInt(),
                      selection.max.toUInt(),
                      entry.format,
                    )
                  value = TextFieldValue(styled(value.text, styles), TextRange(selection.max))
                }
              }
            }
            .filterTextContextMenuComponents { it.key in KeptMenuKeys || it.key is DraftFormat },
        textStyle =
          MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface),
        cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
      )
      IconButton(onClick = screen::send, modifier = Modifier.testTag(SEND_TAG)) {
        Icon(Icons.AutoMirrored.Filled.Send, contentDescription = null)
      }
    }
  }
}

/** The entries of the platform's text menu the composer keeps next to its formats. */
private val KeptMenuKeys =
  setOf(
    TextContextMenuKeys.CutKey,
    TextContextMenuKeys.CopyKey,
    TextContextMenuKeys.PasteKey,
    TextContextMenuKeys.SelectAllKey,
  )

/** [text] with the draft's [spans] drawn in their styles. */
private fun styled(text: String, spans: List<DraftSpan>) =
  AnnotatedString(
    text,
    spans.map { span ->
      val end = span.end.toInt().coerceAtMost(text.length)
      AnnotatedString.Range(span.style.toSpanStyle(), span.start.toInt().coerceAtMost(end), end)
    },
  )

private fun DraftStyle.toSpanStyle() =
  when (this) {
    DraftStyle.BOLD -> SpanStyle(fontWeight = FontWeight.Bold)
    DraftStyle.ITALIC -> SpanStyle(fontStyle = FontStyle.Italic)
    DraftStyle.UNDERLINE -> SpanStyle(textDecoration = TextDecoration.Underline)
    DraftStyle.STRIKETHROUGH -> SpanStyle(textDecoration = TextDecoration.LineThrough)
  }

/** The menu, the question and the vote details of the comments screen. */
@Composable
private fun CommentsDialogs(
  state: CommentsSnapshot,
  screen: CommentsScreenInterface,
  labels: DialogLabels,
) {
  when (val dialog = state.dialog) {
    null -> Unit
    is CommentsDialog.Actions ->
      EhDialogFrame(onDismissRequest = screen::dismissDialog) {
        Column(Modifier.padding(vertical = 8.dp).verticalScroll(rememberScrollState())) {
          for (row in dialog.rows) {
            Text(
              row.label,
              Modifier.fillMaxWidth()
                .clickable { screen.pickAction(row.action) }
                .padding(horizontal = 24.dp, vertical = 16.dp)
                .testTag(commentActionTag(row.action.name)),
              style = MaterialTheme.typography.bodyLarge,
            )
          }
        }
      }
    is CommentsDialog.ConfirmBlock ->
      ConfirmDialog(
        message = dialog.message,
        confirmText = labels.confirm,
        dismissText = labels.dismiss,
        onConfirm = screen::confirm,
        onDismiss = screen::dismissDialog,
      )
    is CommentsDialog.VoteStatus ->
      EhDialogFrame(onDismissRequest = screen::dismissDialog) {
        Column(Modifier.padding(24.dp).verticalScroll(rememberScrollState())) {
          for (voter in dialog.rows) {
            Row(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
              Text(voter.name, Modifier.weight(1f))
              Text(voter.vote, Modifier.padding(start = 16.dp))
            }
          }
        }
      }
  }
}
