package moe.tarsin.ehviewer.rust.ui.settings

import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.testTag
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import moe.tarsin.ehviewer.rust.ui.ShellSession
import moe.tarsin.ehviewer.rust.ui.component.EhIcons
import uniffi.ehviewer.RowControl
import uniffi.ehviewer.RowId
import uniffi.ehviewer.SettingsKind
import uniffi.ehviewer.SettingsPageInterface
import uniffi.ehviewer.SettingsRow
import uniffi.ehviewer.StackEntry

/** The test tag of the scrolling content of a settings page. */
const val SETTINGS_LIST_TAG = "settings-list"

/** The test tag of the progress dialog that shows while a step runs. */
const val SETTINGS_BUSY_TAG = "settings-busy"

/** The rows whose change moves the theme. */
private val THEME_ROWS =
  setOf(RowId.DARK_THEME, RowId.BLACK_DARK_THEME, RowId.HARMONIZE_CATEGORY_COLOR)

/**
 * A settings page: the hub or one of the pages of rows Rust shows. [entry] is the stack entry whose
 * handle the page follows and whose title the top bar shows; the page asks Rust for its snapshot
 * again whenever the entry changes and sends every input to the handle.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(
  entry: StackEntry,
  kind: SettingsKind,
  session: ShellSession,
  labels: DialogLabels,
) {
  val page = remember(entry.id, kind) { session.settingsPage(entry.id, kind) }
  val snapshot = rememberSnapshot(session, entry.id) { page.snapshot() }
  val scroll = TopAppBarDefaults.pinnedScrollBehavior()
  val snackbar = remember { SnackbarHostState() }
  val notice = snapshot?.notice
  LaunchedEffect(notice) {
    if (notice != null) {
      snackbar.showSnackbar(notice)
      page.dismissNotice()
    }
  }
  Scaffold(
    topBar = {
      PageTopBar(entry.title, entry.root, session, scrollBehavior = scroll)
    },
    snackbarHost = { SnackbarHost(snackbar) },
  ) { padding ->
    Column(
      modifier =
        Modifier.nestedScroll(scroll.nestedScrollConnection)
          .verticalScroll(rememberScrollState())
          .padding(padding)
          .animateContentSize()
          .testTag(SETTINGS_LIST_TAG)
    ) {
      snapshot?.rows?.forEach { row -> key(row.id) { SettingRow(row, page, session) } }
    }
  }
  snapshot?.dialog?.let { SettingsDialogs(it, page, labels) }
  snapshot?.busy?.let { BusyDialog(it) }
}

@Composable
private fun SettingRow(row: SettingsRow, page: SettingsPageInterface, session: ShellSession) {
  val modifier = Modifier.testTag(preferenceTag(row.id.name))
  val summary = row.summary?.toAnnotated()
  when (val control = row.control) {
    RowControl.Page ->
      TextPreference(
        title = row.title,
        summary = null,
        modifier = modifier,
        icon = { Icon(row.id.icon(), contentDescription = null) },
        onClick = { page.tap(row.id) },
      )
    RowControl.Action ->
      TextPreference(row.title, summary, modifier, row.enabled, onClick = { page.tap(row.id) })
    RowControl.Info -> TextPreference(row.title, summary, modifier, row.enabled)
    is RowControl.Link ->
      TextPreference(
        row.title,
        summary,
        modifier,
        row.enabled,
        onClick = { page.openLink(control.url) },
      )
    is RowControl.Switch ->
      SwitchPreference(
        title = row.title,
        summary = summary,
        checked = control.checked,
        onCheckedChange = {
          page.setSwitch(row.id, it)
          if (row.id in THEME_ROWS) session.reloadTheme()
        },
        modifier = modifier,
        enabled = row.enabled,
      )
    is RowControl.Choice ->
      DropdownPreference(
        title = row.title,
        summary = summary,
        entries = control.entries.map { it.value to it.label },
        selected = control.selected,
        onSelect = {
          page.choose(row.id, it)
          if (row.id in THEME_ROWS) session.reloadTheme()
        },
        modifier = modifier,
        enabled = row.enabled,
      )
    is RowControl.Slider ->
      SliderPreference(
        title = row.title,
        summary = summary,
        min = control.min,
        max = control.max,
        steps = control.steps,
        value = control.value,
        shown = control.shown,
        onValueChangeFinished = { page.slide(row.id, it) },
        modifier = modifier,
        enabled = row.enabled,
      )
    is RowControl.Language ->
      DropdownPreference(
        title = row.title,
        summary = summary,
        entries = control.entries.map { it.tag to it.label },
        selected = control.selected,
        onSelect = { page.chooseLanguage(it) },
        modifier = modifier,
        enabled = row.enabled,
      )
  }
}

/** The icon the hub shows for the page [this] opens. */
private fun RowId.icon() =
  when (this) {
    RowId.EH -> EhIcons.SadPanda
    RowId.DOWNLOAD -> EhIcons.Download
    RowId.PRIVACY -> EhIcons.Security
    RowId.ADVANCED -> EhIcons.Adb
    else -> Icons.Default.Info
  }
