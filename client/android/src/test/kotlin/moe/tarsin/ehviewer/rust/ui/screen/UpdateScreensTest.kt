package moe.tarsin.ehviewer.rust.ui.screen

import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHasNoClickAction
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.test.espresso.Espresso
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.component.gallery.UPDATE_CANCEL_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.UPDATE_CARD_BUTTON_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.UPDATE_CONFIRM_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.UPDATE_DELETE_TAG
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.detail.DETAIL_NEWER_TAG
import moe.tarsin.ehviewer.rust.ui.screen.detail.DETAIL_UPDATE_TAG
import moe.tarsin.ehviewer.rust.ui.screen.detail.FakeDetailScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.GalleryDetailScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.content
import moe.tarsin.ehviewer.rust.ui.screen.detail.detail
import moe.tarsin.ehviewer.rust.ui.screen.detail.loadedPage
import moe.tarsin.ehviewer.rust.ui.screen.detail.newerVersionTag
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DownloadsScreen
import moe.tarsin.ehviewer.rust.ui.screen.downloads.FakeDownloadsSurface
import moe.tarsin.ehviewer.rust.ui.screen.downloads.downloadButtonTag
import moe.tarsin.ehviewer.rust.ui.screen.downloads.downloadCoverTag
import moe.tarsin.ehviewer.rust.ui.screen.downloads.downloadPillTag
import moe.tarsin.ehviewer.rust.ui.screen.downloads.downloadTag
import moe.tarsin.ehviewer.rust.ui.screen.downloads.fakeDownloadCard
import moe.tarsin.ehviewer.rust.ui.screen.downloads.fakeDownloadsSnapshot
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
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.DetailBody
import uniffi.ehviewer.DetailPage
import uniffi.ehviewer.DetailState
import uniffi.ehviewer.DetailUpdateCard
import uniffi.ehviewer.DownloadsPill
import uniffi.ehviewer.DownloadsPillKind
import uniffi.ehviewer.UpdateDialogSnapshot

private const val MARK = "A newer version is available"

private const val NARROW = "w320dp-h640dp-xhdpi"

private val Available = DownloadsPill(DownloadsPillKind.AVAILABLE, "Update available")

private val Incremental = DownloadsPill(DownloadsPillKind.INCREMENTAL, "Incremental update")

private val Full = DownloadsPill(DownloadsPillKind.FULL, "Full download")

private const val CHECKING = "Checking which pages can be kept"

private const val SHARED =
  "Pages of the newer version already downloaded: 30 of 34. Still to download: 4."

private val Checking = UpdateDialogSnapshot("Update gallery", CHECKING, true, null, false, null)

private val Offered =
  UpdateDialogSnapshot(
    "Update gallery",
    SHARED,
    false,
    "Delete the earlier version once this one has finished",
    false,
    "Update incrementally",
  )

private val Failed =
  UpdateDialogSnapshot(
    "Update gallery",
    "Could not check the pages: the request timed out",
    false,
    "Delete the earlier version once this one has finished",
    true,
    "Update",
  )

private val Downloaded =
  DetailUpdateCard(true, "A newer version of this gallery is available", SHARED, false, "Update")

/** The pill, the card and the dialog that offer to update a downloaded gallery. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class UpdateScreensTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun show(
    dark: Boolean = false,
    fontScale: Float = 1f,
    direction: LayoutDirection = LayoutDirection.Ltr,
    screen: @Composable () -> Unit,
  ) {
    val mode = if (dark) DarkMode.DARK else DarkMode.LIGHT
    composeRule.show(DefaultThemeSnapshot.copy(darkMode = mode)) {
      CompositionLocalProvider(
        LocalThumbnailLoader provides ThumbnailLoader(FakeImages()),
        LocalDensity provides
          Density(
            LocalDensity.current.density,
            fontScale.takeIf { it != 1f } ?: LocalDensity.current.fontScale,
          ),
        LocalLayoutDirection provides direction,
      ) {
        screen()
      }
    }
  }

  private fun downloads(
    surface: FakeDownloadsSurface,
    dark: Boolean = false,
    fontScale: Float = 1f,
    direction: LayoutDirection = LayoutDirection.Ltr,
  ) =
    show(dark, fontScale, direction) {
      DownloadsScreen(
        surface.view,
        surface.bar,
        surface.actions,
        surface.update,
        DialogLabels("OK", "Cancel"),
        onMenu = {},
      )
    }

  private fun gallery(
    surface: FakeDetailScreen,
    dark: Boolean = false,
    fontScale: Float = 1f,
    direction: LayoutDirection = LayoutDirection.Ltr,
  ) =
    show(dark, fontScale, direction) {
      GalleryDetailScreen(
        surface.view,
        surface.actions,
        surface.update,
        DialogLabels("OK", "Cancel"),
        onBack = {},
      )
    }

  private fun cards(vararg pills: DownloadsPill) =
    fakeDownloadsSnapshot(count = pills.size)
      .copy(
        cards =
          pills.mapIndexed { index, pill ->
            fakeDownloadCard(index).copy(newer = MARK, update = pill)
          }
      )

  private fun page(
    card: DetailUpdateCard?,
    newer: List<String> = listOf("Gallery v2"),
  ): DetailPage = loadedPage(newer = newer).copy(update = card)

  private fun detailOf(page: DetailPage, dialog: UpdateDialogSnapshot? = null) =
    FakeDetailScreen(
      detail(DetailBody.Content(content(DetailState.Loaded(page)))).copy(update = dialog)
    )

  private fun role(role: Role) = SemanticsMatcher.expectValue(SemanticsProperties.Role, role)

  private val announced =
    SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)

  private val running =
    SemanticsMatcher.expectValue(
      SemanticsProperties.ProgressBarRangeInfo,
      ProgressBarRangeInfo.Indeterminate,
    )

  private fun bounds(tag: String) =
    composeRule.onNodeWithTag(tag, useUnmergedTree = true).getBoundsInRoot()

  @Test
  fun thePillIsAButtonThatOpensTheDialogWithoutMovingTheCard() {
    val surface = FakeDownloadsSurface(fakeDownloadsSnapshot(count = 2))
    downloads(surface)
    val card = bounds(downloadTag(0))
    val button = bounds(downloadButtonTag(0))
    composeRule.onNodeWithTag(downloadPillTag(0)).assertDoesNotExist()

    surface.state.value = cards(Available, Full)
    composeRule.waitForIdle()
    assertEquals(card, bounds(downloadTag(0)))
    assertEquals(button, bounds(downloadButtonTag(0)))
    composeRule
      .onNodeWithTag(downloadPillTag(0))
      .assert(role(Role.Button))
      .assertHasClickAction()
      .assertHeightIsAtLeast(48.dp)
      .assertWidthIsAtLeast(48.dp)
    composeRule.onNodeWithText("Update available").assertIsDisplayed()
    composeRule.onNodeWithText("Full download").assertIsDisplayed()
    composeRule.onNodeWithTag(downloadPillTag(1)).performClick()
    assertEquals("update:1", surface.calls.last())
  }

  @Test
  fun aSelectionTakesTheTapsOfThePillAndTheGridKeepsItsBadge() {
    val surface = FakeDownloadsSurface(cards(Incremental).copy(selecting = true))
    downloads(surface)
    composeRule.onNodeWithTag(downloadPillTag(0), useUnmergedTree = true).assertHasNoClickAction()
    // The label is read as part of the card, not as a stop of its own.
    composeRule.onNodeWithText("Incremental update").assertHasClickAction()
    composeRule.onNodeWithText("Incremental update", useUnmergedTree = true).performClick()
    assertEquals("tap:0", surface.calls.last())

    surface.state.value =
      fakeDownloadsSnapshot(count = 1, grid = true).copy(cards = cards(Incremental).cards)
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(downloadPillTag(0), useUnmergedTree = true).assertDoesNotExist()
    composeRule.onNodeWithContentDescription(MARK, useUnmergedTree = true).assertIsDisplayed()
  }

  @Test
  @Config(qualifiers = NARROW)
  fun aLongLabelAndALargeFontLeaveTheButtonAndTheCardAsTheyAre() {
    val surface = FakeDownloadsSurface(fakeDownloadsSnapshot(count = 3))
    downloads(surface, fontScale = 2f)
    val card = bounds(downloadTag(0))
    val button = bounds(downloadButtonTag(0))
    surface.state.value = cards(DownloadsPill(DownloadsPillKind.FULL, "全ページ取得"), Full, Incremental)
    composeRule.waitForIdle()
    assertEquals(card, bounds(downloadTag(0)))
    assertEquals(button, bounds(downloadButtonTag(0)))
    composeRule.capture("update", "downloads_narrow_large_font")
    val pill = bounds(downloadPillTag(0))
    assertTrue(pill.right - pill.left >= 48.dp, "$pill")
    val cover = bounds(downloadCoverTag(0))
    assertTrue(pill.right <= cover.right, "pill $pill, cover $cover")
  }

  @Test
  fun thePillsInTheLightTheme() {
    downloads(FakeDownloadsSurface(cards(Available, Incremental, Full)))
    composeRule.capture("update", "downloads")
  }

  @Test
  @Config(qualifiers = "w360dp-h740dp-xhdpi")
  fun aCardWithoutRoomForTheLabelShowsItOnTheCover() {
    val surface = FakeDownloadsSurface(cards(Available, Incremental, Full))
    downloads(surface)
    for (gid in 0L..2L) {
      val pill = bounds(downloadPillTag(gid))
      val cover = bounds(downloadCoverTag(gid))
      assertTrue(pill.left >= cover.left && pill.right <= cover.right, "pill $pill, cover $cover")
    }
    assertShortPills()
    composeRule.onNodeWithText("Full download").assertIsDisplayed()
    composeRule.capture("update", "downloads_360")
    surface.state.value =
      cards(
        DownloadsPill(DownloadsPillKind.AVAILABLE, "更新あり"),
        DownloadsPill(DownloadsPillKind.INCREMENTAL, "差分更新可能"),
        DownloadsPill(DownloadsPillKind.FULL, "全ページ取得"),
      )
    composeRule.waitForIdle()
    assertShortPills()
    composeRule.capture("update", "downloads_360_ja")
    // After the pictures, which would otherwise hold what is left of the ripple of the tap.
    composeRule.onNodeWithTag(downloadPillTag(2)).performClick()
    assertEquals("update:2", surface.calls.last())
  }

  /**
   * Three lines of a label are higher than the touch target, which holds two with a margin around
   * the pill; the target may end where the cover does.
   */
  private fun assertShortPills() {
    for (gid in 0L..2L) {
      val pill = bounds(downloadPillTag(gid))
      val cover = bounds(downloadCoverTag(gid))
      assertTrue(pill.bottom <= cover.bottom, "pill $pill, cover $cover")
      assertEquals(48.dp.value, (pill.bottom - pill.top).value, 0.5f, "pill $pill")
    }
  }

  @Test
  fun thePillsInTheDarkTheme() {
    downloads(FakeDownloadsSurface(cards(Available, Incremental, Full)), dark = true)
    composeRule.capture("update", "downloads_dark")
  }

  @Test
  fun longJapaneseAndChineseLabelsFromRightToLeft() {
    downloads(
      FakeDownloadsSurface(
        cards(
          DownloadsPill(DownloadsPillKind.FULL, "全ページ取得"),
          DownloadsPill(DownloadsPillKind.INCREMENTAL, "差分更新可能"),
          DownloadsPill(DownloadsPillKind.FULL, "需完整下载"),
        )
      ),
      direction = LayoutDirection.Rtl,
    )
    for (gid in 0L..2L) {
      val pill = bounds(downloadPillTag(gid))
      val button = bounds(downloadButtonTag(gid))
      // From right to left the pill stands to the right of the button.
      assertTrue(pill.left >= button.right - 4.dp, "pill $pill, button $button")
    }
    for (text in listOf("全ページ取得", "差分更新可能", "需完整下载")) {
      composeRule.onNodeWithText(text).assertIsDisplayed()
    }
    composeRule.capture("update", "downloads_cjk_rtl")
  }

  @Test
  fun theDialogChecksThenOffersAndSendsItsAnswers() {
    val surface = FakeDownloadsSurface(fakeDownloadsSnapshot().copy(update = Checking))
    downloads(surface)
    composeRule.onNodeWithContentDescription(CHECKING).assert(running).assert(announced)
    composeRule.onNodeWithTag(UPDATE_CONFIRM_TAG).assertDoesNotExist()
    composeRule.onNodeWithTag(UPDATE_DELETE_TAG).assertDoesNotExist()
    composeRule.capture("update", "dialog_checking", settle = false)

    surface.state.value = surface.state.value!!.copy(update = Offered)
    composeRule.waitForIdle()
    composeRule
      .onNodeWithContentDescription(SHARED)
      .assert(announced)
      .assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.ProgressBarRangeInfo))
    composeRule.capture("update", "dialog_offered")
    composeRule
      .onNodeWithTag(UPDATE_DELETE_TAG)
      .assert(role(Role.Checkbox))
      .assertIsOff()
      .assertHeightIsAtLeast(48.dp)
      .performClick()
    assertEquals("update-delete:true", surface.calls.last())
    composeRule.onNodeWithText("Update incrementally").performClick()
    assertEquals("update-confirm", surface.calls.last())
    composeRule.onNodeWithTag(UPDATE_CANCEL_TAG).performClick()
    assertEquals("update-dismiss", surface.calls.last())
    surface.calls.clear()
    Espresso.pressBack()
    composeRule.waitForIdle()
    assertEquals(listOf("update-dismiss"), surface.calls)

    surface.state.value = surface.state.value!!.copy(update = null)
    composeRule.waitForIdle()
    composeRule.onNodeWithText("Update gallery").assertDoesNotExist()
  }

  @Test
  fun aFailedCheckStillOffersTheUpdateInTheDarkTheme() {
    val surface = detailOf(page(Downloaded), Failed)
    gallery(surface, dark = true)
    composeRule.onNodeWithContentDescription(Failed.message).assertIsDisplayed()
    composeRule.onNodeWithTag(UPDATE_DELETE_TAG).assertIsOn()
    composeRule.capture("update", "dialog_failed_dark")
    composeRule.onNodeWithTag(UPDATE_CONFIRM_TAG).performClick()
    assertEquals("update-confirm", surface.calls.last())
  }

  @Test
  @Config(qualifiers = NARROW, fontScale = 2f)
  fun theDialogWithALargeFontKeepsItsButtons() {
    val message = "新しいバージョンの 340 ページ中 300 ページはダウンロード済みです。40 ページをダウンロードします。"
    val dialog =
      Offered.copy(
        title = "ギャラリーを更新",
        message = message,
        deleteText = "ダウンロード完了後に以前のバージョンを削除",
        confirmText = "全ページをダウンロード",
      )
    downloads(FakeDownloadsSurface(fakeDownloadsSnapshot().copy(update = dialog)))
    composeRule.onNodeWithTag(UPDATE_CONFIRM_TAG).assertIsDisplayed()
    composeRule.onNodeWithTag(UPDATE_CANCEL_TAG).assertIsDisplayed()
    composeRule.capture("update", "dialog_narrow_large_font")
  }

  @Test
  fun aConfirmedDownloadIsAskedForItsLabelOnTheDownloads() {
    val sheet = ActionSheet.DownloadLabel("Download label", listOf("Default"), "Remember")
    val surface =
      FakeDownloadsSurface(
        fakeDownloadsSnapshot().copy(actions = ActionsSnapshot(sheet, "Added to downloads"))
      )
    downloads(surface)
    composeRule.onNodeWithText("Added to downloads").assertIsDisplayed()
    composeRule.onNodeWithText("Default").performClick()
    assertTrue("download-label:0:false" in surface.calls, "${surface.calls}")
  }

  @Test
  fun theCardStandsForTheLineAndItsButtonOpensTheDialog() {
    val surface = detailOf(page(Downloaded))
    gallery(surface)
    composeRule.onNodeWithTag(DETAIL_NEWER_TAG).assertDoesNotExist()
    composeRule
      .onNodeWithTag(DETAIL_UPDATE_TAG)
      .assert(role(Role.Button))
      .assert(
        SemanticsMatcher("is named by its title") { node ->
          node.config[SemanticsProperties.Text].any { it.text == Downloaded.title }
        }
      )
    composeRule.onNodeWithContentDescription(SHARED).assert(announced)
    composeRule.capture("update", "detail_card")
    composeRule.onNodeWithTag(UPDATE_CARD_BUTTON_TAG).assert(role(Role.Button)).performClick()
    assertEquals("openUpdate", surface.calls.last())
    composeRule.onNodeWithTag(newerVersionTag(0)).assertDoesNotExist()
    composeRule.onNodeWithText(Downloaded.title).performClick()
    composeRule.onNodeWithTag(newerVersionTag(0)).performClick()
    assertEquals("newerVersion:0", surface.calls.last())
  }

  @Test
  fun theCardAnnouncesTheVerdictThatArrives() {
    val checking = Downloaded.copy(verdict = CHECKING, checking = true)
    val surface = detailOf(page(checking))
    gallery(surface)
    composeRule.onNodeWithContentDescription(CHECKING).assert(running).assert(announced)
    val node = composeRule.onNodeWithContentDescription(CHECKING).fetchSemanticsNode().id

    surface.state.value = detailOf(page(Downloaded)).state.value
    composeRule.waitForIdle()
    // The same node takes the new text, which is what a screen reader announces.
    assertEquals(node, composeRule.onNodeWithContentDescription(SHARED).fetchSemanticsNode().id)
  }

  @Test
  fun theCardOfTheUpdateItselfKeepsTheLineAndTakesNoTapsWithoutVersions() {
    val earlier = Downloaded.copy(replacesLine = false, title = "An earlier version is downloaded")
    val surface = detailOf(page(earlier))
    gallery(surface)
    composeRule.onNodeWithTag(DETAIL_NEWER_TAG).assertIsDisplayed()
    composeRule.onNodeWithTag(DETAIL_UPDATE_TAG).assertIsDisplayed()

    surface.state.value = detailOf(page(earlier, newer = emptyList())).state.value
    composeRule.waitForIdle()
    composeRule.onNodeWithTag(DETAIL_NEWER_TAG).assertDoesNotExist()
    composeRule.onNodeWithTag(DETAIL_UPDATE_TAG).assertHasNoClickAction()
    composeRule.onNodeWithTag(UPDATE_CARD_BUTTON_TAG).performClick()
    assertEquals("openUpdate", surface.calls.last())
  }

  @Test
  fun theLineOfNewerVersionsIsAButtonNamedByItsText() {
    gallery(detailOf(page(null)))
    composeRule.onNodeWithTag(DETAIL_NEWER_TAG).assert(role(Role.Button)).assertHasClickAction()
    composeRule.onNodeWithText("Newer versions").assert(role(Role.Button))
  }

  @Test
  fun theCardInTheDarkThemeFromRightToLeft() {
    gallery(detailOf(page(Downloaded)), dark = true, direction = LayoutDirection.Rtl)
    composeRule.capture("update", "detail_card_dark_rtl")
  }

  @Test
  @Config(qualifiers = NARROW)
  fun theCardWithALargeFontAndLongText() {
    val card =
      Downloaded.copy(
        title = "このギャラリーの新しいバージョンがあります",
        verdict = "新しいバージョンの 340 ページ中 300 ページはダウンロード済みです。40 ページをダウンロードします。",
        button = "更新",
      )
    gallery(detailOf(page(card)), fontScale = 1.8f)
    composeRule.onNode(hasScrollToNodeAction()).performScrollToNode(hasTestTag(DETAIL_UPDATE_TAG))
    composeRule.onNodeWithTag(UPDATE_CARD_BUTTON_TAG).assertIsDisplayed()
    composeRule.capture("update", "detail_card_narrow_large_font")
  }
}
