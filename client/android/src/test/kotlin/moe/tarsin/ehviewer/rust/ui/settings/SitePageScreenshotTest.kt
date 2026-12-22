package moe.tarsin.ehviewer.rust.ui.settings

import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.EXPANDED
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * The site's pages once the page is shown. The platform's WebView draws over the window, outside
 * Compose, and Robolectric draws no page, so the baselines show the bar and the window the page
 * fills.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK])
class SitePageScreenshotTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private fun render(session: FakeSitePageSession, title: String) {
    composeRule.show { SitePageScreen(session.view, title, onBack = session::back) }
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactMyTags() {
    render(FakeSitePageSession(sitePageSnapshot(shown = true)), MY_TAGS)
    composeRule.capture("site_page", "compact_my_tags")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactUserConfig() {
    render(FakeSitePageSession(configSnapshot()), USER_CONFIG)
    composeRule.capture("site_page", "compact_user_config")
  }

  @Test
  @Config(qualifiers = COMPACT)
  fun compactUserConfigWithTheTip() {
    render(
      FakeSitePageSession(configSnapshot("Tap the check mark to save the settings")),
      USER_CONFIG,
    )
    composeRule.capture("site_page", "compact_user_config_tip")
  }

  @Test
  @Config(qualifiers = EXPANDED)
  fun expandedUserConfig() {
    render(FakeSitePageSession(configSnapshot()), USER_CONFIG)
    composeRule.capture("site_page", "expanded_user_config")
  }
}
