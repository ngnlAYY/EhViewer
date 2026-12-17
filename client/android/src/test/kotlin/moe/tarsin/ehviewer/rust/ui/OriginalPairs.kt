package moe.tarsin.ehviewer.rust.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import java.io.File
import kotlin.test.assertEquals

/** One of this application's baselines next to the original's baseline of the same name. */
internal class OriginalPair(val directory: String, val name: String, val mineName: String = name)

/** A named rectangular region in pixels for partial screenshot comparison. */
internal class OriginalRegion(
  val name: String,
  val left: Int,
  val top: Int,
  val right: Int,
  val bottom: Int,
) {
  val pixels: Int
    get() = (right - left) * (bottom - top)
}

/** Decodes a PNG [file] into a [Bitmap]. */
internal fun decodePng(file: File): Bitmap =
  checkNotNull(BitmapFactory.decodeFile(file.path)) { "$file" }

/** Root directory containing extracted original baselines. */
internal fun originalBaselinesRoot(): File =
  File(System.getProperty("original.baselines"), "app/src/test/screenshots")

/** Counts differing pixels between [mine] and [original] inside [region]. */
internal fun countRegionDifferences(
  mine: Bitmap,
  original: Bitmap,
  region: OriginalRegion,
): Int {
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

/** Asserts every [region] in [mine] and [original] is pixel-identical. */
internal fun assertRegionsIdentical(
  mine: Bitmap,
  original: Bitmap,
  regions: List<OriginalRegion>,
) {
  for (region in regions) {
    assertEquals(0, countRegionDifferences(mine, original, region), region.name)
  }
}

/**
 * Compares every pair pixel by pixel over the whole image, prints the count of differing pixels of
 * each and fails with the pairs that differ.
 */
internal fun assertPixelIdentical(pairs: List<OriginalPair>) {
  val root = originalBaselinesRoot()
  val different = mutableMapOf<String, Int>()
  for (pair in pairs) {
    val original = decodePng(File(root, "${pair.directory}/${pair.name}.png"))
    val mine = decodePng(File("$SCREENSHOTS/${pair.directory}/${pair.mineName}.png"))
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

/**
 * Compares every pair pixel by pixel grouped by horizontal [bands] for diagnostic failure labels.
 */
internal fun assertBandsIdentical(
  pairs: List<OriginalPair>,
  bands: (height: Int, name: String) -> List<Pair<String, IntRange>>,
) {
  val root = originalBaselinesRoot()
  val different = mutableMapOf<String, Int>()
  for (pair in pairs) {
    val original = decodePng(File(root, "${pair.directory}/${pair.name}.png"))
    val mine = decodePng(File("$SCREENSHOTS/${pair.directory}/${pair.mineName}.png"))
    assertEquals(original.width to original.height, mine.width to mine.height, pair.name)
    for ((band, rows) in bands(original.height, pair.name)) {
      var count = 0
      for (y in rows) {
        for (x in 0 until original.width) if (original.getPixel(x, y) != mine.getPixel(x, y))
          count++
      }
      println("original comparison: ${pair.directory}/${pair.name}, $band: $count differ")
      if (count > 0) different["${pair.directory}/${pair.name} $band"] = count
    }
  }
  assertEquals(emptyMap(), different)
}
