package moe.tarsin.ehviewer.rust.ui.settings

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
 * The baselines of the settings pages and their dialogs next to the original application's
 * Roborazzi baselines of the directories `about`, `advanced`, `download`, `eh`, `filter` and
 * `privacy`, recorded on the same Android level, windows and density. Each pair is compared pixel
 * by pixel over the whole window.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36])
class SettingsOriginalBaselineTest {
  private val baselines =
    mapOf(
      "about" to
        listOf(
          "compact_backup_monthly",
          "compact_check_failed",
          "compact_check_found",
          "compact_checking",
          "compact_latest",
          "compact_new_version",
          "compact_top",
          "expanded",
          "expanded_end",
        ),
      "advanced" to
        listOf(
          "compact_backup_failed",
          "compact_backup_nothing",
          "compact_backup_progress",
          "compact_changed_settings",
          "compact_exported",
          "compact_import_failed",
          "compact_language_menu",
          "compact_log_dump_failed",
          "compact_log_dumped",
          "compact_signed_in_end",
          "compact_signed_out",
          "expanded_signed_in",
          "expanded_signed_in_end",
        ),
      "download" to
        listOf(
          "compact_cannot_get_location",
          "compact_changed_settings",
          "compact_concurrency_menu",
          "compact_not_empty_warning",
          "compact_top",
          "compact_tree_used",
          "expanded",
          "expanded_end",
        ),
      "eh" to
        listOf(
          "compact_fav_slot_picked",
          "compact_fav_slot_signed_in",
          "compact_fav_slot_signed_out",
          "compact_news_time_picker",
          "compact_sign_out_dialog",
          "compact_sign_out_dialog_without_igneous",
          "compact_signed_in",
          "compact_signed_in_end",
          "compact_signed_out",
          "expanded_signed_in",
        ),
      "filter" to
        listOf(
          "compact_add_dialog",
          "compact_add_empty_text",
          "compact_add_existing_text",
          "compact_delete_confirmation",
          "compact_empty",
          "compact_filters",
          "compact_help",
          "expanded_filters",
        ),
      "privacy" to
        listOf(
          "compact_clear_confirmation",
          "compact_cleared",
          "compact_lock_delay",
          "compact_lock_immediately",
          "compact_lock_off",
          "expanded_lock_delay",
        ),
    )

  private fun decode(file: File): Bitmap =
    checkNotNull(BitmapFactory.decodeFile(file.path)) { "$file" }

  @Test
  fun everyBaselineMatchesTheOriginalsPixelForPixel() {
    val root = File(System.getProperty("original.baselines"), "app/src/test/screenshots")
    val different = mutableMapOf<String, Int>()
    var pairs = 0
    for ((directory, names) in baselines) {
      for (name in names) {
        pairs++
        val original = decode(File(root, "$directory/$name.png"))
        val mine = decode(File("$SCREENSHOTS/$directory/$name.png"))
        assertEquals(
          original.width to original.height,
          mine.width to mine.height,
          "$directory/$name",
        )
        var count = 0
        for (y in 0 until original.height) {
          for (x in 0 until original.width) if (original.getPixel(x, y) != mine.getPixel(x, y))
            count++
        }
        println("original comparison: $directory/$name: $count differ")
        if (count > 0) different["$directory/$name"] = count
      }
    }
    assertEquals(
      baselines.keys.sumOf { File(root, it).listFiles { f -> f.extension == "png" }!!.size },
      pairs,
    )
    assertEquals(emptyMap(), different)
  }
}
