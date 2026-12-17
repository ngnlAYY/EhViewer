package moe.tarsin.ehviewer.rust.ui.screen.list

import java.io.File
import moe.tarsin.ehviewer.rust.ui.COMPACT
import moe.tarsin.ehviewer.rust.ui.OriginalRegion
import moe.tarsin.ehviewer.rust.ui.SCREENSHOTS
import moe.tarsin.ehviewer.rust.ui.SCREENSHOT_SDK
import moe.tarsin.ehviewer.rust.ui.assertRegionsIdentical
import moe.tarsin.ehviewer.rust.ui.decodePng
import moe.tarsin.ehviewer.rust.ui.originalBaselinesRoot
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
  private fun compare(mine: String, original: String, regions: List<OriginalRegion>) {
    assertRegionsIdentical(
      decodePng(File("$SCREENSHOTS/gallery_list/$mine.png")),
      decodePng(File(originalBaselinesRoot(), "gallery_list/$original.png")),
      regions,
    )
  }

  @Test
  fun thePageDialogMatchesTheOriginalsGoToPage() =
    compare(
      "page_dialog",
      "compact_go_to_page",
      listOf(
        OriginalRegion("dialog, top strip", 150, 659, 670, 700),
        OriginalRegion("dialog, left margin", 83, 720, 130, 1060),
        OriginalRegion("dialog, right margin", 700, 720, 735, 1060),
        OriginalRegion("dialog, bottom strip with the button", 150, 1000, 670, 1122),
      ),
    )

  @Test
  fun theToplistSheetMatchesTheOriginalsSheetFrame() =
    compare(
      "toplist_sheet",
      "compact_toplist_sheet",
      listOf(
        OriginalRegion("sheet, title strip", 260, 0, 822, 120),
        OriginalRegion("sheet, empty body", 224, 600, 822, 1740),
      ),
    )

  @Test
  fun theButtonsMatchTheOriginalsOpenButtons() =
    compare(
      "list_buttons_open",
      "compact_fab",
      listOf(
        OriginalRegion("main button body", 700, 1660, 768, 1730),
        OriginalRegion("refresh button body", 702, 1318, 766, 1366),
        OriginalRegion("go to button body", 702, 1430, 766, 1478),
      ),
    )

  @Test
  fun theSearchBarMatchesTheOriginalsFrame() {
    compare(
      "list_detail",
      "compact_list",
      listOf(
        OriginalRegion("search bar, top strip", 32, 16, 790, 40),
        OriginalRegion("search bar, bottom strip", 32, 104, 790, 127),
        OriginalRegion("search bar, menu icon", 32, 16, 120, 127),
        OriginalRegion("first item, category chip", 281, 456, 460, 503),
      ),
    )
  }
}
