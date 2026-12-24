package moe.tarsin.ehviewer.rust.ui.component.gallery

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize
import uniffi.ehviewer.GalleryItem

const val LIST_TAG = "gallery-list"

const val LIST_FAILURE_TAG = "list-failure"

private val CompactMargin = 12.dp
private val MediumMargin = 20.dp
private val WideMargin = 76.dp
private const val WIDE_WIDTH = 720
val MarginVertical = 4.dp
val DetailInterval = 12.dp
val GridInterval = 4.dp
val WideColumn = 480.dp
val NarrowColumn = 320.dp
val FailureWidth = 228.dp

/** The window width from which a screen takes the expanded layout. */
internal val ExpandedWidth = 840.dp

/** The smaller window side from which the larger dimensions apply. */
internal val WideSide = 600.dp

private val MinimumItemHeight = 120.dp
private const val ITEM_HEIGHT_FACTOR = 9
const val RATIO_MIN = 0.5f
const val RATIO_MAX = 1.5f

fun GalleryItem.card(grid: Boolean) =
  GalleryCardData(
    title = title,
    uploader = uploader,
    uploaderDisowned = disowned,
    rating = rating,
    favorite = favorite,
    favoriteText = favoriteText,
    downloaded = downloaded,
    newer = newer,
    language = language,
    pages = if (grid) badgePages else pages,
    badge = badge,
    posted = posted,
  )

@Composable
internal fun windowSize(): DpSize =
  with(LocalDensity.current) { LocalWindowInfo.current.containerSize.toSize().toDpSize() }

@Composable
fun listMarginHorizontal(): Dp {
  val window = windowSize()
  val smallest = minOf(window.width, window.height)
  return when {
    smallest >= WIDE_WIDTH.dp && window.width > window.height -> WideMargin
    smallest >= WideSide -> MediumMargin
    else -> CompactMargin
  }
}

/** The content padding of a list of cards; [below] is the room a strip at the bottom takes. */
fun cardListPadding(
  barPadding: PaddingValues,
  navigation: PaddingValues,
  direction: LayoutDirection,
  margin: Dp,
  below: Dp = 0.dp,
): PaddingValues =
  PaddingValues(
    start = margin + navigation.calculateStartPadding(direction),
    top = barPadding.calculateTopPadding() + MarginVertical,
    end = margin + navigation.calculateEndPadding(direction),
    bottom = navigation.calculateBottomPadding() + MarginVertical + below,
  )

@Composable
fun listItemHeight(thumbSize: UInt): Dp =
  with(LocalDensity.current) {
    (thumbSize.toInt().toDp() * ITEM_HEIGHT_FACTOR).coerceAtLeast(MinimumItemHeight)
  }
