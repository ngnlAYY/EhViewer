package moe.tarsin.ehviewer.rust.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import java.io.File
import kotlin.test.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * The gallery list screen's baselines next to the original application's Roborazzi baselines of
 * `gallery_list`, recorded on the same Android level, window and density.
 *
 * The baselines hold different galleries and texts, so only regions that hold no gallery content
 * are compared: the frames of the dialog and the side sheet, the search bar's strips and the action
 * buttons' bodies. Every compared region is pixel-identical.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [SCREENSHOT_SDK], qualifiers = COMPACT)
class GalleryListOriginalBaselineTest {
  private fun original(name: String): Bitmap =
    decodePng(
      File(
        System.getProperty("original.baselines"),
        "app/src/test/screenshots/gallery_list/$name.png",
      )
    )

  private fun mine(name: String): Bitmap = decodePng(File("$SCREENSHOTS/gallery_list/$name.png"))

  private fun differences(mine: Bitmap, original: Bitmap, region: ListRegion): Int {
    check(mine.width == original.width && mine.height == original.height) { "size differs" }
    var different = 0
    for (y in region.top until region.bottom) {
      for (x in region.left until region.right) {
        if (mine.getPixel(x, y) != original.getPixel(x, y)) different++
      }
    }
    println("original comparison: ${region.name}: $different of ${region.pixels} pixels differ")
    return different
  }

  private fun compare(mine: String, original: String, regions: List<ListRegion>) {
    val ours = mine(mine)
    val theirs = original(original)
    for (region in regions) assertEquals(0, differences(ours, theirs, region), region.name)
  }

  @Test
  fun thePageDialogMatchesTheOriginalsGoToPage() =
    compare(
      "page_dialog",
      "compact_go_to_page",
      listOf(
        ListRegion("dialog, top strip", 150, 659, 670, 700),
        ListRegion("dialog, left margin", 83, 720, 130, 1060),
        ListRegion("dialog, right margin", 700, 720, 735, 1060),
        ListRegion("dialog, bottom strip with the button", 150, 1000, 670, 1122),
      ),
    )

  @Test
  fun theToplistSheetMatchesTheOriginalsSheetFrame() =
    compare(
      "toplist_sheet",
      "compact_toplist_sheet",
      listOf(
        ListRegion("sheet, title strip", 260, 0, 822, 120),
        ListRegion("sheet, empty body", 224, 600, 822, 1740),
      ),
    )

  @Test
  fun theButtonsMatchTheOriginalsOpenButtons() =
    compare(
      "list_buttons_open",
      "compact_fab",
      listOf(
        ListRegion("main button body", 700, 1660, 768, 1730),
        ListRegion("refresh button body", 702, 1318, 766, 1366),
        ListRegion("go to button body", 702, 1430, 766, 1478),
      ),
    )

  @Test
  fun theSearchBarMatchesTheOriginalsFrame() {
    compare(
      "list_detail",
      "compact_list",
      listOf(
        ListRegion("search bar, top strip", 32, 16, 790, 40),
        ListRegion("search bar, bottom strip", 32, 104, 790, 127),
        ListRegion("search bar, menu icon", 32, 16, 120, 127),
        ListRegion("first item, category chip", 281, 456, 460, 503),
      ),
    )
  }
}

private fun decodePng(file: File): Bitmap =
  checkNotNull(BitmapFactory.decodeFile(file.path)) { "$file" }

private class ListRegion(
  val name: String,
  val left: Int,
  val top: Int,
  val right: Int,
  val bottom: Int,
) {
  val pixels
    get() = (right - left) * (bottom - top)
}
