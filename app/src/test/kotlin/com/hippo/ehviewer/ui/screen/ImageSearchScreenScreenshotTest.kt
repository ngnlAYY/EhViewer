package com.hippo.ehviewer.ui.screen

import android.app.Application
import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.performClick
import com.hippo.ehviewer.bridge.screen.ImageSearchScreenWire
import com.hippo.ehviewer.ui.COMPACT
import com.hippo.ehviewer.ui.EXPANDED
import com.hippo.ehviewer.ui.RegisterHostActivity
import com.hippo.ehviewer.ui.ScreenshotHost
import com.ramcosta.composedestinations.navigation.EmptyDestinationsNavigator
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val SCREENSHOTS = "src/test/screenshots/imagesearch"

/**
 * Screenshot and interaction gate for [ImageSearchScreen] (ADR 0009: render-only refactors keep
 * pixels and interactions), rendered by [ScreenshotHost].
 *
 * The baselines were recorded before the screen's state moved to Rust: the empty screen, and the
 * search button without an image, which shows a snackbar and lifts the button above it. Picking an
 * image needs the system photo picker, which no host test can answer. Rust's answers come from
 * `image_search_screen_wire.tsv`, so every action the screen sends must be one the Rust tests
 * answered.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], application = Application::class)
class ImageSearchScreenScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val rules: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val host = ScreenshotHost(composeRule, SCREENSHOTS)

  @Test
  @Config(qualifiers = COMPACT)
  fun compactInitial() {
    showScreen()
    host.capture("compact_initial")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactSearchWithoutImage() {
    showScreen()
    searchButton().performClick()
    host.capture("compact_search_without_image")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedInitial() {
    showScreen()
    host.capture("expanded_initial")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedSearchWithoutImage() {
    showScreen()
    searchButton().performClick()
    host.capture("expanded_search_without_image")
  }

  private fun showScreen() =
    host.show(LocalImageSearchScreenCall provides ImageSearchScreenWire::nativeCall) {
      ImageSearchScreen(EmptyDestinationsNavigator)
    }

  /** The floating search button, the only button without text. */
  private fun searchButton() =
    composeRule.onNode(
      SemanticsMatcher("button without text") { node ->
        node.config.getOrNull(SemanticsProperties.Role) == Role.Button &&
          node.config.getOrNull(SemanticsProperties.Text) == null
      }
    )
}
