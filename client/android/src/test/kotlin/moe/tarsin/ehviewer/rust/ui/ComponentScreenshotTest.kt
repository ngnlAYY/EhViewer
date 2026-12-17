package moe.tarsin.ehviewer.rust.ui

import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import kotlin.test.assertEquals
import kotlinx.coroutines.runBlocking
import moe.tarsin.ehviewer.rust.ui.component.CategoryChip
import moe.tarsin.ehviewer.rust.ui.component.DetailRating
import moe.tarsin.ehviewer.rust.ui.component.EhAlertDialog
import moe.tarsin.ehviewer.rust.ui.component.EhBottomSheet
import moe.tarsin.ehviewer.rust.ui.component.EhCollapsingTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.EhDialogFrame
import moe.tarsin.ehviewer.rust.ui.component.EhDrawerTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.EhSearchBar
import moe.tarsin.ehviewer.rust.ui.component.EhTopAppBar
import moe.tarsin.ehviewer.rust.ui.component.EmptyState
import moe.tarsin.ehviewer.rust.ui.component.ErrorTip
import moe.tarsin.ehviewer.rust.ui.component.FastScrollLazyColumn
import moe.tarsin.ehviewer.rust.ui.component.GalleryCardData
import moe.tarsin.ehviewer.rust.ui.component.GalleryGridItem
import moe.tarsin.ehviewer.rust.ui.component.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.ListRating
import moe.tarsin.ehviewer.rust.ui.component.LoadFailure
import moe.tarsin.ehviewer.rust.ui.component.LoadingIndicator
import moe.tarsin.ehviewer.rust.ui.component.RatingInput
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.CategoryColor
import uniffi.ehviewer.DarkMode

/** The shared components in the light theme on Android 16: a baseline each, and their inputs. */
@OptIn(ExperimentalMaterial3Api::class)
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class ComponentScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val light = DefaultThemeSnapshot.copy(darkMode = DarkMode.LIGHT)
  private val dark = DefaultThemeSnapshot.copy(darkMode = DarkMode.DARK)

  private val badges =
    listOf(
      CategoryColor(2, "DOUJINSHI", 0xFFF44336u),
      CategoryColor(4, "MANGA", 0xFFFF9800u),
      CategoryColor(8, "ARTISTCG", 0xFFFBC02Du),
      CategoryColor(16, "GAMECG", 0xFF4CAF50u),
      CategoryColor(512, "WESTERN", 0xFF8BC34Au),
      CategoryColor(256, "NON-H", 0xFF2196F3u),
      CategoryColor(32, "IMAGESET", 0xFF3F51B5u),
      CategoryColor(64, "COSPLAY", 0xFF9C27B0u),
      CategoryColor(128, "ASIANPORN", 0xFF9575CDu),
      CategoryColor(1, "MISC", 0xFFF06292u),
      CategoryColor(2048, "UNKNOWN", 0xFF000000u),
    )

  private val gallery =
    GalleryCardData(
      title = "A sample gallery with a title long enough to need two lines in the list item",
      uploader = "uploader",
      rating = 3.5f,
      favorite = true,
      favoriteText = "Favourite 3",
      downloaded = true,
      language = "EN",
      pages = "12/32P",
      badge = badges[0],
      posted = "2026-11-05 09:15",
    )

  private val thumbnail: @Composable (Modifier) -> Unit = { modifier ->
    Box(modifier.fillMaxHeight().background(Color(0xFF8E8E93)))
  }

  @Test
  fun topAppBars() {
    composeRule.show(light) {
      Column {
        EhTopAppBar(
          title = "Settings",
          onBack = {},
          actions = { IconButton(onClick = {}) { Icon(Icons.Default.MoreVert, null) } },
        )
        EhTopAppBar(title = "No back button")
        EhDrawerTopAppBar(title = "Toplist")
        val behavior = TopAppBarDefaults.exitUntilCollapsedScrollBehavior()
        EhCollapsingTopAppBar(
          title = "Gallery",
          scrollBehavior = behavior,
          onBack = {},
          modifier = Modifier.nestedScroll(behavior.nestedScrollConnection),
        )
      }
    }
    composeRule.capture("components", "top_app_bars")
  }

  @Test
  fun backButtonSendsItsClick() {
    var clicks = 0
    composeRule.show(light) {
      EhTopAppBar(title = "Settings", onBack = { clicks++ }, backDescription = "Back")
    }
    composeRule.onNodeWithContentDescription("Back").performClick()
    assertEquals(1, clicks)
  }

  @Test
  fun searchBarFrame() {
    composeRule.show(light) {
      EhSearchBar(
        state = rememberTextFieldState(),
        title = "Home",
        hint = "Search",
        expanded = false,
        onExpandedChange = {},
        onSearch = {},
        onMenu = {},
        modifier = Modifier.align(Alignment.TopCenter),
        trailing = { Icon(Icons.Default.MoreVert, null) },
      )
    }
    composeRule.capture("components", "search_bar")
  }

  @Test
  fun searchBarExpanded() {
    composeRule.show(light) {
      EhSearchBar(
        state = rememberTextFieldState("tag"),
        title = "Home",
        hint = "Search",
        expanded = true,
        onExpandedChange = {},
        onSearch = {},
        onMenu = {},
        results = { ListItem(headlineContent = { Text("a recent search") }) },
      )
    }
    composeRule.capture("components", "search_bar_expanded")
  }

  @Test
  fun galleryListItem() {
    composeRule.show(light) {
      Column(verticalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(12.dp)) {
        GalleryListItem(
          gallery,
          onClick = {},
          onLongClick = {},
          modifier = Modifier.height(180.dp),
          thumbnail = thumbnail,
        )
        GalleryListItem(
          gallery.copy(
            title = "Short title",
            uploader = "(Disowned)",
            uploaderDisowned = true,
            rating = 0f,
            favorite = false,
            downloaded = false,
            language = null,
            pages = null,
            badge = badges[3],
          ),
          onClick = {},
          onLongClick = {},
          modifier = Modifier.height(120.dp),
          thumbnail = thumbnail,
        )
      }
    }
    composeRule.capture("components", "gallery_list_item")
  }

  @Test
  fun galleryListItemInTheDarkTheme() {
    composeRule.show(dark) {
      Column(modifier = Modifier.padding(12.dp)) {
        GalleryListItem(
          gallery,
          onClick = {},
          onLongClick = {},
          modifier = Modifier.height(180.dp),
          thumbnail = thumbnail,
        )
      }
    }
    composeRule.capture("components", "gallery_list_item_dark")
  }

  @Test
  fun galleryListItemSendsClickAndLongClick() {
    val events = mutableListOf<String>()
    composeRule.show(light) {
      GalleryListItem(
        gallery,
        onClick = { events += "click" },
        onLongClick = { events += "long" },
        modifier = Modifier.height(180.dp),
        thumbnail = thumbnail,
      )
    }
    composeRule.onNodeWithText("uploader").performClick()
    composeRule.onNodeWithText("uploader").performTouchInput { longClick() }
    assertEquals(listOf("click", "long"), events)
  }

  @Test
  fun galleryGridItem() {
    composeRule.show(light) {
      Column(verticalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(12.dp)) {
        GalleryGridItem(
          gallery,
          onClick = {},
          onLongClick = {},
          modifier = Modifier.width(140.dp),
        ) {
          Box(Modifier.fillMaxWidth().height(200.dp).background(Color(0xFF8E8E93)))
        }
        GalleryGridItem(
          gallery.copy(favorite = false, language = null, pages = null, badge = badges[1]),
          onClick = {},
          onLongClick = {},
          modifier = Modifier.width(140.dp),
        ) {
          Box(Modifier.fillMaxWidth().height(160.dp).background(Color(0xFF8E8E93)))
        }
      }
    }
    composeRule.capture("components", "gallery_grid_item")
  }

  @Test
  fun categoryChips() {
    composeRule.show(light) {
      Column(verticalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(12.dp)) {
        badges.forEach { CategoryChip(it) }
      }
    }
    composeRule.capture("components", "category_chips")
  }

  @Test
  fun categoryChipsWithoutHarmonizing() {
    composeRule.show(light.copy(harmonizeCategoryColor = false)) {
      Column(verticalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(12.dp)) {
        badges.forEach { CategoryChip(it) }
      }
    }
    composeRule.capture("components", "category_chips_plain")
  }

  @Test
  fun categoryChipsInTheDarkTheme() {
    composeRule.show(dark) {
      Column(verticalArrangement = Arrangement.spacedBy(6.dp), modifier = Modifier.padding(12.dp)) {
        badges.forEach { CategoryChip(it) }
      }
    }
    composeRule.capture("components", "category_chips_dark")
  }

  @Test
  fun ratingBars() {
    composeRule.show(light) {
      Column(verticalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(12.dp)) {
        for (rating in listOf(0f, 0.5f, 2.5f, 4f, 5f)) ListRating(rating)
        DetailRating(3.5f)
        RatingInput(4.5f, onRatingChange = {})
      }
    }
    composeRule.capture("components", "rating_bars")
  }

  @Test
  fun ratingInputTapSetsTheRating() {
    var rating = 0f
    composeRule.show(light) {
      Box(Modifier.size(240.dp, 48.dp).align(Alignment.TopStart)) {
        RatingInput(rating, onRatingChange = { rating = it })
      }
    }
    // Each star is 48 dp wide: a tap at 100 dp is past two and a half stars.
    composeRule.onRoot().performTouchInput { click(Offset(100.dp.toPx(), 24.dp.toPx())) }
    assertEquals(2f, rating)
  }

  @Test
  fun dialogFrame() {
    composeRule.show(light) {
      EhDialogFrame(onDismissRequest = {}) {
        Column(modifier = Modifier.padding(24.dp)) {
          Text("Gallery actions")
          Text("Read")
          Text("Download")
        }
      }
    }
    composeRule.capture("components", "dialog_frame")
  }

  @Test
  fun alertDialogSendsItsButtons() {
    val events = mutableListOf<String>()
    composeRule.show(light) {
      EhAlertDialog(
        onDismissRequest = { events += "dismiss" },
        onConfirm = { events += "confirm" },
        confirmText = "OK",
        dismissText = "Cancel",
        title = "Remove the download?",
      ) {
        Text("The files are deleted.")
      }
    }
    composeRule.capture("components", "alert_dialog")
    composeRule.onNodeWithText("OK").performClick()
    assertEquals(listOf("confirm"), events)
  }

  @Test
  fun bottomSheet() {
    composeRule.show(light) {
      EhBottomSheet(
        onDismissRequest = {},
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
      ) {
        ListItem(headlineContent = { Text("Share") })
        ListItem(headlineContent = { Text("Copy link") })
      }
    }
    composeRule.capture("components", "bottom_sheet")
    composeRule.onNodeWithText("Share").assertIsDisplayed()
  }

  @Test
  fun listStates() {
    composeRule.show(light) {
      Column {
        Box(Modifier.fillMaxWidth().height(260.dp)) { EmptyState("No history") }
        Box(Modifier.fillMaxWidth().height(260.dp)) { ErrorTip("The site cannot be reached") }
        LoadingIndicator(Modifier.padding(16.dp))
        LoadFailure(
          "Timed out",
          "Retry",
          onRetry = {},
          modifier = Modifier.fillMaxWidth().padding(16.dp),
        )
      }
    }
    composeRule.capture("components", "list_states")
  }

  @Test
  fun loadFailureSendsRetry() {
    var retries = 0
    composeRule.show(light) { LoadFailure("Timed out", "Retry", onRetry = { retries++ }) }
    composeRule.onNodeWithText("Retry").performClick()
    assertEquals(1, retries)
  }

  @Test
  fun fastScrollerShowsWhileTheListScrolls() {
    lateinit var state: androidx.compose.foundation.lazy.LazyListState
    composeRule.show(light) {
      state = rememberLazyListState()
      FastScrollLazyColumn(modifier = Modifier.fillMaxSize(), state = state) {
        items(200) { index -> ListItem(headlineContent = { Text("Item $index") }) }
      }
    }
    composeRule.runOnIdle { runBlocking { state.scrollToItem(60) } }
    // The finger is still down while the list scrolls, so the thumb is showing.
    composeRule.mainClock.autoAdvance = false
    composeRule.onRoot().performTouchInput {
      down(center)
      moveBy(Offset(0f, -200f))
    }
    composeRule.mainClock.advanceTimeBy(400)
    composeRule.capture("components", "fast_scroller", settle = false)
    composeRule.onRoot().performTouchInput { up() }
  }
}
