package moe.tarsin.ehviewer.rust.ui

import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.captureScreenRoboImage
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.reader.FakeReader
import moe.tarsin.ehviewer.rust.ui.reader.ReaderScreen
import moe.tarsin.ehviewer.rust.ui.reader.pageTag
import moe.tarsin.ehviewer.rust.ui.reader.readerSnapshot
import moe.tarsin.ehviewer.rust.ui.reader.reading
import moe.tarsin.ehviewer.rust.ui.screen.comments.FakeCommentsScreen
import moe.tarsin.ehviewer.rust.ui.screen.comments.GalleryCommentsScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.FakeDetailScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.GalleryDetailScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.commentsSnapshot
import moe.tarsin.ehviewer.rust.ui.screen.detail.content
import moe.tarsin.ehviewer.rust.ui.screen.detail.detail
import moe.tarsin.ehviewer.rust.ui.screen.detail.loadedPage
import moe.tarsin.ehviewer.rust.ui.screen.detail.previewCells
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DownloadsScreen
import moe.tarsin.ehviewer.rust.ui.screen.downloads.FakeDownloadsSurface
import moe.tarsin.ehviewer.rust.ui.screen.downloads.fakeDownloadCard
import moe.tarsin.ehviewer.rust.ui.screen.downloads.fakeDownloadsSnapshot
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.ActionRow
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.DetailBody
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.DetailState
import uniffi.ehviewer.DownloadsPill
import uniffi.ehviewer.DownloadsPillKind
import uniffi.ehviewer.GalleryAction

/** The places of a long name, at 360 dp. */
@OptIn(ExperimentalRoborazziApi::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = PHONE)
class LongNamesScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun show(content: @Composable () -> Unit) = composeRule.show {
    CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(FakeImages())) {
      content()
    }
  }

  private fun shot(name: String) = composeRule.capture("long_names", name)

  /** Captures the whole screen, a dialog's window with it. */
  private fun screenShot(name: String) {
    composeRule.mainClock.advanceTimeBy(2_000)
    composeRule.waitForIdle()
    captureScreenRoboImage("$SCREENSHOTS/long_names/$name.png", EXACT)
  }

  private fun detailScreen(snapshot: DetailSnapshot) {
    val session = FakeDetailScreen(snapshot)
    show {
      GalleryDetailScreen(
        session.view,
        session.actions,
        session.update,
        DialogLabels("OK", "Cancel"),
        onBack = {},
      )
    }
  }

  private fun titled(title: String = LONG_TITLE, uploader: String = "alice") =
    detail(
        DetailBody.Content(
          content(DetailState.Loaded(loadedPage(previewCells(30)))).copy(uploader = uploader)
        )
      )
      .copy(title = title)

  private fun sheet(sheet: ActionSheet) =
    detailScreen(detail(actions = ActionsSnapshot(sheet, null)))

  @Test
  fun detailExpanded() {
    detailScreen(titled())
    shot("detail_expanded")
  }

  @Test
  fun detailCollapsed() {
    detailScreen(titled())
    composeRule.onNode(hasScrollToNodeAction()).performTouchInput { swipeUp() }
    shot("detail_collapsed")
  }

  @Test
  fun detailLongUploader() {
    detailScreen(titled(CJK_TITLE, LONG_WORD))
    shot("detail_long_uploader")
  }

  @Test
  fun actionMenu() {
    sheet(
      ActionSheet.Menu(
        LONG_TITLE,
        listOf(
          ActionRow(GalleryAction.READ, "Read"),
          ActionRow(GalleryAction.DOWNLOAD, "Download"),
          ActionRow(GalleryAction.FAVORITE, "Add to favorites"),
        ),
      )
    )
    screenShot("action_menu")
  }

  @Test
  fun removalQuestion() {
    sheet(
      ActionSheet.ConfirmRemove(
        "Remove download item",
        "Remove $LONG_TITLE from download list ?",
        "Delete image files",
        true,
      )
    )
    screenShot("removal_question")
  }

  @Test
  fun commentsBar() {
    show {
      GalleryCommentsScreen(
        FakeCommentsScreen(commentsSnapshot()).view,
        "Commentaires de la galerie",
        DialogLabels("OK", "Cancel"),
        onBack = {},
      )
    }
    shot("comments_bar")
  }

  @Test
  fun downloadCardWithPill() {
    val card =
      fakeDownloadCard(0)
        .copy(
          title = LONG_TITLE,
          uploader = LONG_WORD,
          update = DownloadsPill(DownloadsPillKind.AVAILABLE, "Update available"),
        )
    val surface = FakeDownloadsSurface(fakeDownloadsSnapshot(count = 1).copy(cards = listOf(card)))
    show {
      DownloadsScreen(
        surface.view,
        surface.bar,
        surface.actions,
        surface.update,
        DialogLabels("OK", "Cancel"),
        onMenu = {},
      )
    }
    shot("download_card")
  }

  @Test
  fun readerBar() {
    val session = FakeReader(readerSnapshot(reading(bars = true).copy(title = LONG_TITLE)))
    show { ReaderScreen(session.view, DialogLabels("OK", "Cancel"), onBack = {}) }
    composeRule.waitUntil(10_000) {
      composeRule.mainClock.advanceTimeBy(50)
      composeRule.onAllNodesWithTag(pageTag(0)).fetchSemanticsNodes().isNotEmpty()
    }
    shot("reader_bar")
  }
}
