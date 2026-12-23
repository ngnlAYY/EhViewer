package moe.tarsin.ehviewer.rust.ui.settings

import androidx.compose.foundation.layout.BoxScope
import androidx.compose.runtime.Composable
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.test.junit4.AndroidComposeTestRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import moe.tarsin.ehviewer.rust.ui.FakeSession
import moe.tarsin.ehviewer.rust.ui.capture
import moe.tarsin.ehviewer.rust.ui.show
import uniffi.ehviewer.FilterSnapshot
import uniffi.ehviewer.RowId
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsSnapshot

/**
 * Renders a settings page the way the original application's screenshot tests render theirs and
 * compares it with the baseline of [directory]: the focus is cleared before each capture, so a
 * blinking cursor cannot make images differ.
 */
internal class SettingsShots(
  private val rule: AndroidComposeTestRule<*, *>,
  private val directory: String,
) {
  private lateinit var focus: FocusManager

  /** Shows [content] in the application's theme. */
  fun show(content: @Composable BoxScope.() -> Unit) = rule.show {
    focus = LocalFocusManager.current
    content()
  }

  /** Shows the settings page [kind] titled [title] over [snapshot]. */
  fun settings(snapshot: SettingsSnapshot?, kind: SettingsKind, title: String): FakeSession {
    val shell = settingsSession()
    shell.settings = FakeSettingsPage(snapshot)
    show { SettingsScreen(stackEntry(title), kind, shell, LABELS) }
    return shell
  }

  /** Shows the filter page over [snapshot]. */
  fun filter(snapshot: FilterSnapshot?): FakeSession {
    val shell = settingsSession()
    shell.filter = FakeFilterPage(snapshot)
    show { FilterScreen(stackEntry("Blockers"), shell, LABELS) }
    return shell
  }

  /** Scrolls the page to the row [id]. */
  fun scrollTo(id: RowId) {
    rule.onNodeWithTag(preferenceTag(id.name)).performScrollTo()
  }

  /** Taps the row [id] after scrolling to it. */
  fun tap(id: RowId) {
    rule.onNodeWithTag(preferenceTag(id.name)).performScrollTo().performClick()
    rule.waitForIdle()
  }

  /** Gives the page of [shell] a new snapshot, as a change notice does. */
  fun update(shell: FakeSession, snapshot: SettingsSnapshot) {
    shell.settings.current = snapshot
    shell.changes.tryEmit(ENTRY)
    rule.waitForIdle()
  }

  /** Types [text] into the text field of the add dialog. */
  fun type(text: String) {
    rule.onNodeWithTag(FILTER_TEXT_TAG).performTextInput(text)
    rule.waitForIdle()
  }

  /** Compares the screen with the baseline [name] of the directory. */
  fun capture(name: String) {
    rule.runOnIdle { focus.clearFocus(force = true) }
    rule.capture(directory, name)
  }
}
