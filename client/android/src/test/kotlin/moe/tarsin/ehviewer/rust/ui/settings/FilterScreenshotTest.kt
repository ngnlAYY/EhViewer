package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.EXPANDED
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.FilterSnapshot

/** The filter page and its dialogs in the states of the original's baselines. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class FilterScreenshotTest {
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(rule)

  private val shots = SettingsShots(rule, "filter")

  private fun page(snapshot: FilterSnapshot) = shots.filter(snapshot)

  @Test
  @Config(qualifiers = COMPACT)
  fun compactEmpty() {
    page(FilterFixtures.empty())
    shots.capture("compact_empty")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactFilters() {
    page(FilterFixtures.filters())
    shots.capture("compact_filters")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedFilters() {
    page(FilterFixtures.filters())
    shots.capture("expanded_filters")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactHelp() {
    page(FilterFixtures.empty().copy(help = FilterFixtures.helpDialog()))
    shots.capture("compact_help")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAddDialog() {
    page(FilterFixtures.empty().copy(add = FilterFixtures.addDialog()))
    shots.capture("compact_add_dialog")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAddEmptyText() {
    page(FilterFixtures.empty().copy(add = FilterFixtures.addDialog("Text is empty")))
    shots.capture("compact_add_empty_text")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactAddExistingText() {
    page(FilterFixtures.filters().copy(add = FilterFixtures.addDialog("Label exists")))
    shots.type("sample title")
    shots.capture("compact_add_existing_text")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactDeleteConfirmation() {
    page(FilterFixtures.filters().copy(confirm = FilterFixtures.deleteDialog()))
    shots.capture("compact_delete_confirmation")
  }
}
