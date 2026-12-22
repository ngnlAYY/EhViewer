package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.component.gallery.CommentCardView
import uniffi.ehviewer.CommentsPreview
import uniffi.ehviewer.GalleryDetailScreenInterface

/** The test tag of the card of comments. */
const val DETAIL_COMMENTS_TAG = "detail-comments"

/** The test tag of the footer of the card of comments. */
const val DETAIL_COMMENTS_FOOTER_TAG = "detail-comments-footer"

/** The lines of a previewed comment's text. */
private const val PREVIEW_COMMENT_LINES = 5

/** The cards of the first comments and the footer that opens the comments screen. */
@Composable
internal fun DetailComments(
  comments: CommentsPreview,
  screen: GalleryDetailScreenInterface,
  modifier: Modifier = Modifier,
) {
  Column(
    modifier.testTag(DETAIL_COMMENTS_TAG),
    verticalArrangement = Arrangement.spacedBy(8.dp),
  ) {
    for (card in comments.comments) {
      key(card.id) {
        CommentCardView(
          card,
          onClick = screen::comments,
          onAuthor = screen::comments,
          onLink = screen::commentLink,
          maxLines = PREVIEW_COMMENT_LINES,
        )
      }
    }
    Text(
      comments.footer,
      Modifier.fillMaxWidth()
        .clickable(onClick = screen::comments)
        .testTag(DETAIL_COMMENTS_FOOTER_TAG),
      textAlign = TextAlign.Center,
      style = MaterialTheme.typography.bodyLarge,
    )
  }
}
