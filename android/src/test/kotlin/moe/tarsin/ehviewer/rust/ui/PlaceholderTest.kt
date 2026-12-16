package moe.tarsin.ehviewer.rust.ui

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onChild
import androidx.compose.ui.test.onNodeWithTag
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A placeholder shows the title of its entry until the screen of its step replaces it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class PlaceholderTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  @Test
  fun itShowsTheTitleItIsGiven() {
    composeRule.setContent { EhTheme { Placeholder(3uL, "设置") } }
    composeRule.onNodeWithTag(placeholderTag(3uL)).onChild().assertTextEquals("设置")
  }
}
