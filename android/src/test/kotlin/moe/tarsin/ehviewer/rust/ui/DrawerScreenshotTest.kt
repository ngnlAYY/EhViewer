package moe.tarsin.ehviewer.rust.ui

import androidx.activity.ComponentActivity
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.DarkMode
import uniffi.ehviewer.Destination
import uniffi.ehviewer.DrawerDestination

/**
 * The open drawer over the home list and over the image search: the header image under the status
 * bar, then the entries.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class DrawerScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun drawer(mode: DarkMode, top: Destination, selected: DrawerDestination) {
    val session = FakeSession(snapshot(listOf(top), selected, open = true))
    composeRule.setContent {
      EhTheme(DefaultThemeSnapshot.copy(darkMode = mode)) {
        val current by session.snapshot.collectAsState()
        EhNavHost(current, session, dialogLabels, FakePlatform())
      }
    }
  }

  @Test
  fun lightDrawer() {
    drawer(DarkMode.LIGHT, Destination.HomePage, DrawerDestination.HOME_PAGE)
    composeRule.capture("drawer", "light")
  }

  @Test
  fun darkDrawer() {
    drawer(DarkMode.DARK, Destination.ImageSearch, DrawerDestination.HOME_PAGE)
    composeRule.capture("drawer", "dark")
  }
}
