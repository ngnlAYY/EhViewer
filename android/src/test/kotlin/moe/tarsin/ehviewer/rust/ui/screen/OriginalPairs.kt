package moe.tarsin.ehviewer.rust.ui.screen

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import java.io.File
import kotlin.test.assertEquals
import moe.tarsin.ehviewer.rust.ui.SCREENSHOTS

/** One of this application's baselines next to the original's baseline of the same name. */
internal class OriginalPair(val directory: String, val name: String)

private fun decode(file: File): Bitmap =
  checkNotNull(BitmapFactory.decodeFile(file.path)) { "$file" }

/**
 * Compares every pair pixel by pixel over the whole image, prints the count of differing pixels of
 * each and fails with the pairs that differ.
 */
internal fun assertPixelIdentical(pairs: List<OriginalPair>) {
  val root = File(System.getProperty("original.baselines"), "app/src/test/screenshots")
  val different = mutableMapOf<String, Int>()
  for (pair in pairs) {
    val original = decode(File(root, "${pair.directory}/${pair.name}.png"))
    val mine = decode(File("$SCREENSHOTS/${pair.directory}/${pair.name}.png"))
    assertEquals(original.width to original.height, mine.width to mine.height, pair.name)
    var count = 0
    for (y in 0 until original.height) {
      for (x in 0 until original.width) if (original.getPixel(x, y) != mine.getPixel(x, y)) count++
    }
    println(
      "original comparison: ${pair.directory}/${pair.name}: $count of ${original.width * original.height} pixels differ"
    )
    if (count > 0) different["${pair.directory}/${pair.name}"] = count
  }
  assertEquals(emptyMap(), different)
}
