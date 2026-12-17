package moe.tarsin.ehviewer.rust.ui.reader

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import moe.tarsin.ehviewer.rust.ui.DialogLabels
import uniffi.ehviewer.ReaderDialog
import uniffi.ehviewer.ReaderSettingsPage
import uniffi.ehviewer.ReaderSettingsView
import uniffi.ehviewer.ReaderTexts

/** The test tag of the password dialog's field. */
const val PASSWORD_FIELD_TAG = "reader-password-field"

/** The test tag of the password dialog's confirm button. */
const val PASSWORD_CONFIRM_TAG = "reader-password-confirm"

/** The test tag of the page sheet's action named [name]. */
fun pageActionTag(name: String): String = "reader-page-action-$name"

/** The password dialog of a locked archive; leaving it leaves the reader. */
@Composable
internal fun PasswordDialog(
  session: ReaderSession,
  dialog: ReaderDialog.Password,
  texts: ReaderTexts,
  labels: DialogLabels,
) {
  val field = rememberTextFieldState()
  AlertDialog(
    onDismissRequest = session::passwordDismissed,
    title = { Text(texts.passwordTitle, style = MaterialTheme.typography.headlineSmall) },
    text = {
      OutlinedTextField(
        state = field,
        modifier = Modifier.testTag(PASSWORD_FIELD_TAG),
        label = { Text(texts.passwordHint) },
        isError = dialog.error != null,
        trailingIcon = dialog.error?.let { { Icon(Icons.Filled.Info, contentDescription = null) } },
        supportingText = dialog.error?.let { { Text(it) } },
        lineLimits = androidx.compose.foundation.text.input.TextFieldLineLimits.SingleLine,
      )
    },
    confirmButton = {
      TextButton(
        onClick = { session.passwordEntered(field.text.toString()) },
        enabled = !dialog.busy,
        modifier = Modifier.testTag(PASSWORD_CONFIRM_TAG),
      ) {
        Text(labels.confirm)
      }
    },
  )
}

/** The sheet of the actions of page [index]; each action closes it. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun PageSheet(session: ReaderSession, index: Int, texts: ReaderTexts) {
  val state = rememberModalBottomSheetState()
  val scope = rememberCoroutineScope()
  fun act(run: () -> Unit) {
    run()
    scope.launch {
      state.hide()
      session.dismissDialog()
    }
  }
  ModalBottomSheet(
    onDismissRequest = session::dismissDialog,
    modifier = Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top)),
    sheetState = state,
    contentWindowInsets = { WindowInsets() },
  ) {
    Column(Modifier.verticalScroll(rememberScrollState()).navigationBarsPadding()) {
      PageAction(Icons.Default.Refresh, texts.actionRefresh, "refresh") {
        act { session.retry(index, false) }
      }
      PageAction(
        moe.tarsin.ehviewer.rust.ui.component.EhIcons.Visibility,
        texts.actionViewOriginal,
        "original",
      ) {
        act { session.retry(index, true) }
      }
      PageAction(Icons.Default.Share, texts.actionShare, "share") { act { session.share(index) } }
      PageAction(ReaderIcons.FileCopy, texts.actionCopy, "copy") { act { session.copy(index) } }
      PageAction(ReaderIcons.Save, texts.actionSave, "save") { act { session.save(index) } }
      PageAction(ReaderIcons.Save, texts.actionSaveTo, "save-to") { act { session.saveTo(index) } }
    }
  }
}

@Composable
private fun PageAction(icon: ImageVector, text: String, name: String, onClick: () -> Unit) {
  Row(
    modifier =
      Modifier.fillMaxWidth()
        .height(56.dp)
        .clickable(onClick = onClick)
        .padding(horizontal = 16.dp)
        .testTag(pageActionTag(name)),
    verticalAlignment = Alignment.CenterVertically,
  ) {
    Icon(imageVector = icon, contentDescription = null)
    Spacer(modifier = Modifier.size(32.dp))
    Text(text = text)
  }
}

/**
 * The settings sheet: three pages under tabs, the last without a scrim so the pages show through.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SettingsSheet(
  session: ReaderSession,
  page: ReaderSettingsPage,
  settings: ReaderSettingsView,
  texts: ReaderTexts,
  webtoon: Boolean,
) {
  val pagerState = rememberPagerState(page.ordinal) { SETTINGS_PAGES.size }
  val scope = rememberCoroutineScope()
  LaunchedEffect(pagerState) {
    snapshotFlow { pagerState.currentPage }.collect { session.settingsPage(SETTINGS_PAGES[it]) }
  }
  val scrim by
    animateColorAsState(
      targetValue =
        if (page == ReaderSettingsPage.COLOR_FILTER) Color.Transparent
        else BottomSheetDefaults.ScrimColor,
      label = "ScrimColor",
    )
  ModalBottomSheet(
    onDismissRequest = session::dismissDialog,
    modifier = Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top)),
    scrimColor = scrim,
    dragHandle = null,
    contentWindowInsets = { WindowInsets() },
  ) {
    val tabs = listOf(texts.tabMode, texts.tabGeneral, texts.tabColorFilter)
    Column(Modifier.fillMaxSize()) {
      PrimaryTabRow(
        selectedTabIndex = pagerState.currentPage,
        containerColor = BottomSheetDefaults.ContainerColor,
      ) {
        tabs.forEachIndexed { index, title ->
          Tab(
            selected = pagerState.currentPage == index,
            onClick = { scope.launch { pagerState.animateScrollToPage(index) } },
            text = { Text(text = title) },
            unselectedContentColor = MaterialTheme.colorScheme.onSurface,
            modifier = Modifier.testTag(settingsTabTag(index)),
          )
        }
      }
      HorizontalPager(state = pagerState, verticalAlignment = Alignment.Top) { index ->
        ProvideTextStyle(value = MaterialTheme.typography.labelLarge) {
          when (index) {
            0 -> ReaderModeSettings(session, settings, texts, webtoon)
            1 -> ReaderGeneralSettings(session, settings, texts)
            else -> ReaderColorSettings(session, settings, texts)
          }
        }
      }
    }
  }
}

/** The pages of the settings sheet in tab order. */
private val SETTINGS_PAGES =
  listOf(ReaderSettingsPage.MODE, ReaderSettingsPage.GENERAL, ReaderSettingsPage.COLOR_FILTER)

/** The test tag of the settings sheet's tab at [index]. */
fun settingsTabTag(index: Int): String = "reader-settings-tab-$index"
