package moe.tarsin.ehviewer.rust.ui

import androidx.activity.ComponentActivity
import androidx.compose.material3.Text
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.test.assertEquals
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The snapshot an entry's view shows over its change notices. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class EntryViewTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private val notices = MutableStateFlow(0)
  private var current: String? = "first"
  private var reads = 0

  private fun read(): String? {
    reads++
    return current
  }

  private fun show() {
    val view = EntryView(Unit, ::read, notices, ::read, EmptyCoroutineContext)
    rule.setContent { Text(view.shown() ?: "nothing") }
    rule.waitForIdle()
  }

  private fun change(value: String?) {
    current = value
    notices.value++
    rule.waitForIdle()
  }

  @Test
  fun theSnapshotIsReadOnEntryAndAfterEachNotice() {
    show()
    rule.onNodeWithText("first").assertIsDisplayed()
    assertEquals(1, reads)
    change("second")
    rule.onNodeWithText("second").assertIsDisplayed()
    assertEquals(2, reads)
  }

  @Test
  fun theLastSnapshotStaysOnceTheEntryLeftTheStack() {
    show()
    change(null)
    rule.onNodeWithText("first").assertIsDisplayed()
  }

  @Test
  fun aViewOfAVanishedEntryShowsNothing() {
    current = null
    show()
    rule.onNodeWithText("nothing").assertIsDisplayed()
  }
}
