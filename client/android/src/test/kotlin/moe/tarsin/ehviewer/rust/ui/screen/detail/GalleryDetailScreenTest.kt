package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.filter
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.component.BACK_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.DEFAULT_THUMB_RATIO
import moe.tarsin.ehviewer.rust.ui.component.gallery.REMEMBER_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.choiceTag
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.THUMBNAIL_FAILED_TAG
import moe.tarsin.ehviewer.rust.ui.image.THUMBNAIL_IMAGE_TAG
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.DetailBody
import uniffi.ehviewer.DetailState
import uniffi.ehviewer.DetailTag
import uniffi.ehviewer.DetailTagGroup
import uniffi.ehviewer.PreviewState
import uniffi.ehviewer.ReadOffer
import uniffi.ehviewer.TagAction
import uniffi.ehviewer.TagMenuRow

/**
 * The gallery detail screen over a session whose snapshot a test sets and whose inputs it records.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class GalleryDetailScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val images = FakeImages()
  private var backs = 0

  private fun show(session: FakeDetailScreen, fontScale: Float? = null) {
    composeRule.show {
      val density = LocalDensity.current
      CompositionLocalProvider(
        LocalThumbnailLoader provides ThumbnailLoader(images),
        LocalDensity provides
          if (fontScale == null) density else Density(density.density, fontScale),
      ) {
        GalleryDetailScreen(
          session.view,
          session.actions,
          DialogLabels("OK", "Cancel"),
          onBack = { backs++ },
        )
      }
    }
  }

  private fun session(snapshot: uniffi.ehviewer.DetailSnapshot = detail()) =
    FakeDetailScreen(snapshot)

  private fun scrollTo(tag: String) {
    composeRule.onNode(hasScrollToNodeAction()).performScrollToNode(hasTestTag(tag))
  }

  private fun click(tag: String) {
    composeRule.onNodeWithTag(tag).performClick()
  }

  @Test
  fun thePageShowsTheFactsTheButtonsTheRatingAndTheTags() {
    show(session())
    for (text in
      listOf(
        "Commented gallery",
        "English",
        "12 MiB",
        "2020-03-01 08:00",
        "DOUJINSHI",
        "alice",
        "Download",
        "Read",
        "Read Later",
        "Similar",
        "Archive",
        "Torrent (0)",
        "AMAZING (4.50, 10)",
        "language",
        "english",
      )) {
      composeRule.onNodeWithText(text).assertIsDisplayed()
    }
  }

  @Test
  fun theButtonsAndChipsSendTheirInputs() {
    val session = session()
    show(session)
    click(DETAIL_READ_TAG)
    click(DETAIL_DOWNLOAD_TAG)
    click(DETAIL_CATEGORY_TAG)
    composeRule.onNodeWithText("alice", useUnmergedTree = true).performClick()
    click(DETAIL_FAVORITE_TAG)
    click(DETAIL_SIMILAR_TAG)
    click(DETAIL_ARCHIVE_TAG)
    click(DETAIL_TORRENT_TAG)
    click(DETAIL_RATING_TAG)
    assertEquals(
      listOf(
        "read",
        "download",
        "category",
        "uploader",
        "favorite",
        "similar",
        "archives",
        "torrents",
        "rate",
      ),
      session.calls,
    )
  }

  @Test
  @Config(qualifiers = "w640dp-h360dp-xhdpi")
  fun aWindowNarrowerThanExpandedKeepsTheButtonsSideBySide() {
    show(session())
    scrollTo(DETAIL_READ_TAG)
    composeRule.onNodeWithTag(DETAIL_READ_TAG).assertWidthIsAtLeast(120.dp)
    composeRule.onNodeWithTag(DETAIL_DOWNLOAD_TAG).assertWidthIsAtLeast(120.dp)
  }

  @Test
  fun theReadAndDownloadButtonsGrowWithTheFont() {
    show(session(), fontScale = 2f)
    composeRule.onNodeWithTag(DETAIL_READ_TAG).assertHeightIsAtLeast(48.dp)
    composeRule.onNodeWithTag(DETAIL_DOWNLOAD_TAG).assertHeightIsAtLeast(48.dp)
  }

  @Test
  fun aLongFavoriteNameLeavesTheOtherActionsTheirSize() {
    val page = loadedPage().copy(favoriteText = "A favorite category with a long name ".repeat(3))
    show(session(detail(DetailBody.Content(content(DetailState.Loaded(page))))))
    scrollTo(DETAIL_TORRENT_TAG)
    composeRule
      .onNodeWithTag(DETAIL_TORRENT_TAG)
      .performScrollTo()
      .assertIsDisplayed()
      .assertWidthIsAtLeast(40.dp)
  }

  @Test
  fun theCardOfFactsOpensTheDetailsAndTheUploaderIconAsksToBlock() {
    val session = session()
    show(session)
    click(DETAIL_INFO_TAG)
    click(DETAIL_BLOCK_UPLOADER_TAG)
    assertEquals(listOf("info", "blockUploader"), session.calls)
  }

  @Test
  fun wrappedTagsStayInTheColumnRightOfTheGroupName() {
    val tags =
      listOf(
        DetailTag(
          "artist:tag_first",
          "First long tag name",
          weak = false,
          solid = false,
          vote = null,
        ),
        DetailTag(
          "artist:tag_second",
          "Second long tag name",
          weak = false,
          solid = false,
          vote = null,
        ),
      )
    val page = loadedPage().copy(tags = listOf(DetailTagGroup("artist", tags)))
    show(session(detail(DetailBody.Content(content(DetailState.Loaded(page))))))
    scrollTo(detailTagTag("artist:tag_second"))
    val first =
      composeRule.onNodeWithTag(detailTagTag("artist:tag_first")).fetchSemanticsNode().boundsInRoot
    val second =
      composeRule.onNodeWithTag(detailTagTag("artist:tag_second")).fetchSemanticsNode().boundsInRoot
    assertTrue(second.top > first.bottom, "$first $second")
    assertTrue(kotlin.math.abs(second.left - first.left) < 1f, "$first $second")
    assertTrue(second.left > 0f, "$second")
  }

  @Test
  fun aTagSearchesAndALongPressOpensItsMenu() {
    val session = session()
    session.menu =
      listOf(TagMenuRow(TagAction.SEARCH, "Search"), TagMenuRow(TagAction.COPY, "Copy"))
    show(session)
    click(detailTagTag("language:english"))
    composeRule.onNodeWithTag(detailTagTag("language:rewrite")).performTouchInput { longClick() }
    composeRule.onNodeWithText("Search").assertIsDisplayed()
    click(tagActionTag("COPY"))
    assertEquals(
      listOf("tagTapped:language:english", "pickTagAction:language:rewrite:COPY"),
      session.calls,
    )
    composeRule.onNodeWithText("Search").assertDoesNotExist()
  }

  @Test
  fun theCommentsOpenTheCommentsScreen() {
    val session = session()
    show(session)
    scrollTo(DETAIL_COMMENTS_FOOTER_TAG)
    click(DETAIL_COMMENTS_FOOTER_TAG)
    composeRule.onNodeWithText("alice (Uploader)").performClick()
    composeRule.onNodeWithText("Thanks for reading.").performClick()
    assertTrue(session.calls.count { it == "comments" } >= 2, session.calls.toString())
  }

  @Test
  fun aLinkOfACommentIsReported() {
    val address = "https://e-hentai.org/g/1/a/"
    val linked =
      loadedPage(
        comments =
          uniffi.ehviewer.CommentsPreview(
            listOf(card(5, "bob", listOf(run(address, link = address)))),
            "No more comments",
          )
      )
    val session = session(detail(DetailBody.Content(content(DetailState.Loaded(linked)))))
    show(session)
    scrollTo(DETAIL_COMMENTS_FOOTER_TAG)
    composeRule.onNodeWithText(address, useUnmergedTree = true).performClick()
    assertEquals(listOf("commentLink:$address"), session.calls)
  }

  @Test
  fun aPreviewedCommentShowsAtMostFiveLines() {
    val long = (1..8).joinToString("\n") { "Line $it" }
    val page =
      loadedPage(
        comments =
          uniffi.ehviewer.CommentsPreview(
            listOf(card(5, "bob", listOf(run(long)))),
            "No more comments",
          )
      )
    show(session(detail(DetailBody.Content(content(DetailState.Loaded(page))))))
    scrollTo(DETAIL_COMMENTS_FOOTER_TAG)
    val layouts = mutableListOf<TextLayoutResult>()
    composeRule
      .onNodeWithText("Line 1", substring = true, useUnmergedTree = true)
      .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(layouts) }
    assertEquals(5, layouts.single().lineCount)
    assertTrue(layouts.single().hasVisualOverflow)
  }

  @Test
  fun thePreviewsReportWhenTheyShowAndOpenTheReader() {
    val session =
      session(detail(DetailBody.Content(content(DetailState.Loaded(loadedPage(previewCells(4)))))))
    show(session)
    scrollTo(previewTag(3))
    click(previewTag(3))
    assertTrue("previewShown:3" in session.calls)
    assertTrue("openPreview:3" in session.calls)
    assertTrue(session.calls.any { it.startsWith("prefetch:") })
    assertTrue(images.previewLoads.isNotEmpty())
  }

  @Test
  fun thePreviewsTheSessionNamesAreWarmedAsTheGridScrolls() {
    val cells = previewCells(4)
    val session =
      session(detail(DetailBody.Content(content(DetailState.Loaded(loadedPage(cells))))))
    val warm = listOfNotNull(cells.last().image)
    session.prefetched = warm
    show(session)
    scrollTo(previewTag(3))
    composeRule.waitForIdle()
    assertTrue(warm in images.previewPrefetches, images.previewPrefetches.toString())
  }

  @Test
  fun thePreviewsFillTheColumnsTheSettingSays() {
    val page = loadedPage(previewCells(3))
    show(
      session(detail(DetailBody.Content(content(DetailState.Loaded(page), previewColumns = 2u))))
    )
    scrollTo(previewTag(2))
    val top = { position: Int ->
      composeRule.onNodeWithTag(previewTag(position)).fetchSemanticsNode().boundsInRoot.top
    }
    assertEquals(top(0), top(1))
    assertTrue(top(2) > top(1))
  }

  @Test
  fun previewsOfEveryShapeTakeCellsOfOneSize() {
    images.sizes = ShapedSizes
    val page = loadedPage(shapedPreviews())
    show(session(detail(DetailBody.Content(content(DetailState.Loaded(page))))))
    scrollTo(previewTag(5))
    composeRule.waitForIdle()
    val sizes =
      List(page.previews.size) {
        composeRule.onNodeWithTag(previewTag(it)).fetchSemanticsNode().size
      }
    assertEquals(1, sizes.toSet().size)
    assertEquals(DEFAULT_THUMB_RATIO, sizes[0].width.toFloat() / sizes[0].height, 0.01f)
    assertEquals(
      page.previews.size,
      composeRule.onAllNodesWithTag(THUMBNAIL_IMAGE_TAG, true).fetchSemanticsNodes().size - 1,
    )
  }

  @Test
  fun thePreviewsAreReportedAgainAfterThePageLoadedAnew() {
    val loaded =
      detail(DetailBody.Content(content(DetailState.Loaded(loadedPage(previewCells(4))))))
    val session = session(loaded)
    show(session)
    scrollTo(previewTag(3))
    composeRule.waitForIdle()
    val reports = { session.calls.count { it == "previewShown:3" } }
    val first = reports()
    assertTrue(first > 0)
    session.state.value = detail(DetailBody.Content(content(DetailState.Loading)))
    composeRule.waitForIdle()
    session.state.value = loaded
    composeRule.waitForIdle()
    scrollTo(previewTag(3))
    composeRule.waitForIdle()
    assertTrue(reports() > first, session.calls.toString())
  }

  @Test
  fun aStepThePageWaitsForShowsTheProgressDialog() {
    val session = session(detail(busy = "Please wait"))
    show(session)
    composeRule.onNodeWithTag(DETAIL_BUSY_TAG).assertIsDisplayed()
    session.state.value = detail()
    composeRule.waitForIdle()
    composeRule.onAllNodesWithTag(DETAIL_BUSY_TAG).assertCountEquals(0)
  }

  @Test
  fun aFailureOfThePreviewsIsAskedAgainByATap() {
    val failed = loadedPage(previewCells(1), PreviewState.Failed("Offline"))
    val session = session(detail(DetailBody.Content(content(DetailState.Loaded(failed)))))
    show(session)
    scrollTo(PREVIEWS_FAILED_TAG)
    composeRule.onNodeWithText("Offline").performClick()
    assertTrue("retryPreviews" in session.calls)
  }

  @Test
  fun aLoadingPreviewShowsASpinner() {
    val loading = loadedPage(previewCells(1), PreviewState.Loading)
    show(session(detail(DetailBody.Content(content(DetailState.Loaded(loading))))))
    scrollTo(previewTag(0))
    composeRule.onNodeWithTag(previewTag(0)).assertIsDisplayed()
  }

  @Test
  fun aFailedPreviewImageShowsTheFailureIcon() {
    images.failing = setOf("https://previews.test/p0.jpg")
    show(
      session(detail(DetailBody.Content(content(DetailState.Loaded(loadedPage(previewCells(1)))))))
    )
    scrollTo(previewTag(0))
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(THUMBNAIL_FAILED_TAG, useUnmergedTree = true).assertExists()
    images.failing = emptySet()
    composeRule.onNodeWithTag(previewTag(0)).performTouchInput { longClick() }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(THUMBNAIL_FAILED_TAG, useUnmergedTree = true).assertDoesNotExist()
    assertEquals(
      2,
      composeRule.onAllNodesWithTag(THUMBNAIL_IMAGE_TAG, true).fetchSemanticsNodes().size,
    )
  }

  @Test
  fun theNewerVersionsAreListedAndOpened() {
    val session =
      session(
        detail(
          DetailBody.Content(content(DetailState.Loaded(loadedPage(newer = listOf("v2", "v3")))))
        )
      )
    show(session)
    composeRule.onNodeWithText("Newer versions").assertIsDisplayed()
    click(DETAIL_NEWER_TAG)
    click(newerVersionTag(1))
    assertEquals(listOf("newerVersion:1"), session.calls)
  }

  @Test
  fun aVotedTagShowsItsVote() {
    val voted =
      loadedPage()
        .copy(
          tags =
            listOf(
              DetailTagGroup(
                "artist",
                listOf(DetailTag("artist:alice", "alice", weak = false, solid = true, vote = "+1")),
              )
            )
        )
    show(session(detail(DetailBody.Content(content(DetailState.Loaded(voted))))))
    composeRule.onNodeWithText("+1").assertIsDisplayed()
  }

  @Test
  fun aGalleryWithoutTagsOrCommentsSaysSo() {
    val bare = loadedPage(comments = null).copy(tags = emptyList())
    show(session(detail(DetailBody.Content(content(DetailState.Loaded(bare))))))
    composeRule.onNodeWithText("No tags").assertIsDisplayed()
    composeRule.onAllNodesWithTag(DETAIL_COMMENTS_TAG).assertCountEquals(0)
  }

  @Test
  fun theSpinnerShowsWhileThePageLoads() {
    show(session(detail(DetailBody.Content(content(DetailState.Loading)))))
    composeRule.onNodeWithTag(DETAIL_LOADING_TAG).assertIsDisplayed()
  }

  @Test
  fun aFailedPageShowsItsErrorAndATapAsksAgain() {
    val session = session(detail(DetailBody.Content(content(DetailState.Failed("Offline")))))
    show(session)
    composeRule.onNodeWithText("Offline").assertIsDisplayed()
    click(DETAIL_ERROR_TAG)
    assertEquals(listOf("retry"), session.calls)
  }

  @Test
  fun aFailureBeforeAnyPageShowsItsErrorToo() {
    val session = session(detail(DetailBody.Failed("Bad link")))
    show(session)
    composeRule.onNodeWithText("Bad link").assertIsDisplayed()
    click(DETAIL_FAILED_TAG)
    assertEquals(listOf("retry"), session.calls)
  }

  @Test
  fun theSpinnerShowsBeforeAnyContent() {
    show(session(detail(DetailBody.Loading)))
    composeRule.onNodeWithText("Commented gallery").assertIsDisplayed()
  }

  @Test
  fun theBackArrowGoesBackTheToolbarSharesAndTheOverflowHoldsTheRest() {
    val session = session()
    show(session)
    click(BACK_TAG)
    assertEquals(1, backs)
    composeRule.onNodeWithContentDescription("Share", useUnmergedTree = true).performClick()
    click(DETAIL_MORE_TAG)
    val labels =
      listOf("Add tag", "Refresh", "Clear image cache", "Open in other app", "Export as archive")
    for (label in labels) {
      composeRule.onNodeWithText(label).performClick()
      composeRule.waitForIdle()
      click(DETAIL_MORE_TAG)
    }
    assertEquals(
      listOf("share", "addTag", "refresh", "clearCache", "openBrowser", "exportArchive"),
      session.calls,
    )
  }

  @Test
  fun aNoticeShowsOnceAndIsDismissed() {
    val session = session(detail(notice = "Tags added"))
    show(session)
    composeRule.onNodeWithText("Tags added").assertIsDisplayed()
    composeRule.mainClock.advanceTimeBy(10_000)
    composeRule.waitForIdle()
    assertTrue("dismissNotice" in session.calls)
  }

  @Test
  fun theLabelQuestionOfTheDownloadSendsItsPickAndItsMessageShowsOnce() {
    val question =
      ActionsSnapshot(
        ActionSheet.DownloadLabel("Download to", listOf("Default", "Later"), "Remember"),
        null,
      )
    val session = session(detail(actions = question))
    show(session)
    composeRule.onNodeWithTag(REMEMBER_TAG).performClick()
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertEquals("pickDownloadLabel:1:true", session.calls.last())

    session.state.value = detail(actions = ActionsSnapshot(null, "Added to download list"))
    composeRule.onNodeWithText("Added to download list").assertIsDisplayed()
    composeRule.mainClock.advanceTimeBy(10_000)
    composeRule.waitForIdle()
    assertTrue("dismissSheetNotice" in session.calls)
  }

  @Test
  fun theOfferToContinueReadingIsAnsweredByItsButton() {
    val session = session(detail(readOffer = ReadOffer("Read page 3", "Read")))
    show(session)
    composeRule.onNodeWithText("Read page 3").assertIsDisplayed()
    composeRule.onAllNodesWithText("Read").filter(!hasTestTag(DETAIL_READ_TAG))[0].performClick()
    composeRule.waitForIdle()
    assertEquals(listOf("readFromAnswered:true"), session.calls)
  }

  @Test
  fun dismissingTheOfferDeclinesIt() {
    val session = session(detail(readOffer = ReadOffer("Read page 3", "Read")))
    show(session)
    composeRule.onNodeWithContentDescription("Dismiss").performClick()
    composeRule.waitForIdle()
    assertEquals(listOf("readFromAnswered:false"), session.calls)
  }
}
