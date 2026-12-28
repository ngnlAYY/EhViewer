package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.EXPANDED
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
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
import uniffi.ehviewer.DetailDialog
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.DetailState
import uniffi.ehviewer.PreviewState
import uniffi.ehviewer.ReadOffer

/**
 * The gallery detail screen in the states of the original's baselines of the directories
 * `gallery_detail` and `gallery_detail_body` and in more of its own, at the compact phone and the
 * expanded tablet.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class GalleryDetailScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun render(
    snapshot: DetailSnapshot,
    images: FakeImages = FakeImages(),
  ): FakeDetailScreen {
    val session = FakeDetailScreen(snapshot)
    composeRule.show {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(images)) {
        GalleryDetailScreen(
          session.view,
          session.actions,
          session.update,
          DialogLabels("OK", "Cancel"),
          onBack = {},
        )
      }
    }
    return session
  }

  private fun shot(name: String, directory: String = "gallery_detail") =
    composeRule.capture(directory, name)

  /** Captures the screen while the tip [text] shows, which is gone once the screen settled. */
  private fun shotOfTip(text: String, name: String) {
    render(detail(loaded(), notice = text))
    composeRule.onNodeWithText(text).assertIsDisplayed()
    composeRule.capture("gallery_detail_body", name, settle = false)
  }

  private fun loaded(page: uniffi.ehviewer.DetailPage = loadedPage(previewCells(6, clip = true))) =
    DetailBody.Content(content(DetailState.Loaded(page)))

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDetail() {
    render(detail(loaded()))
    shot("compact_detail")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedDetail() {
    render(detail(loaded()))
    shot("expanded_detail")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPreviews() {
    render(detail(loaded(loadedPage(previewCells(30, clip = true), PreviewState.Loading))))
    composeRule.onNode(hasScrollToNodeAction()).performScrollToNode(hasTestTag(previewTag(29)))
    shot("compact_previews")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactWideCover() {
    render(detail(loaded()), FakeImages().apply { sizes = ShapedSizes })
    shot("compact_wide_cover")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactPreviewShapes() {
    render(
      detail(loaded(loadedPage(shapedPreviews()))),
      FakeImages().apply { sizes = ShapedSizes },
    )
    composeRule.onNode(hasScrollToNodeAction()).performScrollToNode(hasTestTag(previewTag(5)))
    shot("compact_preview_shapes")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactNewerVersions() {
    render(detail(loaded(loadedPage(newer = listOf("Commented gallery v2 (2020-04-01)")))))
    shot("compact_newer_versions")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactOverflow() {
    render(detail(loaded()))
    composeRule.onNodeWithTag(DETAIL_MORE_TAG).performClick()
    shot("compact_overflow")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedOverflow() {
    render(detail(loaded()))
    composeRule.onNodeWithTag(DETAIL_MORE_TAG).performClick()
    shot("expanded_overflow")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAddTag() {
    render(detail(loaded(), dialog = DetailDialog.AddTags("Add tag", "Enter new tags")))
    shot("compact_add_tag")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactClearCache() {
    render(
      detail(
        loaded(),
        dialog =
          DetailDialog.ConfirmClearCache(
            "Clear image cache",
            "Delete the cached images of this gallery?",
            "Clear",
          ),
      )
    )
    shot("compact_clear_cache")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDownloadFirst() {
    render(detail(loaded(), dialog = DetailDialog.DownloadFirst("Download the gallery first")))
    shot("compact_download_first")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLinkError() {
    render(detail(DetailBody.Failed("Wrong link")))
    shot("compact_link_error")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLoadError() {
    render(detail(DetailBody.Content(content(DetailState.Failed("Request failed")))))
    shot("compact_load_error")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactLoading() {
    render(detail(DetailBody.Content(content(DetailState.Loading))))
    shot("compact_loading")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactReadFrom() {
    render(detail(loaded(), readOffer = ReadOffer("Read page 3", "Read")))
    shot("compact_read_from")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFilterUploader() {
    render(detail(loaded(), dialog = DetailDialog.ConfirmBlock("Hide galleries of alice?")))
    shot("compact_filter_uploader", "gallery_detail_body")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInfoSheet() {
    val rows =
      listOf(
        InfoRows[0],
        uniffi.ehviewer.InfoRow("Token", "c0ffee1234", uniffi.ehviewer.InfoAction.COPY),
        InfoRows[1],
        uniffi.ehviewer.InfoRow("Title", "Commented gallery", uniffi.ehviewer.InfoAction.COPY),
        uniffi.ehviewer.InfoRow("Category", "doujinshi", uniffi.ehviewer.InfoAction.COPY),
        uniffi.ehviewer.InfoRow("Uploader", "alice", uniffi.ehviewer.InfoAction.COPY),
        uniffi.ehviewer.InfoRow("Posted", "2020-03-01 08:00", uniffi.ehviewer.InfoAction.COPY),
        InfoRows[2],
      )
    render(detail(loaded(), dialog = DetailDialog.Info("Gallery Info", rows)))
    shot("compact_info_sheet", "gallery_detail_body")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactRateDialog() {
    val words =
      listOf("", "WORST", "WORST", "BAD", "BAD", "POOR", "POOR", "GOOD", "GOOD", "GREAT", "AMAZING")
    render(detail(loaded(), dialog = DetailDialog.Rating("Rate", 4.5f, words)))
    shot("compact_rate_dialog", "gallery_detail_body")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactRemoveDownload() {
    val sheet =
      ActionSheet.ConfirmRemove(
        "Delete download",
        "Remove \"Commented gallery\" from the favorites?",
        "Delete the files too",
        true,
      )
    render(detail(loaded(), actions = ActionsSnapshot(sheet, null)))
    shot("compact_remove_download", "gallery_detail_body")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFavoriteSlots() {
    render(detail(loaded(), actions = ActionsSnapshot(favoriteSheet(), null)))
    shot("compact_favorite_slots")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactTorrents() {
    render(detail(loaded(), dialog = DetailDialog.Torrents("Torrents", Torrents)))
    shot("compact_torrents")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactArchives() {
    render(detail(loaded(), dialog = Archives))
    shot("compact_archives")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactReadProgress() = shotOfTip("Reading from page 3", "compact_read_progress")

  @Test
  @Config(qualifiers = COMPACT)
  fun compactRated() = shotOfTip("Rated: 4.5 stars", "compact_rated")
}
