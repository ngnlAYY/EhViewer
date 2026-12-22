package moe.tarsin.ehviewer.rust.ui.component

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.staggeredgrid.LazyStaggeredGridState
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.items
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeLeft
import androidx.compose.ui.unit.LayoutDirection
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What the frames and the fast scroller do beyond their screenshots. */
@OptIn(ExperimentalMaterial3Api::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class ComponentBehaviourTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  @Test
  fun aFrameWithoutThePlatformWidthShowsItsContent() {
    composeRule.show {
      EhDialogFrame(onDismissRequest = {}, respectDefaultWidth = false) { Text("Frame") }
    }
    composeRule.onNodeWithText("Frame").assertIsDisplayed()
  }

  @Test
  fun aSheetWithItsDefaultStateSkipsAnUnchangedRecomposition() {
    var tick by mutableIntStateOf(0)
    var composed = 0
    val dismiss = {}
    val content: @Composable ColumnScope.() -> Unit = {
      composed++
      Text("Sheet")
    }
    composeRule.show {
      tick.hashCode()
      EhBottomSheet(onDismissRequest = dismiss, content = content)
    }
    composeRule.onNodeWithText("Sheet").assertIsDisplayed()
    val before = composed
    composeRule.runOnIdle { tick++ }
    composeRule.waitForIdle()
    assertEquals(before, composed)
  }

  @Test
  fun draggingTheThumbMovesTheList() {
    var tick by mutableIntStateOf(0)
    val state = LazyListState()
    val items: LazyListScope.() -> Unit = {
      items(200) { index -> ListItem(headlineContent = { Text("Item $index") }) }
    }
    composeRule.show {
      tick.hashCode()
      FastScrollLazyColumn(modifier = Modifier.fillMaxSize(), state = state, content = items)
    }
    composeRule.runOnIdle { tick++ }
    composeRule.onNodeWithTag(FAST_SCROLL_THUMB_TAG).performTouchInput {
      down(center)
      moveBy(Offset(0f, 40f))
      moveBy(Offset(0f, 400f))
      up()
    }
    composeRule.waitForIdle()
    assertTrue(state.firstVisibleItemIndex > 0)
  }

  @Test
  fun aListWithItsDefaultStateShowsItsItems() {
    composeRule.show {
      FastScrollLazyColumn { items(3) { index -> Text("Row $index") } }
    }
    composeRule.onNodeWithText("Row 0").assertIsDisplayed()
  }

  @Test
  fun draggingTheThumbMovesAGrid() {
    var tick by mutableIntStateOf(0)
    val state = LazyGridState()
    composeRule.show {
      tick.hashCode()
      FastScrollLazyVerticalGrid(GridCells.Fixed(2), Modifier.fillMaxSize(), state = state) {
        items(400) { index -> Text("Item $index") }
      }
    }
    composeRule.runOnIdle { tick++ }
    dragTheThumb()
    assertTrue(state.firstVisibleItemIndex > 0)
  }

  @Test
  fun draggingTheThumbMovesAStaggeredGrid() {
    var tick by mutableIntStateOf(0)
    val state = LazyStaggeredGridState()
    composeRule.show {
      tick.hashCode()
      FastScrollLazyVerticalStaggeredGrid(
        StaggeredGridCells.Fixed(2),
        Modifier.fillMaxSize(),
        state = state,
      ) {
        items(400) { index -> Text("Item $index") }
      }
    }
    composeRule.runOnIdle { tick++ }
    dragTheThumb()
    assertTrue(state.firstVisibleItemIndex > 0)
  }

  @Test
  fun aGridWithItsDefaultStateShowsItsItems() {
    composeRule.show {
      FastScrollLazyVerticalGrid(GridCells.Fixed(1)) { items(2) { Text("Grid $it") } }
    }
    composeRule.onNodeWithText("Grid 0").assertIsDisplayed()
  }

  @Test
  fun aStaggeredGridWithItsDefaultStateShowsItsItems() {
    composeRule.show {
      FastScrollLazyVerticalStaggeredGrid(StaggeredGridCells.Fixed(1)) {
        items(2) { Text("Staggered $it") }
      }
    }
    composeRule.onNodeWithText("Staggered 0").assertIsDisplayed()
  }

  private fun dragTheThumb() {
    composeRule.onNodeWithTag(FAST_SCROLL_THUMB_TAG).performTouchInput {
      down(center)
      moveBy(Offset(0f, 40f))
      moveBy(Offset(0f, 400f))
      up()
    }
    composeRule.waitForIdle()
  }

  @Test
  fun manySmallDragsOfTheThumbAddUp() {
    val state = LazyListState()
    composeRule.show {
      FastScrollLazyColumn(modifier = Modifier.fillMaxSize(), state = state) {
        items(40) { index -> ListItem(headlineContent = { Text("Item $index") }) }
      }
    }
    composeRule.runOnIdle {}
    composeRule.onNodeWithTag(FAST_SCROLL_THUMB_TAG).performTouchInput { down(center) }
    repeat(150) {
      composeRule.onNodeWithTag(FAST_SCROLL_THUMB_TAG).performTouchInput {
        moveBy(Offset(0f, 2f))
      }
      composeRule.waitForIdle()
    }
    composeRule.onNodeWithTag(FAST_SCROLL_THUMB_TAG).performTouchInput { up() }
    assertTrue(state.firstVisibleItemIndex > 0, "moved to ${state.firstVisibleItemIndex}")
  }

  @Test
  fun aLongChoiceListLeavesRoomForItsFooter() {
    composeRule.show {
      SelectItemDialog(
        rows = List(100) { "Row $it" },
        onDismissRequest = {},
        onPick = {},
        rowTag = { "row-$it" },
        title = "Pick",
        footer = { Text("Footer") },
      )
    }
    composeRule.onNodeWithText("Footer").assertIsDisplayed()
  }

  @Test
  fun aSheetOfARightToLeftLayoutClosesWithADragToTheLeft() {
    var dismissed = 0
    composeRule.show {
      CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
        SideSheet(visible = true, onDismissRequest = { dismissed++ }) { Text("Sheet") }
      }
    }
    composeRule.onNodeWithTag(SIDE_SHEET_TAG).performTouchInput { swipeLeft() }
    composeRule.waitForIdle()
    assertEquals(1, dismissed)
  }
}
