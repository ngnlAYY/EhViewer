package moe.tarsin.ehviewer.rust.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import moe.tarsin.ehviewer.rust.ui.component.IntSlider
import moe.tarsin.ehviewer.rust.ui.component.RollingNumber
import uniffi.ehviewer.StyledText
import uniffi.ehviewer.TextStyle as RustTextStyle

/** The padding of a preference's content and the space between its parts. */
private val PreferencePadding = 16.dp

/** The widest the icon container is at least. */
private val IconContainerMinWidth = 56.dp

/** The opacity of a disabled preference. */
private const val DISABLED_OPACITY = 0.38f

/** The digits the value of a slider reserves room for. */
private const val VALUE_DIGITS = 5

/** The test tag of the preference of [id]. */
fun preferenceTag(id: String): String = "preference-$id"

/** The test tag of the dropdown entry with [label]. */
fun entryTag(label: String): String = "entry-$label"

/** The text of [this] with its styled ranges. */
fun StyledText.toAnnotated(): AnnotatedString = buildAnnotatedString {
  append(text)
  for (span in spans) {
    val style =
      when (span.style) {
        RustTextStyle.BOLD -> SpanStyle(fontWeight = FontWeight.Bold)
        RustTextStyle.STRIKE -> SpanStyle(textDecoration = TextDecoration.LineThrough)
      }
    addStyle(style, span.start.toInt(), span.end.toInt())
  }
}

/**
 * A row of a settings page: an optional [icon], the [title] and an optional [summary] under it, an
 * optional [widget] at the end. It reacts to taps when [onClick] is set and [enabled].
 */
@Composable
fun Preference(
  title: String,
  modifier: Modifier = Modifier,
  enabled: Boolean = true,
  icon: (@Composable () -> Unit)? = null,
  summary: (@Composable () -> Unit)? = null,
  widget: (@Composable () -> Unit)? = null,
  onClick: (() -> Unit)? = null,
) {
  val clickable = if (onClick != null) Modifier.clickable(enabled, onClick = onClick) else Modifier
  Row(
    modifier = modifier.fillMaxWidth().then(clickable),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    if (icon != null) {
      Box(
        modifier =
          Modifier.widthIn(min = IconContainerMinWidth)
            .padding(
              PaddingValues(
                start = PreferencePadding,
                top = PreferencePadding,
                bottom = PreferencePadding,
              )
            ),
        contentAlignment = Alignment.CenterStart,
      ) {
        CompositionLocalProvider(
          LocalContentColor provides MaterialTheme.colorScheme.onSurfaceVariant.dimmed(enabled),
          content = icon,
        )
      }
    }
    Box(modifier = Modifier.weight(1f)) {
      Column(
        modifier =
          Modifier.padding(
            start = if (icon != null) 0.dp else PreferencePadding,
            top = PreferencePadding,
            end = if (widget != null) 0.dp else PreferencePadding,
            bottom = PreferencePadding,
          )
      ) {
        Text(
          text = title,
          color = MaterialTheme.colorScheme.onSurface.dimmed(enabled),
          style = MaterialTheme.typography.titleMedium,
        )
        if (summary != null) {
          CompositionLocalProvider(
            LocalContentColor provides MaterialTheme.colorScheme.onSurfaceVariant.dimmed(enabled)
          ) {
            ProvideTextStyle(
              MaterialTheme.typography.bodyMedium,
              content = summary,
            )
          }
        }
      }
    }
    widget?.invoke()
  }
}

private fun Color.dimmed(enabled: Boolean): Color =
  if (enabled) this else copy(alpha = DISABLED_OPACITY)

/** A preference that shows [summary] as text under its [title]. */
@Composable
fun TextPreference(
  title: String,
  summary: AnnotatedString?,
  modifier: Modifier = Modifier,
  enabled: Boolean = true,
  icon: (@Composable () -> Unit)? = null,
  onClick: (() -> Unit)? = null,
) {
  Preference(
    title = title,
    modifier = modifier,
    enabled = enabled,
    icon = icon,
    summary = summary?.let { { Text(it) } },
    onClick = onClick,
  )
}

/** A preference with a switch: the whole row toggles it. */
@Composable
fun SwitchPreference(
  title: String,
  summary: AnnotatedString?,
  checked: Boolean,
  onCheckedChange: (Boolean) -> Unit,
  modifier: Modifier = Modifier,
  enabled: Boolean = true,
) {
  Preference(
    title = title,
    modifier = modifier.toggleable(checked, enabled, Role.Switch, onValueChange = onCheckedChange),
    enabled = enabled,
    summary = summary?.let { { Text(it) } },
    widget = {
      Switch(
        checked = checked,
        onCheckedChange = null,
        modifier = Modifier.padding(PaddingValues(PreferencePadding)),
        enabled = enabled,
      )
    },
  )
}

/**
 * A preference with a slider over `min..max` with `steps` positions between its ends; the number at
 * its end shows [shown] while the slider is idle and the position under the thumb while it moves.
 * The value is stored when the thumb is released.
 */
@Composable
fun SliderPreference(
  title: String,
  summary: AnnotatedString?,
  min: Int,
  max: Int,
  steps: Int,
  value: Int,
  shown: Int,
  onValueChangeFinished: (Int) -> Unit,
  modifier: Modifier = Modifier,
  enabled: Boolean = true,
  shownPositions: List<Int> = emptyList(),
) {
  var moving by remember(value) { mutableStateOf<Float?>(null) }
  val position = moving ?: value.toFloat()
  Preference(
    title = title,
    modifier = modifier,
    enabled = enabled,
    summary = {
      Column {
        if (summary != null) Text(summary)
        Row(verticalAlignment = Alignment.CenterVertically) {
          IntSlider(
            value = position,
            onValueChange = { moving = it },
            modifier = Modifier.weight(1f),
            enabled = enabled,
            valueRange = min.toFloat()..max.toFloat(),
            steps = steps,
            onValueChangeFinished = {
              moving?.let {
                val released = it.roundToInt()
                onValueChangeFinished(released)
                // The stored value stays, so no new one ends the move.
                if (released == value) moving = null
              }
            },
          )
          Box(modifier = Modifier.padding(start = PreferencePadding)) {
            RollingNumber(
              number =
                if (moving == null) shown
                else shownAt(position, min, max, steps, shownPositions),
              color = MaterialTheme.colorScheme.onSurface,
              style = MaterialTheme.typography.bodyLarge,
              length = VALUE_DIGITS,
            )
          }
        }
      }
    },
  )
}

/**
 * The number a slider shows while its thumb is at [position]: that of the step the thumb is on in
 * [shownPositions], or the value itself when the slider names none.
 */
private fun shownAt(
  position: Float,
  min: Int,
  max: Int,
  steps: Int,
  shownPositions: List<Int>,
): Int {
  val step = ((position - min) * (steps + 1) / (max - min)).roundToInt()
  return shownPositions.getOrNull(step) ?: position.roundToInt()
}

/**
 * A preference whose tap opens a menu of [entries]; the entry whose value is [selected] is
 * highlighted.
 */
@Composable
fun <T> DropdownPreference(
  title: String,
  summary: AnnotatedString?,
  entries: List<Pair<T, String>>,
  selected: T,
  onSelect: (T) -> Unit,
  modifier: Modifier = Modifier,
  enabled: Boolean = true,
) {
  var open by remember { mutableStateOf(false) }
  Box(modifier = modifier) {
    Box(modifier = Modifier.fillMaxWidth().padding(horizontal = PreferencePadding)) {
      DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
        for ((value, label) in entries) {
          DropdownMenuItem(
            text = { Text(label) },
            onClick = {
              open = false
              onSelect(value)
            },
            modifier =
              Modifier.testTag(entryTag(label))
                .then(
                  if (value == selected) {
                    Modifier.background(MaterialTheme.colorScheme.secondaryContainer)
                  } else {
                    Modifier
                  }
                ),
          )
        }
      }
    }
    Preference(
      title = title,
      enabled = enabled,
      summary = summary?.let { { Text(it) } },
      onClick = { open = true },
    )
  }
}
