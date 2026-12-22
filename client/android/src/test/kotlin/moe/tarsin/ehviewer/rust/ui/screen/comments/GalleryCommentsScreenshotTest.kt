package moe.tarsin.ehviewer.rust.ui.screen.comments

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EXPANDED
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.screen.detail.card
import moe.tarsin.ehviewer.rust.ui.screen.detail.run
import moe.tarsin.ehviewer.rust.ui.show
import moe.tarsin.ehviewer.rust.ui.wholeList
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.CommentAction
import uniffi.ehviewer.CommentActionRow
import uniffi.ehviewer.CommentsDialog
import uniffi.ehviewer.CommentsPadding
import uniffi.ehviewer.CommentsSnapshot
import uniffi.ehviewer.DraftSpan
import uniffi.ehviewer.DraftStyle
import uniffi.ehviewer.VoterRow

/**
 * The comments screen in the states of the original's baselines of the directory
 * `gallery_comments`.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class GalleryCommentsScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val thread =
    listOf(
      card(
        0,
        "Sample uploader (Uploader)",
        listOf(run("Thanks for reading. "), run("Part two", bold = true), run(" is coming soon.")),
        "Mar 1, 2020",
      ),
      card(
        1,
        "Reader one",
        listOf(
          run(
            "Lovely art and a well paced story. The colours in the later chapters stand out, and the ending ties every thread together."
          )
        ),
        score = "+5",
      ),
      card(
        2,
        "Reader two",
        listOf(
          run("My own comment, "),
          uniffi.ehviewer.BodyRun.Text("edited", false, false, true, false, null),
          run(" once to fix a typo in the second sentence."),
        ),
        score = "+3",
        edited = "Last edited: Mar 3, 2020",
      ),
      card(
        3,
        "Reader three",
        listOf(run("A comment I voted up, because it explains the translation notes at the end.")),
        score = "-2",
      ),
      card(4, "Reader seven", listOf(run("#c1109", link = "#c1109"), run(" has the answer."))),
      card(
        5,
        "Reader four",
        listOf(
          run(
            "https://e-hentai.org/g/3000002/a1b2c3d4e5/",
            link = "https://e-hentai.org/g/3000002/a1b2c3d4e5/",
          )
        ),
      ),
      card(
        6,
        "Reader five",
        listOf(
          run(
            "https://e-hentai.org/s/abcdef1234/4000001-3",
            link = "https://e-hentai.org/s/abcdef1234/4000001-3",
          )
        ),
      ),
      card(
        7,
        "Reader six",
        listOf(run("https://example.org/artist", link = "https://example.org/artist")),
      ),
      card(8, "Reader eight", listOf(run("#c9999", link = "#c9999"), run(" was removed."))),
      card(
        9,
        "Reader ten",
        listOf(run("A longer comment, which runs over two lines on a phone, about chapter 2.")),
      ),
      card(10, "Reader eleven", listOf(run("Last one."))),
    )

  private fun render(
    commenting: Boolean = false,
    draft: String = "",
    draftSpans: List<DraftSpan> = emptyList(),
    dialog: CommentsDialog? = null,
    reply: Boolean = !commenting,
  ) {
    val snapshot =
      CommentsSnapshot(
        thread,
        wholeList(thread.size),
        false,
        "Click to load more comments",
        reply,
        if (commenting) CommentsPadding.COMPOSER else CommentsPadding.MINIMUM,
        commenting,
        draft,
        draftSpans,
        emptyList(),
        false,
        false,
        dialog,
        null,
      )
    composeRule.show {
      GalleryCommentsScreen(
        FakeCommentsScreen(snapshot).view,
        "Gallery Comments",
        DialogLabels("OK", "Cancel"),
        onBack = {},
      )
    }
  }

  private fun shot(name: String) = composeRule.capture("gallery_comments", name)

  @Test
  @Config(qualifiers = COMPACT)
  fun compactComments() {
    render()
    shot("compact_comments")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedComments() {
    render()
    shot("expanded_comments")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactComposer() {
    render(commenting = true)
    shot("compact_composer")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactEditing() {
    render(
      commenting = true,
      draft = "My own comment, edited once to fix a typo in the second sentence.",
      draftSpans = listOf(DraftSpan(DraftStyle.UNDERLINE, 16u, 22u)),
    )
    shot("compact_editing")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactCommentMenu() {
    val rows =
      listOf(
        CommentActionRow(CommentAction.COPY, "Copy comment text"),
        CommentActionRow(CommentAction.BLOCK, "Block the commenter"),
        CommentActionRow(CommentAction.VOTE_UP, "Vote up"),
        CommentActionRow(CommentAction.VOTE_DOWN, "Vote down"),
        CommentActionRow(CommentAction.VOTE_STATUS, "View vote details"),
      )
    render(dialog = CommentsDialog.Actions(rows))
    shot("compact_comment_menu")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactBlockConfirm() {
    render(dialog = CommentsDialog.ConfirmBlock("Block Reader one? Their comments are hidden."))
    shot("compact_block_confirm")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactVoteStatus() {
    render(
      dialog =
        CommentsDialog.VoteStatus(
          listOf(VoterRow("alice", "+1"), VoterRow("bob", "-1"), VoterRow("carol", "+1"))
        )
    )
    shot("compact_vote_status")
  }
}
