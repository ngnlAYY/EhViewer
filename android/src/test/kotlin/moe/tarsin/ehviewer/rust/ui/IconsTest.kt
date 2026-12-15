package moe.tarsin.ehviewer.rust.ui

import android.graphics.BitmapFactory
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.StarHalf
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.SentimentDissatisfied
import androidx.compose.material.icons.filled.StarOutline
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.Icon
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The icons the components draw themselves are pixel-identical to Material's extended icons. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class IconsTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  /** Draws both icons alone in the same place, records them and counts the pixels that differ. */
  private fun differingPixels(name: String, mine: ImageVector, material: ImageVector): Int {
    var shown by mutableStateOf(mine)
    composeRule.setContent {
      Icon(shown, contentDescription = null, modifier = Modifier.size(120.dp))
    }
    composeRule.waitForIdle()
    composeRule.capture("icons", name)
    composeRule.runOnIdle { shown = material }
    composeRule.waitForIdle()
    composeRule.capture("icons", "${name}_material")
    val first = BitmapFactory.decodeFile("$SCREENSHOTS/icons/$name.png")
    val second = BitmapFactory.decodeFile("$SCREENSHOTS/icons/${name}_material.png")
    var different = 0
    var drawn = 0
    for (y in 0 until first.height) {
      for (x in 0 until first.width) {
        if (first.getPixel(x, y) != second.getPixel(x, y)) different++
        if (first.getPixel(x, y) != first.getPixel(0, 0)) drawn++
      }
    }
    check(drawn > 0) { "the icon drew nothing" }
    return different
  }

  @Test
  fun starOutline() =
    assertEquals(0, differingPixels("star_outline", EhIcons.StarOutline, Icons.Default.StarOutline))

  @Test
  fun starHalf() =
    assertEquals(
      0,
      differingPixels("star_half", EhIcons.StarHalf, Icons.AutoMirrored.Default.StarHalf),
    )

  @Test
  fun download() =
    assertEquals(0, differingPixels("download", EhIcons.Download, Icons.Default.Download))

  @Test
  fun history() =
    assertEquals(0, differingPixels("history", EhIcons.History, Icons.Default.History))

  @Test
  fun visibility() =
    assertEquals(0, differingPixels("visibility", EhIcons.Visibility, Icons.Default.Visibility))

  @Test
  fun visibilityOff() =
    assertEquals(
      0,
      differingPixels("visibility_off", EhIcons.VisibilityOff, Icons.Default.VisibilityOff),
    )

  @Test
  fun sentimentDissatisfied() =
    assertEquals(
      0,
      differingPixels(
        "sentiment_dissatisfied",
        EhIcons.SentimentDissatisfied,
        Icons.Default.SentimentDissatisfied,
      ),
    )
}
