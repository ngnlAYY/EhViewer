package moe.tarsin.ehviewer.rust.ui.image

import androidx.compose.ui.layout.ContentScale
import kotlin.test.assertEquals
import org.junit.Test

/** How a card scales a picture of each shape. */
class CardScaleTest {
  @Test
  fun aPictureAboutAsUprightAsTheCardFillsIt() {
    for ((width, height) in listOf(1 to 2, 2 to 3, 4 to 5, 200 to 282)) {
      assertEquals(ContentScale.Crop, cardScale(width, height), "$width by $height")
    }
  }

  @Test
  fun aWideOrALongPictureShowsWhole() {
    for ((width, height) in listOf(1 to 1, 3 to 2, 200 to 141, 81 to 100, 49 to 100, 1 to 3)) {
      assertEquals(ContentScale.Fit, cardScale(width, height), "$width by $height")
    }
  }
}
