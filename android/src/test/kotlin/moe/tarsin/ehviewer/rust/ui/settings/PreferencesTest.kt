package moe.tarsin.ehviewer.rust.ui.settings

import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import kotlin.test.assertEquals
import org.junit.Test
import uniffi.ehviewer.StyleSpan
import uniffi.ehviewer.StyledText
import uniffi.ehviewer.TextStyle

class PreferencesTest {
  @Test
  fun styledRangesBecomeSpanStyles() {
    val text =
      StyledText(
        "a bold strike",
        listOf(StyleSpan(TextStyle.BOLD, 2u, 6u), StyleSpan(TextStyle.STRIKE, 7u, 13u)),
      )
    val annotated = text.toAnnotated()
    assertEquals("a bold strike", annotated.text)
    assertEquals(
      listOf(
        SpanStyle(fontWeight = FontWeight.Bold),
        SpanStyle(textDecoration = TextDecoration.LineThrough),
      ),
      annotated.spanStyles.map { it.item },
    )
    assertEquals(listOf(2 to 6, 7 to 13), annotated.spanStyles.map { it.start to it.end })
  }
}
