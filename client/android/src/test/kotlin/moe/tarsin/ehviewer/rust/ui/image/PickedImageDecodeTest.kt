package moe.tarsin.ehviewer.rust.ui.image

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Color
import android.media.ExifInterface
import android.net.Uri
import androidx.test.core.app.ApplicationProvider
import java.io.File
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The preview of a picked image: the way up its EXIF data says, and no larger than promised. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PickedImageDecodeTest {
  private val context = ApplicationProvider.getApplicationContext<Application>()

  /** A file of [width] by [height] pixels, red on the left half and blue on the right. */
  private fun picture(width: Int, height: Int, orientation: Int? = null): Uri {
    val file = File.createTempFile("picked", ".jpg")
    file.deleteOnExit()
    val pixels = IntArray(width * height) { if (it % width < width / 2) Color.RED else Color.BLUE }
    val bitmap = Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888)
    file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.JPEG, 100, it) }
    if (orientation != null) {
      ExifInterface(file.path).apply {
        setAttribute(ExifInterface.TAG_ORIENTATION, orientation.toString())
        saveAttributes()
      }
    }
    return Uri.fromFile(file)
  }

  private fun decoded(uri: Uri): Bitmap = assertNotNull(context.decodePreview(uri))

  private fun assertRed(color: Int) =
    assertTrue(Color.red(color) > 200 && Color.blue(color) < 60, "red: ${color.toUInt()}")

  private fun theLongestEdgeIsAtMostThePromisedOne() {
    val large = decoded(picture(2000, 100))
    assertEquals(1024 to 51, large.width to large.height)
    val small = decoded(picture(60, 40))
    assertEquals(60 to 40, small.width to small.height)
  }

  private fun aPortraitPhotoStandsUp() {
    // Orientation 6: shown turned a quarter to the right, so the left half comes on top.
    val turned = decoded(picture(60, 40, ExifInterface.ORIENTATION_ROTATE_90))
    assertEquals(40 to 60, turned.width to turned.height)
    assertRed(turned.getPixel(20, 5))
  }

  private fun everyOrientationIsApplied() {
    // Where the red left half ends up, as a point of the shown picture.
    val cases =
      mapOf(
        ExifInterface.ORIENTATION_NORMAL to (5 to 20),
        ExifInterface.ORIENTATION_FLIP_HORIZONTAL to (55 to 20),
        ExifInterface.ORIENTATION_ROTATE_180 to (55 to 20),
        ExifInterface.ORIENTATION_FLIP_VERTICAL to (5 to 20),
        ExifInterface.ORIENTATION_TRANSPOSE to (20 to 5),
        ExifInterface.ORIENTATION_ROTATE_90 to (20 to 5),
        ExifInterface.ORIENTATION_TRANSVERSE to (20 to 55),
        ExifInterface.ORIENTATION_ROTATE_270 to (20 to 55),
      )
    for ((orientation, red) in cases) {
      val shown = decoded(picture(60, 40, orientation))
      assertRed(shown.getPixel(red.first, red.second))
    }
  }

  @Test @Config(sdk = [35]) fun theSizeIsCapped() = theLongestEdgeIsAtMostThePromisedOne()

  @Test @Config(sdk = [35]) fun thePhotoIsTurnedUpright() = aPortraitPhotoStandsUp()

  @Test
  @Config(sdk = [27])
  fun theSizeIsCappedBeforeAndroid9() = theLongestEdgeIsAtMostThePromisedOne()

  @Test @Config(sdk = [27]) fun thePhotoIsTurnedUprightBeforeAndroid9() = aPortraitPhotoStandsUp()

  @Test @Config(sdk = [27]) fun everyOrientationBeforeAndroid9() = everyOrientationIsApplied()

  @Test
  @Config(sdk = [27])
  fun aFileThatIsNotThereReadsAsNothing() {
    assertNull(context.decodePreview(Uri.parse("file:///nonexistent/none.jpg")))
  }
}
