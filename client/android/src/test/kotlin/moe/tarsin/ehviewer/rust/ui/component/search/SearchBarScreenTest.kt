package moe.tarsin.ehviewer.rust.ui.component.search

import android.view.View
import android.view.WindowInsets
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import androidx.core.graphics.Insets
import androidx.core.view.WindowInsetsCompat
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The height of the status bar the window reports, in pixels. */
private const val STATUS_BAR = 48

/** The test tag of the list's row. */
private const val ROW_TAG = "row"

/** The screen under a search bar while the window's status bar hides and returns. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class SearchBarScreenTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  @Test
  fun theBarAndTheListStayInPlaceWhileAHiddenStatusBarReturns() {
    lateinit var view: View
    composeRule.show {
      view = LocalView.current
      SearchBarScreen(
        state = rememberTextFieldState(),
        title = "Title",
        hint = "Hint",
        expanded = false,
        onExpandedChange = {},
        onSearch = {},
        onMenu = {},
        suggestions = emptyList(),
        onSuggestion = {},
        onDeleteSuggestion = {},
        onImageSearch = {},
      ) { padding ->
        LazyColumn(Modifier.fillMaxSize(), contentPadding = padding) {
          item { Box(Modifier.fillMaxWidth().height(40.dp).testTag(ROW_TAG)) }
        }
      }
    }
    composeRule.runOnIdle { view.dispatchApplyWindowInsets(statusBar(shown = false)) }
    val hidden = edges()
    composeRule.runOnIdle { view.dispatchApplyWindowInsets(statusBar(shown = true)) }
    assertEquals(hidden, edges())
    val frame = with(composeRule.density) { 72.dp.toPx() }
    assertEquals(STATUS_BAR.toFloat(), hidden[0])
    assertEquals(STATUS_BAR + frame, hidden[2])
  }

  /** The scrim's bottom edge and the top edges of the bar's menu button and of the list's row. */
  private fun edges(): List<Float> {
    composeRule.waitForIdle()
    fun bounds(tag: String) = composeRule.onNodeWithTag(tag).fetchSemanticsNode().boundsInRoot
    return listOf(bounds(SEARCH_SCRIM_TAG).bottom, bounds(SEARCH_MENU_TAG).top, bounds(ROW_TAG).top)
  }

  /** The window's insets with a status bar [STATUS_BAR] pixels high that is [shown] or hidden. */
  private fun statusBar(shown: Boolean): WindowInsets {
    val bar = Insets.of(0, STATUS_BAR, 0, 0)
    val type = WindowInsetsCompat.Type.statusBars()
    return WindowInsetsCompat.Builder()
      .setInsets(type, if (shown) bar else Insets.NONE)
      .setInsetsIgnoringVisibility(type, bar)
      .setVisible(type, shown)
      .build()
      .toWindowInsets()!!
  }
}
