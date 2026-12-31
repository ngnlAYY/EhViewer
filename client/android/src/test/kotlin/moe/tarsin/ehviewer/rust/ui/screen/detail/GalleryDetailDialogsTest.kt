package moe.tarsin.ehviewer.rust.ui.screen.detail

import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.component.gallery.FILES_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.choiceTag
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.show
import moe.tarsin.ehviewer.rust.ui.showRestorable
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.ActionSheet
import uniffi.ehviewer.ActionsSnapshot
import uniffi.ehviewer.DetailDialog
import uniffi.ehviewer.DetailSnapshot

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class GalleryDetailDialogsTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun open(dialog: DetailDialog): FakeDetailScreen = open(detail(dialog = dialog))

  private fun open(sheet: ActionSheet): FakeDetailScreen =
    open(detail(actions = ActionsSnapshot(sheet, null)))

  private fun open(snapshot: DetailSnapshot): FakeDetailScreen {
    val session = FakeDetailScreen(snapshot)
    composeRule.show { Screen(session) }
    return session
  }

  @Composable
  private fun Screen(session: FakeDetailScreen) =
    CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(FakeImages())) {
      GalleryDetailScreen(
        session.view,
        session.actions,
        session.update,
        DialogLabels("OK", "Cancel"),
        onBack = {},
      )
    }

  private fun click(text: String) {
    composeRule.onNodeWithText(text).performClick()
  }

  @Test
  fun theNewTagsAreCollectedAsChipsAndSent() {
    val session = open(DetailDialog.AddTags("Add tag", "Enter new tags"))
    composeRule.onNodeWithText("Enter new tags").assertIsDisplayed()
    composeRule.onNodeWithTag(ADD_TAG_FIELD_TAG).performTextInput("female:glasses")
    composeRule.onNodeWithTag(ADD_TAG_BUTTON_TAG).performClick()
    composeRule.onNodeWithTag(ADD_TAG_FIELD_TAG).performTextInput("artist:x")
    composeRule.onNodeWithTag(ADD_TAG_BUTTON_TAG).performClick()
    composeRule.onNodeWithText("artist:x").performClick()
    composeRule.onNodeWithTag(ADD_TAG_FIELD_TAG).performTextInput("male:y")
    click("OK")
    assertEquals(listOf("tagsChosen:female:glasses,male:y"), session.calls)
  }

  @Test
  fun theChipsAndTheTypedTagOutliveTheActivity() {
    val session = FakeDetailScreen(detail(dialog = DetailDialog.AddTags("Add tag", "New tags")))
    val recreate = composeRule.showRestorable { Screen(session) }
    composeRule.onNodeWithTag(ADD_TAG_FIELD_TAG).performTextInput("female:glasses")
    composeRule.onNodeWithTag(ADD_TAG_BUTTON_TAG).performClick()
    composeRule.onNodeWithTag(ADD_TAG_FIELD_TAG).performTextInput("male:y")
    recreate()
    click("OK")
    assertEquals(listOf("tagsChosen:female:glasses,male:y"), session.calls)
  }

  @Test
  fun aTypedTagIsKeptOnlyOnceAndAnEmptyFieldAddsNothing() {
    val session = open(DetailDialog.AddTags("Add tag", "Enter new tags"))
    composeRule.onNodeWithTag(ADD_TAG_BUTTON_TAG).performClick()
    for (round in 1..2) {
      composeRule.onNodeWithTag(ADD_TAG_FIELD_TAG).performTextInput("female:glasses")
      composeRule.onNodeWithTag(ADD_TAG_BUTTON_TAG).performClick()
    }
    click("Cancel")
    assertEquals(listOf("dismissDialog"), session.calls)
  }

  @Test
  fun clearingTheCacheIsConfirmedWithItsOwnButton() {
    val session =
      open(DetailDialog.ConfirmClearCache("Clear image cache", "Delete the cache?", "Clear"))
    composeRule.onNodeWithText("Delete the cache?").assertIsDisplayed()
    click("Clear")
    assertEquals(listOf("confirm"), session.calls)
  }

  @Test
  fun theDownloadFirstMessageIsDismissedByItsButton() {
    val session = open(DetailDialog.DownloadFirst("Download it first"))
    click("OK")
    assertEquals(listOf("dismissDialog"), session.calls)
  }

  @Test
  fun aBlockIsConfirmed() {
    val session = open(DetailDialog.ConfirmBlock("Block alice?"))
    click("OK")
    assertEquals(listOf("confirm"), session.calls)
  }

  @Test
  fun theRatingStartsWhereItWasAndTheWordFollowsTheStars() {
    val texts = List(11) { "word $it" }
    val session = open(DetailDialog.Rating("Rate", 4.5f, texts))
    composeRule.onNodeWithText("word 9").assertIsDisplayed()
    composeRule.onNodeWithTag(RATING_INPUT_TAG).performTouchInput {
      click(centerLeft + Offset(30f, 0f))
    }
    composeRule.onNodeWithText("word 9").assertDoesNotExist()
    click("OK")
    assertEquals(1, session.calls.size)
    assertEquals(true, session.calls[0].startsWith("ratingChosen:"))
  }

  @Test
  fun theRatingIsAtLeastHalfAStar() {
    val session = open(DetailDialog.Rating("Rate", 4.5f, List(11) { "word $it" }))
    composeRule.onNodeWithTag(RATING_INPUT_TAG).performTouchInput {
      click(centerLeft + Offset(1f, 0f))
    }
    composeRule.onNodeWithText("word 1").assertIsDisplayed()
    click("OK")
    assertEquals(listOf("ratingChosen:0.5"), session.calls)
  }

  @Test
  fun theRatingCanBeCancelled() {
    val session = open(DetailDialog.Rating("Rate", 0f, List(11) { "word $it" }))
    click("Cancel")
    assertEquals(listOf("dismissDialog"), session.calls)
  }

  @Test
  fun theInfoRowsCopyOrOpen() {
    val session = open(DetailDialog.Info("Gallery Info", InfoRows))
    composeRule.onNodeWithText("Gallery Info").assertIsDisplayed()
    composeRule.onNodeWithTag(infoRowTag(0)).performClick()
    composeRule.onNodeWithTag(infoRowTag(1)).performClick()
    composeRule.onNodeWithTag(infoRowTag(2)).performClick()
    assertEquals(
      listOf(
        "copy:4000001",
        "copyLink:https://e-hentai.org/g/4000001/c0ffee1234",
        "commentLink:https://e-hentai.org/g/3000001/aaaa",
      ),
      session.calls,
    )
  }

  @Test
  fun theFavoriteQuestionPicksASlotWithTheNote() {
    val session = open(favoriteSheet())
    composeRule.onNodeWithTag(choiceTag(1)).performClick()
    assertEquals(listOf("pickFavoriteSlot:1:note"), session.calls)
  }

  @Test
  fun theRemovalIsConfirmedWithTheFilesBox() {
    val sheet = ActionSheet.ConfirmRemove("Delete download", "Remove it?", "Delete the files", true)
    val session = open(sheet)
    composeRule.onNodeWithTag(FILES_TAG).performClick()
    click("OK")
    assertEquals(listOf("confirmRemove:false"), session.calls)
  }

  @Test
  fun aTorrentIsPicked() {
    val session = open(DetailDialog.Torrents("Torrents", Torrents))
    composeRule.onNodeWithText("old.torrent").assertIsDisplayed()
    composeRule.onNodeWithTag(torrentTag(1)).performClick()
    assertEquals(listOf("pickTorrent:1"), session.calls)
  }

  @Test
  fun anArchiveIsPickedFromTheSiteOrTheHathList() {
    val session = open(Archives)
    composeRule.onNodeWithText("Funds").assertIsDisplayed()
    composeRule.onNodeWithText("H@H").assertIsDisplayed()
    composeRule.onNodeWithTag(archiveTag(2)).performClick()
    composeRule.onNodeWithTag(archiveTag(3)).performClick()
    assertEquals(listOf("pickArchive:2", "pickArchive:3"), session.calls)
  }

  @Test
  fun theArchiveOptionsAreButtons() {
    open(Archives)
    for (source in 1..3) {
      composeRule
        .onNodeWithTag(archiveTag(source))
        .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button))
    }
  }

  @Test
  fun anArchiveListWithoutFundsOrHathHasNeitherHeading() {
    open(Archives.copy(funds = emptyList(), hath = emptyList()))
    composeRule.onNodeWithText("Funds").assertDoesNotExist()
    composeRule.onNodeWithText("H@H").assertDoesNotExist()
  }
}
