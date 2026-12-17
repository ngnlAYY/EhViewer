package moe.tarsin.ehviewer.rust.ui

import android.app.Application
import android.content.ComponentName
import androidx.activity.ComponentActivity
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.test.core.app.ApplicationProvider
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.rules.TestRule
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** The theme hands its settings to the content and skips when nothing it takes changed. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class EhThemeTest {
  // The compose rule starts Compose's own host activity, which the package manager of the test
  // application learns first.
  private val hostActivity = TestRule { base, _ ->
    val application = ApplicationProvider.getApplicationContext<Application>()
    shadowOf(application.packageManager)
      .addActivityIfNotPresent(
        ComponentName(application.packageName, ComponentActivity::class.java.name)
      )
    base
  }
  private val rule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(hostActivity).around(rule)

  @Test
  fun aSchemeOfThePlatformReplacesTheSettingsColors() {
    var primary = Color.Unspecified
    val platform = lightColorScheme(primary = Color(0xFF123456))
    rule.setContent {
      EhTheme(dynamicScheme = platform) { primary = MaterialTheme.colorScheme.primary }
    }
    rule.waitForIdle()
    assertEquals(Color(0xFF123456), primary)
  }

  @Test
  fun theBadgesFollowTheHarmonizeSetting() {
    var harmonize = true
    rule.setContent {
      EhTheme(DefaultThemeSnapshot.copy(harmonizeCategoryColor = false)) {
        harmonize = LocalHarmonizeCategoryColor.current
      }
    }
    rule.waitForIdle()
    assertFalse(harmonize)
  }

  @Test
  fun aRecompositionWithUnchangedInputsSkipsTheTheme() {
    var tick by mutableIntStateOf(0)
    var composed = 0
    val content: @Composable () -> Unit = { composed++ }
    rule.setContent {
      tick.hashCode()
      EhTheme(content = content)
    }
    rule.runOnIdle { tick++ }
    rule.waitForIdle()
    assertEquals(1, composed)
  }
}
