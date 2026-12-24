package moe.tarsin.ehviewer.rust.ui.component

import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryCardData
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryGridItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.gallery.VersionCheckBar
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.CategoryColor
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.VersionCheckSnapshot

private const val MARK = "A newer version is available"

/** The mark of a newer version on the gallery cards and the strip of a running check. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class VersionScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val light = DefaultThemeSnapshot.copy(darkMode = DarkMode.LIGHT)
  private val dark = DefaultThemeSnapshot.copy(darkMode = DarkMode.DARK)

  private val gallery =
    GalleryCardData(
      title = "A sample gallery with a title long enough to need two lines in the list item",
      uploader = "uploader",
      rating = 3.5f,
      downloaded = true,
      newer = MARK,
      language = "EN",
      pages = "12/32P",
      badge = CategoryColor("DOUJINSHI", 0xFFF44336u),
      posted = "2026-11-05 09:15",
    )

  private val thumbnail: @Composable (Modifier) -> Unit = { modifier ->
    Box(modifier.background(Color(0xFF8E8E93)))
  }

  private fun marks() = composeRule.onAllNodesWithContentDescription(MARK, useUnmergedTree = true)

  private fun listCards(theme: uniffi.ehviewer.ThemeSnapshot) {
    composeRule.show(theme) {
      Column(verticalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(12.dp)) {
        for (data in
          listOf(gallery, gallery.copy(downloaded = false), gallery.copy(newer = null))) {
          GalleryListItem(
            data,
            onClick = {},
            onLongClick = {},
            modifier = Modifier.height(150.dp),
            thumbnail = thumbnail,
          )
        }
      }
    }
  }

  @Test
  fun markedListCards() {
    listCards(light)
    marks().assertCountEquals(2)
    composeRule.capture("components", "newer_list_item")
  }

  @Test
  fun markedListCardsInTheDarkTheme() {
    listCards(dark)
    composeRule.capture("components", "newer_list_item_dark")
  }

  @Test
  fun markedGridCard() {
    composeRule.show(light) {
      Column(verticalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(12.dp)) {
        for (data in listOf(gallery.copy(favorite = true), gallery.copy(newer = null))) {
          GalleryGridItem(data, onClick = {}, onLongClick = {}, modifier = Modifier.width(140.dp)) {
            Box(Modifier.fillMaxWidth().height(200.dp).background(Color(0xFF8E8E93)))
          }
        }
      }
    }
    marks().assertCountEquals(1)
    composeRule.capture("components", "newer_grid_item")
  }

  private fun bounds(text: String) =
    composeRule.onNodeWithText(text, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot

  @Test
  fun theMarkMovesNothingOfAListCard() {
    // The second card is that of a 360 dp window, whose rating row the long texts fill.
    var narrow by mutableStateOf(false)
    var newer by mutableStateOf<String?>(null)
    composeRule.show(light) {
      GalleryListItem(
        if (narrow) gallery.copy(newer = newer, language = "ZH", pages = "123/456P")
        else gallery.copy(newer = newer),
        onClick = {},
        onLongClick = {},
        modifier = if (narrow) Modifier.width(336.dp).height(180.dp) else Modifier.height(150.dp),
        thumbnail = thumbnail,
      )
    }
    for (texts in listOf(listOf("EN", "12/32P"), listOf("ZH", "123/456P"))) {
      narrow = "ZH" in texts
      newer = null
      composeRule.waitForIdle()
      val all = texts + listOf("uploader", "2026-11-05 09:15")
      marks().assertCountEquals(0)
      val bare = all.map(::bounds)
      newer = MARK
      composeRule.waitForIdle()
      marks().assertCountEquals(1)
      assertEquals(bare, all.map(::bounds), "$texts")
    }
  }

  @Test
  fun theMarkLeavesThePagesOfANarrowGridCardClear() {
    // Five columns on a 411 dp window.
    composeRule.show(light) {
      GalleryGridItem(
        gallery.copy(language = "ZH", pages = "123/456"),
        onClick = {},
        onLongClick = {},
        modifier = Modifier.width(73.dp),
      ) {
        Box(Modifier.fillMaxWidth().height(100.dp))
      }
    }
    val mark = marks()[0].fetchSemanticsNode().boundsInRoot
    val pages = bounds("123/456")
    assertFalse(mark.overlaps(pages), "mark $mark, pages $pages")
  }

  @Test
  fun versionCheckBar() {
    var cancels = 0
    composeRule.show(light) {
      Box(Modifier.fillMaxSize()) {
        VersionCheckBar(
          VersionCheckSnapshot("Checking for newer versions: 125/1000", 0.125f),
          "Cancel",
        ) {
          cancels++
        }
      }
    }
    composeRule.capture("components", "version_check_bar")
    composeRule.onNodeWithText("Cancel").performClick()
    assertEquals(1, cancels)
  }
}
