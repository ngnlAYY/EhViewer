package moe.tarsin.ehviewer.rust

import android.app.Application
import android.content.ComponentName
import androidx.activity.ComponentActivity
import androidx.compose.material3.DrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.EhTheme
import moe.tarsin.ehviewer.rust.ui.FAILURE_TAG
import moe.tarsin.ehviewer.rust.ui.ShellScreen
import moe.tarsin.ehviewer.rust.ui.TITLE_TAG
import moe.tarsin.ehviewer.rust.ui.drawerEntryTag
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.rules.TestRule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.ehviewer.DrawerDestination
import uniffi.ehviewer.DrawerEntry
import uniffi.ehviewer.Phase
import uniffi.ehviewer.ShellSnapshot

/**
 * The first screen over snapshots as Rust renders them: the drawer's entries with the labels of the
 * snapshot's locale, the selected destination in the top bar and the services' failure.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class ShellScreenTest {
  // The compose rule starts Compose's own host activity, which only debug builds of the test
  // manifest declare; the package manager of the test application learns it first.
  private val hostActivity = TestRule { base, _ ->
    val application = ApplicationProvider.getApplicationContext<Application>()
    shadowOf(application.packageManager)
      .addActivityIfNotPresent(
        ComponentName(application.packageName, ComponentActivity::class.java.name)
      )
    base
  }
  private val composeRule = createComposeRule()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(hostActivity).around(composeRule)
  private val rule
    get() = composeRule

  private val labels =
    listOf(
      DrawerDestination.HOME_PAGE to "主页",
      DrawerDestination.SUBSCRIPTION to "订阅",
      DrawerDestination.WHATSHOT to "热门",
      DrawerDestination.TOPLIST to "排行榜",
      DrawerDestination.FAVOURITES to "收藏",
      DrawerDestination.HISTORY to "历史",
      DrawerDestination.DOWNLOADS to "下载",
      DrawerDestination.SETTINGS to "设置",
    )

  private fun snapshot(
    selected: DrawerDestination = DrawerDestination.HOME_PAGE,
    phase: Phase = Phase.Ready,
  ) =
    ShellSnapshot(
      locale = "zh-CN",
      phase = phase,
      drawer = labels.map { (destination, label) -> DrawerEntry(destination, label) },
      selected = selected,
    )

  @Test
  fun theTopBarShowsTheSelectedLabel() {
    rule.setContent {
      EhTheme { ShellScreen(snapshot(DrawerDestination.DOWNLOADS), onSelect = {}) }
    }
    rule.onNodeWithTag(TITLE_TAG).assertTextEquals("下载")
  }

  @Test
  fun theOpenDrawerListsEveryDestinationInRustsLabels() {
    rule.setContent {
      EhTheme {
        ShellScreen(
          snapshot(),
          onSelect = {},
          drawerState = DrawerState(DrawerValue.Open),
        )
      }
    }
    for ((destination, label) in labels) {
      rule.onNodeWithTag(drawerEntryTag(destination)).assertIsDisplayed()
      rule.onNodeWithTag(drawerEntryTag(destination)).assertTextEquals(label)
    }
  }

  @Test
  fun aTapOnAnEntrySendsItsDestination() {
    val selected = mutableListOf<DrawerDestination>()
    rule.setContent {
      EhTheme {
        ShellScreen(
          snapshot(),
          onSelect = { selected += it },
          drawerState = DrawerState(DrawerValue.Open),
        )
      }
    }
    rule.onNodeWithTag(drawerEntryTag(DrawerDestination.SETTINGS)).performClick()
    assertEquals(listOf(DrawerDestination.SETTINGS), selected)
  }

  @Test
  fun theMenuButtonOpensTheDrawer() {
    rule.setContent { EhTheme { ShellScreen(snapshot(), onSelect = {}) } }
    rule.onNodeWithText("≡").performClick()
    rule.onNodeWithTag(drawerEntryTag(DrawerDestination.HISTORY)).assertIsDisplayed()
  }

  @Test
  fun aSelectionClosesTheDrawer() {
    val state = DrawerState(DrawerValue.Open)
    rule.setContent { EhTheme { ShellScreen(snapshot(), onSelect = {}, drawerState = state) } }
    rule.onNodeWithTag(drawerEntryTag(DrawerDestination.HISTORY)).performClick()
    rule.waitForIdle()
    assertEquals(DrawerValue.Closed, state.currentValue)
  }

  @Test
  fun startingServicesShowProgress() {
    rule.setContent { EhTheme { ShellScreen(snapshot(phase = Phase.Starting), onSelect = {}) } }
    rule
      .onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo))
      .assertIsDisplayed()
  }

  @Test
  fun aRecompositionWithUnchangedInputsKeepsTheScreen() {
    var tick by mutableIntStateOf(0)
    val shown = snapshot()
    rule.setContent {
      tick.hashCode()
      EhTheme(darkTheme = false) { ShellScreen(shown, onSelect = {}) }
    }
    rule.runOnIdle { tick++ }
    rule.onNodeWithTag(TITLE_TAG).assertTextEquals("主页")
  }

  @Test
  fun theThemeUsesTheDynamicSchemeOrTheBaselineOfTheMode() {
    val primaries = mutableListOf<Color>()
    val dynamic = darkColorScheme(primary = Color.Red)
    rule.setContent {
      EhTheme(darkTheme = true, dynamicScheme = dynamic) {
        primaries += MaterialTheme.colorScheme.primary
      }
      EhTheme(darkTheme = true) { primaries += MaterialTheme.colorScheme.primary }
      EhTheme(darkTheme = false) { primaries += MaterialTheme.colorScheme.primary }
    }
    assertEquals(
      listOf(dynamic.primary, darkColorScheme().primary, lightColorScheme().primary),
      primaries,
    )
  }

  @Test
  fun aFailedStartShowsItsMessage() {
    rule.setContent {
      EhTheme { ShellScreen(snapshot(phase = Phase.Failed("no platform")), onSelect = {}) }
    }
    rule.onNodeWithTag(FAILURE_TAG).assertTextEquals("no platform")
  }
}
