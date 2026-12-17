package moe.tarsin.ehviewer.rust.ui.component

import android.graphics.Bitmap
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import java.io.File
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.DefaultThemeSnapshot
import moe.tarsin.ehviewer.rust.ui.EhTheme
import moe.tarsin.ehviewer.rust.ui.OriginalRegion
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOTS
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.assertRegionsIdentical
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryCardData
import moe.tarsin.ehviewer.rust.ui.component.gallery.GalleryListItem
import moe.tarsin.ehviewer.rust.ui.component.search.EhSearchBar
import moe.tarsin.ehviewer.rust.ui.decodePng
import moe.tarsin.ehviewer.rust.ui.originalBaselinesRoot
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import uniffi.ehviewer.CategoryColor
import uniffi.ehviewer.DarkMode

/**
 * The components next to the original application's Roborazzi baseline
 * `common_operations/compact_gallery_actions.png`: the history list under the gallery actions
 * dialog, recorded on the same Android level, window and density.
 *
 * The baseline is a whole screen with its own data, so the test renders the parts that are shared
 * components (the search bar, the first list item, the dialog frame and the scrim over them) in the
 * baseline's places and compares regions that hold no content of the screen (frame edges, text
 * areas the components lay out themselves). Every compared region is pixel-identical; the dialog's
 * top left corner is left out because the original's second list item lies behind it.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class OriginalBaselineTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val original: Bitmap =
    decodePng(File(originalBaselinesRoot(), "common_operations/compact_gallery_actions.png"))

  private val doujinshi = CategoryColor(category = 2, label = "DOUJINSHI", argb = 0xFFF44336u)

  @Test
  fun theSharedComponentsMatchTheOriginalsBaseline() {
    composeRule.setContent {
      EhTheme(DefaultThemeSnapshot.copy(darkMode = DarkMode.LIGHT)) {
        Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
          Box(modifier = Modifier.fillMaxSize()) {
            EhSearchBar(
              state = rememberTextFieldState(),
              title = "History",
              hint = "",
              expanded = false,
              onExpandedChange = {},
              onSearch = {},
              onMenu = {},
              modifier = Modifier.align(Alignment.TopCenter),
            )
            GalleryListItem(
              data =
                GalleryCardData(
                  title = "Plain sample gallery",
                  uploader = "uploader five",
                  rating = 4f,
                  language = "EN",
                  pages = "32P",
                  badge = doujinshi,
                  posted = "2026-11-05 09:15",
                ),
              onClick = {},
              onLongClick = {},
              modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 72.dp).height(180.dp),
            ) { modifier ->
              Box(modifier.fillMaxHeight().background(Color(0xFF383838)))
            }
            EhDialogFrame(onDismissRequest = {}) { Spacer(Modifier.height(208.dp)) }
          }
        }
      }
    }
    composeRule.capture("original_comparison", "history_with_gallery_actions")
    val mine = decodePng(File("$SCREENSHOTS/original_comparison/history_with_gallery_actions.png"))
    val regions =
      listOf(
        OriginalRegion("scrimmed background", 0, 1120, 822, 1782),
        OriginalRegion("search bar, top strip", 32, 16, 790, 40),
        OriginalRegion("search bar, bottom strip", 32, 104, 790, 127),
        OriginalRegion("dialog frame, top strip", 190, 683, 691, 715),
        OriginalRegion("dialog frame, bottom strip", 131, 1070, 691, 1099),
        OriginalRegion("dialog frame, left margin", 131, 740, 160, 1099),
        OriginalRegion("search bar, menu icon and title", 32, 16, 700, 127),
        OriginalRegion("search bar, right cap", 760, 16, 790, 127),
        OriginalRegion("dialog frame, right margin", 670, 683, 691, 1099),
        OriginalRegion("list item text, title row", 281, 144, 822, 190),
        OriginalRegion("list item text, uploader to badges", 281, 370, 822, 500),
      )
    assertRegionsIdentical(mine, original, regions)
  }
}
