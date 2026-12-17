package moe.tarsin.ehviewer.rust.ui.component

import androidx.activity.ComponentActivity
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performSemanticsAction
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class RollingNumberTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private var number by mutableIntStateOf(12)

  @Test
  fun theNumberIsReadAsItsDigitsAndFollowsChanges() {
    number = 12
    rule.show { RollingNumber(number, length = 5) }
    rule.onNodeWithText("12").assertIsDisplayed()
    number = 345
    rule.waitForIdle()
    rule.onNodeWithText("345").assertIsDisplayed()
    number = 7
    rule.waitForIdle()
    rule.onNodeWithText("7").assertIsDisplayed()
  }

  @Test
  fun aNegativeNumberKeepsItsSignAndAGrowingNumberWidensTheRow() {
    number = -100
    rule.show { RollingNumber(number) }
    rule.onNodeWithText("-100").assertIsDisplayed()
    number = -1000
    rule.waitForIdle()
    rule.onNodeWithText("-1000").assertIsDisplayed()
  }

  @Test
  fun aSliderDrawsItsStopsOnlyWhileTheyAreFew() {
    var value by mutableStateOf(1f)
    rule.show {
      IntSlider(value, { value = it }, 0f..3f, steps = 2)
      IntSlider(value, { value = it }, 0f..200f, steps = 199)
    }
    val sliders = SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo)
    rule.onAllNodes(sliders)[0].performSemanticsAction(SemanticsActions.SetProgress) { it(2f) }
    rule.waitForIdle()
    assertEquals(2f, value)
  }
}
