package moe.tarsin.ehviewer.rust.ui

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasTextExactly
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import java.io.File
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.component.EhDrawerTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.EhTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.SideSheetRow
import moe.tarsin.ehviewer.rust.ui.component.gallery.CommentCardView
import moe.tarsin.ehviewer.rust.ui.component.gallery.FILES_TAG
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryCardData
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.actionTag
import moe.tarsin.ehviewer.rust.ui.image.LocalThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.image.ThumbnailLoader
import moe.tarsin.ehviewer.rust.ui.screen.detail.DETAIL_CATEGORY_TAG
import moe.tarsin.ehviewer.rust.ui.screen.detail.DETAIL_NEWER_TAG
import moe.tarsin.ehviewer.rust.ui.screen.detail.DETAIL_SIMILAR_TAG
import moe.tarsin.ehviewer.rust.ui.screen.detail.FakeDetailScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.GalleryDetailScreen
import moe.tarsin.ehviewer.rust.ui.screen.detail.card
import moe.tarsin.ehviewer.rust.ui.screen.detail.content
import moe.tarsin.ehviewer.rust.ui.screen.detail.detail
import moe.tarsin.ehviewer.rust.ui.screen.detail.loadedPage
import moe.tarsin.ehviewer.rust.ui.screen.detail.newerVersionTag
import moe.tarsin.ehviewer.rust.ui.screen.detail.previewCells
import moe.tarsin.ehviewer.rust.ui.screen.detail.run
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DOWNLOADS_MENU_TAG
import moe.tarsin.ehviewer.rust.ui.screen.downloads.DownloadsScreen
import moe.tarsin.ehviewer.rust.ui.screen.downloads.FakeDownloadsSurface
import moe.tarsin.ehviewer.rust.ui.screen.downloads.downloadsMenuTag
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
import uniffi.ehviewer.CategoryColor
import uniffi.ehviewer.DetailBody
import uniffi.ehviewer.DetailDialog
import uniffi.ehviewer.DetailSnapshot
import uniffi.ehviewer.DetailState
import uniffi.ehviewer.DetailTag
import uniffi.ehviewer.DetailTagGroup
import uniffi.ehviewer.GalleryAction
import uniffi.ehviewer.VersionRow

/** Long names at 360 dp: how many lines they take and what stays on the screen beside them. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = PHONE)
class LongNamesTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun render(snapshot: DetailSnapshot) {
    val session = FakeDetailScreen(snapshot)
    composeRule.show {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(FakeImages())) {
        GalleryDetailScreen(
          session.view,
          session.actions,
          session.update,
          DialogLabels("OK", "Cancel"),
          onBack = {},
        )
      }
    }
  }

  private fun page() = loadedPage(previewCells(30))

  private fun titled(title: String) =
    detail(DetailBody.Content(content(DetailState.Loaded(page())))).copy(title = title)

  private fun assertBar(title: String) {
    render(titled(title))
    // The merged tree, as a screen reader sees it: one title, heard whole.
    val expanded = composeRule.onNodeWithText(title).textLayout()
    assertEquals(2, expanded.lineCount)
    assertTrue(expanded.cut)
    composeRule.onNode(hasScrollToNodeAction()).performTouchInput { swipeUp() }
    composeRule.waitForIdle()
    val collapsed = composeRule.onNodeWithText(title).textLayout()
    assertEquals(1, collapsed.lineCount)
    assertTrue(collapsed.cut)
  }

  @Test fun theDetailBarCutsALongTitle() = assertBar(LONG_TITLE)

  @Test fun theDetailBarCutsAWordWithoutSpaces() = assertBar(LONG_WORD)

  @Test fun theDetailBarCutsAChineseAndJapaneseTitle() = assertBar(CJK_TITLE)

  @Test @Config(fontScale = 2f) fun theDetailBarCutsALongTitleInALargeFont() = assertBar(LONG_TITLE)

  private fun assertButtons(vararg texts: String) {
    val window = composeRule.activity.resources.configuration.screenHeightDp.dp
    for (text in texts) {
      val button = composeRule.onNodeWithText(text)
      button.assertIsDisplayed()
      assertTrue(button.getBoundsInRoot().bottom <= window, text)
    }
  }

  private fun sheet(sheet: ActionSheet) = render(detail(actions = ActionsSnapshot(sheet, null)))

  @Test
  @Config(fontScale = 2f)
  fun theActionMenuKeepsItsActionsInView() {
    sheet(ActionSheet.Menu(LONG_TITLE, listOf(ActionRow(GalleryAction.READ, "Read"))))
    val title = composeRule.layoutOf(LONG_TITLE)
    assertEquals(2, title.lineCount)
    assertTrue(title.cut)
    composeRule.onNodeWithTag(actionTag(GalleryAction.READ)).assertIsDisplayed()
  }

  @Test
  @Config(fontScale = 2f)
  fun theRemovalQuestionKeepsItsBoxAndButtons() {
    val question = "Remove $LONG_TITLE from download list ?"
    sheet(ActionSheet.ConfirmRemove("Remove download item", question, "Delete files", false))
    composeRule.onNodeWithTag(FILES_TAG).assertIsDisplayed()
    assertTrue(composeRule.onNodeWithTag(FILES_TAG).getBoundsInRoot().height >= 40.dp)
    assertButtons("OK", "Cancel")
  }

  @Test
  @Config(fontScale = 2f)
  fun theReplacementQuestionScrollsAboveItsButtons() {
    val question = "Delete the download of $LONG_TITLE and its files?"
    sheet(ActionSheet.ReplaceEarlier("Delete earlier version", question, "Delete", "Keep"))
    composeRule.onNode(hasScrollAction().and(hasTextExactly(question))).assertIsDisplayed()
    assertButtons("Delete", "Keep")
  }

  @Test
  @Config(fontScale = 2f)
  fun aConfirmationWithALongNameScrolls() {
    val question = "Block the uploader $LONG_WORD?"
    render(detail(dialog = DetailDialog.ConfirmBlock(question)))
    composeRule.onNode(hasScrollAction().and(hasTextExactly(question))).assertIsDisplayed()
    assertButtons("OK", "Cancel")
  }

  @Test
  fun theUploaderAndCategoryChipsKeepOneLine() {
    render(
      detail(
        DetailBody.Content(
          content(DetailState.Loaded(loadedPage(comments = null))).copy(uploader = LONG_WORD)
        )
      )
    )
    val uploader = composeRule.layoutOf(LONG_WORD)
    assertEquals(1, uploader.lineCount)
    assertTrue(uploader.cut)
    composeRule.onNodeWithTag(DETAIL_CATEGORY_TAG).assertIsDisplayed()
  }

  @Test
  fun aLongFavoriteNameLeavesTheActionsInView() {
    render(
      detail(
        DetailBody.Content(
          content(DetailState.Loaded(loadedPage().copy(favoriteText = LONG_TITLE)))
        )
      )
    )
    val name = composeRule.layoutOf(LONG_TITLE)
    assertEquals(2, name.lineCount)
    assertTrue(name.cut)
    composeRule.onNodeWithTag(DETAIL_SIMILAR_TAG).assertIsDisplayed()
  }

  @Test
  @Config(fontScale = 1.3f)
  fun theLabelOfAGalleryThatIsNotAFavoriteStaysWhole() {
    val label = translations("not_favorited").maxBy { it.length }
    val page = loadedPage().copy(favorited = false, favoriteText = label)
    render(detail(DetailBody.Content(content(DetailState.Loaded(page)))))
    val layout = composeRule.layoutOf(label)
    assertEquals(1, layout.lineCount)
    assertFalse(layout.cut)
  }

  @Test
  fun aLongTagKeepsOneLine() {
    val tags =
      listOf(DetailTagGroup("misc", listOf(DetailTag("misc:x", LONG_WORD, false, false, null))))
    render(detail(DetailBody.Content(content(DetailState.Loaded(loadedPage().copy(tags = tags))))))
    assertEquals(1, composeRule.layoutOf(LONG_WORD).lineCount)
  }

  @Test
  fun aVersionKeepsItsDateBelowTheCutTitle() {
    val versions = listOf(VersionRow(LONG_TITLE, "2026-08-03"))
    render(
      detail(
        DetailBody.Content(content(DetailState.Loaded(loadedPage().copy(newerVersions = versions))))
      )
    )
    composeRule.onNodeWithTag(DETAIL_NEWER_TAG).performClick()
    composeRule.onNodeWithTag(newerVersionTag(0)).assertIsDisplayed()
    val title = composeRule.layoutOf(LONG_TITLE)
    assertEquals(2, title.lineCount)
    assertTrue(title.cut)
    composeRule.onNodeWithText("2026-08-03", useUnmergedTree = true).assertIsDisplayed()
  }

  @Test
  fun aLongUploaderAndNoteShareTheLineOfAListCard() {
    val data =
      GalleryCardData(
        title = LONG_TITLE,
        uploader = LONG_WORD,
        rating = 4f,
        favorite = true,
        favoriteText = CJK_TITLE,
        favoriteNote = true,
        badge = CategoryColor("DOUJINSHI", 0xFFF44336u),
        posted = "2026-11-01 09:15",
      )
    composeRule.show {
      GalleryListItem(data, {}, {}, Modifier.height(128.dp)) {}
    }
    val uploader = composeRule.layoutOf(LONG_WORD)
    val note = composeRule.layoutOf(CJK_TITLE)
    assertEquals(1, uploader.lineCount)
    assertEquals(1, note.lineCount)
    assertTrue(uploader.cut && note.cut)
    assertTrue(uploader.size.width > 0 && note.size.width > 0)
    composeRule.onNodeWithText("2026-11-01 09:15", useUnmergedTree = true).assertIsDisplayed()
  }

  @Test
  fun aShortUploaderLeavesItsShareToTheFavorite() {
    val data =
      GalleryCardData(
        title = "Title",
        uploader = "bob",
        rating = 4f,
        favorite = true,
        favoriteText = LONG_TITLE,
        badge = CategoryColor("DOUJINSHI", 0xFFF44336u),
      )
    composeRule.show { GalleryListItem(data, {}, {}, Modifier.height(128.dp)) {} }
    assertFalse(composeRule.layoutOf("bob").cut)
    val width = composeRule.onRoot().getBoundsInRoot().width
    val favorite = composeRule.onNodeWithText(LONG_TITLE, useUnmergedTree = true).getBoundsInRoot()
    assertTrue(favorite.width > width / 3)
  }

  @Test
  fun aLongCommenterLeavesTheTimeOnItsLine() {
    composeRule.show {
      CommentCardView(card(1, LONG_WORD, listOf(run("Text")), "Mar 2, 2020"), {}, {}, {})
    }
    assertEquals(1, composeRule.layoutOf(LONG_WORD).lineCount)
    assertTrue(composeRule.layoutOf(LONG_WORD).cut)
    assertEquals(1, composeRule.layoutOf("Mar 2, 2020").lineCount)
    val time = composeRule.layoutOf("Mar 2, 2020")
    assertTrue(time.size.width + 1 >= time.multiParagraph.intrinsics.maxIntrinsicWidth)
  }

  @Test
  @Config(fontScale = 2f)
  fun aSideSheetRowKeepsItsCount() {
    composeRule.show {
      SideSheetRow(LONG_TITLE, selected = false, Modifier.width(248.dp), count = "[12]")
    }
    val name = composeRule.layoutOf(LONG_TITLE)
    assertEquals(2, name.lineCount)
    assertTrue(name.cut)
    composeRule.onNodeWithText("[12]", useUnmergedTree = true).assertIsDisplayed()
  }

  /** The row of a label that can be edited, in the sheet of a window of 320 dp. */
  @Test
  @Config(fontScale = 2f)
  fun aCountLeavesTheNameItsRoomBesideTwoButtons() {
    composeRule.show {
      SideSheetRow(
        "translated works",
        selected = false,
        Modifier.width(208.dp),
        trailing = {
          Row {
            repeat(2) {
              IconButton(onClick = {}) { Icon(Icons.Default.MoreVert, contentDescription = null) }
            }
          }
        },
        count = "[123]",
      )
    }
    val name = composeRule.onNodeWithText("translated works", useUnmergedTree = true)
    val count = composeRule.onNodeWithText("[123]", useUnmergedTree = true)
    assertTrue(name.getBoundsInRoot().width >= 48.dp)
    assertTrue(count.getBoundsInRoot().top >= name.getBoundsInRoot().bottom)
    count.assertIsDisplayed()
  }

  /** The title of the labels' sheet has what its three buttons leave of the sheet. */
  @Test
  fun theChineseTitlesOfTheLabelSheetFitBesideItsButtons() {
    val titles = translations("download_labels").filter { it.startsWith("下") }
    assertEquals(2, titles.size)
    val snapshot = fakeDownloadsSnapshot()
    val surface = FakeDownloadsSurface(snapshot)
    composeRule.show {
      CompositionLocalProvider(LocalThumbnailLoader provides ThumbnailLoader(FakeImages())) {
        DownloadsScreen(
          surface.view,
          surface.bar,
          surface.actions,
          surface.update,
          DialogLabels("OK", "Cancel"),
          onMenu = {},
        )
      }
    }
    composeRule.onNodeWithTag(DOWNLOADS_MENU_TAG).performClick()
    composeRule.onNodeWithTag(downloadsMenuTag(0)).performClick()
    for (title in titles) {
      surface.state.value = snapshot.copy(sheet = snapshot.sheet?.copy(title = title))
      composeRule.waitForIdle()
      assertFalse(composeRule.layoutOf(title).cut, title)
    }
  }

  @Test
  fun aBarWithOneRowCutsALongTitle() {
    composeRule.show { EhTopAppBar(LONG_TITLE, onBack = {}) }
    val title = composeRule.layoutOf(LONG_TITLE)
    assertEquals(1, title.lineCount)
    assertTrue(title.cut)
  }

  /** The catalog's translations of [keys], from the resources the titles are compiled from. */
  private fun translations(vararg keys: String): List<String> =
    File("../../rust/crates/ehviewer-i18n/resources")
      .listFiles()!!
      .flatMap { directory ->
        val xml = File(directory, "strings.xml").readText()
        keys.mapNotNull { key ->
          Regex("<string name=\"$key\"[^>]*>(.*?)</string>")
            .find(xml)
            ?.groupValues
            ?.get(1)
            ?.replace("\\", "")
        }
      }
      .distinct()

  @Test
  fun everyCatalogTitleFitsItsBar() {
    val pages =
      translations(
        "gallery_comments",
        "my_tags",
        "u_config",
        "settings",
        "settings_download",
        "settings_eh",
        "settings_privacy",
        "settings_advanced",
        "settings_about",
        "filter",
        "license",
        "sign_in_via_webview",
      )
    assertTrue(pages.size > 50)
    composeRule.show {
      Column {
        // A back button and one action, as the site's configuration page has.
        for (title in pages) {
          EhTopAppBar(
            title,
            onBack = {},
            actions = {
              IconButton(onClick = {}) { Icon(Icons.Default.MoreVert, contentDescription = null) }
            },
          )
        }
      }
    }
    val cut = pages.filter { composeRule.layoutOf(it).cut }
    assertEquals(emptyList<String>(), cut)
  }

  @Test
  fun everyDrawerTitleFitsItsSheet() {
    val titles = translations("toplist", "collections", "quick_search")
    composeRule.show {
      Column(Modifier.width(248.dp)) {
        for (title in titles) {
          EhDrawerTopAppBar(title)
        }
      }
    }
    assertEquals(emptyList<String>(), titles.filter { composeRule.layoutOf(it).cut })
  }
}
