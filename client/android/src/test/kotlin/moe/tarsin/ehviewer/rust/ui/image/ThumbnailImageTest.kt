package moe.tarsin.ehviewer.rust.ui.image

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import kotlin.test.assertEquals
import kotlinx.coroutines.runBlocking
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.RegisterHostActivity
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.screen.list.FakeImages
import moe.tarsin.ehviewer.rust.ui.screen.list.fakeKey
import moe.tarsin.ehviewer.rust.ui.show
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A thumbnail over a loader whose memory cache already holds its image, or does not. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class ThumbnailImageTest {
  private val composeRule = createAndroidComposeRule<ComponentActivity>()

  @get:Rule val chain: RuleChain = RuleChain.outerRule(RegisterHostActivity()).around(composeRule)

  private val images = FakeImages()

  @Test
  fun aCachedThumbnailShowsAndIsReportedWithoutAnotherLoad() {
    val loader = ThumbnailLoader(images)
    val image = runBlocking { loader.load(fakeKey(1)) }
    val reported = mutableListOf<Any>()
    composeRule.show {
      CompositionLocalProvider(LocalThumbnailLoader provides loader) {
        ThumbnailImage(fakeKey(1), Modifier.size(96.dp), onLoaded = { reported += it })
      }
    }
    composeRule.onNodeWithTag(THUMBNAIL_IMAGE_TAG).assertExists()
    assertEquals(listOf<Any>(image), reported)
    assertEquals(listOf(fakeKey(1).key), images.loads)
  }
}
