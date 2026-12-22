package moe.tarsin.ehviewer.rust.ui.component

import android.graphics.BitmapFactory
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.DriveFileMove
import androidx.compose.material.icons.automirrored.filled.Label
import androidx.compose.material.icons.automirrored.filled.LastPage
import androidx.compose.material.icons.automirrored.filled.MenuBook
import androidx.compose.material.icons.automirrored.filled.Reply
import androidx.compose.material.icons.automirrored.filled.StarHalf
import androidx.compose.material.icons.filled.Download
import androidx.compose.material.icons.filled.FolderZip
import androidx.compose.material.icons.filled.HeartBroken
import androidx.compose.material.icons.filled.Help
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.ImageSearch
import androidx.compose.material.icons.filled.NewLabel
import androidx.compose.material.icons.filled.NoAccounts
import androidx.compose.material.icons.filled.Reorder
import androidx.compose.material.icons.filled.RestartAlt
import androidx.compose.material.icons.filled.SentimentDissatisfied
import androidx.compose.material.icons.filled.Shuffle
import androidx.compose.material.icons.filled.StarOutline
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material.icons.outlined.Bookmarks
import androidx.compose.material3.Icon
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOTS
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.capture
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

  /** Draws both icons alone in the same place against the one baseline [name]. */
  private fun assertSame(name: String, mine: ImageVector, material: ImageVector) {
    var shown by mutableStateOf(mine)
    composeRule.setContent {
      Icon(shown, contentDescription = null, modifier = Modifier.size(120.dp))
    }
    composeRule.waitForIdle()
    composeRule.capture("icons", name)
    composeRule.runOnIdle { shown = material }
    composeRule.waitForIdle()
    composeRule.capture("icons", name)
    val drawn = BitmapFactory.decodeFile("$SCREENSHOTS/icons/$name.png")
    val pixels = IntArray(drawn.width * drawn.height)
    drawn.getPixels(pixels, 0, drawn.width, 0, 0, drawn.width, drawn.height)
    check(pixels.any { it != pixels[0] }) { "the icon drew nothing" }
  }

  @Test
  fun starOutline() = assertSame("star_outline", EhIcons.StarOutline, Icons.Default.StarOutline)

  @Test
  fun starHalf() = assertSame("star_half", EhIcons.StarHalf, Icons.AutoMirrored.Default.StarHalf)

  @Test fun download() = assertSame("download", EhIcons.Download, Icons.Default.Download)

  @Test fun history() = assertSame("history", EhIcons.History, Icons.Default.History)

  @Test fun visibility() = assertSame("visibility", EhIcons.Visibility, Icons.Default.Visibility)

  @Test
  fun visibilityOff() =
    assertSame("visibility_off", EhIcons.VisibilityOff, Icons.Default.VisibilityOff)

  @Test
  fun sentimentDissatisfied() =
    assertSame(
      "sentiment_dissatisfied",
      EhIcons.SentimentDissatisfied,
      Icons.Default.SentimentDissatisfied,
    )

  @Test fun shuffle() = assertSame("shuffle", EhIcons.Shuffle, Icons.Default.Shuffle)

  @Test
  fun lastPage() = assertSame("last_page", EhIcons.LastPage, Icons.AutoMirrored.Default.LastPage)

  @Test
  fun menuBook() = assertSame("menu_book", EhIcons.MenuBook, Icons.AutoMirrored.Default.MenuBook)

  @Test
  fun heartBroken() = assertSame("heart_broken", EhIcons.HeartBroken, Icons.Default.HeartBroken)

  @Test
  fun driveFileMove() =
    assertSame(
      "drive_file_move",
      EhIcons.DriveFileMove,
      Icons.AutoMirrored.Default.DriveFileMove,
    )

  @Test fun bookmarks() = assertSame("bookmarks", EhIcons.Bookmarks, Icons.Outlined.Bookmarks)

  @Test
  fun imageSearch() = assertSame("image_search", EhIcons.ImageSearch, Icons.Default.ImageSearch)

  @Test fun noAccounts() = assertSame("no_accounts", EhIcons.NoAccounts, Icons.Default.NoAccounts)

  @Test fun restartAlt() = assertSame("restart_alt", EhIcons.RestartAlt, Icons.Default.RestartAlt)

  @Test fun reorder() = assertSame("reorder", EhIcons.Reorder, Icons.Default.Reorder)

  @Test fun help() = assertSame("help", EhIcons.Help, Icons.Default.Help)

  @Test fun reply() = assertSame("reply", EhIcons.Reply, Icons.AutoMirrored.Default.Reply)

  @Test fun label() = assertSame("label", EhIcons.Label, Icons.AutoMirrored.Default.Label)

  @Test fun newLabel() = assertSame("new_label", EhIcons.NewLabel, Icons.Default.NewLabel)

  @Test fun folderZip() = assertSame("folder_zip", EhIcons.FolderZip, Icons.Default.FolderZip)

  @Test
  fun magnet() {
    assertSame("magnet", EhIcons.Magnet, EhIcons.Magnet)
  }
}
