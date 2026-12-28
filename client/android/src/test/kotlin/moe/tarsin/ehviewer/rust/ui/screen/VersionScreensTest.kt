package moe.tarsin.ehviewer.rust.ui.screen

import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.component.FAB_MAIN_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.LIST_TAG
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DOWNLOADS_LIST_TAG
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DOWNLOADS_MENU_TAG
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DownloadsScreen
import moe.tarsin.ehviewer.rust.ui.screen.downloads.FakeDownloadsSurface
import moe.tarsin.ehviewer.rust.ui.screen.downloads.downloadButtonTag
import moe.tarsin.ehviewer.rust.ui.screen.downloads.downloadTag
import moe.tarsin.ehviewer.rust.ui.screen.downloads.downloadsMenuTag
import moe.tarsin.ehviewer.rust.ui.screen.downloads.fakeDownloadCard
import moe.tarsin.ehviewer.rust.ui.screen.downloads.fakeDownloadsSnapshot
import moe.tarsin.ehviewer.rust.ui.screen.favorites.FAVORITES_LIST_TAG
import moe.tarsin.ehviewer.rust.ui.screen.favorites.FakeFavoritesSurface
import moe.tarsin.ehviewer.rust.ui.screen.favorites.FavoritesScreen
import moe.tarsin.ehviewer.rust.ui.screen.favorites.fakeFavoriteItem
import moe.tarsin.ehviewer.rust.ui.screen.favorites.fakeFavoritesSnapshot
import moe.tarsin.ehviewer.rust.ui.screen.favorites.favoriteTag
import moe.tarsin.ehviewer.rust.ui.screen.history.FakeHistorySurface
import moe.tarsin.ehviewer.rust.ui.screen.history.HistoryScreen
import moe.tarsin.ehviewer.rust.ui.screen.history.fakeHistorySnapshot
import moe.tarsin.ehviewer.rust.ui.screen.history.historyTag
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeGallery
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
import uniffi.ehviewer.DownloadsProgress
import uniffi.ehviewer.FavoritesFab
import uniffi.ehviewer.HistoryBody
import uniffi.ehviewer.VersionCheckSnapshot

private const val MARK = "A newer version is available"

private const val CHECK = "Check for newer versions"

private val Running = VersionCheckSnapshot("Checking for newer versions: 25/60", 0.4f)

private val Question =
  ActionSheet.ReplaceEarlier(
    title = "Delete the earlier version?",
    message =
      "Delete the download of “Earlier gallery” and its files after this newer version has " +
        "finished downloading?",
    confirm = "Delete after download",
    keep = "Keep",
  )

/** What the downloads, history and favorites screens show of newer versions. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class VersionScreensTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val labels = DialogLabels(confirm = "OK", dismiss = "Cancel")

  private fun show(screen: @Composable () -> Unit) {
    composeRule.show {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(FakeImages())) {
        screen()
      }
    }
  }

  private fun downloads(surface: FakeDownloadsSurface) = show {
    DownloadsScreen(
      surface.view,
      surface.bar,
      surface.actions,
      surface.update,
      labels,
      onMenu = {},
    )
  }

  private fun history(surface: FakeHistorySurface) = show {
    HistoryScreen(surface.view, surface.bar, surface.actions, labels, onMenu = {})
  }

  private fun favorites(surface: FakeFavoritesSurface) = show {
    FavoritesScreen(
      surface.view,
      surface.bar,
      surface.account,
      surface.actions,
      labels,
      onMenu = {},
    )
  }

  private fun assertMarks(count: Int) =
    composeRule
      .onAllNodesWithContentDescription(MARK, useUnmergedTree = true)
      .assertCountEquals(count)

  /** The strip lies beside the main action button, not under it. */
  private fun assertStripBesideFab() {
    val cancel = composeRule.onNodeWithText("Cancel").getBoundsInRoot()
    val fab = composeRule.onNodeWithTag(FAB_MAIN_TAG).getBoundsInRoot()
    assertTrue(cancel.right < fab.left, "Cancel $cancel, button $fab")
  }

  @Test
  fun downloadCardsMarkOnlyNewerVersionsInListAndGrid() {
    val surface = FakeDownloadsSurface(fakeDownloadsSnapshot(count = 3))
    downloads(surface)
    assertMarks(0)
    val button =
      composeRule.onNodeWithTag(downloadButtonTag(0), useUnmergedTree = true).getBoundsInRoot()

    val cards =
      listOf(
        fakeDownloadCard(0).copy(newer = MARK),
        fakeDownloadCard(1),
        fakeDownloadCard(2, progress = DownloadsProgress.Running("3/10", "1.2 MiB/s", 0.3f))
          .copy(newer = MARK),
      )
    surface.state.value = surface.state.value!!.copy(cards = cards)
    composeRule.waitForIdle()
    assertMarks(2)
    assertEquals(
      button,
      composeRule.onNodeWithTag(downloadButtonTag(0), useUnmergedTree = true).getBoundsInRoot(),
    )
    composeRule.capture("components", "newer_download_card")

    // The pictures of a selection's buttons keep the mark beside them.
    surface.state.value = surface.state.value!!.copy(selecting = true)
    composeRule.waitForIdle()
    assertMarks(2)

    surface.state.value = fakeDownloadsSnapshot(count = 3, grid = true).copy(cards = cards)
    composeRule.waitForIdle()
    assertMarks(2)
    surface.state.value = fakeDownloadsSnapshot(count = 3, grid = true)
    composeRule.waitForIdle()
    assertMarks(0)
  }

  @Test
  fun historyCardsMarkOnlyNewerVersions() {
    val surface = FakeHistorySurface(fakeHistorySnapshot(count = 3))
    history(surface)
    assertMarks(0)
    surface.state.value =
      surface.state.value!!.copy(
        items = listOf(fakeGallery(0).copy(newer = MARK), fakeGallery(1), fakeGallery(2))
      )
    composeRule.waitForIdle()
    assertMarks(1)
  }

  @Test
  fun favoriteCardsMarkOnlyNewerVersionsInListAndGrid() {
    val items =
      listOf(
        fakeFavoriteItem(0).let { it.copy(item = it.item.copy(newer = MARK)) },
        fakeFavoriteItem(1),
      )
    val surface = FakeFavoritesSurface(fakeFavoritesSnapshot(count = 2))
    favorites(surface)
    assertMarks(0)
    surface.state.value = fakeFavoritesSnapshot(count = 2).copy(items = items)
    composeRule.waitForIdle()
    assertMarks(1)
    surface.state.value = fakeFavoritesSnapshot(count = 2, grid = true).copy(items = items)
    composeRule.waitForIdle()
    assertMarks(1)
  }

  @Test
  fun downloadsMenuStartsTheCheckAndTheStripCancelsIt() {
    val surface = FakeDownloadsSurface()
    downloads(surface)
    composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).performClick()
    composeRule.onNodeWithText(CHECK).assertIsDisplayed()
    composeRule.onNodeWithTag(downloadsMenuTag(5)).performClick()
    assertEquals("check-versions", surface.calls.last())
    composeRule.onNodeWithTag(downloadsMenuTag(5)).assertDoesNotExist()

    composeRule.onNodeWithText(Running.text).assertDoesNotExist()
    surface.state.value = surface.state.value!!.copy(check = Running)
    composeRule.waitForIdle()
    composeRule.onNodeWithText(Running.text).assertIsDisplayed()
    assertStripBesideFab()
    composeRule.capture("components", "version_check_downloads")
    composeRule.onNodeWithTag(downloadTag(0)).performClick()
    assertEquals("tap:0", surface.calls.last())
    composeRule.onNodeWithText("Cancel").performClick()
    assertEquals("cancel-version-check", surface.calls.last())
  }

  @Test
  fun historyButtonStartsTheCheckAndTheStripCancelsIt() {
    val surface = FakeHistorySurface()
    history(surface)
    composeRule.onNodeWithContentDescription(CHECK).performClick()
    assertEquals("check-versions", surface.calls.last())

    surface.state.value = surface.state.value!!.copy(check = Running)
    composeRule.waitForIdle()
    composeRule.onNodeWithText(Running.text).assertIsDisplayed()
    composeRule.onNodeWithTag(historyTag(0)).performClick()
    assertEquals("open:0", surface.calls.last())
    composeRule.onNodeWithText("Cancel").performClick()
    assertEquals("cancel-version-check", surface.calls.last())

    surface.state.value = surface.state.value!!.copy(check = null)
    composeRule.waitForIdle()
    composeRule.onNodeWithText(Running.text).assertDoesNotExist()
  }

  @Test
  fun favoritesActionStartsTheCheckAndTheStripCancelsIt() {
    val surface =
      FakeFavoritesSurface(
        fakeFavoritesSnapshot(
          fabs = listOf(FavoritesFab.REFRESH, FavoritesFab.CHECK_VERSIONS),
          fabsExpanded = true,
        )
      )
    favorites(surface)
    composeRule.onNodeWithContentDescription(CHECK).performClick()
    assertEquals("fab:CHECK_VERSIONS", surface.calls.last())

    surface.state.value = surface.state.value!!.copy(fabsExpanded = false, check = Running)
    composeRule.waitForIdle()
    composeRule.onNodeWithText(Running.text).assertIsDisplayed()
    assertStripBesideFab()
    composeRule.onNodeWithTag(favoriteTag(0)).performClick()
    assertEquals("tap:0", surface.calls.last())
    composeRule.onNodeWithText("Cancel").performClick()
    assertEquals("cancel-version-check", surface.calls.last())
  }

  /** Scrolls [list] to its end and checks that the item [last] lies wholly above the strip. */
  private fun assertEndAboveStrip(list: String, last: String) {
    // A grid's cells take their height as their pictures load, which moves its end.
    repeat(2) {
      composeRule.onNodeWithTag(list).performScrollToIndex(29)
      composeRule.waitForIdle()
    }
    // The strip's card begins 12 dp above its text.
    val strip = composeRule.onNodeWithText(Running.text).getBoundsInRoot().top - 12.dp
    val item = composeRule.onNodeWithTag(last).getBoundsInRoot()
    assertTrue(item.bottom <= strip, "item $item, strip from $strip")
  }

  @Test
  fun theEndOfTheDownloadsScrollsAboveTheStripInListAndGrid() {
    val surface = FakeDownloadsSurface(fakeDownloadsSnapshot(count = 30).copy(check = Running))
    downloads(surface)
    assertEndAboveStrip(DOWNLOADS_LIST_TAG, downloadTag(29))
    surface.state.value = fakeDownloadsSnapshot(count = 30, grid = true).copy(check = Running)
    composeRule.waitForIdle()
    assertEndAboveStrip(DOWNLOADS_LIST_TAG, downloadTag(29))
  }

  @Test
  fun theEndOfTheHistoryScrollsAboveTheStrip() {
    val surface = FakeHistorySurface(fakeHistorySnapshot(count = 30).copy(check = Running))
    history(surface)
    assertEndAboveStrip(LIST_TAG, historyTag(29))
  }

  @Test
  fun theEndOfTheFavoritesScrollsAboveTheStripInListAndGrid() {
    val surface = FakeFavoritesSurface(fakeFavoritesSnapshot(count = 30).copy(check = Running))
    favorites(surface)
    assertEndAboveStrip(FAVORITES_LIST_TAG, favoriteTag(29))
    surface.state.value = fakeFavoritesSnapshot(count = 30, grid = true).copy(check = Running)
    composeRule.waitForIdle()
    assertEndAboveStrip(FAVORITES_LIST_TAG, favoriteTag(29))
  }

  @Test
  fun theQuestionAboutTheEarlierDownloadSendsItsAnswers() {
    val surface =
      FakeHistorySurface(
        fakeHistorySnapshot(
          count = 0,
          body = HistoryBody.Empty("No history"),
          actions = ActionsSnapshot(Question, null),
        )
      )
    history(surface)
    composeRule.onNodeWithText(Question.message).assertIsDisplayed()
    composeRule.capture("components", "replace_earlier")
    composeRule.onNodeWithText(Question.confirm).performClick()
    assertEquals("replace:true", surface.calls.last())
    composeRule.onNodeWithText(Question.keep).performClick()
    assertEquals("replace:false", surface.calls.last())
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals("dismiss-sheet", surface.calls.last())
  }

  @Test
  fun favoritesAsksAboutTheEarlierDownload() {
    val surface =
      FakeFavoritesSurface(fakeFavoritesSnapshot().copy(actions = ActionsSnapshot(Question, null)))
    favorites(surface)
    composeRule.onNodeWithText(Question.title).assertIsDisplayed()
    composeRule.onNodeWithText(Question.confirm).performClick()
    assertEquals("replace:true", surface.calls.last())
  }
}
