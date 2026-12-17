package moe.tarsin.ehviewer.rust.ui.login

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import java.io.File
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.SCREENSHOTS
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * The baselines of the sign-in screens next to the original application's Roborazzi baselines of
 * the directories `signin` and `webviewsignin`, recorded on the same Android level, windows and
 * density: the compact phone and the expanded tablet. Each pair is compared pixel by pixel over the
 * whole window and split into the regions of the layout (the logo, the fields, the notice, the
 * buttons) so a difference names the part that moved.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36])
class SignInOriginalBaselineTest {
  private class Pair(val directory: String, val original: String, val mine: String = original)

  private val pairs =
    listOf(
      Pair("signin", "compact_initial"),
      Pair("signin", "compact_username_error"),
      Pair("signin", "compact_password_error"),
      Pair("signin", "compact_sticky_errors"),
      Pair("signin", "compact_password_hidden"),
      Pair("signin", "compact_password_hidden_again"),
      Pair("signin", "compact_password_visible"),
      Pair("signin", "expanded_initial"),
      Pair("signin", "expanded_sticky_errors"),
      Pair("signin", "expanded_password_visible"),
      Pair("webviewsignin", "compact_attempt_begun"),
      Pair("webviewsignin", "expanded_attempt_begun"),
    )

  private fun decode(file: File): Bitmap =
    checkNotNull(BitmapFactory.decodeFile(file.path)) { "$file" }

  /** The regions of the screen as horizontal bands, in pixels of the compared image. */
  private fun bands(height: Int, expanded: Boolean) =
    if (expanded) {
      listOf("caption and form" to (0 to height))
    } else {
      listOf(
        "logo" to (0 to 300),
        "fields" to (300 to 660),
        "notice" to (660 to 1240),
        "buttons" to (1240 to height),
      )
    }

  @Test
  fun everyBaselineMatchesTheOriginalsPixelForPixel() {
    val root = File(System.getProperty("original.baselines"), "app/src/test/screenshots")
    val different = mutableMapOf<String, Int>()
    for (pair in pairs) {
      val original = decode(File(root, "${pair.directory}/${pair.original}.png"))
      val mine = decode(File("$SCREENSHOTS/${pair.directory}/${pair.mine}.png"))
      assertEquals(original.width to original.height, mine.width to mine.height, pair.original)
      for ((band, rows) in bands(original.height, pair.original.startsWith("expanded"))) {
        var count = 0
        for (y in rows.first until rows.second) {
          for (x in 0 until original.width) if (original.getPixel(x, y) != mine.getPixel(x, y))
            count++
        }
        println("original comparison: ${pair.directory}/${pair.original}, $band: $count differ")
        if (count > 0) different["${pair.directory}/${pair.original} $band"] = count
      }
    }
    assertEquals(emptyMap(), different)
  }
}
