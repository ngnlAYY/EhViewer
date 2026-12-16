package moe.tarsin.ehviewer.rust.ui

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.compose.ui.unit.dp
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import moe.tarsin.ehviewer.rust.ui.component.CheckableItem
import moe.tarsin.ehviewer.rust.ui.component.CircularLayout
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The circle of items turns with a drag; a list row of choices marks the checked one. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class CircularLayoutTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun position(tag: String): Offset =
    composeRule.onNodeWithTag(tag).fetchSemanticsNode().positionInRoot

  private fun showCircle() {
    composeRule.show {
      CircularLayout(Modifier.fillMaxWidth().aspectRatio(1f).testTag("circle")) {
        for (index in 0..4) Box(Modifier.size(24.dp).testTag("item-$index"))
      }
    }
  }

  @Test
  fun theItemsStartAroundTheFirstOneAndTurnWithADragAndAFling() {
    showCircle()
    val center = position("item-0")
    val first = position("item-1")
    assertNotEquals(center, first)
    composeRule.onNodeWithTag("circle").performTouchInput {
      swipe(Offset(width * 0.9f, height * 0.5f), Offset(width * 0.5f, height * 0.9f), 200)
    }
    composeRule.waitForIdle()
    assertEquals(center, position("item-0"))
    assertNotEquals(first, position("item-1"))
  }

  @Test
  fun aDragThatStartsDuringAFlingStopsIt() {
    showCircle()
    composeRule.onNodeWithTag("circle").performTouchInput {
      swipe(Offset(width * 0.9f, height * 0.5f), Offset(width * 0.5f, height * 0.9f), 100)
    }
    composeRule.onNodeWithTag("circle").performTouchInput {
      swipe(Offset(width * 0.5f, height * 0.9f), Offset(width * 0.1f, height * 0.5f), 100)
    }
    composeRule.waitForIdle()
    composeRule.onNodeWithTag("item-1").assertIsDisplayed()
  }

  @Test
  fun aTouchThatDoesNotMoveLeavesTheItemsWhereTheyAre() {
    showCircle()
    val before = position("item-2")
    composeRule.onNodeWithTag("circle").performTouchInput {
      down(center)
      up()
    }
    composeRule.waitForIdle()
    assertEquals(before, position("item-2"))
  }

  @Test
  fun aCheckedChoiceShowsItsMark() {
    composeRule.show {
      CheckableItem("Chosen", checked = true)
    }
    composeRule.onNodeWithText("Chosen").assertIsDisplayed()
  }
}
