package moe.tarsin.ehviewer.rust.ui

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.SemanticsNodeInteractionsProvider
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.text.TextLayoutResult

/** A gallery title of 250 characters, as the site writes them. */
internal val LONG_TITLE =
  ("(C99) [Circle Name (Artist Name)] A Very Long Title ~With A Subtitle~ | Second Title " +
      "(Parody) [English] [Translator] [Digital] ")
    .repeat(3)
    .take(250)

/** One word of 200 characters. */
internal val LONG_WORD = "Supercalifragilistic".repeat(10)

internal val CJK_TITLE =
  "(C99) [サークル名 (作家名)] とても長い題名のある作品 ～副題もとても長いのです～ (原作) [中国翻訳] [DL版]".repeat(2)

/** A phone of 360 dp. */
internal const val PHONE = "w360dp-h800dp-xhdpi"

/** The layout of the one text node that says [text]. */
internal fun SemanticsNodeInteraction.textLayout(): TextLayoutResult {
  val results = mutableListOf<TextLayoutResult>()
  performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(results) }
  return results.single()
}

internal fun SemanticsNodeInteractionsProvider.layoutOf(text: String): TextLayoutResult =
  onNodeWithText(text, useUnmergedTree = true).textLayout()

internal val TextLayoutResult.cut: Boolean
  get() = isLineEllipsized(lineCount - 1)
