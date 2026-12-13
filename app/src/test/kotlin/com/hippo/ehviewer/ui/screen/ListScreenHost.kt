package com.hippo.ehviewer.ui.screen

import androidx.activity.ComponentActivity
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.material3.DrawerState
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.rememberDrawerState2
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.navigation.NavOptions
import androidx.navigation.Navigator
import com.ehviewer.core.i18n.R
import com.ehviewer.core.ui.component.FAB_ANIMATE_TIME
import com.ehviewer.core.ui.component.LocalSideSheetState
import com.ehviewer.core.ui.component.MutableSideSheet
import com.hippo.ehviewer.download.DownloadManager
import com.hippo.ehviewer.ui.LocalDrawerHandle
import com.hippo.ehviewer.ui.LocalNavDrawerState
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.DestinationsNavOptionsBuilder
import com.ramcosta.composedestinations.navigation.DestinationsNavigator
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import com.ramcosta.composedestinations.spec.Direction
import kotlin.concurrent.thread

/** How long a test waits for the list or the database. */
private const val WAIT_MILLIS = 5_000L

/** Longer than the side sheet's open and close animations. */
internal const val SHEET_MILLIS = 1_000L

/** Longer than the action buttons' expand and collapse animations. */
private const val FAB_MILLIS = FAB_ANIMATE_TIME * 3L

/** Wider than any action button; the list's rows span the screen. */
private const val FAB_MAX_WIDTH_DP = 100

/** The sample page's first gallery: once it shows, the list has loaded. */
internal const val FIRST_GALLERY = "Sample gallery one"

/**
 * Renders a gallery list screen with [ScreenshotHost] inside the side sheet, drawer handle and
 * navigation drawer `MainActivity` gives it, and waits for what the screen loads and runs.
 */
internal class ListScreenHost(
  private val rule: AndroidComposeTestRule<*, ComponentActivity>,
  directory: String,
) {
  private val screenshots = ScreenshotHost(rule, directory)

  /** Shows [screen] and waits until its list has loaded, which shows [until]. */
  fun show(until: String = FIRST_GALLERY, screen: @Composable AnimatedVisibilityScope.() -> Unit) {
    // On a device the download manager starts off the main thread, and it checks that it does.
    thread { DownloadManager.hashCode() }.join()
    screenshots.show(LocalNavDrawerState provides DrawerState(DrawerValue.Closed)) {
      val sheet = rememberDrawerState2(DrawerValue.Closed)
      val handle = remember { mutableStateListOf<Long>() }
      CompositionLocalProvider(
        LocalSideSheetState provides sheet,
        LocalDrawerHandle provides handle,
      ) {
        MutableSideSheet(drawerState = sheet, modifier = Modifier, enabled = handle.isNotEmpty()) {
          screen()
        }
      }
    }
    awaitText(until)
  }

  fun capture(name: String) = screenshots.capture(name)

  /** Opens the side sheet from the search bar's bookmark button. */
  fun openSheet() {
    rule.onNodeWithContentDescription(string(R.string.quick_search)).performClick()
    rule.mainClock.advanceTimeBy(SHEET_MILLIS)
    awaitIdle()
  }

  /**
   * Opens the side sheet from the search bar's button next to the avatar, for a screen whose button
   * has no label.
   */
  fun openSheetNextToAvatar() {
    val root = rule.onRoot().fetchSemanticsNode().boundsInRoot
    val maxWidth = FAB_MAX_WIDTH_DP * rule.density.density
    val buttons =
      rule
        .onAllNodes(
          SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button) and hasClickAction()
        )
        .fetchSemanticsNodes()
        .filter { it.boundsInRoot.bottom < root.height / 4 && it.boundsInRoot.width < maxWidth }
        .sortedBy { it.boundsInRoot.left }
    // The avatar is the last button.
    val button = buttons[buttons.size - 2]
    rule.onNode(SemanticsMatcher("node ${button.id}") { it.id == button.id }).performClick()
    rule.mainClock.advanceTimeBy(SHEET_MILLIS)
    awaitIdle()
  }

  /** Runs the main looper until the screen's work that hops from the IO dispatcher has landed. */
  fun awaitIdle() {
    repeat(20) {
      rule.waitForIdle()
      Thread.sleep(10)
    }
  }

  fun awaitText(text: String) = awaitUntil {
    rule.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
  }

  fun awaitUntil(condition: () -> Boolean) {
    val end = System.currentTimeMillis() + WAIT_MILLIS
    while (!condition()) {
      check(System.currentTimeMillis() < end) { "Timed out" }
      rule.waitForIdle()
      Thread.sleep(10)
    }
    awaitIdle()
  }

  fun string(id: Int, vararg args: Any): String = rule.activity.getString(id, *args)

  /** The action buttons: the small ones top to bottom, in the order the screen adds them. */
  private fun fabs(): List<SemanticsNode> {
    val root = rule.onRoot().fetchSemanticsNode().boundsInRoot
    val maxWidth = FAB_MAX_WIDTH_DP * rule.density.density
    return rule
      .onAllNodes(
        SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button) and hasClickAction()
      )
      .fetchSemanticsNodes()
      .filter { it.boundsInRoot.top > root.height / 2 && it.boundsInRoot.width < maxWidth }
      .sortedBy { it.boundsInRoot.top }
  }

  /** Taps the main action button, which shows the small ones. */
  fun expandFab() = tapMainFab()

  /** Taps the main action button: it shows the small ones, or closes them when they show. */
  fun tapMainFab() {
    val main = fabs().maxBy { it.boundsInRoot.width }
    rule.onNode(SemanticsMatcher("node ${main.id}") { it.id == main.id }).performClick()
    rule.mainClock.advanceTimeBy(FAB_MILLIS)
    awaitIdle()
  }

  /** Taps the [index]th small action button, counted from the top. */
  fun tapFab(index: Int) {
    val buttons = fabs()
    val main = buttons.maxBy { it.boundsInRoot.width }
    val button = (buttons - main)[index]
    rule.onNode(SemanticsMatcher("node ${button.id}") { it.id == button.id }).performClick()
    awaitIdle()
  }

  /** The dialog's text field; the search bar has another. */
  fun dialogField() = rule.onNode(hasSetTextAction() and hasAnyAncestor(isDialog()))

  /** Cancels the dialog. */
  fun cancel() {
    rule.onNodeWithText(string(android.R.string.cancel)).performClick()
    awaitIdle()
  }

  /** Confirms the dialog. */
  fun confirm() {
    rule.onNodeWithText(string(android.R.string.ok)).performClick()
    awaitIdle()
  }
}

/** A navigator that keeps the route of every screen it is asked to open, in order. */
internal class RecordingNavigator : DestinationsNavigator by EmptyDestinationsNavigator {
  val routes = mutableListOf<String>()

  override fun navigate(direction: Direction, builder: DestinationsNavOptionsBuilder.() -> Unit) {
    routes += direction.route
  }

  override fun navigate(
    direction: Direction,
    navOptions: NavOptions?,
    navigatorExtras: Navigator.Extras?,
  ) {
    routes += direction.route
  }
}
